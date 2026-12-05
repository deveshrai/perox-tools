"""Rebuilds a sample's form in the designer the way a person does, from slintdump's JSON
of the original: widgets dragged from the palette onto the canvas, names, properties,
events and actions set in the inspector, values code uses exposed with its "use from
code" toggle. What the designer can't do is logged as a gap (left for the Source view);
what goes wrong is a failure. Then the result is compared with the original."""
import json, re, subprocess, time

from core.session import NotOnScreen

STRING = re.compile(r'^"((?:[^"\\]|\\.)*)"$')
NUMBER = re.compile(r'^(-?\d+(?:\.\d+)?)(px|phx|%|ms|s|deg|)$')
HORIZONTAL = ("HorizontalBox", "HorizontalLayout")
CONTAINERS = ("VerticalBox", "HorizontalBox", "GridBox", "VerticalLayout", "HorizontalLayout",
              "GridLayout", "Rectangle", "GroupBox", "ScrollView", "TabWidget", "Tab", "Flickable",
              "TouchArea")


def pkey(path):
    return "#" + ".".join(map(str, path))


def dump(slintdump, path):
    return json.loads(subprocess.check_output([slintdump, path]))


class FormReplay:
    def __init__(self, session, slintdump, form_path):
        self.s, self.r = session, session.report
        self.slintdump, self.form = slintdump, form_path
        session.form = form_path
        self.actions = []
        self.root = {}     # the original's root properties: name -> ("link", "id.prop") | ("value", default)
        self.exposed = {}  # original root property -> the name the designer gave it

    def log(self, kind, msg):
        self.r.log(kind, msg)

    # The form's state, read from the IDE (unsaved edits included)

    def tree(self):
        return self.s.x("designer.tree", {"path": self.form})

    def tree_at(self, path):
        t = self.tree()["root"]
        for i in path:
            t = t["children"][i]
        return t

    # Selecting

    def select(self, path):
        """Clicks the element's row in the Objects tree; checks it's the one selected."""
        for attempt in range(3):
            self.s.click(f"designer.object.{path}", settle=0.5)
            got = self.tree().get("selected")
            if got == path:
                if attempt:
                    self.log("warn", f"selecting {path} took {attempt + 1} clicks")
                return True
        self.log("fail", f"clicked {path}'s row in Objects 3 times, {got} is selected")
        return False

    # Properties

    def has_field(self, name):
        return self.s.find(f"designer.field.{name}")

    def set_prop(self, path, name, value, kind):
        if not self.has_field(name):
            self.log("gap", f"{pkey(path)} {kind}.{name}: no field in the inspector (value {value})")
            return False
        m = STRING.match(value)
        if m:
            self.s.type_field(name, m.group(1).replace('\\"', '"').replace("\\\\", "\\"))
            return True
        if value in ("true", "false"):
            # A checkbox, off to start with: on by a click.
            if value == "true":
                self.s.click(f"designer.field.{name}", 0.15, 0.5, settle=0.4)
            return True
        n = NUMBER.match(value)
        if n:
            self.s.type_field(name, n.group(1) if n.group(2) in ("px", "") else value)
            return True
        if re.match(r"^[a-z][a-z0-9-]*$", value) or re.match(r"^\w+\.[a-z0-9-]+$", value):
            choice = value.rsplit(".", 1)[-1]
            self.s.click(f"designer.field.{name}", settle=0.5)
            if f"{name}.{choice}" in self.s.fields():
                self.s.click(f"designer.field.{name}.{choice}", settle=0.5)
                return True
            self.s.press("escape")
            self.log("gap", f"{pkey(path)} {kind}.{name}: `{value}` isn't one of the choices")
            return False
        self.log("gap", f"{pkey(path)} {kind}.{name}: an expression (`{value}`), not editable in the inspector")
        return False

    def trim(self, path, e):
        """Resets, with each property's reset button, what the palette or the template
        set that the original doesn't."""
        want = dict(e["props"])
        for name, value in list(self.tree_at(path)["props"].items()):
            if name in want:
                continue
            if self.has_field(f"reset.{name}"):
                self.s.click(f"designer.field.reset.{name}", settle=0.6)
                if name in self.tree_at(path)["props"]:
                    self.log("fail", f"{pkey(path)} {e['kind']}.{name}: its reset button didn't remove it")
            else:
                self.log("gap", f"{pkey(path)} {e['kind']}.{name}: set on drop (`{value}`), and no reset button")

    # Root properties and code

    def read_root_props(self, props):
        for p in props:
            src = p["source"]
            m = re.match(r"^(?:in-out |in |out )?property\s*<[^>]+>\s*([\w-]+)\s*<=>\s*([\w-]+\.[\w-]+)\s*;", src)
            if m:
                self.root[m.group(1)] = ("link", m.group(2))
                continue
            m = re.match(r"^(?:in-out |in |out )?property\s*<[^>]+>\s*([\w-]+)\s*(?::\s*(.*?))?\s*;$", src)
            if m:
                self.root[m.group(1)] = ("value", m.group(2))

    def expose(self, path, prop, orig, kind):
        """Clicks the property's "use from code" toggle; remembers the name it got."""
        if not self.has_field(f"expose.{prop}"):
            self.log("gap", f"{pkey(path)} {kind}.{prop}: no 'use from code' toggle (for root.{orig})")
            return
        self.s.click(f"designer.field.expose.{prop}", settle=0.8)
        el = self.tree_at(path)
        name = f"{el['id']}_{prop}".replace("-", "_") if el["id"] else None
        self.exposed[orig] = name
        self.log("info", f"root.{orig} is {name} (use from code on {pkey(path)} {kind}.{prop})")

    def wire(self, path, kind, h):
        """A handler as a person makes one: a button's or menu item's through its Action
        menu (making the action on the window first if needed); another widget's by typing
        the callback's name into its `on <event>` field."""
        body = h["body"].strip()
        m = re.match(r"^root\.(\w+)\((.*)\);?$", body)
        if not m:
            self.log("gap", f"{pkey(path)} {kind}.{h['event']}: code (`{body[:60]}`), only in the Source view")
            return
        cb = m.group(1)
        if kind in ("Button", "MenuItem"):
            if cb not in self.actions:
                self.select("#")
                self.s.type_field("#new-action", cb)
                self.actions.append(cb)
                self.select(pkey(path))
            if "#action" in self.s.fields_now():
                self.s.click("designer.field.#action", settle=0.5)
                if f"#action.{cb}" in self.s.fields():
                    self.s.click(f"designer.field.#action.{cb}", settle=0.6)
                    return
                self.s.press("escape")
                self.log("gap", f"{pkey(path)} {kind}: action {cb} isn't in its Action menu")
                return
        field = f"on {h['event']}"
        if self.has_field(field):
            self.s.type_field(field, cb)
            self.actions.append(cb)
            return
        self.log("gap", f"{pkey(path)} {kind}: no field for the `{h['event']}` event")

    # Elements

    def element(self, path, e):
        if e["id"]:
            self.s.type_field("#id", e["id"])
        if e["header"]:
            self.s.type_field("#header", e["header"])
        later = []
        for name, value in e["props"]:
            m = re.match(r"^root\.([\w-]+)$", value)
            if m and self.root.get(m.group(1), ("",))[0] == "value":
                # Bound to a root property with a value: the element shows the value, and
                # code changes it through "use from code".
                default = self.root[m.group(1)][1]
                if default:
                    self.set_prop(path, name, default, e["kind"])
                later.append((name, m.group(1)))
                continue
            self.set_prop(path, name, value, e["kind"])
        for h in e["handlers"]:
            self.wire(path, e["kind"], h)
        for orig, (how, target) in self.root.items():
            if how == "link" and e["id"] and target.split(".")[0] == e["id"]:
                later.append((target.split(".", 1)[1], orig))
        for prop, orig in later:
            self.expose(path, prop, orig, e["kind"])
        self.trim(path, e)

    def drop_point(self, parent_path, parent_kind, kids):
        """Where to drop so the new widget comes last in the parent: inside the trailing
        edge of its last child when that's a plain widget, else the gap after it."""
        parent = f"designer.element.{pkey(parent_path)}"
        P = self.s.wait_for(parent)
        if not kids:
            return (parent, 0.5, 0.5)
        last = f"designer.element.{pkey(parent_path + [len(kids) - 1])}"
        L = self.s.wait_for(last)
        horiz = parent_kind in HORIZONTAL
        if kids[-1] not in CONTAINERS:
            return (last, 0.92, 0.5) if horiz else (last, 0.5, 0.92)
        if horiz:
            gap = (P["x"] + P["w"]) - (L["x"] + L["w"])
            return (parent, ((L["x"] + L["w"] + gap / 2) - P["x"]) / P["w"], 0.5)
        gap = (P["y"] + P["h"]) - (L["y"] + L["h"])
        if gap < 3:
            self.log("warn", f"{pkey(parent_path)}: only {gap:.1f} pt after its last child to drop into")
        return (parent, 0.5, ((L["y"] + L["h"] + gap / 2) - P["y"]) / P["h"])

    def add_children(self, parent_path, children, have=0, parent_kind="VerticalBox", kids=None):
        palette = {k.split(".", 2)[2] for k in self.s.keys("designer.palette.")}
        kids = list(kids or [])
        for i, c in enumerate(children):
            path = parent_path + [have + i]
            try:
                target = self.drop_point(parent_path, parent_kind, kids)
            except NotOnScreen:
                self.log("fail", f"{pkey(parent_path)} isn't drawn on the canvas: can't drop into it")
                return
            if c["kind"] in palette:
                self.s.drag(f"designer.palette.{c['kind']}", target)
            else:
                comps = [k.split(".", 2)[2] for k in self.s.keys("designer.component.")]
                if c["kind"] not in comps:
                    self.log("gap", f"{pkey(path)}: `{c['kind']}` isn't in the widgets palette or the components")
                    continue
                self.s.drag(f"designer.component.{c['kind']}", target)
            if not self.s.find(f"designer.object.{pkey(path)}", "designer.panel.objects"):
                self.log("fail", f"{pkey(path)}: the dropped {c['kind']} isn't in the Objects tree")
                continue
            got = self.tree_at(path)["kind"] if self._exists(path) else None
            if got != c["kind"]:
                self.log("fail", f"{pkey(path)}: dropped {c['kind']}, the form has {got} there")
            self.select(pkey(path))
            kids.append(c["kind"])
            self.element(path, c)
            if c["children"]:
                self.add_children(path, c["children"], parent_kind=c["kind"])

    def _exists(self, path):
        try:
            self.tree_at(path)
            return True
        except (IndexError, KeyError):
            return False

    # The whole form

    def rebuild(self, original_file, component=None):
        """Rebuilds the original's main window (or `component`) into this app's form."""
        orig = dump(self.slintdump, original_file)["components"]
        main = next(c for c in orig if (c["name"] == component if component else
                                         c["exported"] and c["root"]["kind"] in ("Window", "")))
        self.read_root_props(main["properties"])
        self.select("#")
        for n, v in main["root"]["props"]:
            self.set_prop([], n, v, main["root"]["kind"] or "Window")
        kids = main["root"]["children"]
        have = dump(self.slintdump, self.form)["components"][0]["root"]["children"]
        if kids and have and kids[0]["kind"] == have[0]["kind"]:
            # The template's box is the original's first child: fill it.
            self.select("#0")
            for n, v in kids[0]["props"]:
                if dict(have[0]["props"]).get(n) != v:
                    self.set_prop([0], n, v, kids[0]["kind"])
            self.trim([0], kids[0])
            self.add_children([0], kids[0]["children"], parent_kind=kids[0]["kind"])
            self.add_children([], kids[1:], have=1, parent_kind="Window", kids=[have[0]["kind"]])
        else:
            self.add_children([], kids, have=len(have), parent_kind="Window", kids=[h["kind"] for h in have])
        return main

    def as_made(self, row, made):
        """An original row as the designer makes it: a value code uses (`text:
        root.result`, `result` exposed) is the element's own value, and the element is
        named (the toggle names it)."""
        path, kind, el_id, props, handlers = row
        changed = False
        out = []
        for name, value in props:
            m = re.match(r"^root\.([\w-]+)$", value)
            if m and m.group(1) in self.exposed and self.root.get(m.group(1), ("",))[0] == "value":
                default = self.root[m.group(1)][1]
                changed = True
                if default:
                    out.append((name, default))
                continue
            out.append((name, value))
        if changed and el_id is None:
            el_id = next((r[2] for r in made if r[0] == path), None)
        return (path, kind, el_id, sorted(out), handlers)

    def compare(self, main):
        """The original against what was made (both as saved)."""
        got = next(c for c in dump(self.slintdump, self.form)["components"] if c["name"] == main["name"])

        def flat(e, path=()):
            yield (list(path), e["kind"], e["id"], sorted(map(tuple, e["props"])),
                   [(h["event"], h["body"]) for h in e["handlers"]])
            for i, c in enumerate(e["children"]):
                yield from flat(c, path + (i,))

        a, b = list(flat(main["root"])), list(flat(got["root"]))
        a = [self.as_made(row, b) for row in a]
        diffs = []
        for i in range(max(len(a), len(b))):
            if i >= len(a) or i >= len(b) or a[i] != b[i]:
                diffs.append({"original": a[i] if i < len(a) else None, "made": b[i] if i < len(b) else None})
        return {
            "elements": [len(a), len(b)],
            "differing": diffs,
            "callbacks": [[c["source"] for c in main["callbacks"]], [c["source"] for c in got["callbacks"]]],
            "properties": [[p["source"] for p in main["properties"]], [p["source"] for p in got["properties"]]],
            "exposed": self.exposed,
        }

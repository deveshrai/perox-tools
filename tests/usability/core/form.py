"""Rebuilds a sample's form in the designer the way a person does, from slintdump's JSON
of the original: widgets dragged from the palette onto the canvas, names, properties,
events and actions set in the inspector, values code uses exposed with its "use from
code" toggle. What the designer can't do is logged as a gap (left for the Source view);
what goes wrong is a failure. Then the result is compared with the original."""
import json, os, re, subprocess, time


# The choice properties (the designer's catalog::enum_type): a bare value is one of
# their choices even when an element has that name (`alignment: start` beside a
# `start` button).
ENUM_PROPS = {"input-type", "horizontal-alignment", "vertical-alignment", "wrap", "overflow",
              "image-fit", "fit", "alignment", "mouse-cursor", "kind", "flex-direction",
              "flex-wrap", "cross-axis-alignment", "cross-axis-self-alignment",
              "accessible-role"}


def unesc(v):
    """`\\u{b7}` read as `·`: the same string (Android types the escape, adb's input
    being ASCII only)."""
    return re.sub(r"\\u\{([0-9a-fA-F]+)\}", lambda m: chr(int(m.group(1), 16)), v) if isinstance(v, str) else v

from core.code import CodeTyper
from core.session import NotOnScreen

STRING = re.compile(r'^"((?:[^"\\]|\\.)*)"$')
NUMBER = re.compile(r'^(-?\d+(?:\.\d+)?)(px|phx|%|ms|s|deg|)$')
HORIZONTAL = ("HorizontalBox", "HorizontalLayout")
# Not on the canvas (the tray under it, or the window's menu bar).
NON_VISUAL = ("Timer", "MenuBar")
# Parents that place their children themselves; anything else places them freely.
LAYOUTS = ("VerticalBox", "HorizontalBox", "GridBox", "VerticalLayout", "HorizontalLayout",
           "GridLayout")
def forwards(h):
    """Whether a handler is one the designer can wire: `root.x(...)` called with just the
    event's own parameters (`picked(index) => { root.size_picked(index); }`, a Button's
    `clicked => { root.x(); }`). The designer's Action menu and on-event fields forward the
    event's parameters, so a call with other arguments (`root.sugar_changed(-1)`,
    `root.drink_picked(d.name)`) is typed, with its callback's declaration."""
    m = re.match(r"^root\.(\w+)\((.*)\);?$", h["body"].strip())
    hm = re.match(r"^\s*[\w-]+\s*(?:\(([^)]*)\))?\s*=>", h["source"])
    if not m or not hm:
        return False
    args = [a.strip() for a in m.group(2).split(",") if a.strip()]
    params = [a.strip() for a in (hm.group(1) or "").split(",") if a.strip()]
    return args == params


# CSS colour names Slint takes as brushes (the ones samples use, and the common rest).
COLOUR_NAMES = {"transparent", "black", "white", "red", "green", "blue", "yellow", "orange",
                "purple", "gray", "grey", "silver", "maroon", "navy", "teal", "olive", "lime",
                "aqua", "fuchsia", "cyan", "magenta", "pink", "brown", "gold"}

# Built-in parents that place children freely (by x and y).
FREE = ("Rectangle", "Window", "Dialog", "PopupWindow", "TouchArea", "Flickable", "ContextMenuArea",
        "Tab", "GroupBox", "ScrollView", "")
CONTAINERS = ("VerticalBox", "HorizontalBox", "GridBox", "VerticalLayout", "HorizontalLayout",
              "GridLayout", "Rectangle", "GroupBox", "ScrollView", "TabWidget", "Tab", "Flickable",
              "TouchArea", "ListView")


def pkey(path):
    return "#" + ".".join(map(str, path))


def reindent(source):
    """A statement's lines with their common indentation taken off (the first line has
    none, from the dump)."""
    lines = source.split("\n")
    rest = [l for l in lines[1:] if l.strip()]
    # A block's closing line lines up with its first: the least indented of the rest.
    cut = min((len(l) - len(l.lstrip()) for l in rest), default=0)
    return [lines[0]] + [l[cut:] for l in lines[1:]]


def dump(slintdump, path):
    # Windows sometimes fails to start a process at all (0xC0000142, its DLLs couldn't
    # initialise: a busy desktop after many quick starts); a moment later it starts.
    if isinstance(path, str) and path.startswith("/data/"):
        # A file on an Android device: dumped from a copy here.
        from core import device
        import tempfile
        local = os.path.join(tempfile.gettempdir(), "perox-usability-dump-" + os.path.basename(path))
        device.pull(path, local)
        path = local
    for attempt in range(4):
        try:
            return json.loads(subprocess.check_output([slintdump, path]))
        except subprocess.CalledProcessError as e:
            if e.returncode != 0xC0000142 or attempt == 3:
                raise
            time.sleep(1 + attempt)


class FormReplay:
    def __init__(self, session, slintdump, form_path):
        self.s, self.r = session, session.report
        self.slintdump, self.form = slintdump, form_path
        session.form = form_path
        self.actions = []
        self.typed = set()  # root properties declared by typing them (not exposed)
        self.part = False   # rebuilding a part (its properties declared by name)
        self.ids_all, self.ids_made, self.deferred = set(), set(), []  # see set_prop
        self.loop_vars = set()  # a repeater's item and index names
        self.code_later = []  # (path, lines) typed into the Source view after the tree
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

    def has_children(self, path):
        try:
            return bool(self.tree_at(path)["children"])
        except (IndexError, KeyError):
            return False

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
        """Whether the inspector has `name`, scrolling to it and opening closed sections
        (Size and layout, Animations…) to look for it."""
        if self.s.find(f"designer.field.{name}"):
            return True
        for key in [k for k in self.s.fields_now() if k.startswith("#section-closed.")]:
            self.s.click(f"designer.field.{key}", settle=0.5)
            if self.s.find(f"designer.field.{name}"):
                return True
        return False

    def set_prop(self, path, name, value, kind):
        # Already so (a template's value): nothing to do.
        have = self.tree_at(path)["props"].get(name)
        if have is not None and have.replace(" ", "") == value.replace(" ", ""):
            return True
        if have is not None and name in ENUM_PROPS and have.rsplit(".", 1)[-1] == value.rsplit(".", 1)[-1]:
            # The designer writes `LayoutAlignment.start` when the form has an element
            # called `start`: the same choice.
            return True
        if not self.has_field(name):
            self.log("gap", f"{pkey(path)} {kind}.{name}: no field in the inspector (value {value})")
            return False
        m = STRING.match(value)
        if m and name == "font-family":
            # A drop-down of the project's fonts, and a field for an installed one.
            family = m.group(1)
            self.s.click(f"designer.field.{name}", settle=0.5)
            if f"{name}.{family}" in self.s.fields():
                self.s.click(f"designer.field.{name}.{family}", settle=0.5)
                return True
            if f"{name}.#installed" not in self.s.fields():
                self.s.press("escape")
                self.log("gap", f"{pkey(path)} {kind}.{name}: no way to choose the font `{family}`")
                return False
            self.s.click(f"designer.field.{name}.#installed", settle=0.3)
            self.s.type_text(family)
            self.s.press("return")
            self.s.pause(0.6)
            return True
        if m and self.s.driver.name == "android" and not m.group(1).isascii():
            # adb types ASCII only: the string as an expression, where the driver types
            # `·` as its escape (`"Low so far \\u{b7} average"`), the same string.
            return self.bind(path, name, value, kind)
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
        # A choice: `center`, `TextHorizontalAlignment.center`; not `root.cup` or
        # `parent.width`, which are expressions.
        names = self.ids_all | self.loop_vars
        # A colour's name (`fill: transparent`) is a brush, set as an expression: a colour
        # field opens a picker, not a list of choices.
        colour = value in COLOUR_NAMES
        if not colour and ((re.match(r"^[a-z][a-z0-9-]*$", value)
                            and (value not in names or name in ENUM_PROPS))
                           or re.match(r"^[A-Z]\w*\.[a-z0-9-]+$", value)):
            choice = value.rsplit(".", 1)[-1]
            self.s.click(f"designer.field.{name}", settle=0.3)
            # Its choices once the drop-down is drawn (a moment on a busy machine).
            opened = self.s.fields()
            for attempt in range(2):
                t = time.time()
                while not any(k.startswith(f"{name}.") for k in opened) and time.time() - t < 2:
                    time.sleep(0.2)
                    opened = self.s.fields()
                if any(k.startswith(f"{name}.") for k in opened) or attempt:
                    break
                # Not open yet: once more, as a person clicks again.
                self.s.click(f"designer.field.{name}", settle=0.3)
                opened = self.s.fields()
            if f"{name}.{choice}" in opened:
                self.s.click(f"designer.field.{name}.{choice}", settle=0.5)
                return True
            if any(k.startswith(f"{name}.") for k in opened):
                # Open, without it: closed with Escape (it only closes a drop-down).
                self.s.press("escape")
                self.log("gap", f"{pkey(path)} {kind}.{name}: `{value}` isn't one of the choices")
                return False
            # Nothing opened (no Escape then: in the designer it selects the parent).
            if not getattr(self, "shot_menu", False):
                self.shot_menu = True
                self.log("warn", f"{pkey(path)} {kind}.{name}: its drop-down didn't open when clicked twice")
                self.r.screenshot(self.s, f"menu-not-open-{name}")
            # Not a menu: a name (a repeater's `item`), bound as an expression.
        # An expression naming an element that isn't made yet waits for it, as a person
        # adds the TouchArea before writing `area.has-hover` (until then the form doesn't
        # compile, and the canvas keeps its last picture).
        missing = [i for i in re.findall(r"\b([a-z_][\w-]*)\.", value)
                   if i in self.ids_all and i not in self.ids_made]
        if missing:
            self.deferred.append((list(path), name, value, kind))
            self.log("info", f"{pkey(path)} {kind}.{name}: `{value[:50]}` set after {', '.join(sorted(set(missing)))} is made")
            return True
        return self.bind(path, name, value, kind)

    def bind(self, path, name, value, kind):
        """An expression, with the property's bind button: click it, type, Enter."""
        if not self.has_field(f"bind.{name}") and self.has_field(name):
            # Already an expression field (a component's struct property): typed into.
            self.s.type_field(name, value)
            self.s.pause(0.6)
            got = self.tree_at(path)["props"].get(name)
            if unesc(got or "").replace(" ", "") == value.replace(" ", ""):
                return True
        if not self.has_field(f"bind.{name}"):
            self.log("gap", f"{pkey(path)} {kind}.{name}: no way to bind it to `{value[:60]}` in the inspector")
            if not getattr(self, "shot_bind", False):
                self.shot_bind = True
                self.r.screenshot(self.s, f"no-bind-{name}")
            return False
        for wait in (0.4, 1.2):
            # The expression field takes the keyboard a frame or two after the click
            # (longer on a busy machine): typed too soon, the keys go nowhere.
            self.s.click(f"designer.field.bind.{name}", settle=wait)
            self.s.type_text(value)
            if wait > 0.4 and not getattr(self, "shot_bind_typed", False):
                # The second try: how it looks with the expression typed, before Enter.
                self.shot_bind_typed = True
                self.r.screenshot(self.s, f"bind-typed-{name}")
            self.s.press("return")
            self.s.pause(0.6)
            got = self.tree_at(path)["props"].get(name)
            if unesc(got or "").replace(" ", "") == value.replace(" ", ""):
                break
        if unesc(got or "").replace(" ", "") != value.replace(" ", ""):
            self.log("fail", f"{pkey(path)} {kind}.{name}: bound to `{value[:60]}`, the form has `{got}`")
            return False
        return True

    def gone(self, path, name, wait=3.0):
        """Whether `name` has left the element (the form catches up a moment later on a
        busy machine)."""
        t = time.time()
        while time.time() - t < wait:
            if name not in self.tree_at(path)["props"]:
                return True
            time.sleep(0.2)
        return False

    def slot(self, path, e):
        """Where the original takes the children it's given (`@children`, in a part):
        the palette's Children entry dropped on its row in the Objects tree, after its
        own children."""
        if "@children" not in [o.strip() for o in e.get("others", [])]:
            return
        if not self.s.find("designer.palette.@children", "designer.panel.palette", tries=24):
            self.log("gap", f"{pkey(path)}: no Children entry in the palette for its @children")
            return
        self.s.drag("designer.palette.@children", self.tree_target(path))
        self.s.pause(0.8)
        if "@children" not in open(self.form, encoding="utf-8").read() and not self._has_slot():
            self.log("fail", f"{pkey(path)}: the Children entry dropped on its row didn't add @children")

    def _has_slot(self):
        """@children in the form as it is in the IDE (not yet saved)."""
        try:
            r = self.s.x("file.read", {"path": self.form})
            return "@children" in (r.get("text", "") if isinstance(r, dict) else str(r))
        except Exception:
            return False

    def unplace(self, path, e):
        """Dropped where children are placed freely, it got the drop point's `x`, `y`
        (and a starting size): reset those the original doesn't have, as a person who
        wants it to fill its parent does, before anything goes into it."""
        want = dict(e["props"])
        have = self.tree_at(path)["props"]
        for name in ("x", "y", "width", "height"):
            if name in have and name not in want:
                if self.has_field(f"reset.{name}"):
                    self.s.click(f"designer.field.reset.{name}", settle=0.6)
                    if not self.gone(path, name):
                        self.log("fail", f"{pkey(path)} {e['kind']}.{name}: its reset button didn't remove it")
                    self.r.screenshot(self.s, f"reset-missed-{name}")
                else:
                    self.log("gap", f"{pkey(path)} {e['kind']}.{name}: set on drop (`{have[name]}`), and no reset button")

    def trim(self, path, e):
        """Resets, with each property's reset button, what the palette or the template
        set that the original doesn't."""
        want = dict(e["props"])
        for name, value in list(self.tree_at(path)["props"].items()):
            if name in want:
                continue
            if self.has_field(f"reset.{name}"):
                self.s.click(f"designer.field.reset.{name}", settle=0.6)
                if not self.gone(path, name):
                    self.log("fail", f"{pkey(path)} {e['kind']}.{name}: its reset button didn't remove it")
                    self.r.screenshot(self.s, f"reset-missed-{name}")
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
        # Made, or not: the window declares it now (`<=> id.prop`, or, for a property
        # that had a value, the value moved there and the element bound to it).
        if not name or not re.search(rf"property\s*<[^>]+>\s*{re.escape(name)}\s*(<=>|:|;)", "\n".join(self.file_lines())):
            self.save()
        if not name or not re.search(rf"property\s*<[^>]+>\s*{re.escape(name)}\s*(<=>|:|;)", "\n".join(self.file_lines())):
            self.log("fail", f"{pkey(path)} {kind}.{prop}: 'use from code' made no property (for root.{orig})")
            return
        self.exposed[orig] = name
        self.log("info", f"root.{orig} is {name} (use from code on {pkey(path)} {kind}.{prop})")

    def wire(self, path, kind, h):
        """A handler as a person makes one: a button's or menu item's through its Action
        menu (making the action on the window first if needed); another widget's by typing
        the callback's name into its `on <event>` field."""
        body = h["body"].strip()
        m = re.match(r"^root\.(\w+)\((.*)\);?$", body)
        if not m:
            self.code_later.append((path, h["source"]))
            return
        cb = m.group(1)
        if not forwards(h):
            self.code_later.append((path, h["source"]))
            return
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
        m = re.match(r"^for\s+(\w+)(?:\s*\[\s*(\w+)\s*\])?\s+in\b", e.get("header") or "")
        if m:
            self.loop_vars.update(v for v in m.groups() if v)
        if e["id"]:
            self.s.type_field("#id", e["id"])
            self.ids_made.add(e["id"])
        if e["header"]:
            self.s.type_field("#header", e["header"])
        later = []
        for name, value in e["props"]:
            m = re.match(r"^root\.([\w-]+)$", value)
            if m and m.group(1) in self.typed:
                self.set_prop(path, name, value, e["kind"])
                continue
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
            if orig in self.typed:
                continue
            if how == "link" and e["id"] and target.split(".")[0] == e["id"]:
                later.append((target.split(".", 1)[1], orig))
        for prop, orig in later:
            self.expose(path, prop, orig, e["kind"])
        if not e["children"]:
            self.trim(path, e)

    def drop_point(self, parent_path, parent_kind, kids):
        """As _drop_point, but a point outside what an enclosing element shows (the end of
        a ScrollView's content, clipped by the ScrollView: no panning of the canvas brings
        it into sight) goes to the parent's row in the Objects tree, as a person would."""
        t = self._drop_point(parent_path, parent_kind, kids)
        if isinstance(t, tuple) and len(t) == 3 and str(t[0]).startswith("designer.element."):
            try:
                r = self.s.rect(t[0])
                x, y = r["x"] + t[1] * r["w"], r["y"] + t[2] * r["h"]
                for n in range(len(parent_path)):
                    a = self.s.rect(f"designer.element.{pkey(parent_path[:n])}")
                    if not (a["x"] - 1 <= x <= a["x"] + a["w"] + 1 and a["y"] - 1 <= y <= a["y"] + a["h"] + 1):
                        self.log("info", f"{pkey(parent_path)}: the drop point is outside {pkey(parent_path[:n])}, which clips it; dropped on its row in the Objects tree")
                        return self.tree_target(parent_path)
            except Exception:
                pass
        return t

    def _drop_point(self, parent_path, parent_kind, kids):
        """Where to drop so the new widget comes last in the parent: inside the trailing
        edge of its last child when that's a plain widget, else the gap after it."""
        parent = f"designer.element.{pkey(parent_path)}"
        try:
            P = self.s.wait_for(parent, wait=8)
        except NotOnScreen:
            # Not in sight on the canvas (scrolled off in a ScrollView, or too small):
            # its row in the Objects tree takes the drop, as a person would use it.
            # As far as tree_target looks: a big grid's row is dozens of rows above its
            # newest child (the one selected), and a wheel notch scrolls less on Windows.
            if self.s.find(f"designer.object.{pkey(parent_path)}", "designer.panel.objects", tries=160):
                self.log("info", f"{pkey(parent_path)} isn't in sight on the canvas; dropped on its row in the Objects tree")
                return self.tree_target(parent_path)
            raise
        seen = [i for i, k in enumerate(kids) if k not in NON_VISUAL]
        if not seen:
            return (parent, 0.5, 0.5)
        if parent_kind not in LAYOUTS and parent_kind not in FREE:
            # A project component (a Card): where its children go is its own (often a
            # layout, where the drop point picks the place in line). On its row in the
            # Objects tree, a drop goes last.
            return self.tree_target(parent_path)
        if parent_kind not in LAYOUTS:
            # Placed freely: anywhere in it that isn't inside a child it would go into.
            inside = []
            for i in seen:
                # A project component (AdaptiveNav filling the window) takes a drop on it
                # into its own @children, as a container does.
                # So does any child with children of its own (an Image holding a
                # gesture handler's TouchArea, over the whole stage).
                if (kids[i] in CONTAINERS or kids[i] in self.components()
                        or self.has_children(parent_path + [i])):
                    try:
                        inside.append(self.s.rect(f"designer.element.{pkey(parent_path + [i])}"))
                    except Exception:
                        pass
            # A child's box is taken 3 points bigger all round: a 1-pixel line (a chart's
            # grid) is reported 0 wide on Windows but still takes a drop on it. The later
            # points are off the tenths, where grid lines tend to be.
            m = 3
            for fx, fy in ((0.5, 0.5), (0.1, 0.1), (0.9, 0.9), (0.1, 0.9), (0.9, 0.1), (0.5, 0.05), (0.5, 0.95),
                           (0.15, 0.15), (0.35, 0.65), (0.65, 0.35), (0.85, 0.85), (0.05, 0.5)):
                x, y = P["x"] + fx * P["w"], P["y"] + fy * P["h"]
                if not any(r["x"] - m <= x <= r["x"] + r["w"] + m and r["y"] - m <= y <= r["y"] + r["h"] + m
                           for r in inside):
                    return (parent, fx, fy)
            # No room on the canvas: on its row in the Objects tree instead.
            self.log("info", f"{pkey(parent_path)}: its children cover it; dropped on its row in the Objects tree")
            return self.tree_target(parent_path)
        kids = [kids[i] for i in seen]
        # After a project component (a Card), which would take the drop itself: on the
        # parent's row in the Objects tree.
        if kids[-1] in self.components():
            return self.tree_target(parent_path)
        last = f"designer.element.{pkey(parent_path + [seen[-1]])}"
        try:
            L = self.s.wait_for(last)
        except NotOnScreen:
            # The last child isn't drawn (a page shown only sometimes, `if root.tab == 2`):
            # on the parent's row in the Objects tree, where a drop goes last.
            self.log("info", f"{pkey(parent_path)}: its last child isn't drawn; dropped on its row in the Objects tree")
            return self.tree_target(parent_path)
        # After the last child: past its far edge along the layout's direction; a grid
        # reads left to right, so past its right edge (its bottom edge's middle counts as
        # before it).
        horiz = parent_kind in HORIZONTAL or parent_kind in ("GridBox", "GridLayout")
        if kids[-1] not in CONTAINERS:
            return (last, 0.92, 0.5) if horiz else (last, 0.5, 0.92)
        # The room after the last child (points). A finger needs more than a pointer: egui
        # gives a touch a wider reach, so a narrow gap takes the drop into the container
        # beside it.
        least = 12 if self.s.driver.name == "android" else 3
        if horiz:
            gap = (P["x"] + P["w"]) - (L["x"] + L["w"])
            if gap < least:
                self.log("info", f"{pkey(parent_path)}: no room after its last child; dropped on its row in the Objects tree")
                return self.tree_target(parent_path)
            return (parent, ((L["x"] + L["w"] + gap / 2) - P["x"]) / P["w"], 0.5)
        gap = (P["y"] + P["h"]) - (L["y"] + L["h"])
        if gap < least:
            self.log("info", f"{pkey(parent_path)}: no room after its last child; dropped on its row in the Objects tree")
            return self.tree_target(parent_path)
        return (parent, 0.5, ((L["y"] + L["h"] + gap / 2) - P["y"]) / P["h"])

    def components(self):
        """The project's own components (the palette's Components section)."""
        return getattr(self, "_components", set())

    def tree_target(self, path):
        """The element's row in the Objects tree as a drop target, scrolled into sight."""
        key = f"designer.object.{pkey(path)}"
        # (A long tree: far enough up for the window's row with hundreds of rows below.)
        if not self.s.find(key, "designer.panel.objects", tries=160):
            raise NotOnScreen(f"`{key}` isn't in the Objects tree, even scrolled")
        return (key, 0.5, 0.5)

    def add_children(self, parent_path, children, have=0, parent_kind="VerticalBox", kids=None):
        kids = list(kids or [])
        for i, c in enumerate(children):
            path = parent_path + [have + i]
            try:
                target = self.drop_point(parent_path, parent_kind, kids)
            except NotOnScreen as e:
                drawn = [k[len("designer.element."):] for k in self.s.keys("designer.element.")]
                self.log("fail", f"no place to drop {c['kind']} into {pkey(parent_path)}: {str(e)[:120]} "
                                 f"(drawn on the canvas: {drawn})")
                return
            # A 3D View: in Slint an Image holding the gesture handler and touch area the
            # designer's View3D item writes; a person drops that one item.
            view3d = c["kind"] == "Image" and any(k["kind"] == "ScaleRotateGestureHandler" for k in c["children"])
            if view3d and self.s.find("designer.palette.View3D", "designer.panel.palette", tries=24):
                source = "designer.palette.View3D"
            # In the palette (scrolled to), else the project's components.
            elif self.s.find(f"designer.palette.{c['kind']}", "designer.panel.palette", tries=24):
                source = f"designer.palette.{c['kind']}"
            elif self.s.find(f"designer.component.{c['kind']}", "designer.panel.palette", tries=24):
                source = f"designer.component.{c['kind']}"
            else:
                self.log("gap", f"{pkey(path)}: `{c['kind']}` isn't in the widgets palette or the components")
                continue
            count = len(self.tree_at(parent_path)["children"])
            try:
                self.s.drag(source, target)
            except NotOnScreen:
                if not (isinstance(target, tuple) and str(target[0]).startswith("designer.element.")):
                    raise
                # Drawn when the drop point was picked, gone a moment later (its `if`
                # applied, the canvas caught up): its parent's row in the Objects tree.
                self.log("info", f"{pkey(parent_path)} left the canvas before the drop; dropped on its row in the Objects tree")
                target = self.tree_target(parent_path)
                self.s.drag(source, target)
            if len(self.tree_at(parent_path)["children"]) == count:
                # Nothing added at all (rare, cause not found yet: about one drop in a
                # few hundred, on macOS and Windows). Noted, then dropped again as a
                # person would, so one lost drop doesn't put every later step off by one.
                self.log("warn", f"{pkey(path)}: a drop of {c['kind']} on {target} added nothing; dropped again")
                self.r.screenshot(self.s, f"drop-lost-{pkey(path)[1:]}")
                try:
                    target = self.drop_point(parent_path, parent_kind, kids)
                except NotOnScreen:
                    pass
                self.s.drag(source, target)
            if not self.s.find(f"designer.object.{pkey(path)}", "designer.panel.objects"):
                drawn = {k[len("designer.element."):]: self._rect(k) for k in self.s.keys("designer.element.")}
                self.log("fail", f"{pkey(path)}: the dropped {c['kind']} isn't in the Objects tree "
                                 f"(dropped on {target}; on the canvas: {drawn})")
                self.r.screenshot(self.s, f"drop-missed-{pkey(path)[1:]}")
                continue
            got = self.tree_at(path)["kind"] if self._exists(path) else None
            if got != c["kind"]:
                self.log("fail", f"{pkey(path)}: dropped {c['kind']}, the form has {got} there")
            self.select(pkey(path))
            if parent_kind not in LAYOUTS:
                self.unplace(path, c)
            kids.append(c["kind"])
            if view3d:
                # The View3D item wrote its image's source, size and resize handlers (all
                # tied to code by its id): the rest is the person's.
                c = dict(c, props=[pv for pv in c["props"] if pv[0] not in ("source", "width", "height")],
                         handlers=[h for h in c["handlers"] if not h["event"].startswith(("changed", "init"))])
            self.element(path, c)
            # The View3D item made its own gesture handler and touch area.
            if c["children"] and not view3d:
                self.add_children(path, c["children"], parent_kind=c["kind"])
                # Its placeholder size (an empty box has none of its own) once the
                # children give it one.
                self.select(pkey(path))
                self.trim(path, c)
            self.slot(path, c)

    def _exists(self, path):
        try:
            self.tree_at(path)
            return True
        except (IndexError, KeyError):
            return False

    # Code, typed in the form's Source view

    def source_view(self, on):
        self.s.click("designer.tab.Source" if on else "designer.tab.Design", settle=0.8)

    def save(self):
        self.s.press("s", "primary")
        time.sleep(1.2)

    def made(self, component):
        return next(c for c in dump(self.slintdump, self.form)["components"] if c["name"] == component)

    def plan_declarations(self, main):
        """What the replay types as declarations: root properties that aren't simply one
        element's value (models, values in expressions, struct types), and callbacks no
        element's handler names."""
        uses = {}

        def walk(e):
            for _, v in e["props"]:
                for x in re.findall(r"\broot\.([\w-]+)", v):
                    uses.setdefault(x, []).append(v.strip() == f"root.{x}")
            for h in e["handlers"]:
                for x in re.findall(r"\broot\.([\w-]+)", h["body"]):
                    uses.setdefault(x, []).append(False)
            for o in e.get("others", []):
                for x in re.findall(r"\broot\.([\w-]+)", o):
                    uses.setdefault(x, []).append(False)
            if e.get("header"):
                for x in re.findall(r"\broot\.([\w-]+)|\bin\s+([\w-]+)", e["header"]):
                    for y in x:
                        if y:
                            uses.setdefault(y, []).append(False)
            for c in e["children"]:
                walk(c)

        walk(main["root"])
        # A 3D View's wiring is the designer's (its View3D item writes it, and renaming
        # the view renames it): never typed.
        designer_wrote = set()

        def view3ds(e):
            if (e["kind"] == "Image" and e.get("id")
                    and any(k["kind"] == "ScaleRotateGestureHandler" for k in e["children"])):
                for w in ("image", "width", "height", "resized", "view3d"):
                    designer_wrote.update({f"{e['id']}_{w}", f"{e['id']}-{w}"})
            for c in e["children"]:
                view3ds(c)

        view3ds(main["root"])
        lines = []
        for p in main["properties"]:
            if p["name"] in designer_wrote:
                continue
            how = self.root.get(p["name"], ("",))[0]
            u = uses.get(p["name"], [])
            simple = how == "link" or (how == "value" and len(u) == 1 and u[0])
            # A part's properties are what the forms using it set by name: declared as
            # they are, the elements bound to them (an exposed one would be text1_text).
            if self.part and how == "link":
                # An alias names an element (`<=> field.text`): typed once it exists.
                self.code_later.append(([], p["source"]))
                self.typed.add(p["name"])
            elif not simple or self.part:
                lines.append(p["source"])
                self.typed.add(p["name"])
        wired, by_action = set(), set()

        def handlers(e):
            for h in e["handlers"]:
                # Only those the designer wires (which declares their callback too): the
                # call forwards the event's own parameters (see wire()).
                if forwards(h):
                    cb = re.match(r"^root\.(\w+)\(", h["body"].strip()).group(1)
                    wired.add(cb)
                    if e["kind"] in ("Button", "MenuItem"):
                        by_action.add(cb)
            for c in e["children"]:
                handlers(c)

        handlers(main["root"])
        for cb in main["callbacks"]:
            if cb["name"] in designer_wrote:
                continue
            # One with no arguments, shared by events that give some (a LineEdit's
            # `accepted(text)`) and events that don't: declared first, as a person does,
            # or the designer would declare it with the first event's arguments.
            shared = (cb["name"] not in by_action
                      and re.search(r"callback\s+[\w-]+\s*\(\s*\)", cb["source"]))
            if cb["name"] not in wired or shared:
                lines.append(cb["source"])
        return lines

    def type_declarations(self, component, lines, imports=(), top=()):
        """Types imports at the top, the file's structs (`top`) above `component`, and
        declarations at its start."""
        if not lines and not imports and not top:
            return
        self.save()
        self.source_view(True)
        typer = CodeTyper(self.s, self.form, check=False)
        if imports:
            typer.insert_after(0, list(imports))
        if top:
            self.save()
            at = self.made(component)["line"]
            block = []
            for piece in top:
                block += piece.split("\n") + [""]
            typer.insert_after(at - 1, block)
        if lines:
            self.save()
            at = self.made(component)["line"]
            typer.insert_after(at, ["    " + l for l in lines])
        self.save()
        self.source_view(False)
        self.log("info", f"typed {len(imports)} imports, {len(top)} structs and {len(lines)} declarations in the Source view")

    def type_code(self, component):
        """Each element's handler code and other statements, typed at its closing brace."""
        if not self.code_later:
            return
        self.save()
        self.source_view(True)
        typer = CodeTyper(self.s, self.form, check=False)
        for path, source in self.code_later:
            el = self.made(component)["root"]
            try:
                for i in path:
                    el = el["children"][i]
            except (IndexError, KeyError):
                self.log("fail", f"{pkey(path)}: not in the made form, so its code wasn't typed")
                continue
            lines = self.file_lines()
            close = el["close_line"]
            indent = len(lines[close - 1]) - len(lines[close - 1].lstrip()) + 4
            block = [(" " * indent + l.rstrip()) if l.strip() else "" for l in reindent(source)]
            if el.get("open_line") == close:
                # A one-line element (`Button { text: "+"; }`): its closing brace shares
                # the line with the rest. The code goes inside it, before that brace, on
                # lines of its own (Enter, the code, Enter), as a person opens it up.
                self.type_inside_one_line(typer, close, block)
            else:
                typer.insert_after(close - 1, block)
            self.save()
        self.source_view(False)
        self.log("info", f"typed {len(self.code_later)} pieces of code in the Source view")

    def type_inside_one_line(self, typer, line, block):
        """Opens up the one-line element on `line` (1-based) before its closing brace and
        types `block` there."""
        if not typer.focus():
            self.log("fail", f"line {line}: the editor didn't take the keyboard")
            return
        typer.goto(line)
        self.s.press("end")
        time.sleep(0.1)
        text = typer.buffer().split("\n")[line - 1]
        # Back over the closing brace (and any spaces before it).
        back = len(text) - len(text.rstrip()[:-1].rstrip())
        for _ in range(back):
            self.s.press("left")
            time.sleep(0.05)
        typer.type_lines(block, newline_first=True)
        self.s.press("return")
        time.sleep(0.2)
        # The brace came down with the space that was before it (`it; }`): that space
        # goes, so the brace sits at the element's depth.
        for _ in range(4):
            ln, col = typer.cursor()
            rest = typer.buffer().split("\n")[ln - 1][col - 1:]
            if not rest.startswith(" "):
                break
            self.s.press("fdelete")
            time.sleep(0.08)

    def _rect(self, key):
        try:
            r = self.s.locate(key)["points"]
            return f"{r['x']:.0f},{r['y']:.0f} {r['w']:.0f}x{r['h']:.0f}"
        except Exception:
            return "?"

    def file_lines(self):
        return open(self.form, encoding="utf-8").read().split("\n")

    # The whole form

    def rebuild(self, original_file, component=None):
        """Rebuilds the original's main window (or `component`) into this app's form."""
        orig = dump(self.slintdump, original_file)["components"]
        main = next(c for c in orig if (c["name"] == component if component else
                                         c["exported"] and c["root"]["kind"] in ("Window", "")))
        self.part = component is not None
        self.read_root_props(main["properties"])
        # The project's components this form uses: what its imports name from its own files.
        self._components = {n for i in dump(self.slintdump, original_file)["imports"]
                            if i["from"] != "std-widgets.slint" for n in i["names"]}
        self.ids_all, self.ids_made, self.deferred = set(), set(), []

        def ids(e):
            if e.get("id"):
                self.ids_all.add(e["id"])
            for c in e["children"]:
                ids(c)
        ids(main["root"])
        decls = self.plan_declarations(main)
        name = main["name"] if component else self.made_name()
        # The file's structs, globals and enums (a main window's own `struct Fact` too),
        # less what the template's form already has.
        have_top = set(dump(self.slintdump, self.form)["top_level"])
        top = [t for t in dump(self.slintdump, original_file)["top_level"] if t not in have_top]
        self.select("#")
        self.remove_template_declarations(main)
        # Not again what the template already declares, word for word.
        kept = {p["source"].strip() for c in dump(self.slintdump, self.form)["components"]
                if c["exported"] for p in c["properties"]}
        decls = [d for d in decls if d.strip() not in kept]
        self.type_declarations(name, decls, self.imports_for(original_file), top)
        self.select("#")
        for n, v in main["root"]["props"]:
            self.set_prop([], n, v, main["root"]["kind"] or "Window")
        self.reconcile([], main["root"]["children"], main["root"]["kind"] or "Window")
        for path, name, value, kind in self.deferred:
            self.select(pkey(path))
            self.bind(path, name, value, kind)
        self.slot([], main["root"])
        for o in main["root"].get("others", []):
            if o.strip() == "@children":
                continue
            if not re.match(r"^(in-out |in |out |private )?property\b|^callback\b", o):
                self.code_later.append(([], o))
        self.type_code(main["name"] if component else self.made_name())
        return main

    def reconcile(self, path, want, parent_kind):
        """Makes the children of the element at `path` the original's (`want`) from what
        the template put there: each that's already the right kind in the right place is
        filled in; from the first that isn't, the template's are deleted and the rest
        dropped in."""
        have = self.tree_at(path)["children"]
        i = 0
        while i < len(want) and i < len(have) and have[i]["kind"] == want[i]["kind"]:
            p = path + [i]
            self.select(pkey(p))
            self.element(p, want[i])
            if want[i]["children"] or have[i]["children"]:
                # The template's own settings the original doesn't have (a column that
                # packs at the top), before its children go in: they'd lay out wrong.
                self.trim(p, want[i])
                self.reconcile(p, want[i]["children"], want[i]["kind"])
            self.slot(p, want[i])
            i += 1
        # The template's extra elements, last first (paths of the earlier stay put).
        for j in range(len(have) - 1, i - 1, -1):
            p = pkey(path + [j])
            self.select(p)
            self.s.press("delete")
            self.s.pause(0.6)
            if len(self.tree_at(path)["children"]) != j:
                self.log("fail", f"{p}: Delete didn't remove the selected {have[j]['kind']}")
        if i < len(want):
            self.add_children(path, want[i:], have=i, parent_kind=parent_kind,
                              kids=[w["kind"] for w in want[:i]])

    def remove_template_declarations(self, main):
        """Declarations the template made that the original doesn't have (a part's
        `title`), with their remove buttons."""
        # Kept only when it's the original's own declaration, word for word: Card's
        # `title` defaults to "", the template's to "Card" (kept, it was declared twice).
        want = {p["name"]: p["source"].strip() for p in main["properties"]}
        comp = next(c for c in dump(self.slintdump, self.form)["components"] if c["exported"])
        for p in comp["properties"]:
            if p.get("alias") or want.get(p["name"]) == p["source"].strip():
                continue
            key = f"#decl-remove.{p['name']}"
            if self.has_field(key):
                self.s.click(f"designer.field.{key}", settle=0.8)
                self.log("info", f"removed the template's declaration of `{p['name']}`")
            else:
                self.log("gap", f"the template declares `{p['name']}`, and no remove button was found")

    def made_name(self):
        comps = dump(self.slintdump, self.form)["components"]
        return next((c["name"] for c in comps if c["exported"]), comps[0]["name"])

    def imports_for(self, original_file):
        """The original's imports of its own files (structs it uses), with the path the
        made app has them at: components the replay makes go in ui/ itself."""
        out = []
        here = os.path.dirname(self.form)
        d = dump(self.slintdump, original_file)
        # The standard library's globals the declarations use (`Palette.foreground`):
        # typed as a person does. Its widgets the designer imports itself, on the drop.
        kinds = set()

        def walk(e):
            kinds.add(e["kind"])
            for c in e["children"]:
                walk(c)
        for c in d["components"]:
            walk(c["root"])
        have = {n for i in dump(self.slintdump, self.form)["imports"]
                if i["from"] == "std-widgets.slint" for n in i["names"]}
        for i in d["imports"]:
            if i["from"] == "std-widgets.slint":
                names = [n for n in i["names"] if n not in kinds and n not in have]
                if names:
                    out.append(f'import {{ {", ".join(names)} }} from "std-widgets.slint";')
                continue
            if i["from"].endswith(".slint"):
                # Where the original has it, when the app has it there too (the sample's
                # parts copied in, a run started at a later stage); else beside the form.
                at = i["from"] if os.path.exists(os.path.join(here, i["from"])) else os.path.basename(i["from"])
                out.append(i["source"].replace(i["from"], at))
        return out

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
            yield (list(path), e["kind"], e["id"], sorted((k, unesc(v)) for k, v in e["props"]),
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

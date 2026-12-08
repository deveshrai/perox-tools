"""Builds a sample app's forms through PeroxIDE's designer, over its MCP server: every
element, property, event and declaration goes in with the designer's own commands (the
ones its palette, inspector and menus run), so what comes out is what a person makes in
the designer, and the designer can open, show and change all of it.

A form is described as a tree:

    ui = Form(ide, "ui/main_window.slint")
    ui.struct("Client", [("id", "int"), ("name", "string")])
    ui.prop("clients", "[Client]", "[]")
    ui.add("#", W("VerticalLayout", "page", spacing="12px")[
        W("Text", text=q("Clients"), font_size="24px"),
        W("Button", "add", text=q("Add client"), on={"clicked": Rust("add_client")}),
    ])

`q("…")` quotes a string; other values are .slint expressions as written. Property names
may use `_` for `-` (Slint treats them as the same). `on` maps an event, with its
parameter names if it has any (`"edited(text)"`), to .slint statements or `Rust(name)`, a
method of the window's Rust handlers.
"""
import json, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, os.path.join(REPO, "tests", "usability"))
from core.ide import Ide, IdeError  # noqa: E402


def q(text):
    """A .slint string literal."""
    return json.dumps(text, ensure_ascii=False)


class Rust:
    """An event handled in Rust: the window's `<name>` callback."""

    def __init__(self, name):
        self.name = name


class W:
    """An element: kind, optional id, then properties. `header` makes it `for`/`if`."""

    def __init__(self, kind, id=None, header=None, on=None, **props):
        self.kind, self.id, self.header, self.on = kind, id, header, on or {}
        self.props = {k.replace("_", "-") if not k.startswith("@") else k[1:]: v for k, v in props.items()}
        self.children = []

    def __getitem__(self, children):
        if not isinstance(children, (tuple, list)):
            children = (children,)
        for c in children:
            if isinstance(c, (tuple, list)):
                self[tuple(c)]
            elif c is not None:
                self.children.append(c)
        return self


class Form:
    def __init__(self, ide, path, component=None, log=True):
        self.ide, self.path, self.component, self.log = ide, path, component, log
        self.count = 0
        self.pending = []

    def _args(self, **kw):
        a = {"path": self.path}
        if self.component:
            a["component"] = self.component
        a.update({k: v for k, v in kw.items() if v is not None})
        return a

    def x(self, command, **kw):
        try:
            return self.ide.x(command, self._args(**kw))
        except IdeError as e:
            raise IdeError(f"{e}\n  in {command} {json.dumps(kw, ensure_ascii=False)[:400]}") from None

    # Declarations

    def struct(self, name, fields):
        return self.x("designer.declare_struct", name=name, fields=[list(f) for f in fields])

    def prop(self, name, type, default=None, vis="in-out"):
        return self.x("designer.declare_property", name=name, type=type, default=default, visibility=vis)

    def callback(self, name, params=()):
        return self.x("designer.declare_callback", name=name, params=[list(p) for p in params])

    def icon(self, name):
        """An icon from the library beside the form: its `@image-url(…)`."""
        v = self.ide.x("designer.add_icon", {"path": self.path, "name": name})
        return v["expression"] if isinstance(v, dict) else v

    def set(self, widget, name, value, size=None):
        return self.x("designer.set_property", widget=widget, name=name.replace("_", "-"), value=value, size=size)

    def handler(self, widget, event, code):
        params = None
        if "(" in event:
            event, rest = event.split("(", 1)
            params = [p.strip() for p in rest.rstrip(")").split(",") if p.strip()]
        if isinstance(code, Rust):
            return self.x("designer.set_handler", widget=widget, event=event, method=code.name, params=params)
        return self.x("designer.set_handler", widget=widget, event=event, code=code, params=params)

    # Elements

    def add(self, parent, el, index=None):
        """Adds `el` (and its children) into `parent` (an id or `#0.1` path). Returns its path.

        Properties that use an element added later (a hover colour from a TouchArea
        inside) are set once it's there, as a person does in the designer."""
        import re
        props, later = dict(el.props), {}
        while True:
            ok, r = self.ide.call("designer.add_widget", self._args(
                parent=parent, kind=el.kind, id=el.id, props=props or None, header=el.header, index=index))
            if ok:
                break
            m = re.search(r"Cannot access id '([^']+)'", str(r))
            moved = [k for k, v in props.items() if m and re.search(r"\b%s\b" % re.escape(m.group(1)), v)]
            if not moved:
                raise IdeError(f"designer.add_widget: {r}\n  adding {el.kind} {el.id or ''} into {parent} "
                               f"{json.dumps(props, ensure_ascii=False)[:300]}")
            for k in moved:
                later[k] = props.pop(k)
        self.count += 1
        at = el.id or r["added"]
        for c in el.children:
            self.add(at, c)
        for k, v in later.items():
            self.set(at, k, v)
        for ev, code in el.on.items():
            self.handler(at, ev, code)
        return r["added"]

    def root(self, **props):
        """Sets properties on the component's root. One that uses an element not there
        yet is set at `save()`."""
        for k, v in props.items():
            ok, r = self.ide.call("designer.set_property", self._args(widget="#", name=k.replace("_", "-"), value=v))
            if not ok:
                if "Cannot access id" not in str(r):
                    raise IdeError(f"designer.set_property # {k}: {r}")
                self.pending.append((k, v))

    def clear(self, props=("title",)):
        """Empties a new form or part: the template's elements and its starting
        declarations (a new part's `title`)."""
        tree = self.ide.x("designer.tree", self._args())
        for i in reversed(range(len(tree["root"]["children"]))):
            self.x("designer.remove_widget", widget=f"#{i}")
        for p in props:
            self.ide.call("designer.remove_declaration", self._args(name=p))

    def save(self):
        for k, v in self.pending:
            self.set("#", k, v)
        self.pending = []
        self.ide.x("file.save", {"path": self.path})


def part(ide, path):
    """A new part (component) at `path`, emptied: its Form."""
    ide.x("form.new", {"path": path, "kind": "component"})
    f = Form(ide, path)
    f.clear()
    return f


def start_ide(run_dir, port=27893):
    """A PeroxIDE of this checkout, on its own config, for building samples."""
    os.makedirs(run_dir, exist_ok=True)
    ide = Ide(REPO, run_dir, port, {}, os.path.join(REPO, "crates"))
    ide.start(os.path.join(run_dir, "ide.pid"))
    return ide

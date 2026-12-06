"""What a person does in the IDE, by locate key: click it, drag it onto something, type
into it, scroll it into view. Where things are comes from the IDE (view.locate, in
points inside the window); the click itself is a real OS event from the driver, and
only lands if the IDE is the topmost window there."""
import collections, time

PACES = {
    # Regression runs: as fast as the IDE keeps up.
    "test": {"type_delay": 0.025, "glide": 0.0, "settle": 1.0, "pause": 0.0},
    # Recorded videos: the pointer travels, typing reads, steps breathe.
    "video": {"type_delay": 0.085, "glide": 0.45, "settle": 1.4, "pause": 0.5},
}


class NotOnScreen(RuntimeError):
    pass


class Session:
    def __init__(self, ide, driver, report, pace="test"):
        self.ide, self.driver, self.report = ide, driver, report
        self.pace = PACES[pace]
        self.pace_name = pace
        self.form = None  # the form being designed (path), for designer.tree
        # The last inputs sent, for a report when something lands where it shouldn't.
        self.history = collections.deque(maxlen=24)
        t0 = time.time()

        def recorded(name, fn):
            def wrapper(*args, **kwargs):
                shown = ", ".join(f"{a:.0f}" if isinstance(a, float) else repr(a) for a in args)
                self.history.append(f"{time.time() - t0:7.1f}s {name}({shown})")
                return fn(*args, **kwargs)
            return wrapper
        for name in ("click", "drag", "press", "scroll", "scroll_x"):
            if hasattr(driver, name):
                setattr(driver, name, recorded(name, getattr(driver, name)))

    # Reading

    def x(self, command, args=None, timeout=120):
        return self.ide.x(command, args, timeout)

    def locate(self, key):
        ok, v = self.ide.call("view.locate", {"what": key})
        if not ok:
            raise NotOnScreen(v)
        return v

    def keys(self, prefix=""):
        """The locate keys on screen now that start with `prefix`."""
        ok, v = self.ide.call("view.locate", {})
        keys = v.get("keys", []) if ok and isinstance(v, dict) else []
        return [k for k in keys if k.startswith(prefix)]

    def on_screen(self, key):
        return self.ide.call("view.locate", {"what": key})[0]

    def rect(self, key):
        return self.locate(key)["points"]

    def point(self, key, fx=0.5, fy=0.5):
        """`key`'s point at (fx, fy) of its rect, on the screen."""
        return self.driver.screen_point(self.locate(key), fx, fy)

    def settled(self, key, timeout=2.0):
        """`key`'s rect once it stops moving (scrolling is animated)."""
        last, t = None, time.time()
        while time.time() - t < timeout:
            r = self.rect(key)
            if r == last:
                return r
            last = r
            time.sleep(0.12)
        return last

    def wait_for(self, key, wait=20.0):
        """`key`'s rect once it's drawn (the preview rebuilds after each edit)."""
        t = time.time()
        while True:
            try:
                r = self.rect(key)
                if time.time() - t > 3:
                    self.report.log("warn", f"{key} took {time.time() - t:.1f}s to be drawn")
                return r
            except NotOnScreen:
                if time.time() - t > wait:
                    raise
                time.sleep(0.3)

    # Scrolling

    @staticmethod
    def panel_of(key):
        """The scrolling panel `key` is drawn in; None for popups and the rest."""
        if key.startswith(("designer.palette.", "designer.component.")):
            return "designer.panel.palette"
        if key.startswith("designer.object."):
            return "designer.panel.objects"
        if key.startswith("designer.prop."):
            return "designer.panel.properties"
        if key.startswith("designer.element."):
            return "designer.panel.canvas"
        if key.startswith("designer.field."):
            rest = key[len("designer.field."):]
            if rest.startswith("#action.") or (not rest.startswith(("expose.", "reset.", "bind.", "#decl-remove.", "#section")) and "." in rest):
                return None  # a menu's choice
            return "designer.panel.properties"
        return None

    def scroll_at(self, within, lines):
        cx, cy = self.point(within)
        self.driver.guard(cx, cy)
        self.driver.scroll(cx, cy, lines)

    def visible(self, key, within, tries=40):
        """Scrolls `within` by the wheel until `key` is wholly inside it; a key that
        isn't drawn at all is looked for up, then down."""
        # The Objects tree of a big form is hundreds of rows: far enough to reach its top
        # from its bottom (as find/tree_target look).
        if within == "designer.panel.objects":
            tries = max(tries, 160)
        missing = 0
        r = p = None
        for _ in range(tries):
            if not self.on_screen(within):
                return
            p = self.rect(within)
            try:
                r = self.settled(key)
            except NotOnScreen:
                missing += 1
                if missing > tries:
                    raise
                self.scroll_at(within, 3 if missing <= tries // 2 else -3)
                time.sleep(0.3)
                continue
            # Its middle well inside: where a click lands. A field scrolled out of sight
            # below is a line of no height just under the view: scrolled down to.
            # A sliver at the edge (a row cut off by the panel's edge reports just its
            # visible part, a point high) isn't in sight: its middle must be 6 points in.
            cy = r["y"] + r["h"] / 2
            margin = 6
            if r["h"] > 0 and p["y"] + margin <= cy <= p["y"] + p["h"] - margin:
                return
            if r["h"] <= 0:
                self.scroll_at(within, -2)
                time.sleep(0.2)
                continue
            self.scroll_at(within, -2 if cy > p["y"] + p["h"] / 2 else 2)
            time.sleep(0.2)
        raise NotOnScreen(f"couldn't scroll {key} into view in {within} (it's at {r}, the panel {p})")

    def visible_point(self, key, fx, fy, tries=30):
        """Scrolls `key`'s panel until its point (fx, fy) is inside it, with a margin:
        enough for dropping onto part of a big element."""
        within = self.panel_of(key)
        for _ in range(tries):
            p, r = self.rect(within), self.settled(key)
            if r["h"] <= 0:
                # Out of sight below (a line of no height under the view).
                self.scroll_at(within, -2)
                time.sleep(0.25)
                continue
            y = r["y"] + r["h"] * fy
            x = r["x"] + r["w"] * fx
            # Some room around the point, but no more than the target has (a tree's top
            # row is only a row high, at the very top of its panel).
            my = min(12, r["h"] * min(fy, 1 - fy) - 1) if 0 < fy < 1 else 12
            mx = min(12, r["w"] * min(fx, 1 - fx) - 1) if 0 < fx < 1 else 12
            my, mx = max(my, 1), max(mx, 1)
            if p["y"] + my <= y <= p["y"] + p["h"] - my and p["x"] + mx <= x <= p["x"] + p["w"] - mx:
                return
            if y > p["y"] + p["h"] - my:
                self.scroll_at(within, -2)
            elif y < p["y"] + my:
                self.scroll_at(within, 2)
            else:
                # Sideways: shift + wheel.
                self.driver.scroll_x(*self._centre(within), -2 if x > p["x"] + p["w"] - mx else 2)
            time.sleep(0.25)
        raise NotOnScreen(f"couldn't scroll {key} ({fx:.2f}, {fy:.2f}) into view in {within}")

    def _centre(self, within):
        return self.point(within)

    def find(self, key, within="designer.panel.properties", tries=16):
        """Whether `key` exists, scrolling `within` to look for it."""
        if self.on_screen(key):
            return True
        try:
            self.visible(key, within, tries)
        except NotOnScreen:
            return False
        return self.on_screen(key)

    # Acting

    def pause(self, base=0.0):
        time.sleep(base * self.pace["settle"] + self.pace["pause"])

    def click(self, key, fx=0.5, fy=0.5, settle=0.6):
        within = self.panel_of(key)
        if within:
            self.visible(key, within)
        px, py = self.point(key, fx, fy)
        self.driver.guard(px, py)
        self.driver.glide(px, py, self.pace["glide"])
        self.driver.click(px, py)
        self.pause(settle)

    def drag(self, key, to, settle=0.8):
        """Drags from `key`'s centre to `to`: a key, or (key, fx, fy)."""
        target = to[0] if isinstance(to, tuple) else to
        # The target first (scrolling the canvas), then the source: scrolling one panel
        # doesn't move the other.
        if self.panel_of(target):
            self.visible_point(*(to if isinstance(to, tuple) else (to, 0.5, 0.5)))
        within = self.panel_of(key)
        if within:
            self.visible(key, within)
        x0, y0 = self.point(key)
        x1, y1 = self.point(*to) if isinstance(to, tuple) else self.point(to)
        self.driver.guard(x0, y0)
        self.driver.guard(x1, y1)
        self.driver.glide(x0, y0, self.pace["glide"])
        self.driver.drag(x0, y0, x1, y1, duration=0.4 + self.pace["glide"])
        self.pause(settle)

    def press(self, name, *mods):
        """A key with modifiers (`primary` is Command on macOS, Ctrl elsewhere)."""
        self.driver.press(name, mods)
        time.sleep(0.05)

    def type_text(self, text):
        self.driver.type_text(text, self.pace["type_delay"])

    def type_field(self, name, text, commit="return"):
        """Replaces an inspector field's text: click, select all, type, commit."""
        self.click(f"designer.field.{name}", settle=0.25)
        self.press("a", "primary")
        self.type_text(text)
        self.pause(0.15)
        self.press(commit)
        self.pause(0.6)

    def fields(self):
        return [k[len("designer.field."):] for k in self.keys("designer.field.")]

    def fields_now(self, settle=0.4):
        """The inspector's fields once they stop changing (it redraws after a selection)."""
        last = None
        for _ in range(10):
            f = sorted(self.fields())
            if f == last:
                return f
            last = f
            time.sleep(settle)
        return last

"""macOS: CGEvents posted at the HID tap, Accessibility for the window and dialogs.

Lessons built in:
- A background process can't activate an app (NSRunningApplication.activate is ignored,
  synthetic clicks don't activate): set Accessibility's AXFrontmost; read it the same way
  (NSWorkspace's frontmost app is stale).
- Modifiers go as flags-changed events, and every event carries its flags explicitly (even
  0): else a Command from the last shortcut sticks in winit and letters become shortcuts.
- Text goes as real US key codes: Unicode-string key events don't make text in egui.
- The system Save panel is modal: it's driven by Accessibility (its own field and button).
- Other apps' windows can't be captured: pictures come from the IDE (view.screenshot).
Needs Accessibility permission for the terminal that runs the suite."""
import time
import AppKit
import ApplicationServices as AS
import Quartz

from drivers.base import Driver

CMD, SHIFT, ALT, CTRL = (Quartz.kCGEventFlagMaskCommand, Quartz.kCGEventFlagMaskShift,
                         Quartz.kCGEventFlagMaskAlternate, Quartz.kCGEventFlagMaskControl)
MODS = {"primary": CMD, "cmd": CMD, "shift": SHIFT, "alt": ALT, "ctrl": CTRL}
MOD_KEYS = {CMD: 55, SHIFT: 56, ALT: 58, CTRL: 59}
KEYS = {"return": 36, "tab": 48, "space": 49, "delete": 51, "escape": 53, "left": 123,
        "right": 124, "down": 125, "up": 126, "home": 115, "end": 119, "fdelete": 117,
        "pageup": 116, "pagedown": 121}
# US layout: character -> (key code, shift).
_ROWS = {
    0: "a", 1: "s", 2: "d", 3: "f", 4: "h", 5: "g", 6: "z", 7: "x", 8: "c", 9: "v", 11: "b",
    12: "q", 13: "w", 14: "e", 15: "r", 16: "y", 17: "t", 18: "1", 19: "2", 20: "3", 21: "4",
    22: "6", 23: "5", 24: "=", 25: "9", 26: "7", 27: "-", 28: "8", 29: "0", 30: "]", 31: "o",
    32: "u", 33: "[", 34: "i", 35: "p", 37: "l", 38: "j", 39: "'", 40: "k", 41: ";", 42: "\\",
    43: ",", 44: "/", 45: "n", 46: "m", 47: ".", 49: " ", 50: "`",
}
_SHIFTED = dict(zip("abcdefghijklmnopqrstuvwxyz1234567890-=[]\\;',./`",
                    "ABCDEFGHIJKLMNOPQRSTUVWXYZ!@#$%^&*()_+{}|:\"<>?~"))
US = {}
for _code, _ch in _ROWS.items():
    US[_ch] = (_code, False)
    if _ch in _SHIFTED:
        US[_SHIFTED[_ch]] = (_code, True)
US["\n"] = (36, False)
US["\t"] = (48, False)
# Typed with Option on a US keyboard: (key code, shift).
OPTION = {"€": (19, True), "°": (28, True), "·": (25, True), "–": (27, False), "—": (27, True),
          "“": (33, False), "”": (33, True), "‘": (30, False), "’": (30, True), "…": (41, False),
          "≥": (47, False), "≤": (43, False), "±": (24, True), "÷": (44, False), "µ": (46, False),
          "π": (35, False), "√": (9, False), "∞": (23, False), "≠": (24, False), "•": (28, False)}


def attr(e, a):
    err, v = AS.AXUIElementCopyAttributeValue(e, a, None)
    return v if err == 0 else None


def _walk(e, depth=0, limit=7):
    yield e
    if depth < limit:
        for c in attr(e, "AXChildren") or []:
            yield from _walk(c, depth + 1, limit)


class MacDriver(Driver):
    name = "mac"

    def __init__(self):
        if not AS.AXIsProcessTrusted():
            raise SystemExit("Accessibility isn't allowed for this terminal "
                             "(System Settings > Privacy & Security > Accessibility)")
        self.pid = None

    def attach(self, pid):
        self.check_screen()
        self.pid = pid
        self.app = AS.AXUIElementCreateApplication(pid)
        for _ in range(100):
            try:
                self.window_bounds()
                return
            except RuntimeError:
                time.sleep(0.2)
        raise RuntimeError("the IDE's window didn't appear")

    # Geometry

    def displays(self):
        screens = AppKit.NSScreen.screens()
        top = screens[0].frame().size.height  # flip: AppKit's origin is bottom-left
        out = []
        for s in screens:
            v = s.visibleFrame()
            out.append({"x": v.origin.x, "y": top - (v.origin.y + v.size.height),
                        "w": v.size.width, "h": v.size.height})
        return out

    def _window(self):
        wins = attr(self.app, "AXWindows") or []
        mains = [w for w in wins if attr(w, "AXMain")]
        cands = mains or wins
        best, area = None, 0
        for w in cands:
            if attr(w, "AXRole") != "AXWindow" or attr(w, "AXTitle") in ("Save", "Open"):
                continue
            s = self._size(w)
            if s and s[0] * s[1] > area:
                best, area = w, s[0] * s[1]
        return best

    @staticmethod
    def _size(w):
        v = attr(w, "AXSize")
        if v is None:
            return None
        ok, sz = AS.AXValueGetValue(v, AS.kAXValueCGSizeType, None)
        return (sz.width, sz.height) if ok else None

    @staticmethod
    def _pos(w):
        v = attr(w, "AXPosition")
        ok, pt = AS.AXValueGetValue(v, AS.kAXValueCGPointType, None)
        return (pt.x, pt.y)

    def window_bounds(self):
        """From the window server: the IDE's biggest normal window (popups and menus
        are other windows, and a modal panel takes the main window's AXMain)."""
        ws = Quartz.CGWindowListCopyWindowInfo(Quartz.kCGWindowListOptionOnScreenOnly, Quartz.kCGNullWindowID)
        best = None
        for w in ws:
            if w.get("kCGWindowOwnerPID") != self.pid or w.get("kCGWindowLayer") != 0:
                continue
            b = w["kCGWindowBounds"]
            if best is None or b["Width"] * b["Height"] > best["Width"] * best["Height"]:
                best = b
        if best is None:
            raise RuntimeError("the IDE's window isn't on screen")
        return {"x": best["X"], "y": best["Y"], "w": best["Width"], "h": best["Height"]}

    def set_window_bounds(self, x, y, w, h):
        """As a person does: drags the title bar to move it, then the bottom-right corner
        to size it (twice, as macOS keeps windows on screen and may cut the first try)."""
        self.front()
        for _ in range(3):
            b = self.window_bounds()
            if max(abs(b["x"] - x), abs(b["y"] - y), abs(b["w"] - w), abs(b["h"] - h)) <= 1:
                break
            # Move: grab the title bar near its left end (clear of the title text).
            gx, gy = b["x"] + min(120, b["w"] / 3), b["y"] + 12
            self._drag_raw(gx, gy, gx + (x - b["x"]), gy + (y - b["y"]))
            time.sleep(0.4)
            b = self.window_bounds()
            # Size: grab the bottom-right corner, just inside it.
            cx, cy = b["x"] + b["w"] - 2, b["y"] + b["h"] - 2
            self._drag_raw(cx, cy, cx + (x + w - (b["x"] + b["w"])), cy + (y + h - (b["y"] + b["h"])))
            time.sleep(0.6)
        return self.window_bounds()

    def _drag_raw(self, x0, y0, x1, y1, steps=24):
        self._post(Quartz.kCGEventMouseMoved, x0, y0)
        time.sleep(0.15)
        self._post(Quartz.kCGEventLeftMouseDown, x0, y0)
        time.sleep(0.15)
        for i in range(1, steps + 1):
            t = i / steps
            self._post(Quartz.kCGEventLeftMouseDragged, x0 + (x1 - x0) * t, y0 + (y1 - y0) * t)
            time.sleep(0.015)
        time.sleep(0.1)
        self._post(Quartz.kCGEventLeftMouseUp, x1, y1)
        time.sleep(0.2)

    def screen_point(self, loc, fx, fy):
        """The IDE's points are macOS points times its zoom; the title bar is what's left
        of the window's height above the content."""
        b = self.window_bounds()
        z = self.zoom or 1.0
        title = b["h"] - loc["window"]["h"] * z
        r = loc["points"]
        return b["x"] + (r["x"] + r["w"] * fx) * z, b["y"] + title + (r["y"] + r["h"] * fy) * z

    # Safety

    @staticmethod
    def _frontmost():
        """The frontmost app now. NSWorkspace learns of changes through notifications on
        the run loop, which this script doesn't otherwise run: without a turn of it, the
        answer stays what it was first (an IDE closed long ago)."""
        AppKit.NSRunLoop.currentRunLoop().runUntilDate_(
            AppKit.NSDate.dateWithTimeIntervalSinceNow_(0.02))
        return AppKit.NSWorkspace.sharedWorkspace().frontmostApplication()

    def is_front(self):
        """Whether the IDE is the frontmost app, as the system sees it (asking the IDE
        through Accessibility fails while its main thread is busy)."""
        app = self._frontmost()
        if app is None:
            return False
        if app.processIdentifier() == self.pid:
            return True
        # The IDE's own Open or Save dialog runs in the system's panel service, which
        # takes the IDE's name: it counts when the IDE says it's frontmost (it then
        # answers, the dialog being the system's).
        if app.bundleIdentifier() == "com.apple.appkit.xpc.openAndSavePanelService":
            err, v = AS.AXUIElementCopyAttributeValue(self.app, "AXFrontmost", None)
            return not err and bool(v)
        return False

    def who_is_front(self):
        """For a report: the frontmost app, and whether the IDE answers Accessibility."""
        app = self._frontmost()
        name = f"{app.localizedName()} ({app.bundleIdentifier()}, pid {app.processIdentifier()})" if app is not None else None
        err, _ = AS.AXUIElementCopyAttributeValue(self.app, "AXFrontmost", None)
        return f"frontmost: {name}; the IDE {'answers' if not err else f'does not answer (AX error {err})'}"

    def front(self):
        if not self.is_front():
            AS.AXUIElementSetAttributeValue(self.app, "AXFrontmost", True)
            app = AppKit.NSRunningApplication.runningApplicationWithProcessIdentifier_(self.pid)
            if app is not None:
                app.activateWithOptions_(0)
            for _ in range(20):
                if self.is_front():
                    break
                time.sleep(0.1)
            time.sleep(0.2)

    def _top_owner(self, px, py):
        ws = Quartz.CGWindowListCopyWindowInfo(Quartz.kCGWindowListOptionOnScreenOnly, Quartz.kCGNullWindowID)
        for w in ws:
            b = w["kCGWindowBounds"]
            if w.get("kCGWindowLayer", 0) < 0 or w.get("kCGWindowAlpha", 1) == 0:
                continue
            if b["X"] <= px < b["X"] + b["Width"] and b["Y"] <= py < b["Y"] + b["Height"]:
                if w.get("kCGWindowLayer") == 0 or w.get("kCGWindowOwnerPID") == self.pid:
                    return w.get("kCGWindowOwnerPID")
        return None

    @staticmethod
    def screen_locked():
        d = Quartz.CGSessionCopyCurrentDictionary() or {}
        return bool(d.get("CGSSessionScreenIsLocked")) or bool(Quartz.CGDisplayIsAsleep(Quartz.CGMainDisplayID()))

    def check_screen(self):
        """Input can't reach apps while the screen is locked or the display asleep."""
        if self.screen_locked():
            raise SystemExit("the Mac's screen is locked (or its display asleep): real input can't reach the IDE")

    def guard(self, px, py):
        self.check_screen()
        self.front()
        owner = self._top_owner(px, py)
        if owner != self.pid:
            raise RuntimeError(f"not clicking: ({px:.0f},{py:.0f}) is pid {owner}'s, not the IDE's")

    def _keys_ok(self):
        if not self.is_front():
            # Something else took the front (an app's notification, Finder): brought back,
            # and counted. Each costs up to 2 s, so a thief that keeps at it made typing
            # crawl unseen; it's reported, and a run it won't leave alone is stopped.
            thief = self.who_is_front()
            self.front()
            now = time.time()
            self._refronts = [t for t in getattr(self, "_refronts", []) if now - t < 60] + [now]
            self._refronted = getattr(self, "_refronted", 0) + 1
            n = self._refronted
            session = getattr(self, "session", None)
            if session is not None and (n in (1, 10) or n % 100 == 0):
                session.report.log("warn", f"the IDE lost the front {n} times so far ({thief}); brought back")
            if len(self._refronts) > 60:
                raise RuntimeError(f"something keeps taking the front from the IDE ({thief}): over 60 times a minute")
        if not self.is_front():
            raise RuntimeError(f"not typing: the IDE isn't the frontmost app ({self.who_is_front()})")

    # Input

    @staticmethod
    def _post(kind, x, y, clicks=1, flags=0):
        e = Quartz.CGEventCreateMouseEvent(None, kind, (x, y), Quartz.kCGMouseButtonLeft)
        Quartz.CGEventSetIntegerValueField(e, Quartz.kCGMouseEventClickState, clicks)
        Quartz.CGEventSetFlags(e, flags)
        Quartz.CGEventPost(Quartz.kCGHIDEventTap, e)

    @staticmethod
    def cursor():
        p = Quartz.CGEventGetLocation(Quartz.CGEventCreate(None))
        return p.x, p.y

    def glide(self, px, py, seconds):
        if seconds <= 0:
            self._post(Quartz.kCGEventMouseMoved, px, py)
            time.sleep(0.1)
            return
        x0, y0 = self.cursor()
        steps = max(8, int(seconds * 60))
        for i in range(1, steps + 1):
            t = i / steps
            t = t * t * (3 - 2 * t)  # ease in and out
            self._post(Quartz.kCGEventMouseMoved, x0 + (px - x0) * t, y0 + (py - y0) * t)
            time.sleep(seconds / steps)

    def click(self, px, py):
        self._post(Quartz.kCGEventMouseMoved, px, py)
        time.sleep(0.12)
        self._post(Quartz.kCGEventLeftMouseDown, px, py)
        time.sleep(0.06)
        self._post(Quartz.kCGEventLeftMouseUp, px, py)
        time.sleep(0.12)

    def drag(self, x0, y0, x1, y1, duration=0.4):
        self._post(Quartz.kCGEventMouseMoved, x0, y0)
        time.sleep(0.12)
        self._post(Quartz.kCGEventLeftMouseDown, x0, y0)
        time.sleep(0.15)
        steps = max(20, int(duration * 60))
        for i in range(1, steps + 1):
            t = i / steps
            t = t * t * (3 - 2 * t)
            self._post(Quartz.kCGEventLeftMouseDragged, x0 + (x1 - x0) * t, y0 + (y1 - y0) * t)
            time.sleep(duration / steps)
        time.sleep(0.15)
        self._post(Quartz.kCGEventLeftMouseUp, x1, y1)
        time.sleep(0.15)

    def scroll(self, px, py, lines):
        self._post(Quartz.kCGEventMouseMoved, px, py)
        time.sleep(0.05)
        e = Quartz.CGEventCreateScrollWheelEvent(None, Quartz.kCGScrollEventUnitLine, 1, int(lines))
        Quartz.CGEventSetFlags(e, 0)
        Quartz.CGEventPost(Quartz.kCGHIDEventTap, e)
        time.sleep(0.12)

    def scroll_x(self, px, py, columns):
        """Sideways wheel: negative shows what's further right."""
        self._post(Quartz.kCGEventMouseMoved, px, py)
        time.sleep(0.05)
        e = Quartz.CGEventCreateScrollWheelEvent(None, Quartz.kCGScrollEventUnitLine, 2, 0, int(columns))
        Quartz.CGEventSetFlags(e, 0)
        Quartz.CGEventPost(Quartz.kCGHIDEventTap, e)
        time.sleep(0.12)

    @staticmethod
    def _key(code, down, flags=0):
        e = Quartz.CGEventCreateKeyboardEvent(None, code, down)
        Quartz.CGEventSetFlags(e, flags)
        Quartz.CGEventPost(Quartz.kCGHIDEventTap, e)

    @staticmethod
    def _flags_changed(code, flags):
        e = Quartz.CGEventCreateKeyboardEvent(None, code, True)
        Quartz.CGEventSetType(e, Quartz.kCGEventFlagsChanged)
        Quartz.CGEventSetFlags(e, flags)
        Quartz.CGEventPost(Quartz.kCGHIDEventTap, e)
        time.sleep(0.02)

    def press(self, name, mods=()):
        self._keys_ok()
        code = KEYS[name] if name in KEYS else US[name][0]
        flags = 0
        for m in mods:
            flags |= MODS[m]
        held = 0
        for m, k in MOD_KEYS.items():
            if flags & m:
                held |= m
                self._flags_changed(k, held)
        self._key(code, True, flags)
        time.sleep(0.03)
        self._key(code, False, flags)
        time.sleep(0.02)
        for m, k in MOD_KEYS.items():
            if flags & m:
                held &= ~m
                self._flags_changed(k, held)
        time.sleep(0.05)

    def type_text(self, text, delay):
        self._keys_ok()
        for i, ch in enumerate(text):
            if i % 12 == 11:
                self._keys_ok()
            if ch in US:
                code, shift = US[ch]
                flags = SHIFT if shift else 0
                if shift:
                    self._flags_changed(56, SHIFT)
                self._key(code, True, flags)
                time.sleep(0.01)
                self._key(code, False, flags)
                if shift:
                    self._flags_changed(56, 0)
            elif ch in OPTION:
                code, shift = OPTION[ch]
                flags = ALT | (SHIFT if shift else 0)
                self._flags_changed(58, ALT)
                if shift:
                    self._flags_changed(56, flags)
                self._key(code, True, flags)
                time.sleep(0.01)
                self._key(code, False, flags)
                if shift:
                    self._flags_changed(56, ALT)
                self._flags_changed(58, 0)
            else:
                self._paste(ch)
            time.sleep(delay)

    def paste(self, text):
        self._keys_ok()
        self._paste(text)

    def _paste(self, text):
        """A character no key types: pasted, as a person copying it from elsewhere does.
        The clipboard is put back afterwards."""
        pb = AppKit.NSPasteboard.generalPasteboard()
        old = pb.stringForType_(AppKit.NSPasteboardTypeString)
        pb.clearContents()
        pb.setString_forType_(text, AppKit.NSPasteboardTypeString)
        self.press("v", ("primary",))
        time.sleep(0.15)
        pb.clearContents()
        if old is not None:
            pb.setString_forType_(old, AppKit.NSPasteboardTypeString)

    def release_mods(self):
        for k in MOD_KEYS.values():
            self._flags_changed(k, 0)

    # System dialogs

    def _panel(self):
        for w in attr(self.app, "AXWindows") or []:
            if attr(w, "AXRole") != "AXWindow":
                continue
            if attr(w, "AXTitle") in ("Save", "Open"):
                return w
            # A sheet on the main window.
            for c in attr(w, "AXChildren") or []:
                if attr(c, "AXRole") == "AXSheet":
                    return c
        return None

    def save_dialog(self, name):
        """By Accessibility when it answers (the dialog's own field and Save button),
        else by the keyboard: the name field has the focus when it opens."""
        try:
            return self._save_by_ax(name)
        except Exception:
            pass
        time.sleep(1.0)
        self.press("a", ("primary",))
        self.type_text(name, 0.03)
        time.sleep(0.4)
        self.press("return")
        return None

    def _save_by_ax(self, name):
        panel = None
        for _ in range(16):
            panel = self._panel()
            if panel is not None:
                break
            time.sleep(0.25)
        if panel is None:
            raise RuntimeError("no Save dialog by Accessibility")
        field = next((e for e in _walk(panel) if attr(e, "AXRole") == "AXTextField"
                      and attr(e, "AXDescription") != "tag editor"), None)
        if field is None:
            raise RuntimeError("no name field by Accessibility")
        AS.AXUIElementSetAttributeValue(field, "AXValue", name)
        time.sleep(0.3)
        if attr(field, "AXValue") != name:
            raise RuntimeError(f"the Save dialog's name says {attr(field, 'AXValue')!r}")
        where = next((attr(e, "AXValue") for e in _walk(panel) if attr(e, "AXRole") == "AXPopUpButton"), None)
        save = next(e for e in _walk(panel) if attr(e, "AXRole") == "AXButton" and attr(e, "AXTitle") == "Save")
        AS.AXUIElementPerformAction(save, "AXPress")
        return where

"""Android: touch and keys through `adb shell input`, on a phone or tablet over adb (USB or
Wi-Fi). Coordinates are the device's pixels.

Taps and drags are the touchscreen's, as a finger. Scrolling is the mouse wheel's: a finger
swipe over the Objects tree or the canvas would drag what's under it, so the suite scrolls
panels as a mouse does (the IDE takes both). Keys are a hardware keyboard's (`input
keyboard`): text goes to the focused field without the on-screen keyboard.

Safety: input goes only while PeroxIDE is the resumed activity on top, the screen is on and
unlocked, and no other window (a system dialog, the notification shade) covers it."""
import re, shlex, time

from core import device
from drivers.base import Driver

PKG = device.PKG

# Android key codes for the suite's key names.
KEYS = {
    "return": "ENTER", "enter": "ENTER", "tab": "TAB", "escape": "ESCAPE", "space": "SPACE",
    "delete": "DEL", "fdelete": "FORWARD_DEL", "up": "DPAD_UP", "down": "DPAD_DOWN",
    "left": "DPAD_LEFT", "right": "DPAD_RIGHT", "home": "MOVE_HOME", "end": "MOVE_END",
    "pageup": "PAGE_UP", "pagedown": "PAGE_DOWN",
}
MODS = {"primary": "CTRL_LEFT", "ctrl": "CTRL_LEFT", "shift": "SHIFT_LEFT", "alt": "ALT_LEFT"}


def chunks(line, size=10):
    """`line` in pieces of about `size` for `input text`, each ending just after a letter
    or digit where it can, sent with a pause between them. A burst of key events loses
    one now and then before PeroxIDE sees it (1 of 43 in one of 3 bursts on DeX, in
    winit's Android input or Android's injection; none in 10-character pieces 0.3 s
    apart)."""
    out = []
    while len(line) > size:
        cut = size
        while cut > max(1, size // 2) and not line[cut - 1].isalnum():
            cut -= 1
        if not line[cut - 1].isalnum():
            cut = size
        out.append(line[:cut])
        line = line[cut:]
    if line:
        out.append(line)
    return out


def escape_in_strings(text):
    r"""Characters beyond ASCII inside "…" as `\u{hex}` escapes (Slint and Rust both read
    them); the rest untouched."""
    out, in_str, i = [], False, 0
    while i < len(text):
        c = text[i]
        if in_str and c == "\\" and i + 1 < len(text):
            out.append(text[i:i + 2])
            i += 2
            continue
        if c == '"':
            in_str = not in_str
        out.append(f"\\u{{{ord(c):x}}}" if in_str and not c.isascii() else c)
        i += 1
    return "".join(out)


class AndroidDriver(Driver):
    name = "android"

    def __init__(self):
        self.pid = None
        self._frame = None
        self.session = None  # set by run.py: the IDE's own Save window is found over MCP

    # The device

    def sh(self, cmd):
        return device.adb("shell", cmd)

    @property
    def on(self):
        """`input`'s display option: DeX or another screen (PEROX_ADB_DISPLAY)."""
        return f"-d {device.DISPLAY} " if device.DISPLAY else ""

    @property
    def pointer(self):
        """A finger on the phone's screen; a mouse on a DeX desktop (it has one)."""
        return "mouse" if device.DISPLAY else "touchscreen"

    def attach(self, pid):
        self.pid = pid
        self._frame = None

    def frame(self):
        """The IDE window's bounds on screen in pixels (x0, y0, x1, y1)."""
        out = self.sh(f"dumpsys window windows | grep -A40 'Window{{.* {PKG}/' | grep -m1 -E 'mFrame=|frame='")
        m = re.search(r"\[(\d+),(\d+)\]\[(\d+),(\d+)\]", out)
        if m:
            self._frame = tuple(int(v) for v in m.groups())
        if not self._frame:
            w, h = self.screen()
            self._frame = (0, 0, w, h)
        return self._frame

    def screen(self):
        m = re.search(r"(\d+)x(\d+)", self.sh("wm size").splitlines()[-1])
        return int(m.group(1)), int(m.group(2))

    # Geometry: the IDE is full screen; the window step only notes what it got.

    def displays(self):
        x0, y0, x1, y1 = self.frame()
        return [{"x": x0, "y": y0, "w": x1 - x0, "h": y1 - y0}]

    def window_bounds(self):
        x0, y0, x1, y1 = self.frame()
        return {"x": x0, "y": y0, "w": x1 - x0, "h": y1 - y0}

    def set_window_bounds(self, x, y, w, h):
        return self.window_bounds()

    def screen_point(self, loc, fx, fy):
        """From the rect's fractions of the IDE's window, in the window's pixels."""
        x0, y0, x1, y1 = self._frame or self.frame()
        w, h = x1 - x0, y1 - y0
        return (x0 + (loc["x"] + loc["w"] * fx) * w, y0 + (loc["y"] + loc["h"] * fy) * h)

    # Safety

    def top(self):
        if device.DISPLAY:
            # The top of that display's own list (each display has one).
            out = self.sh("dumpsys activity activities")
            part = out.split(f"Display #{device.DISPLAY} ", 1)
            m = re.search(r"topResumedActivity=ActivityRecord\{\w+ u\d+ ([\w.]+)/", part[1]) if len(part) > 1 else None
            return m.group(1) if m else ""
        out = self.sh("dumpsys activity activities | grep -m1 -E 'topResumedActivity|ResumedActivity:'")
        m = re.search(r"u\d+ ([\w.]+)/", out)
        return m.group(1) if m else ""

    def is_front(self):
        return self.top() == PKG

    def who_is_front(self):
        return f"in front: {self.top() or 'nothing'}"

    def front(self):
        if not self.is_front():
            d = f"--display {device.DISPLAY} " if device.DISPLAY else ""
            self.sh(f"am start {d}-n {PKG}/android.app.NativeActivity >/dev/null")
            time.sleep(1.5)

    def guard(self, px, py):
        # Checked at most every 1.5 s (each check is three adb round trips).
        if time.time() - getattr(self, "_guarded", 0) < 1.5:
            x0, y0, x1, y1 = self._frame or self.frame()
            if not (x0 <= px < x1 and y0 <= py < y1):
                raise RuntimeError(f"({px:.0f}, {py:.0f}) is outside PeroxIDE's window {self._frame}")
            return
        if not self.is_front():
            raise RuntimeError(f"PeroxIDE isn't in front ({self.who_is_front()}): no input")
        power = self.sh("dumpsys power | grep -m1 -E 'mWakefulness='")
        if "Awake" not in power:
            raise RuntimeError(f"the screen is off ({power.strip()}): no input")
        if not device.DISPLAY and "isKeyguardShowing=true" in self.sh("dumpsys window policy | grep -m1 isKeyguardShowing"):
            raise RuntimeError("the screen is locked: no input")
        x0, y0, x1, y1 = self._frame or self.frame()
        if not (x0 <= px < x1 and y0 <= py < y1):
            raise RuntimeError(f"({px:.0f}, {py:.0f}) is outside PeroxIDE's window {self._frame}")
        self._guarded = time.time()

    def _keys_ok(self):
        # Checked at most every 1.5 s, as clicks are (each check is a `dumpsys` over adb,
        # which cost more than the key itself).
        if time.time() - getattr(self, "_keys_checked", 0) < 1.5:
            return
        if not self.is_front():
            raise RuntimeError(f"PeroxIDE isn't in front ({self.who_is_front()}): no keys")
        self._keys_checked = time.time()

    # Input

    def glide(self, px, py, seconds):
        pass  # no pointer on a touchscreen

    def click(self, px, py):
        self.sh(f"input {self.pointer} {self.on}tap {px:.0f} {py:.0f}")

    def drag(self, x0, y0, x1, y1, duration=0.4):
        """A finger: down, a moment's hold, moved in steps, resting over the target before
        it lifts (a swipe lifts the instant it arrives, before the Objects tree has seen the
        dragged widget over a row). One shell command, so the timing holds over adb."""
        steps = 8
        i_ = f"input {self.pointer} {self.on}motionevent"
        cmds = [f"{i_} DOWN {x0:.0f} {y0:.0f}", "sleep 0.15"]
        for i in range(1, steps + 1):
            t = i / steps
            cmds.append(f"{i_} MOVE {x0 + (x1 - x0) * t:.0f} {y0 + (y1 - y0) * t:.0f}")
        cmds += ["sleep 0.4", f"{i_} UP {x1:.0f} {y1:.0f}"]
        self.sh("; ".join(cmds))

    def scroll(self, px, py, lines):
        self.sh(f"input mouse {self.on}scroll {px:.0f} {py:.0f} --axis VSCROLL,{lines}")

    def scroll_x(self, px, py, columns):
        self.sh(f"input mouse {self.on}scroll {px:.0f} {py:.0f} --axis HSCROLL,{-columns}")

    def press(self, name, mods=()):
        self._keys_ok()
        key = KEYS.get(name) or (name.upper() if len(name) == 1 else name.upper())
        codes = [f"KEYCODE_{MODS[m]}" for m in mods] + [f"KEYCODE_{key}"]
        if len(codes) == 1:
            self.sh(f"input keyboard {self.on}keyevent {codes[0]}")
        else:
            self.sh(f"input keyboard {self.on}keycombination " + " ".join(codes))

    def type_text(self, text, delay):
        """In runs of plain characters (`input text`, a key each), with Enter for line
        breaks. Inside single quotes the device's shell keeps everything but a single
        quote; `input` itself reads %s as a space (and nothing else)."""
        self._keys_ok()
        if not text.isascii():
            # adb's `input text` types ASCII only (it gave up mid-line at a `·`). In a
            # string of an expression or code, the character's escape (`\\u{b7}`, the
            # same string in Slint and Rust); elsewhere it can't be typed: said.
            text = escape_in_strings(text)
            if not text.isascii() and self.session is not None:
                odd = sorted({c for c in text if not c.isascii()})
                self.session.report.log("warn", f"can't type {''.join(odd)!r} through adb (ASCII only) in `{text[:60]}`")
        for i, line in enumerate(text.split("\n")):
            if i:
                self.sh(f"input keyboard {self.on}keyevent KEYCODE_ENTER")
            for chunk in chunks(line):
                # Only `%s` is special to `input text` (a space); a `%` stays as it is
                # (doubling it typed `%%`: `0%%` in a gradient).
                s = chunk.replace(" ", "%s")
                self.sh(f"input keyboard {self.on}text " + shlex.quote(s))
                time.sleep(max(0.3, delay * len(chunk)))

    def paste(self, text):
        # No system clipboard in PeroxIDE on Android (yet): typed instead.
        self.type_text(text, 0)

    # PeroxIDE's own Save window (Android has no dialog that gives a program a path)

    def save_dialog(self, name):
        s = self.session
        for _ in range(40):
            if s.on_screen("files.name"):
                break
            time.sleep(0.25)
        else:
            raise RuntimeError("PeroxIDE's Save window didn't open")
        s.click("files.name", settle=0.3)
        self.press("a", ("primary",))
        self.type_text(name, 0)
        time.sleep(0.3)
        s.click("files.ok", settle=0.5)
        return None

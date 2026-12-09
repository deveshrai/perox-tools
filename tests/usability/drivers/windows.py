"""Windows: SendInput for the mouse and keys, user32 for windows. Physical pixels
throughout (the process is per-monitor DPI aware); the IDE's rects are mapped from
view.locate's fractions of its client area, so display scaling and the IDE's zoom
don't matter.

Must run on the signed-in user's desktop (an SSH session has none: start it as a
desktop task), with the workstation unlocked."""
import ctypes, time
from ctypes import wintypes

from drivers.base import Driver

user32 = ctypes.WinDLL("user32", use_last_error=True)
dwmapi = ctypes.WinDLL("dwmapi")
try:
    user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))  # per-monitor v2
except Exception:
    user32.SetProcessDPIAware()

ULONG_PTR = ctypes.c_size_t


class MOUSEINPUT(ctypes.Structure):
    _fields_ = [("dx", wintypes.LONG), ("dy", wintypes.LONG), ("mouseData", wintypes.DWORD),
                ("dwFlags", wintypes.DWORD), ("time", wintypes.DWORD), ("dwExtraInfo", ULONG_PTR)]


class KEYBDINPUT(ctypes.Structure):
    _fields_ = [("wVk", wintypes.WORD), ("wScan", wintypes.WORD), ("dwFlags", wintypes.DWORD),
                ("time", wintypes.DWORD), ("dwExtraInfo", ULONG_PTR)]


class _U(ctypes.Union):
    _fields_ = [("mi", MOUSEINPUT), ("ki", KEYBDINPUT), ("pad", ctypes.c_byte * 32)]


class INPUT(ctypes.Structure):
    _fields_ = [("type", wintypes.DWORD), ("u", _U)]


class MONITORINFO(ctypes.Structure):
    _fields_ = [("cbSize", wintypes.DWORD), ("rcMonitor", wintypes.RECT),
                ("rcWork", wintypes.RECT), ("dwFlags", wintypes.DWORD)]


MOVE, LDOWN, LUP, WHEEL, HWHEEL, ABS, VDESK = 0x1, 0x2, 0x4, 0x800, 0x1000, 0x8000, 0x4000
KEYUP, EXTENDED, UNICODE = 0x2, 0x1, 0x4
VK = {"return": 0x0D, "tab": 0x09, "escape": 0x1B, "delete": 0x08, "space": 0x20,
      "left": 0x25, "up": 0x26, "right": 0x27, "down": 0x28, "home": 0x24, "end": 0x23,
      "pageup": 0x21, "pagedown": 0x22, "fdelete": 0x2E}
EXTENDED_KEYS = {0x25, 0x26, 0x27, 0x28, 0x24, 0x23, 0x21, 0x22, 0x2E}
MODS = {"primary": 0x11, "ctrl": 0x11, "shift": 0x10, "alt": 0x12}
SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN = 76, 77, 78, 79

EnumWindowsProc = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
MonitorEnumProc = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HMONITOR, wintypes.HDC,
                                     ctypes.POINTER(wintypes.RECT), wintypes.LPARAM)


def _send(*inputs):
    arr = (INPUT * len(inputs))(*inputs)
    user32.SendInput(len(inputs), arr, ctypes.sizeof(INPUT))


def _key_input(vk, up=False, scan=0, flags=0):
    """A key as a keyboard sends it: its virtual key and its scan code (winit works text
    out from the scan code: without one, keys like ` type nothing)."""
    if vk and not scan and not flags & UNICODE:
        scan = user32.MapVirtualKeyW(vk, 0)  # MAPVK_VK_TO_VSC
    i = INPUT(type=1)
    i.u.ki = KEYBDINPUT(vk, scan, flags | (KEYUP if up else 0) | (EXTENDED if vk in EXTENDED_KEYS else 0), 0, 0)
    return i


def _rect(r):
    return {"x": r.left, "y": r.top, "w": r.right - r.left, "h": r.bottom - r.top}


class WindowsDriver(Driver):
    name = "windows"

    def __init__(self):
        self.pid = None

    # Windows of the IDE

    def _windows(self):
        found = []

        def cb(hwnd, _):
            pid = wintypes.DWORD()
            user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
            if pid.value == self.pid and user32.IsWindowVisible(hwnd):
                found.append(hwnd)
            return True

        user32.EnumWindows(EnumWindowsProc(cb), 0)
        return found

    @staticmethod
    def _class(hwnd):
        buf = ctypes.create_unicode_buffer(256)
        user32.GetClassNameW(hwnd, buf, 256)
        return buf.value

    @staticmethod
    def _title(hwnd):
        buf = ctypes.create_unicode_buffer(256)
        user32.GetWindowTextW(hwnd, buf, 256)
        return buf.value

    def _dialogs(self):
        """The system's dialogs the IDE has open (their window class is #32770)."""
        return [h for h in self._windows() if self._class(h) == "#32770"]

    def _main(self):
        best, area = None, 0
        for h in self._windows():
            r = self._frame(h)
            if r["w"] * r["h"] > area and user32.GetWindow(h, 4) == 0 and self._class(h) != "#32770":
                best, area = h, r["w"] * r["h"]
        if best is None:
            raise RuntimeError("the IDE's window isn't on screen")
        return best

    @staticmethod
    def _frame(hwnd):
        """The window's visible frame (DWM's, without the invisible resize borders)."""
        r = wintypes.RECT()
        if dwmapi.DwmGetWindowAttribute(hwnd, 9, ctypes.byref(r), ctypes.sizeof(r)) != 0:
            user32.GetWindowRect(hwnd, ctypes.byref(r))
        return _rect(r)

    def attach(self, pid):
        self.check_screen()
        self.pid = pid
        for _ in range(150):
            try:
                self._main()
                return
            except RuntimeError:
                time.sleep(0.2)
        raise RuntimeError("the IDE's window didn't appear")

    # Geometry

    def displays(self):
        out = []

        def cb(hmon, hdc, rect, _):
            mi = MONITORINFO()
            mi.cbSize = ctypes.sizeof(MONITORINFO)
            user32.GetMonitorInfoW(hmon, ctypes.byref(mi))
            out.append((not (mi.dwFlags & 1), _rect(mi.rcWork)))
            return True

        user32.EnumDisplayMonitors(None, None, MonitorEnumProc(cb), 0)
        out.sort(key=lambda m: m[0])  # the primary first
        return [r for _, r in out]

    def window_bounds(self):
        return self._frame(self._main())

    def set_window_bounds(self, x, y, w, h):
        """As a person does: drags the title bar, then the bottom-right corner (just
        outside the visible frame, where the resize border is)."""
        x, y, w, h = int(round(x)), int(round(y)), int(round(w)), int(round(h))
        self.front()
        if user32.IsZoomed(self._main()):
            # Maximised: a double click on the title bar restores it.
            b = self.window_bounds()
            self.click(b["x"] + min(200, b["w"] // 3), b["y"] + 12)
            time.sleep(0.05)
            self.click(b["x"] + min(200, b["w"] // 3), b["y"] + 12)
            time.sleep(0.8)
        for _ in range(3):
            b = self.window_bounds()
            if max(abs(b["x"] - x), abs(b["y"] - y), abs(b["w"] - w), abs(b["h"] - h)) <= 2:
                break
            gx, gy = b["x"] + min(160, b["w"] // 3), b["y"] + 12
            self.drag(gx, gy, gx + (x - b["x"]), gy + (y - b["y"]), duration=0.5)
            time.sleep(0.5)
            b = self.window_bounds()
            cx, cy = b["x"] + b["w"] + 3, b["y"] + b["h"] + 3
            self.drag(cx, cy, cx + (x + w - (b["x"] + b["w"])), cy + (y + h - (b["y"] + b["h"])), duration=0.5)
            time.sleep(0.6)
        return self.window_bounds()

    def screen_point(self, loc, fx, fy):
        hwnd = self._main()
        r = wintypes.RECT()
        user32.GetClientRect(hwnd, ctypes.byref(r))
        p = wintypes.POINT(0, 0)
        user32.ClientToScreen(hwnd, ctypes.byref(p))
        cw, ch = r.right - r.left, r.bottom - r.top
        return p.x + (loc["x"] + loc["w"] * fx) * cw, p.y + (loc["y"] + loc["h"] * fy) * ch

    # Safety

    @staticmethod
    def check_screen():
        """Input can't reach apps while the workstation is locked (the input desktop is
        then Winlogon's, which this process can't open)."""
        h = user32.OpenInputDesktop(0, False, 0x0100)
        if not h:
            raise SystemExit("the PC is locked (or this isn't the signed-in user's desktop): "
                             "real input can't reach the IDE")
        user32.CloseDesktop(h)

    def _pid_of(self, hwnd):
        pid = wintypes.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
        return pid.value

    def is_front(self):
        return self._pid_of(user32.GetForegroundWindow()) == self.pid

    def front(self):
        if self.is_front():
            return
        hwnd = self._main()
        # Windows lets a process bring a window forward after it sent input: an Alt tap.
        _send(_key_input(0x12), _key_input(0x12, up=True))
        user32.SetForegroundWindow(hwnd)
        user32.BringWindowToTop(hwnd)
        for _ in range(20):
            if self.is_front():
                break
            time.sleep(0.1)
        time.sleep(0.2)

    def guard(self, px, py):
        self.check_screen()
        self.front()
        hwnd = user32.WindowFromPoint(wintypes.POINT(int(px), int(py)))
        root = user32.GetAncestor(hwnd, 2)
        owner = self._pid_of(root) if root else None
        if owner != self.pid:
            raise RuntimeError(f"not clicking: ({px:.0f},{py:.0f}) is pid {owner}'s, not the IDE's")

    def _keys_ok(self):
        self.check_screen()
        if not self.is_front():
            self.front()
        if not self.is_front():
            raise RuntimeError("not typing: the IDE isn't the foreground window")

    # Input

    @staticmethod
    def _abs(px, py):
        vx, vy = user32.GetSystemMetrics(SM_XVIRTUALSCREEN), user32.GetSystemMetrics(SM_YVIRTUALSCREEN)
        vw, vh = user32.GetSystemMetrics(SM_CXVIRTUALSCREEN), user32.GetSystemMetrics(SM_CYVIRTUALSCREEN)
        return int((px - vx) * 65535 / max(vw - 1, 1)), int((py - vy) * 65535 / max(vh - 1, 1))

    def _mouse(self, flags, px=None, py=None, data=0):
        i = INPUT(type=0)
        if px is not None:
            ax, ay = self._abs(px, py)
            i.u.mi = MOUSEINPUT(ax, ay, data & 0xFFFFFFFF, flags | MOVE | ABS | VDESK, 0, 0)
        else:
            i.u.mi = MOUSEINPUT(0, 0, data & 0xFFFFFFFF, flags, 0, 0)
        _send(i)

    @staticmethod
    def cursor():
        p = wintypes.POINT()
        user32.GetCursorPos(ctypes.byref(p))
        return p.x, p.y

    def glide(self, px, py, seconds):
        if seconds <= 0:
            self._mouse(0, px, py)
            time.sleep(0.1)
            return
        x0, y0 = self.cursor()
        steps = max(8, int(seconds * 60))
        for i in range(1, steps + 1):
            t = i / steps
            t = t * t * (3 - 2 * t)
            self._mouse(0, x0 + (px - x0) * t, y0 + (py - y0) * t)
            time.sleep(seconds / steps)

    def click(self, px, py):
        self._mouse(0, px, py)
        time.sleep(0.12)
        self._mouse(LDOWN, px, py)
        time.sleep(0.06)
        self._mouse(LUP, px, py)
        time.sleep(0.12)

    def drag(self, x0, y0, x1, y1, duration=0.4):
        self._mouse(0, x0, y0)
        time.sleep(0.12)
        self._mouse(LDOWN, x0, y0)
        time.sleep(0.15)
        steps = max(20, int(duration * 60))
        for i in range(1, steps + 1):
            t = i / steps
            t = t * t * (3 - 2 * t)
            self._mouse(0, x0 + (x1 - x0) * t, y0 + (y1 - y0) * t)
            time.sleep(duration / steps)
        time.sleep(0.15)
        self._mouse(LUP, x1, y1)
        time.sleep(0.15)

    def scroll(self, px, py, lines):
        self._mouse(0, px, py)
        time.sleep(0.05)
        self._mouse(WHEEL, data=int(lines) * 120)
        time.sleep(0.12)

    def scroll_x(self, px, py, columns):
        self._mouse(0, px, py)
        time.sleep(0.05)
        self._mouse(HWHEEL, data=-int(columns) * 120)
        time.sleep(0.12)

    def press(self, name, mods=()):
        self._keys_ok()
        vk = VK.get(name) or (ord(name.upper()) if len(name) == 1 else None)
        if vk is None:
            raise ValueError(f"no key {name!r}")
        held = [MODS[m] for m in mods]
        for m in held:
            _send(_key_input(m))
            time.sleep(0.02)
        _send(_key_input(vk))
        time.sleep(0.03)
        _send(_key_input(vk, up=True))
        for m in reversed(held):
            time.sleep(0.02)
            _send(_key_input(m, up=True))
        time.sleep(0.05)

    def type_text(self, text, delay):
        self._keys_ok()
        for i, ch in enumerate(text):
            if i % 12 == 11:
                self._keys_ok()
            if ch == "\n":
                _send(_key_input(0x0D), _key_input(0x0D, up=True))
            else:
                k = user32.VkKeyScanW(ord(ch))
                vk, shift = k & 0xFF, (k >> 8) & 0xFF
                # The backtick key types nothing in the IDE on this PC (English (India)
                # keyboard) when sent as a key, and nor does Shift with it (`~`): as
                # characters until that's understood (an IDE issue to look into).
                if ch in "`~" and not getattr(self, "warned_backtick", False):
                    self.warned_backtick = True
                    print("[warn] the `/~ key types nothing in the IDE here; typed as a character", flush=True)
                if k == -1 or vk == 0xFF or shift & 0x6 or ch in "`~":
                    # Not on this keyboard as a plain or shifted key: as a character.
                    code = ord(ch)
                    _send(_key_input(0, scan=code, flags=UNICODE), _key_input(0, up=True, scan=code, flags=UNICODE))
                else:
                    seq = []
                    if shift & 1:
                        seq.append(_key_input(0x10))
                    seq += [_key_input(vk), _key_input(vk, up=True)]
                    if shift & 1:
                        seq.append(_key_input(0x10, up=True))
                    _send(*seq)
            time.sleep(delay)

    def paste(self, text):
        """Through the clipboard (CF_UNICODETEXT) and Ctrl+V; the clipboard's text is put
        back afterwards."""
        self._keys_ok()
        k32 = ctypes.WinDLL("kernel32")
        k32.GlobalAlloc.restype = ctypes.c_void_p
        k32.GlobalLock.restype = ctypes.c_void_p
        k32.GlobalLock.argtypes = [ctypes.c_void_p]
        k32.GlobalUnlock.argtypes = [ctypes.c_void_p]
        user32.GetClipboardData.restype = ctypes.c_void_p
        user32.SetClipboardData.argtypes = [wintypes.UINT, ctypes.c_void_p]

        def get():
            if not user32.OpenClipboard(None):
                return None
            try:
                h = user32.GetClipboardData(13)
                if not h:
                    return None
                p = k32.GlobalLock(h)
                try:
                    return ctypes.wstring_at(p)
                finally:
                    k32.GlobalUnlock(h)
            finally:
                user32.CloseClipboard()

        def put(t):
            data = ctypes.create_unicode_buffer(t)
            size = ctypes.sizeof(data)
            h = k32.GlobalAlloc(0x0002, size)
            p = k32.GlobalLock(h)
            ctypes.memmove(p, data, size)
            k32.GlobalUnlock(h)
            for _ in range(10):
                if user32.OpenClipboard(None):
                    break
                time.sleep(0.05)
            try:
                user32.EmptyClipboard()
                user32.SetClipboardData(13, h)
            finally:
                user32.CloseClipboard()

        old = get()
        put(text)
        self.press("v", ("ctrl",))
        time.sleep(0.2)
        if old is not None:
            put(old)

    def release_mods(self):
        _send(*[_key_input(v, up=True) for v in (0x10, 0x11, 0x12)])

    # System dialogs

    def save_dialog(self, name):
        """The system's Save dialog opens with its file name field focused: select all,
        type the name, Enter."""
        for _ in range(60):
            if self._dialogs():
                break
            time.sleep(0.25)
        else:
            seen = [(self._class(h), self._title(h)) for h in self._windows()]
            raise RuntimeError(f"no Save dialog appeared; the IDE's windows: {seen}")
        time.sleep(0.8)
        self.press("a", ("ctrl",))
        self.type_text(name, 0.03)
        time.sleep(0.3)
        self.press("return")
        return None

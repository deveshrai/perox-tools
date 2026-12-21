"""What a platform driver does: real OS input to the IDE's window, and its geometry.

Coordinates are the screen's, in points (logical pixels), from the top-left of the
primary display. Every driver refuses to click where the IDE isn't the topmost window
and to type while it isn't the frontmost app: input never goes to another program."""


class Driver:
    name = "base"

    def attach(self, pid):
        """The IDE process to drive (after it started)."""
        raise NotImplementedError

    # Geometry

    def displays(self):
        """Each display: {"x", "y", "w", "h"} of its usable area (no menu bar or dock)."""
        raise NotImplementedError

    def window_bounds(self):
        """The IDE's main window, frame included: {"x", "y", "w", "h"}."""
        raise NotImplementedError

    def set_window_bounds(self, x, y, w, h):
        """Moves and sizes the window, as dragging its title bar and edge would."""
        raise NotImplementedError

    zoom = 1.0  # the IDE's own interface size (scenario `zoom`)

    def screen_point(self, loc, fx, fy):
        """The screen point at (fx, fy) of a view.locate answer's rect. The answer has
        the rect as fractions of the window's content (x, y, w, h) and in the IDE's
        points; drivers map whichever suits their screen."""
        raise NotImplementedError

    # Safety

    def front(self):
        """Brings the IDE to the front."""
        raise NotImplementedError

    def is_front(self):
        raise NotImplementedError

    def guard(self, px, py):
        """Raises unless the IDE is frontmost and its window is topmost at (px, py)."""
        raise NotImplementedError

    # Input

    def glide(self, px, py, seconds):
        """Moves the pointer there over `seconds` (0: jump), as a hand does."""
        raise NotImplementedError

    def click(self, px, py):
        raise NotImplementedError

    def drag(self, x0, y0, x1, y1, duration=0.4):
        raise NotImplementedError

    def scroll(self, px, py, lines):
        """Wheel lines over the point: negative shows what's further down."""
        raise NotImplementedError

    def scroll_x(self, px, py, columns):
        """Sideways wheel over the point: negative shows what's further right."""
        raise NotImplementedError

    def press(self, name, mods=()):
        """A named key (return, tab, escape, delete, up, down, left, right, home, end,
        or a letter) with modifiers: primary (Cmd on macOS, Ctrl elsewhere), shift,
        alt, ctrl."""
        raise NotImplementedError

    def type_text(self, text, delay):
        """Types with real key presses (US layout)."""
        raise NotImplementedError

    def paste(self, text):
        """Puts `text` in at the keyboard focus by pasting it (the clipboard is put back
        afterwards), as a person pastes data copied from elsewhere."""
        raise NotImplementedError

    def release_mods(self):
        """Every modifier up (after an interruption)."""

    # System dialogs

    def save_dialog(self, name):
        """In the system's Save dialog the IDE opened: names the file and saves, in the
        folder the dialog starts in. Returns that folder's name, as the dialog shows it."""
        raise NotImplementedError


def get(platform):
    if platform == "mac":
        from drivers.mac import MacDriver
        return MacDriver()
    if platform == "windows":
        from drivers.windows import WindowsDriver
        return WindowsDriver()
    if platform == "android":
        from drivers.android import AndroidDriver
        return AndroidDriver()
    raise SystemExit(f"no driver for {platform} yet (mac; windows and android are next)")

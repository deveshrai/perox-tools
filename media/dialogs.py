"""The system's dialogs, drawn for a video.

While a video is recorded, perox-ui doesn't open the system's message boxes and file
dialogs (they aren't part of the app's window, so they can't be recorded): it writes
each one to `dialogs.txt` in the run's folder and waits for the script's answer (see
perox-ui's demo.rs). This draws them over the app's frames, in the look of macOS's own
(dark), and says where their parts are, so the script can point and click at them.

Sizes are in the app window's points; `layout` is shared by record.py (where to click)
and direct.py (what to draw), so the two agree.
"""
import os

from PIL import Image, ImageDraw, ImageFont

_FONTS = ["/System/Library/Fonts/SFNS.ttf", "/System/Library/Fonts/Avenir Next.ttc"]

PANEL = (44, 44, 46)
EDGE = (84, 84, 88)
TEXT = (245, 245, 247)
WEAK = (160, 160, 166)
BUTTON = (88, 88, 92)
ACCENT = (10, 132, 255)
FIELD = (30, 30, 32)
ROW = (10, 96, 210)


def font(size, bold=False):
    for f in _FONTS:
        if os.path.exists(f):
            try:
                ft = ImageFont.truetype(f, size)
                if f.endswith("SFNS.ttf"):
                    try:
                        ft.set_variation_by_name("Semibold" if bold else "Regular")
                    except Exception:
                        pass
                elif bold:
                    ft = ImageFont.truetype(f, size, index=2)
                return ft
            except OSError:
                continue
    return ImageFont.load_default()


# ── reading dialogs.txt ─────────────────────────────────────────────────────────────

class Dialog:
    """One dialog: when it showed and was answered (wall clock), what it was, and what
    was done in it."""

    def __init__(self, t, kind, fields):
        self.t0, self.kind, self.fields = t, kind, fields
        self.t1 = None
        self.answer = None
        self.typed = []        # (t, text so far)
        self.picked = []       # (t, row name)

    @property
    def title(self):
        return self.fields[1] if self.kind == "msgbox" else self.fields[0]

    @property
    def text(self):
        return self.fields[2].replace("\\n", "\n") if self.kind == "msgbox" else ""

    @property
    def level(self):
        return self.fields[0] if self.kind == "msgbox" else ""

    @property
    def labels(self):
        if self.kind == "msgbox":
            return [l for l in self.fields[3].split("|") if l] or ["OK"]
        return ["Cancel", {"save": "Save", "open": "Open", "folder": "Open"}[self.kind]]

    @property
    def suggested(self):
        return self.fields[1] if self.kind == "save" and len(self.fields) > 1 else ""

    def typed_at(self, t):
        text = self.suggested
        for when, s in self.typed:
            if when <= t:
                text = s
        return text

    def picked_at(self, t):
        name = None
        for when, s in self.picked:
            if when <= t:
                name = s
        return name


def read(folder):
    """The dialogs of a run, from its dialogs.txt (empty if it had none)."""
    path = f"{folder}/dialogs.txt"
    out = []
    if not os.path.exists(path):
        return out
    for line in open(path):
        line = line.rstrip("\n")
        if not line:
            continue
        t, rest = line.split(" ", 1)
        t = float(t)
        if rest.startswith("show "):
            kind, *fields = rest[5:].split("\t")
            out.append(Dialog(t, kind, fields))
        elif out and out[-1].t1 is None:
            d = out[-1]
            if rest.startswith("answer "):
                d.t1, d.answer = t, rest[7:]
            elif rest.startswith("text "):
                # Typing replaces the suggested name, as in a real Save dialog (it's
                # selected when the dialog opens).
                before = d.typed[-1][1] if d.typed else ""
                d.typed.append((t, before + rest[5:]))
            elif rest == "key Backspace" and d.typed:
                d.typed.append((t, d.typed[-1][1][:-1]))
            elif rest.startswith("pick "):
                d.picked.append((t, rest[5:]))
    return out


# ── where things are ────────────────────────────────────────────────────────────────

def rows_for(kind, answer_path, names=None):
    """What an Open or folder dialog lists: the names in the answer's folder (only names,
    never the path)."""
    if names is not None:
        return names
    if not answer_path or answer_path == "cancel":
        return []
    folder = os.path.dirname(answer_path)
    try:
        items = sorted(os.listdir(folder), key=str.lower)
    except OSError:
        return [os.path.basename(answer_path)]
    items = [i for i in items if not i.startswith(".")]
    if kind == "folder":
        items = [i for i in items if os.path.isdir(os.path.join(folder, i))]
    return items[:9]


def layout(kind, W, H, labels, text="", rows=()):
    """Rects (x, y, w, h, in the app's points) of a dialog's parts: "panel", "icon",
    "title", "text", "field", "where", "row:NAME", "button:LABEL"."""
    r = {}
    if kind == "msgbox":
        pw = min(280, W - 40)
        lines = max(1, len(wrap(text, font(12), pw - 40)))
        ph = 20 + 56 + 10 + 20 + 8 + lines * 16 + 18 + (len(labels) if len(labels) > 2 else 1) * 34 + 10
        px, py = (W - pw) / 2, max(20, (H - ph) / 2 - H * 0.08)
        r["panel"] = (px, py, pw, ph)
        r["icon"] = (px + pw / 2 - 28, py + 20, 56, 56)
        r["title"] = (px + 20, py + 86, pw - 40, 20)
        r["text"] = (px + 20, py + 114, pw - 40, lines * 16)
        by = py + 114 + lines * 16 + 18
        if len(labels) <= 2:
            bw = (pw - 40 - 8 * (len(labels) - 1)) / len(labels)
            for i, l in enumerate(labels):
                r[f"button:{l}"] = (px + 20 + i * (bw + 8), by, bw, 28)
        else:
            for i, l in enumerate(reversed(labels)):     # the default on top
                r[f"button:{l}"] = (px + 20, by + i * 34, pw - 40, 28)
        return r
    # File dialogs: a sheet down from the window's top edge.
    pw = min(560 if kind == "save" else 600, W - 30)
    ph = 150 if kind == "save" else 120 + 26 * max(len(rows), 3)
    px, py = (W - pw) / 2, 0
    r["panel"] = (px, py, pw, ph)
    r["title"] = (px + 20, py + 14, pw - 40, 18)
    if kind == "save":
        r["field"] = (px + 120, py + 44, pw - 160, 26)
        r["where"] = (px + 120, py + 80, pw - 160, 24)
    else:
        r["list"] = (px + 20, py + 40, pw - 40, 26 * max(len(rows), 3) + 8)
        for i, name in enumerate(rows):
            r[f"row:{name}"] = (px + 24, py + 44 + i * 26, pw - 48, 24)
    bw = 92
    for i, l in enumerate(reversed(labels)):
        r[f"button:{l}"] = (px + pw - 20 - bw - i * (bw + 10), py + ph - 42, bw, 28)
    return r


def wrap(text, f, width):
    out = []
    for para in text.split("\n"):
        line = ""
        for word in para.split(" "):
            test = (line + " " + word).strip()
            if f.getlength(test) <= width or not line:
                line = test
            else:
                out.append(line)
                line = word
        out.append(line)
    return out


# ── drawing ────────────────────────────────────────────────────────────────────────

def draw(frame, d, t, W, H):
    """`frame` (the app's picture, at its scale) with dialog `d` over it at wall time
    `t`; the same frame if it isn't showing."""
    if t < d.t0 or (d.t1 is not None and t > d.t1 + 0.18):
        return frame
    k = min(1.0, (t - d.t0) / 0.18)
    if d.t1 is not None and t > d.t1:
        k = min(k, 1.0 - (t - d.t1) / 0.18)
    k = max(0.0, k)
    s = frame.width / W
    img = frame.convert("RGBA")
    # The window dims under a modal dialog.
    dim = Image.new("RGBA", img.size, (0, 0, 0, int(70 * k)))
    img.alpha_composite(dim)
    rows = rows_for(d.kind, d.answer) if d.kind in ("open", "folder") else []
    L = layout(d.kind, W, H, d.labels, d.text, rows)
    layer = Image.new("RGBA", img.size, (0, 0, 0, 0))
    g = ImageDraw.Draw(layer)
    S = lambda rect: tuple(int(round(v * s)) for v in (rect[0], rect[1], rect[0] + rect[2], rect[1] + rect[3]))
    px, py, pw, ph = L["panel"]
    slide = 0 if d.kind == "msgbox" else -(1 - k) * ph
    off = lambda rect: (rect[0], rect[1] + slide, rect[2], rect[3])
    rad = (12 if d.kind == "msgbox" else 10) * s
    g.rounded_rectangle(S(off(L["panel"])), rad, fill=PANEL + (255,), outline=EDGE + (255,), width=max(1, int(s)))
    pressed = d.answer if (d.t1 is not None and d.t1 - 0.16 <= t) else None
    if d.kind == "msgbox":
        ix, iy, iw, ih = off(L["icon"])
        col = {"warning": (255, 204, 0), "error": (255, 69, 58)}.get(d.level, ACCENT)
        g.ellipse(S((ix, iy, iw, ih)), fill=col + (255,))
        mark = "i" if d.level == "info" else "!"
        g.text(((ix + iw / 2) * s, (iy + ih / 2) * s), mark, font=font(int(30 * s), True), fill=(255, 255, 255, 255), anchor="mm")
        tx, ty, tw, _ = off(L["title"])
        g.text(((tx + tw / 2) * s, ty * s), d.title, font=font(int(14 * s), True), fill=TEXT + (255,), anchor="ma")
        x, y, w, _ = off(L["text"])
        for i, line in enumerate(wrap(d.text, font(12), w)):
            g.text(((x + w / 2) * s, (y + i * 16) * s), line, font=font(int(12 * s)), fill=TEXT + (255,), anchor="ma")
    else:
        x, y, w, _ = off(L["title"])
        g.text(((x + w / 2) * s, y * s), d.title, font=font(int(13 * s), True), fill=TEXT + (255,), anchor="ma")
        if d.kind == "save":
            fx, fy, fw, fh = off(L["field"])
            g.text(((fx - 10) * s, (fy + fh / 2) * s), "Save As:", font=font(int(13 * s)), fill=TEXT + (255,), anchor="rm")
            g.rounded_rectangle(S((fx, fy, fw, fh)), 5 * s, fill=FIELD + (255,), outline=ACCENT + (255,), width=max(1, int(2 * s)))
            name = d.typed_at(t)
            g.text(((fx + 8) * s, (fy + fh / 2) * s), name, font=font(int(13 * s)), fill=TEXT + (255,), anchor="lm")
            cw = font(int(13 * s)).getlength(name)
            if int(t * 2) % 2 == 0:
                cx = (fx + 8) * s + cw + 2 * s
                g.line((cx, (fy + 5) * s, cx, (fy + fh - 5) * s), fill=TEXT + (255,), width=max(1, int(s)))
            wx, wy, ww, wh = off(L["where"])
            g.text(((wx - 10) * s, (wy + wh / 2) * s), "Where:", font=font(int(13 * s)), fill=TEXT + (255,), anchor="rm")
            g.rounded_rectangle(S((wx, wy, ww * 0.6, wh)), 5 * s, fill=BUTTON + (255,))
            folder = os.path.basename(os.path.dirname(d.answer)) if d.answer and d.answer != "cancel" else "Documents"
            g.text(((wx + 10) * s, (wy + wh / 2) * s), folder, font=font(int(13 * s)), fill=TEXT + (255,), anchor="lm")
        else:
            g.rounded_rectangle(S(off(L["list"])), 6 * s, fill=FIELD + (255,))
            picked = d.picked_at(t)
            for name in rows:
                rx, ry, rw, rh = off(L[f"row:{name}"])
                if name == picked:
                    g.rounded_rectangle(S((rx, ry, rw, rh)), 4 * s, fill=ROW + (255,))
                icon = "▸ " if d.kind == "folder" or os.path.isdir(os.path.join(os.path.dirname(d.answer or ""), name)) else ""
                g.text(((rx + 10) * s, (ry + rh / 2) * s), icon + name, font=font(int(13 * s)), fill=TEXT + (255,), anchor="lm")
    for l in d.labels:
        bx, by, bw, bh = off(L[f"button:{l}"])
        default = l == d.labels[-1]
        fill = ACCENT if default else BUTTON
        if pressed == l or (d.kind != "msgbox" and pressed and (pressed == "cancel") == (l == "Cancel")):
            fill = tuple(max(0, c - 40) for c in fill)
        g.rounded_rectangle(S((bx, by, bw, bh)), 6 * s, fill=fill + (255,))
        g.text(((bx + bw / 2) * s, (by + bh / 2) * s), l, font=font(int(13 * s)), fill=(255, 255, 255, 255), anchor="mm")
    if k < 1:
        a = layer.getchannel("A").point(lambda v: int(v * k))
        layer.putalpha(a)
    img.alpha_composite(layer)
    return img


def centre(rect, W, H):
    """A rect's middle as fractions of the window (for the script's clicks)."""
    x, y, w, h = rect
    return (x + w / 2) / W, (y + h / 2) / H

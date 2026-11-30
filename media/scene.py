"""The stage for a tutorial: PeroxIDE as an app window on a calm desktop, a camera that
eases in on what's being explained, a highlight round what the narrator points at, and
the narrator (character/anvil.py) beside the window.

    stage = Stage()
    img = stage.frame(ide_png, cam=Camera(), anvil_img=…, highlight=…)
"""
import math, os
from dataclasses import dataclass
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

W, H = 1920, 1080
FONT = "/System/Library/Fonts/Avenir Next.ttc"
ACCENT = (224, 138, 85)


def ease(x):
    x = min(max(x, 0.0), 1.0)
    return x * x * (3 - 2 * x)


@dataclass
class Camera:
    """What the camera looks at: a point in screen space at zoom 1, and the zoom."""
    cx: float = W / 2
    cy: float = H / 2
    zoom: float = 1.0

    def to_screen(self, x, y):
        return ((x - self.cx) * self.zoom + W / 2, (y - self.cy) * self.zoom + H / 2)


def wallpaper(w, h):
    """A calm desktop: a soft warm-to-cool grey, two very faint glows, a little grain so
    the gradient doesn't band."""
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    u, v = xx / w, yy / h
    warm = np.array([232, 228, 223], np.float32)
    cool = np.array([214, 220, 228], np.float32)
    k = np.clip(0.55 * u + 0.45 * v, 0, 1)[..., None]
    img = warm * (1 - k) + cool * k
    for (gx, gy, r, col, a) in [(0.18, 0.22, 0.55, (236, 170, 135), 0.22), (0.86, 0.82, 0.6, (160, 178, 205), 0.20)]:
        d = np.sqrt(((u - gx) * w / h) ** 2 + (v - gy) ** 2) / r
        g = np.clip(1 - d, 0, 1) ** 2 * a
        img = img * (1 - g[..., None]) + np.array(col, np.float32) * g[..., None]
    rng = np.random.default_rng(3)
    img += rng.normal(0, 1.2, img.shape[:2])[..., None]
    return Image.fromarray(img.clip(0, 255).astype(np.uint8)).convert("RGBA")


class Stage:
    """The desktop and the window, laid out once; each frame drops the IDE's picture in."""

    def __init__(self, title="PeroxIDE", content=(1380, 776), left=488, s=2):
        self.s = s                                     # the layers are kept at 2x
        self.title_h = 36
        cw, ch = content
        top = (H - ch - self.title_h) // 2
        # The window, in screen coordinates at zoom 1.
        self.win = (left, top, left + cw, top + self.title_h + ch)
        self.content = (left, top + self.title_h, left + cw, top + self.title_h + ch)
        self.wall = wallpaper(W * s, H * s)
        self.chrome = self._chrome(title)

    def _chrome(self, title):
        s = self.s
        x0, y0, x1, y1 = [v * s for v in self.win]
        r = 12 * s
        layer = Image.new("RGBA", (W * s, H * s), (0, 0, 0, 0))
        # Shadow: a wide soft one and a close one.
        sh = Image.new("L", layer.size, 0)
        ImageDraw.Draw(sh).rounded_rectangle((x0, y0 + 26 * s, x1, y1 + 26 * s), r, fill=95)
        sh = sh.filter(ImageFilter.GaussianBlur(38 * s))
        sh2 = Image.new("L", layer.size, 0)
        ImageDraw.Draw(sh2).rounded_rectangle((x0, y0 + 3 * s, x1, y1 + 3 * s), r, fill=70)
        sh2 = sh2.filter(ImageFilter.GaussianBlur(5 * s))
        shadow = Image.new("RGBA", layer.size, (20, 24, 34, 0))
        shadow.putalpha(Image.fromarray(np.maximum(np.array(sh), np.array(sh2))))
        layer.alpha_composite(shadow)
        d = ImageDraw.Draw(layer)
        # The frame and title bar (dark, to suit the IDE), with a hairline round it.
        d.rounded_rectangle((x0, y0, x1, y1), r, fill=(36, 37, 42, 255), outline=(70, 72, 80, 255), width=s)
        tb = y0 + self.title_h * s
        d.line((x0 + s, tb, x1 - s, tb), fill=(22, 23, 26, 255), width=s)
        for i, col in enumerate([(255, 95, 87), (254, 188, 46), (40, 200, 64)]):
            cx = x0 + (20 + i * 20) * s
            cy = y0 + self.title_h * s / 2
            d.ellipse((cx - 6 * s, cy - 6 * s, cx + 6 * s, cy + 6 * s), fill=col + (255,))
        f = ImageFont.truetype(FONT, 14 * s, index=2)
        tw = d.textlength(title, font=f)
        d.text(((x0 + x1) / 2 - tw / 2, y0 + self.title_h * s / 2), title, font=f, fill=(196, 198, 204, 255), anchor="lm")
        return layer

    def ide_to_screen(self, fx, fy):
        """A point in the IDE's picture (0…1 each way) on the screen at zoom 1."""
        x0, y0, x1, y1 = self.content
        return (x0 + fx * (x1 - x0), y0 + fy * (y1 - y0))

    def frame(self, ide: Image.Image, cam: Camera, overlays=()):
        """The desktop, the window with `ide` in it, seen through `cam`; then `overlays`
        (functions taking the image and the camera), drawn unzoomed on top."""
        s = self.s
        x0, y0, x1, y1 = [v * s for v in self.content]
        # The window's content, rounded at the bottom corners.
        ide2 = ide.convert("RGBA").resize((x1 - x0, y1 - y0), Image.LANCZOS)
        mask = Image.new("L", ide2.size, 0)
        ImageDraw.Draw(mask).rounded_rectangle((0, -40 * s, ide2.width - 1, ide2.height - 1), 12 * s, fill=255)
        if cam.zoom == 1.0 and cam.cx == W / 2 and cam.cy == H / 2:
            out = self.wall.copy()
            out.alpha_composite(self.chrome)
            out.paste(ide2, (x0, y0), mask)
            out = out.resize((W, H), Image.LANCZOS)
        else:
            # The part of the 2x scene the camera sees, scaled to the output.
            vw, vh = W / cam.zoom, H / cam.zoom
            # Keep the view inside the scene.
            cam = Camera(min(max(cam.cx, vw / 2), W - vw / 2), min(max(cam.cy, vh / 2), H - vh / 2), cam.zoom)
            box = ((cam.cx - vw / 2) * s, (cam.cy - vh / 2) * s, (cam.cx + vw / 2) * s, (cam.cy + vh / 2) * s)
            scene = self.wall.copy()
            scene.alpha_composite(self.chrome)
            scene.paste(ide2, (x0, y0), mask)
            out = scene.resize((W, H), Image.LANCZOS, box=box)
        for draw in overlays:
            draw(out, cam)
        out.info["camera"] = cam
        return out.convert("RGB")


def highlight(stage, rect, k, t):
    """A soft rounded ring round `rect` (IDE fractions x, y, w, h), at strength k (0…1),
    breathing gently."""
    def draw(img, cam):
        if k <= 0.01:
            return
        x, y, w, h = rect
        a = stage.ide_to_screen(x, y)
        b = stage.ide_to_screen(x + w, y + h)
        (sx0, sy0), (sx1, sy1) = cam.to_screen(*a), cam.to_screen(*b)
        pad = 7 + 2 * math.sin(t * 4) * k
        grow = (1 - ease(k)) * 18
        box = (sx0 - pad - grow, sy0 - pad - grow, sx1 + pad + grow, sy1 + pad + grow)
        layer = Image.new("RGBA", img.size, (0, 0, 0, 0))
        glow = Image.new("RGBA", img.size, (0, 0, 0, 0))
        ImageDraw.Draw(glow).rounded_rectangle(box, 10, outline=ACCENT + (int(150 * k),), width=10)
        glow = glow.filter(ImageFilter.GaussianBlur(8))
        layer.alpha_composite(glow)
        ImageDraw.Draw(layer).rounded_rectangle(box, 10, outline=ACCENT + (int(255 * k),), width=4)
        img.alpha_composite(layer)
    return draw


def browser(stage, page, k, scroll, url):
    """A browser window over the IDE's, showing `page` (an image as wide as the window's
    content) scrolled `scroll` (0 top … 1 bottom), sliding in as `k` goes 0 → 1."""
    def draw(img, cam):
        if k <= 0.01:
            return
        x0, y0, x1, y1 = stage.win
        cx0, cy0, cx1, cy1 = stage.content
        w, h = cx1 - cx0, cy1 - cy0
        win = Image.new("RGBA", (x1 - x0, y1 - y0), (0, 0, 0, 0))
        d = ImageDraw.Draw(win)
        d.rounded_rectangle((0, 0, win.width - 1, win.height - 1), 12, fill=(36, 37, 42, 255), outline=(70, 72, 80, 255))
        th = stage.title_h
        for i, col in enumerate([(255, 95, 87), (254, 188, 46), (40, 200, 64)]):
            cx, cy = 20 + i * 20, th / 2
            d.ellipse((cx - 6, cy - 6, cx + 6, cy + 6), fill=col + (255,))
        # The address bar, with a padlock.
        f = ImageFont.truetype(FONT, 14, index=7)
        tw = d.textlength(url, font=f)
        bw = max(tw + 70, 420)
        bx0 = (win.width - bw) / 2
        d.rounded_rectangle((bx0, 7, bx0 + bw, th - 7), 8, fill=(24, 25, 29, 255))
        lx = (win.width - tw) / 2
        d.rounded_rectangle((lx - 22, th / 2 - 2, lx - 12, th / 2 + 6), 2, fill=(150, 154, 162, 255))
        d.arc((lx - 21, th / 2 - 9, lx - 13, th / 2 + 1), 180, 360, fill=(150, 154, 162, 255), width=2)
        d.text((lx, th / 2), url, font=f, fill=(206, 208, 214, 255), anchor="lm")
        # The page, scrolled.
        top = int(scroll * max(page.height - h, 0))
        view = page.crop((0, top, w, top + h))
        mask = Image.new("L", view.size, 0)
        ImageDraw.Draw(mask).rounded_rectangle((0, -20, view.width - 1, view.height - 1), 12, fill=255)
        win.paste(view, (0, th), mask)
        # Slide up and fade in.
        e = ease(k)
        win.putalpha(win.getchannel("A").point(lambda v: int(v * e)))
        img.alpha_composite(win, (x0, int(y0 + (1 - e) * 40)))
    return draw


def caption(text, k):
    """An on-screen caption: a dark label at the bottom centre, drawn on top of all."""
    def draw(img, cam):
        if k <= 0.01:
            return
        f = ImageFont.truetype(FONT, 30, index=2)
        d0 = ImageDraw.Draw(img)
        tw = d0.textlength(text, font=f)
        pw, ph = tw + 56, 62
        x, y = (W - pw) / 2, H - 40 - ph
        layer = Image.new("RGBA", img.size, (0, 0, 0, 0))
        d = ImageDraw.Draw(layer)
        e = ease(k)
        d.rounded_rectangle((x, y + (1 - e) * 10, x + pw, y + ph + (1 - e) * 10), 16, fill=(18, 19, 23, int(225 * e)))
        d.text((W / 2, y + ph / 2 + (1 - e) * 10), text, font=f, fill=(244, 245, 247, int(255 * e)), anchor="mm")
        img.alpha_composite(layer)
    return draw

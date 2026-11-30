"""The anvil, PeroxIDE's narrator, drawn frame by frame.

The body comes from build/body.png (made by cutout.py and rig.py, from the artist's
picture); its face and its pointing arm are drawn live, so it blinks, glances, talks in
time with the narration and points at anything on screen. Everything is drawn at the
source picture's resolution and scaled down once at the end, so edges stay smooth.

    a = Anvil(height=420)                       # pixels tall on screen
    a.draw(frame, feet=(260, 1040), p=Pose(t=1.0, mouth=0.6, point=(1400, 300), pointing=1.0))
"""
import json, math, os
from dataclasses import dataclass, field
from PIL import Image, ImageDraw, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
INK = (12, 10, 14, 255)
LID = (236, 138, 158, 255)
TONGUE = (238, 140, 160, 255)
TONGUE_LIGHT = (255, 238, 242, 255)
MOUTH_LIP = (234, 128, 150, 255)


def ease(x):
    x = min(max(x, 0.0), 1.0)
    return x * x * (3 - 2 * x)


@dataclass
class Pose:
    t: float = 0.0
    mouth: float = 0.0          # 0 closed … 1 wide open
    round: float = 0.0          # 0 wide vowel … 1 rounded ("oh")
    smile: float = 1.0          # how much the closed mouth smiles
    blink: float = 0.0          # 0 open … 1 shut
    happy_eyes: float = 0.0     # 1: eyes closed in a smile (^ ^)
    look: tuple = (0.0, 0.0)    # -1…1 each way
    pointing: float = 0.0       # 0 arm resting … 1 pointing
    point: tuple = None         # where to point, in this frame's own pixels (see frame)
    lean: float = 0.0           # degrees, + leans right
    hop: float = 0.0            # how high the feet are off the ground, in body heights
    squash: float = 0.0         # + squashed (landing), - stretched (take-off)
    breathe: float = 1.0
    wave: float = 0.0           # 0…1: the arm waves instead (hello, goodbye)


class Anvil:
    def __init__(self, height=420):
        self.body = Image.open(f"{HERE}/build/body.png").convert("RGBA")
        self.rig = json.load(open(f"{HERE}/build/rig.json"))
        self.W, self.H = self.body.size
        self.scale = height / self.H
        # Room round the body for the arm, in source pixels.
        self.pad = 520
        self.reach_pad = 2700  # room for a stretched arm, up and right
        self.foot = (self.W * 0.52 + self.pad, self.H - 8 + self.pad)

    # ── face ────────────────────────────────────────────────────────────────────────

    def eye(self, d, e, p):
        """An eye as drawn: a tall bullet shape (round top, flat bottom) standing on a
        bold lower lid, with a pink lid line under it and a white highlight."""
        lx, ly = p.look
        lid = e["cy"] + 78                       # the lower lid's line
        cx = e["cx"] + lx * 14
        w, h = 126, 178
        shut = max(p.blink, p.happy_eyes)
        bottom = lid - 4 + ly * 4
        if shut > 0.85:
            if p.happy_eyes > 0.5:
                d.arc((cx - w / 2, lid - 70, cx + w / 2, lid + 30), 200, 340, fill=INK, width=24)
            else:
                d.line((cx - w / 2 + 4, bottom - 6, cx + w / 2 - 4, bottom - 6), fill=INK, width=20)
        else:
            eh = max(h * (1 - shut), 24)
            top = bottom - eh
            rx = w / 2
            ry = min(rx * 1.05, eh * 0.6)
            pts = []
            # Round top: a half ellipse.
            for i in range(25):
                t = math.pi + math.pi * i / 24
                pts.append((cx + rx * math.cos(t), top + ry + ry * math.sin(t)))
            # Straight sides, narrowing a touch, and small round bottom corners.
            r = 18
            pts += [(cx + rx - 3, bottom - r), (cx + rx - 3 - r * 0.3, bottom - 2), (cx + rx - 3 - r, bottom)]
            pts += [(cx - rx + 3 + r, bottom), (cx - rx + 3 + r * 0.3, bottom - 2), (cx - rx + 3, bottom - r)]
            d.polygon(pts, fill=INK)
            if eh > 70:
                k = min(1, eh / h)
                hx, hy = cx + 22 + lx * 4, top + ry * 0.9
                d.ellipse((hx - 19, hy - 30 * k, hx + 19, hy + 30 * k), fill=(255, 255, 255, 255))
        # The lid: a bold line with rounded ends (not when smiling shut), and the pink
        # line under it.
        if p.happy_eyes < 0.5:
            x0, x1 = e["cx"] - 74, e["cx"] + 74
            d.line((x0, lid, x1, lid), fill=INK, width=14)
            for x in (x0, x1):
                d.ellipse((x - 8, lid - 8, x + 8, lid + 8), fill=INK)
        d.arc((e["cx"] - 66, lid - 6, e["cx"] + 66, lid + 26), 20, 160, fill=LID, width=10)

    def mouth(self, img, p):
        """The mouth as drawn: a bean, wide with lifted round corners, a white tongue low
        in it, and a pink lip line round its bottom. Closed, a smile."""
        m = self.rig["mouth"]
        cx, cy = m["cx"], m["cy"] - 34
        o = ease(p.mouth)
        d = ImageDraw.Draw(img)
        if o < 0.06:
            sag = 16 + 18 * p.smile
            d.arc((cx - 84, cy - 30 - sag, cx + 84, cy + 10 + sag), 22, 158, fill=INK, width=18)
            return
        hw = (96 + 16 * o) * (1 - 0.40 * p.round)
        top_h = 14 + 8 * o
        depth = 22 + 104 * o * (0.85 + 0.3 * p.round)
        lift = 16 * (1 - p.round)

        def shape(grow):
            pts = []
            for i in range(73):
                t = 2 * math.pi * i / 72
                x = (hw + grow) * math.cos(t)
                y = (depth + grow) * math.sin(t) if math.sin(t) > 0 else (top_h + grow) * math.sin(t)
                y -= lift * (x / hw) ** 2          # the corners curl up
                pts.append((cx + x, cy + y))
            return pts

        # The pink lip, just outside the bottom.
        lip = Image.new("RGBA", img.size, (0, 0, 0, 0))
        ImageDraw.Draw(lip).polygon(shape(12), fill=MOUTH_LIP)
        cut = Image.new("L", img.size, 0)
        ImageDraw.Draw(cut).rectangle((0, 0, img.width, cy + depth * 0.35), fill=255)
        lip.putalpha(Image.composite(Image.new("L", img.size, 0), lip.getchannel("A"), cut))
        img.alpha_composite(lip)
        d.polygon(shape(0), fill=INK)
        # The tongue: white, low and a little left, inside the mouth only.
        mask = Image.new("L", img.size, 0)
        ImageDraw.Draw(mask).polygon(shape(-6), fill=255)
        tongue = Image.new("RGBA", img.size, (0, 0, 0, 0))
        tw, th = hw * 1.15, depth * 0.62
        tx, ty = cx - hw * 0.12, cy + depth
        ImageDraw.Draw(tongue).ellipse((tx - tw / 2, ty - th, tx + tw / 2, ty + th * 0.4), fill=TONGUE_LIGHT)
        tongue.putalpha(Image.composite(tongue.getchannel("A"), Image.new("L", img.size, 0), mask))
        img.alpha_composite(tongue)

    # ── arm ─────────────────────────────────────────────────────────────────────────

    def arm(self, d, shoulder, hand, bend, finger, unit=1.0):
        """A soft cartoon arm from shoulder to hand, bending to one side: tapering, with
        a mitten hand, a thumb and (pointing) a finger. One ink outline round the whole
        shape, then the colour, then cel shading clipped inside it. `d` is an ImageDraw
        on the layer; sizes are source pixels times `unit`."""
        img = d._image
        sx, sy = shoulder
        hx, hy = hand
        dx, dy = hx - sx, hy - sy
        n = math.hypot(dx, dy) or 1
        ux, uy = dx / n, dy / n                 # along the arm
        px, py = -uy, ux                        # across it
        cx, cy = (sx + hx) / 2 + px * bend, (sy + hy) / 2 + py * bend
        pts = []
        for i in range(81):
            t = i / 80
            x = (1 - t) ** 2 * sx + 2 * (1 - t) * t * cx + t * t * hx
            y = (1 - t) ** 2 * sy + 2 * (1 - t) * t * cy + t * t * hy
            pts.append((x, y, (50 - 16 * t) * unit))
        # The hand's direction: the curve's at its end.
        ex, ey = hx - cx, hy - cy
        en = math.hypot(ex, ey) or 1
        hux, huy = ex / en, ey / en
        hpx, hpy = -huy, hux
        R = 92 * unit
        hand_c = (hx + hux * R * 0.55, hy + huy * R * 0.55)

        def ellipse_pts(c, rx, ry, grow):
            return [(c[0] + hux * (rx + grow) * math.cos(a) + hpx * (ry + grow) * math.sin(a),
                     c[1] + huy * (rx + grow) * math.cos(a) + hpy * (ry + grow) * math.sin(a))
                    for a in [2 * math.pi * i / 48 for i in range(48)]]

        thumb = (hand_c[0] + hpx * R * 0.78 - hux * R * 0.15, hand_c[1] + hpy * R * 0.78 - huy * R * 0.15)
        tr = R * 0.42
        f0 = (hand_c[0] + hux * R * 0.5 + hpx * R * 0.38, hand_c[1] + huy * R * 0.5 + hpy * R * 0.38)
        flen = R * 1.05 * finger
        f1 = (f0[0] + hux * flen, f0[1] + huy * flen)
        fr = R * 0.36

        def shape(draw, grow, colour):
            for x, y, r in pts:
                draw.ellipse((x - r - grow, y - r - grow, x + r + grow, y + r + grow), fill=colour)
            draw.polygon(ellipse_pts(hand_c, R * 1.0, R * 0.92, grow), fill=colour)
            if finger > 0.05:
                draw.line((f0, f1), fill=colour, width=int(2 * (fr + grow)))
                draw.ellipse((f1[0] - fr - grow, f1[1] - fr - grow, f1[0] + fr + grow, f1[1] + fr + grow), fill=colour)

        c = self.rig["arm_colors"]
        fill, shade, light = tuple(c["fill"]) + (255,), tuple(c["shade"]) + (255,), tuple(c["light"]) + (255,)
        T = 26 * unit
        shape(d, T, INK)
        mask = Image.new("L", img.size, 0)
        shape(ImageDraw.Draw(mask), 0, 255)
        paint = Image.new("RGBA", img.size, fill)
        # Cel shading: the shape, less itself moved towards the light, is the shadow side.
        from PIL import ImageChops
        lx, ly = px * 22 * unit + hpx * 0, py * 22 * unit
        lit = ImageChops.offset(mask, int(round(lx)), int(round(ly)))
        shadow = ImageChops.subtract(mask, lit)
        paint.paste(Image.new("RGBA", img.size, shade), (0, 0), shadow)
        pd = ImageDraw.Draw(paint)
        pd.line([(x + px * r * 0.5, y + py * r * 0.5) for x, y, r in pts[10:-8]], fill=light, width=max(1, int(9 * unit)), joint="curve")
        hl = (hand_c[0] + hpx * R * 0.3 - hux * R * 0.25, hand_c[1] + hpy * R * 0.3 - huy * R * 0.25)
        pd.ellipse((hl[0] - 12 * unit, hl[1] - 12 * unit, hl[0] + 12 * unit, hl[1] + 12 * unit), fill=light)
        paint.putalpha(mask)
        img.alpha_composite(paint)

    # ── a frame ─────────────────────────────────────────────────────────────────────

    def draw(self, img, feet, p: Pose):
        """Draws the anvil in pose `p` onto `img` (RGBA, screen pixels), standing with its
        feet at `feet`, with its shadow. `p.point`, if set, is a point on the screen."""
        m = 60                                  # room round the body for the lean
        canvas = Image.new("RGBA", (self.W + 2 * m, self.H + 2 * m), (0, 0, 0, 0))
        body = self.body.copy()
        bd = ImageDraw.Draw(body)
        self.eye(bd, self.rig["left_eye"], p)
        self.eye(bd, self.rig["right_eye"], p)
        self.mouth(body, p)
        canvas.alpha_composite(body, (m, m))

        # Breathing, squash and stretch, lean and hop: one transform about the feet.
        b = 0.010 * math.sin(p.t * 2 * math.pi / 3.4) * p.breathe
        sy = (1 + b) * (1 - 0.10 * p.squash)
        sx = (1 - b * 0.6) * (1 + 0.07 * p.squash)
        a = math.radians(p.lean)
        ca, sa = math.cos(a), math.sin(a)
        # Scale down well first (Lanczos, to twice the final size), transform there,
        # then halve: a single bicubic step from source size would shimmer.
        s2 = 2 * self.scale
        c2 = canvas.resize((round(canvas.width * s2), round(canvas.height * s2)), Image.LANCZOS)
        foot_src = (self.W * 0.52 + m, self.H - 8 + m)
        fx, fy = foot_src[0] * s2, foot_src[1] * s2
        ox, oy = fx, fy - p.hop * self.H * s2
        # Output → input: rotate by the lean, undo the squash (PIL wants the inverse).
        A, B = ca / sx, sa / sx
        D, E = -sa / sy, ca / sy
        C = fx - A * ox - B * oy
        F = fy - D * ox - E * oy
        out = c2.transform(c2.size, Image.AFFINE, (A, B, C, D, E, F), resample=Image.BICUBIC).reduce(2)
        at = (round(feet[0] - fx / 2), round(feet[1] - fy / 2))

        def to_screen(x, y):
            """A source pixel of the body, through the same transform, onto the screen."""
            ux, uy = (x + m) * s2 - fx, (y + m) * s2 - fy
            ux, uy = ux * sx, uy * sy
            rx, ry = ca * ux - sa * uy, sa * ux + ca * uy
            return ((rx + ox) / 2 + at[0], (ry + oy) / 2 + at[1])

        sh = self.shadow(out.width * 0.62, p.hop)
        img.alpha_composite(sh, (round(feet[0] - sh.width / 2), round(feet[1] - sh.height / 2)))
        img.alpha_composite(out, at)

        # The arm, in screen space, in front of the body (as the artist drew the other).
        u = self.scale
        r = self.rig["shoulder"]
        shoulder = to_screen(r[0] - 10, r[1] + 10)
        rest = (shoulder[0] + 80 * u, shoulder[1] + 130 * u)
        k = ease(p.pointing)
        if p.point is not None:
            tx, ty = p.point
            ang = math.atan2(ty - shoulder[1], tx - shoulder[0])
            dist = math.hypot(tx - shoulder[0], ty - shoulder[1])
            # A rubber-hose arm: it stretches to stop just short of what it points at.
            reach = max(dist - 34 - 210 * u, 380 * u)
        else:
            ang, reach = -0.6, 470 * u
        aim = (shoulder[0] + math.cos(ang) * reach, shoulder[1] + math.sin(ang) * reach)
        hand = (rest[0] + (aim[0] - rest[0]) * k, rest[1] + (aim[1] - rest[1]) * k)
        if p.wave > 0:
            wa = -0.85 + 0.32 * math.sin(p.t * 9)
            up = (shoulder[0] + math.cos(wa) * 380 * u, shoulder[1] + math.sin(wa) * 380 * u)
            w = ease(p.wave)
            hand = (hand[0] + (up[0] - hand[0]) * w, hand[1] + (up[1] - hand[1]) * w)
        # Drawn at twice the size over just the area it covers, then halved.
        # Room for the hand, the finger and the arm's curve.
        pad = 300 * u + 0.2 * math.hypot(hand[0] - shoulder[0], hand[1] - shoulder[1])
        x0 = int(min(shoulder[0], hand[0]) - pad)
        y0 = int(min(shoulder[1], hand[1]) - pad)
        x1 = int(max(shoulder[0], hand[0]) + pad)
        y1 = int(max(shoulder[1], hand[1]) + pad)
        layer = Image.new("RGBA", (2 * (x1 - x0), 2 * (y1 - y0)), (0, 0, 0, 0))
        to_layer = lambda q: (2 * (q[0] - x0), 2 * (q[1] - y0))
        self.arm(ImageDraw.Draw(layer), to_layer(shoulder), to_layer(hand),
                 bend=(1 - k) * -80 * u + k * 0.14 * math.hypot(hand[0] - shoulder[0], hand[1] - shoulder[1]) * 2,
                 finger=k * (1 - ease(p.wave)), unit=2 * u)
        img.alpha_composite(layer.reduce(2), (x0, y0))

    def shadow(self, width, hop):
        """The soft shadow under it: smaller and fainter as it hops."""
        k = 1 / (1 + 2.5 * hop)
        w, h = int(width * 0.62 * k), int(width * 0.07 * k)
        img = Image.new("RGBA", (w + 40, h + 40), (0, 0, 0, 0))
        ImageDraw.Draw(img).ellipse((20, 20, 20 + w, 20 + h), fill=(30, 34, 52, int(70 * k)))
        return img.filter(ImageFilter.GaussianBlur(8))

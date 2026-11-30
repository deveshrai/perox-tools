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
    facing: int = 1             # 1: as drawn (stub arm on the right); -1: mirrored


class Anvil:
    def __init__(self, height=420):
        self.body = Image.open(f"{HERE}/build/body.png").convert("RGBA")
        self.rig = json.load(open(f"{HERE}/build/rig.json"))
        self.W, self.H = self.body.size
        # The stub arm, a touch bigger than drawn so it reads at video size.
        stub = Image.open(f"{HERE}/build/arm-stub.png").convert("RGBA")
        self.stub_k = 1.3
        self.stub = stub.resize((round(stub.width * self.stub_k), round(stub.height * self.stub_k)), Image.LANCZOS)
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

    def arm(self, d, path, unit=1.0, crease=1.0):
        """An arm in the style the artist drew the left one: a thick, softly tapering
        limb with a rounded end, dark red with a lighter top, one ink outline, and (at
        rest) the little ink crease of the curled hand. `path` is the arm's centre line,
        shoulder to tip (layer pixels); sizes are source pixels times `unit`."""
        img = d._image
        pts = []
        n = len(path)
        for i, (x, y) in enumerate(path):
            t = i / (n - 1)
            pts.append((x, y, (60 - 10 * t) * unit))
        c = self.rig["arm_colors"]
        fill, shade, light = tuple(c["fill"]) + (255,), tuple(c["shade"]) + (255,), tuple(c["light"]) + (255,)
        T = 27 * unit

        def shape(draw, grow, colour):
            for x, y, r in pts:
                draw.ellipse((x - r - grow, y - r - grow, x + r + grow, y + r + grow), fill=colour)

        shape(d, T, INK)
        mask = Image.new("L", img.size, 0)
        shape(ImageDraw.Draw(mask), 0, 255)
        paint = Image.new("RGBA", img.size, shade)
        # The lighter side: the shape moved away from the body, as on the drawn arm.
        from PIL import ImageChops
        (x0, y0), (x1, y1) = path[0], path[-1]
        dx, dy = x1 - x0, y1 - y0
        m = math.hypot(dx, dy) or 1
        ox, oy = -dy / m * 30 * unit, dx / m * 30 * unit
        if oy > 0:  # keep the light on the upper side
            ox, oy = -ox, -oy
        lit = ImageChops.multiply(mask, ImageChops.offset(mask, int(round(-ox)), int(round(-oy))))
        paint.paste(Image.new("RGBA", img.size, fill), (0, 0), lit)
        pd = ImageDraw.Draw(paint)
        hl = [(x + ox * 0.9, y + oy * 0.9) for x, y, r in pts[3:-6]]
        if len(hl) > 1:
            pd.line(hl, fill=light, width=max(1, int(8 * unit)), joint="curve")
        # The curled hand's crease, near the end (fading as the arm straightens).
        if crease > 0.05 and n > 8:
            ex, ey = path[-1]
            px_, py_ = path[-5]
            vx, vy = ex - px_, ey - py_
            vm = math.hypot(vx, vy) or 1
            vx, vy = vx / vm, vy / vm
            sx_, sy_ = ex - vx * 20 * unit - vy * 14 * unit, ey - vy * 20 * unit + vx * 14 * unit
            pd.line([(sx_, sy_), (sx_ - vx * 46 * unit * crease - vy * 10 * unit, sy_ - vy * 46 * unit * crease + vx * 10 * unit)],
                    fill=INK, width=max(1, int(12 * unit)))
        paint.putalpha(mask)
        img.alpha_composite(paint)

    # ── a frame ─────────────────────────────────────────────────────────────────────

    def stub_arm(self, canvas, m, p, shoulder_screen):
        """The artist's stub arm, swung from its shoulder towards `p.point` (or resting,
        or waving), pasted on `canvas` (source pixels, margin `m`) over the body's edge. It
        keeps its length, and never rises past about 70 degrees above level."""
        st = self.rig["stub"]
        px, py = st["pivot"]
        tx_, ty_ = st["tip"]
        rest = math.atan2(ty_ - py, tx_ - px)
        k = ease(p.pointing)
        want = rest
        if p.point is not None and k > 0:
            dx = (p.point[0] - shoulder_screen[0]) * p.facing
            dy = p.point[1] - shoulder_screen[1]
            # Out to the side, at most 40 degrees up, so it shows against the background.
            aim = min(max(math.atan2(dy, dx), math.radians(-40)), math.radians(60))
            want = rest + (aim - rest) * k
        if p.wave > 0:
            wv = math.radians(-50 + 16 * math.sin(p.t * 9))
            want = want + (wv - want) * ease(p.wave)
        # A little life when resting: it sways with the breath.
        want += math.radians(3) * math.sin(p.t * 2 * math.pi / 3.4) * (1 - k)
        deg = -math.degrees(want - rest)
        ox, oy = st["origin"]
        # Scaled about the shoulder.
        k_ = self.stub_k
        ox, oy = px - (px - ox) * k_, py - (py - oy) * k_
        # rotate keeps the size: give it room first, so nothing is cut off.
        big = Image.new("RGBA", (self.stub.width + 400, self.stub.height + 400), (0, 0, 0, 0))
        big.paste(self.stub, (200, 200))
        rot = big.rotate(deg, resample=Image.BICUBIC, center=(px - ox + 200, py - oy + 200))
        # (paste position uses the scaled origin)
        canvas.alpha_composite(rot, (int(ox - 200 + m), int(oy - 200 + m)))

    def draw(self, img, feet, p: Pose):
        """Draws the anvil in pose `p` onto `img` (RGBA, screen pixels), standing with its
        feet at `feet`, with its shadow. `p.point`, if set, is a point on the screen.
        `p.facing` -1 draws it mirrored (the stub arm then on the left)."""
        m = 90                                  # room round the body for the arm and lean
        canvas = Image.new("RGBA", (self.W + 2 * m, self.H + 2 * m), (0, 0, 0, 0))
        foot_src = (self.W * 0.52 + m, self.H - 8 + m)
        s2 = 2 * self.scale
        # Where the shoulder lands on screen (near enough, for aiming).
        st = self.rig["stub"]
        fx_off = (st["pivot"][0] + m - foot_src[0]) * self.scale * p.facing
        shoulder_screen = (feet[0] + fx_off, feet[1] + (st["pivot"][1] + m - foot_src[1]) * self.scale)
        body = self.body.copy()
        bd = ImageDraw.Draw(body)
        look = p.look
        if p.facing < 0:
            # Drawn mirrored at the end: the eyes look the other way to match.
            p = Pose(**{**p.__dict__, "look": (-look[0], look[1])})
        self.eye(bd, self.rig["left_eye"], p)
        self.eye(bd, self.rig["right_eye"], p)
        self.mouth(body, p)
        canvas.alpha_composite(body, (m, m))
        # The stub arm over the body's edge, where the artist drew it.
        self.stub_arm(canvas, m, p, shoulder_screen)
        if p.facing < 0:
            canvas = canvas.transpose(Image.FLIP_LEFT_RIGHT)
            foot_src = (canvas.width - foot_src[0], foot_src[1])
            # The headband's dots stay red, yellow, green from the left.
            cd = ImageDraw.Draw(canvas)
            dots = self.rig["dots"]
            for (x, y, _), (_, _, col) in zip(dots, reversed(dots)):
                mx = canvas.width - (x + m)
                cd.ellipse((mx - 27, y + m - 27, mx + 27, y + m + 27), fill=tuple(col) + (255,))

        # Breathing, squash and stretch, lean and hop: one transform about the feet.
        b = 0.010 * math.sin(p.t * 2 * math.pi / 3.4) * p.breathe
        sy = (1 + b) * (1 - 0.10 * p.squash)
        sx = (1 - b * 0.6) * (1 + 0.07 * p.squash)
        a = math.radians(p.lean)  # in screen terms: + leans right
        ca, sa = math.cos(a), math.sin(a)
        # Scale down well first (Lanczos, to twice the final size), transform there,
        # then halve: a single bicubic step from source size would shimmer.
        c2 = canvas.resize((round(canvas.width * s2), round(canvas.height * s2)), Image.LANCZOS)
        fx, fy = foot_src[0] * s2, foot_src[1] * s2
        # The hop moves the whole picture up (below), not the body within it, so its
        # head is never cut off at the picture's edge.
        ox, oy = fx, fy
        A, B = ca / sx, sa / sx
        D, E = -sa / sy, ca / sy
        C = fx - A * ox - B * oy
        F = fy - D * ox - E * oy
        out = c2.transform(c2.size, Image.AFFINE, (A, B, C, D, E, F), resample=Image.BICUBIC).reduce(2)
        at = (round(feet[0] - fx / 2), round(feet[1] - fy / 2 - p.hop * self.H * self.scale))
        sh = self.shadow(self.W * self.scale * 0.62, p.hop)
        img.alpha_composite(sh, (round(feet[0] - sh.width / 2), round(feet[1] - sh.height / 2)))
        img.alpha_composite(out, at)

    def shadow(self, width, hop):
        """The soft shadow under it: smaller and fainter as it hops."""
        k = 1 / (1 + 2.5 * hop)
        w, h = int(width * 0.62 * k), int(width * 0.07 * k)
        img = Image.new("RGBA", (w + 40, h + 40), (0, 0, 0, 0))
        ImageDraw.Draw(img).ellipse((20, 20, 20 + w, 20 + h), fill=(30, 34, 52, int(70 * k)))
        return img.filter(ImageFilter.GaussianBlur(8))

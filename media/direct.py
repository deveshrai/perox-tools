"""Directs a recorded episode (record.py's OUT folder) into the finished video: the IDE in
its window on the desktop, the camera, the highlight, and the anvil narrating beside it,
its mouth moving with the narration, pointing where the script says. Then the intro and
outro, with the jingle, and the subtitles.

    python direct.py OUT --jingles JINGLE_FOLDER [--seconds N] [--workers 8]

`--seconds` renders only the start (to check a change quickly).
"""
import dialogs
import argparse, bisect, glob, json, math, os, random, subprocess, sys, time
from multiprocessing import Pool

import numpy as np
import soundfile as sf
from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, f"{HERE}/character")
from scene import Stage, Camera, highlight, browser, caption, wallpaper, ease, app_window, pointer, W, H, FONT  # noqa: E402
from anvil import Anvil, Pose  # noqa: E402

import imageio_ffmpeg  # noqa: E402

FFMPEG = imageio_ffmpeg.get_ffmpeg_exe()
FPS = 30
FEET = (262, 1046)
CLEAR_X = 520       # the narrator stands left of this
RAMP = 0.4          # seconds to raise or lower the arm, or ease the camera


def end_of(e):
    """When a point or zoom ends: after its time, but never after `until` (when
    record.py saw its target move away, as the editor scrolled)."""
    end = e["t"] + e["dur"]
    return min(end, e["until"] - RAMP) if "until" in e else end


SPEED = 5.0          # how much faster a wait for a build plays


def fast_ranges(tl):
    """The waits worth speeding up: from the last words before an app starts (its build)
    to its window, when that's more than a few seconds. Source times."""
    out = []
    ends = sorted(s["start"] + s["duration"] for s in tl["segments"])
    for e in tl["events"]:
        if e["kind"] != "app_run":
            continue
        said = max((x for x in ends if x <= e["t"]), default=0.0)
        t0, t1 = said + 0.8, e["t"] - 0.6
        if t1 - t0 > 3.0:
            out.append((t0, t1))
    return out


def out_time(t, fast):
    """A source time, on the finished video's clock (the sped-up waits shortened)."""
    cut = sum((min(t, b) - a) * (1 - 1 / SPEED) for a, b in fast if t > a)
    return t - cut


def source_time(o, fast):
    """The other way: a time on the finished clock, back to the source's."""
    shift = 0.0
    for a, b in sorted(fast):
        a_out = a - shift
        if o <= a_out:
            break
        b_out = a_out + (b - a) / SPEED
        if o < b_out:
            return a + (o - a_out) * SPEED
        shift += (b - a) * (1 - 1 / SPEED)
    return o + shift


def source_times(end, fast):
    """The source time of each output frame (exactly where out_time puts the sound)."""
    n = int(out_time(end, fast) * FPS)
    return [source_time(i / FPS, fast) for i in range(n)]


def ramp(t, start, end, r=RAMP):
    """0 before `start`, easing to 1 over `r`, 1 until `end`, easing back to 0."""
    if t < start or t > end + r:
        return 0.0
    return ease(min((t - start) / r, 1.0, (end + r - t) / r))


# ── the narration, as the mouth sees it ────────────────────────────────────────────

class Voice:
    """Per-frame mouth opening (0…1) and roundness (0 bright … 1 dark vowel) of the
    narration, for lip-sync.

    Loudness is measured over a window centred 30 ms ahead of each frame, so the mouth
    leads the sound a touch (it reads as in time; lagging reads as dubbed). A gate
    keeps it shut in the quiet between words, and it opens at once and closes within
    two frames, as a mouth does."""

    LEAD = 0.03

    def __init__(self, wav):
        y, sr = sf.read(wav, dtype="float32")
        if y.ndim > 1:
            y = y.mean(1)
        self.sr = sr
        n = int(len(y) / sr * FPS) + 1
        win = int(sr * 0.045)
        rms = np.zeros(n, np.float32)
        for i in range(n):
            c = int((i / FPS + self.LEAD) * sr)
            seg = y[max(0, c - win // 2): c + win // 2]
            rms[i] = np.sqrt((seg ** 2).mean()) if len(seg) else 0.0
        voiced = rms[rms > 1e-3]
        ref = np.percentile(voiced, 90) if len(voiced) else 1.0
        gate = 0.16 * ref
        target = np.clip((rms - gate) / (ref - gate), 0, 1) ** 0.6
        out = np.zeros_like(target)
        for i in range(1, n):
            a = 0.85 if target[i] > out[i - 1] else 0.6
            out[i] = out[i - 1] + (target[i] - out[i - 1]) * a
        out[out < 0.04] = 0.0
        self.env = out
        # Roundness from where the energy sits: a low centroid is "oo", "oh".
        hop = sr // FPS
        frames = np.zeros((n, hop), np.float32)
        for i in range(n):
            c = int((i / FPS + self.LEAD) * sr)
            seg = y[c: c + hop]
            frames[i, : len(seg)] = seg
        spec = np.abs(np.fft.rfft(frames * np.hanning(hop), axis=1))
        freqs = np.fft.rfftfreq(hop, 1 / sr)
        cen = (spec * freqs).sum(1) / np.maximum(spec.sum(1), 1e-9)
        self.round = np.clip((1800 - cen) / 1200, 0, 1)
        k = int(FPS * 0.6)
        self.talk = np.convolve((out > 0.12).astype(np.float32), np.ones(k) / k, mode="same")

    def at(self, t):
        i = min(max(int(round(t * FPS)), 0), len(self.env) - 1)
        return float(self.env[i]), float(self.round[i]), float(self.talk[i])


# ── the director ────────────────────────────────────────────────────────────────────

HOP_S = 0.26        # one hop along the floor
HOP_DX = 170        # how far one hop goes


class AppRun:
    """One run of the app, as perox-ui's demo mode recorded it (app/run-*): its frames
    on the IDE recording's clock, its size, and where its window sits on the desktop."""

    def __init__(self, folder, wall0, stage):
        rows = [l.split() for l in open(f"{folder}/frames.txt") if l.strip()]
        rows.sort(key=lambda r: float(r[1]))
        self.dir = folder
        self.t = [float(t) - wall0 for _, t in rows]
        self.n = [int(n) for n, _ in rows]
        w, h, _scale = map(float, open(f"{folder}/window.txt").read().split())
        self.size = (w, h)
        # The system's dialogs it showed (drawn over its frames), on the same clock.
        self.dialogs = dialogs.read(folder)
        for d in self.dialogs:
            d.t0 -= wall0
            d.t1 = None if d.t1 is None else d.t1 - wall0
            d.typed = [(x - wall0, v) for x, v in d.typed]
            d.picked = [(x - wall0, v) for x, v in d.picked]
        # Clicks, to tell a dialog opened from a menu (a click in the menu bar, then on
        # an item) from one opened by a button. The click that opened the dialog is
        # logged after it closes (its handler waited on it), so the last click before
        # the dialog is the menu's.
        clicks = []
        if os.path.exists(f"{folder}/input.txt"):
            for line in open(f"{folder}/input.txt"):
                p = line.split()
                if len(p) >= 4 and p[1] == "click":
                    clicks.append((float(p[0]) - wall0, float(p[3])))
        for d in self.dialogs:
            before = [c for c in clicks if c[0] <= d.t0]
            d.before_menu = None
            if before and before[-1][1] < 0.07 and d.t0 - before[-1][0] < 4.0:
                d.before_menu = before[-1][0] - 0.05
        self.t0, self.t1 = (self.t[0], self.t[-1]) if self.t else (0.0, -1.0)
        # As big, next to the IDE, as it would be on a real screen (the IDE's scale), but
        # never over the narrator, and inside the screen.
        # At the IDE's scale, or a little larger for a small app, so its text reads at
        # 1080p; never bigger than the room right of the narrator.
        cx0, _, cx1, _ = stage.content
        f = max((cx1 - cx0) / 1280, min(1.5, 640 / w))
        f = min(f, (W - CLEAR_X - 120) / w, 820 / h)
        bw, bh = w * f, h * f
        # Lower right, over the IDE's window, as an app opens on top of the IDE (and off
        # the designer's own preview of the form, which sits in the middle).
        cx = W - 70 - bw / 2
        cy = min(H - 60 - bh / 2, max(H * 0.58, 70 + bh / 2))
        self.box = (cx - bw / 2, cy - bh / 2, cx + bw / 2, cy + bh / 2)

    def frame_at(self, t):
        if not self.t or t < self.t0:
            return None
        # Under a dialog opened from a menu, the window as it was before the menu opened:
        # Slint closes its menu after the item's handler returns, and the handler is
        # waiting on the dialog (a system menu would be gone already).
        for d in self.dialogs:
            if d.t0 <= t <= (d.t1 if d.t1 is not None else t) and d.before_menu is not None:
                t = d.before_menu
        i = max(bisect.bisect_right(self.t, t) - 1, 0)
        return f"{self.dir}/frame-{self.n[i]:06d}.png"

    def to_screen(self, fx, fy):
        x0, y0, x1, y1 = self.box
        return (x0 + fx * (x1 - x0), y0 + fy * (y1 - y0))


class Director:
    def __init__(self, out, timeline, stage):
        self.out, self.tl = out, timeline
        self.stage = stage
        self.events = [dict(e) for e in timeline.get("events", [])]
        wall0 = timeline.get("wall0", 0.0)
        self.runs = []
        for folder in sorted(glob.glob(f"{out}/app/run-*")):
            if os.path.exists(f"{folder}/window.txt") and os.path.getsize(f"{folder}/frames.txt") > 0:
                self.runs.append(AppRun(folder, wall0, stage))
        self.plan_moves(stage)
        self.plan_pointer()
        times = [tuple(map(float, l.split())) for l in open(f"{out}/frames/frames.txt") if l.strip()]
        times.sort(key=lambda x: x[1])
        self.frame_t = [t for _, t in times]
        self.frame_n = [int(n) for n, _ in times]
        self.voice = Voice(f"{out}/narration.wav")
        rng = random.Random(11)
        # Blinks: every 2.5 to 5.5 s, sometimes a double.
        self.blinks, t = [], 1.0
        while t < timeline["end"] + 5:
            self.blinks.append(t)
            if rng.random() < 0.18:
                self.blinks.append(t + 0.32)
            t += rng.uniform(2.5, 5.5)
        # Glances: small looks about while talking.
        self.glances, t = [], 0.5
        while t < timeline["end"] + 5:
            self.glances.append((t, (rng.uniform(-0.2, 0.9), rng.uniform(-0.5, 0.25))))
            t += rng.uniform(1.8, 4.0)

    def run_at(self, t):
        """The app run showing at `t` (the last one started, while it ran, and for a
        moment after, as its window closes)."""
        for r in reversed(self.runs):
            if r.t0 - 0.05 <= t <= r.t1 + RAMP:
                return r
        # Before it started or after it ended: the nearest, for events that refer to it.
        return min(self.runs, key=lambda r: min(abs(t - r.t0), abs(t - r.t1))) if self.runs else None

    def to_screen(self, e, fx, fy):
        """A point of event `e`'s rect or position (fractions) on the screen at zoom 1."""
        if e.get("space") == "app":
            r = self.run_at(e["t"])
            if r:
                return r.to_screen(fx, fy)
        return self.stage.ide_to_screen(fx, fy)

    def plan_pointer(self):
        """The mouse pointer's moves: to each `mouse` event's spot, arriving at its time,
        gliding there on a slight curve, slow-fast-slow, as a hand moves a mouse."""
        self.moves_ptr = []          # (start, end, from, to, drag)
        self.clicks = []
        pos = None
        for e in sorted((e for e in self.events if e["kind"] in ("mouse", "click")), key=lambda e: e["t"]):
            p = self.to_screen(e, *e["pos"])
            if e["kind"] == "click":
                self.clicks.append((e["t"], p))
                continue
            if pos is None:
                pos = (p[0] - 160, p[1] + 120)    # comes in from below left
            dist = math.hypot(p[0] - pos[0], p[1] - pos[1])
            d = 0.12 if e.get("drag") else min(max(0.3 + dist / 1600, 0.35), 0.8)
            self.moves_ptr.append((e["t"] - d, e["t"], pos, p, e.get("drag", False), e.get("label")))
            pos = p

    def pointer_at(self, t):
        """Where the pointer is, how visible (it fades out after a while still), and the
        click ring's progress."""
        if not self.moves_ptr:
            return None, 0.0, 0.0, None
        pos, last, fade_from = None, None, None
        prev_end = None
        label = None
        for start, end, a, b, drag, lab in self.moves_ptr:
            if t < start:
                break
            # Carrying something (from the palette): labelled while it moves, and a
            # moment after, until it's dropped.
            label = lab if (lab and t <= end + 0.15) else None
            # Back after a long while still: fade in again as it starts to move.
            if prev_end is not None and start - prev_end > 3.5:
                fade_from = start
            prev_end = end
            last = end
            if t >= end:
                pos = b
                continue
            u = (t - start) / (end - start)
            if drag:
                pos = (a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u)
            else:
                v = ease(u)
                # A gentle arc: the control point off to one side of the straight line.
                mx, my = (a[0] + b[0]) / 2, (a[1] + b[1]) / 2
                nx, ny = -(b[1] - a[1]) * 0.12, (b[0] - a[0]) * 0.12
                cx, cy = mx + nx, my + ny
                pos = ((1 - v) ** 2 * a[0] + 2 * (1 - v) * v * cx + v * v * b[0],
                       (1 - v) ** 2 * a[1] + 2 * (1 - v) * v * cy + v * v * b[1])
        if pos is None:
            first = self.moves_ptr[0]
            k = ease((t - (first[0] - 0.3)) / 0.3)
            return first[2], k, 0.0, None
        k = 1.0 if t <= last + 3.0 else ease(1 - (t - last - 3.0) / 0.5)
        if fade_from is not None and t < fade_from + 0.3:
            k = min(k, ease((t - fade_from) / 0.3))
        # Visible again as soon as a new move starts (handled above); hidden when far idle.
        click = 0.0
        for tc, _ in self.clicks:
            if tc <= t <= tc + 0.45:
                click = (t - tc) / 0.45
        return pos, k, click, label

    def plan_moves(self, stage):
        """Where the narrator stands: at home on the left, or, to point at something far
        away, hopping along the floor to stand near it (never over it). Before a zoom it
        hops home again. Points start once it has arrived."""
        self.moves = []          # (start, x0, x1, hops)
        x = FEET[0]
        for e in sorted(self.events, key=lambda e: e["t"]):
            if e["kind"] == "point":
                rx, ry, rw, rh = e["rect"]
                tx, ty = self.to_screen(e, rx + rw / 2, ry + rh / 2)
                if tx < 760:
                    want = FEET[0]
                else:
                    want = tx - 330
                    if ty > 640:        # low on screen: stand well clear of it
                        want = self.to_screen(e, rx, ry)[0] - 300
                    want = min(max(want, FEET[0]), W - 260)
            elif e["kind"] == "zoom":
                want = FEET[0]
            else:
                continue
            if abs(want - x) > 40:
                hops = max(1, math.ceil(abs(want - x) / HOP_DX))
                self.moves.append((e["t"], x, want, hops))
                travel = hops * HOP_S + 0.15
                e["t_point"] = e["t"] + travel
                e["dur"] = max(e["dur"], travel + 1.4)
                x = want
        self.moves.sort()

    def place(self, t):
        """Where the feet are at `t`, how high off the floor (body heights) and squash."""
        x, hop, squash = FEET[0], 0.0, 0.0
        for start, x0, x1, hops in self.moves:
            if t < start:
                break
            dur = hops * HOP_S
            if t >= start + dur:
                x = x1
                after = t - start - dur
                if after < 0.25:
                    squash = 0.5 * math.sin(after / 0.25 * math.pi)
                continue
            u = (t - start) / dur * hops
            i, f = int(u), u - int(u)
            x = x0 + (x1 - x0) * (i + ease(f)) / hops
            hop = 0.075 * math.sin(math.pi * f)
            squash = -0.35 * math.sin(math.pi * f) if f < 0.85 else 0.4 * math.sin((f - 0.85) / 0.15 * math.pi)
        return x, hop, squash

    def ide_frame(self, t):
        i = max(bisect.bisect_right(self.frame_t, t) - 1, 0)
        return f"{self.out}/frames/frame-{self.frame_n[i]:06d}.png"

    def camera(self, stage, t):
        cam = Camera()
        for e in self.events:
            if e["kind"] != "zoom":
                continue
            k = ramp(t, e["t"], e["t"] + e["dur"], 0.8)
            if k > 0:
                x, y, w, h = e["rect"]
                cx, cy = self.to_screen(e, x + w / 2, y + h / 2)
                (x0, y0), (x1, y1) = self.to_screen(e, x, y), self.to_screen(e, x + w, y + h)
                # The target fits, with a margin, in the room right of the narrator.
                left = CLEAR_X
                zmax = min((W - left - 80) / max(x1 - x0, 1), (H - 120) / max(y1 - y0, 1))
                zt = max(1.0, min(e["zoom"], zmax))
                z = 1 + (zt - 1) * k
                # Put the target's centre in the middle of that room.
                aim_x = (left + W) / 2
                ccx = cx - (aim_x - W / 2) / zt
                cam = Camera(W / 2 + (ccx - W / 2) * k, H / 2 + (cy - H / 2) * k, z)
        return cam

    def pose(self, stage, cam, t, feet):
        env, rnd, talk = self.voice.at(t)
        p = Pose(t=t, mouth=env, round=rnd)
        # Blink: shut for a tenth of a second.
        for b in self.blinks:
            if b - 0.06 <= t <= b + 0.12:
                p.blink = 1 - abs(t - b - 0.03) / 0.09
                break
        # Glances, eased.
        look = (0.3, -0.1)
        for gt, g in self.glances:
            if gt <= t:
                look = g
        p.look = look
        # Talking: a gentle bob and sway.
        p.squash = 0.35 * math.sin(t * 2 * math.pi * 2.1) * talk * 0.5
        p.lean = 1.6 * math.sin(t * 1.3) * talk
        for e in self.events:
            if "dur" not in e:          # the pointer's and the app's own events
                continue
            k = ramp(t, e.get("t_point", e["t"]), end_of(e))
            if k <= 0:
                continue
            if e["kind"] == "point":
                x, y, w, h = e["rect"]
                tx, ty = cam.to_screen(*self.to_screen(e, x + w / 2, y + h / 2))
                p.pointing, p.point = k, (tx, ty)
                # Turn to face it (the stub arm is on the side it faces).
                p.facing = -1 if tx < feet[0] - 80 else 1
                dx, dy = tx - feet[0], ty - (feet[1] - 250)
                n = math.hypot(dx, dy) or 1
                p.look = (p.look[0] * (1 - k) + dx / n * k, p.look[1] * (1 - k) + dy / n * k)
                # Lean towards it.
                p.lean += (6 if tx >= feet[0] else -6) * k
            elif e["kind"] == "wave":
                p.wave = k
            elif e["kind"] == "happy":
                p.happy_eyes = 1.0 if k > 0.5 else 0.0
            elif e["kind"] == "hop":
                u = (t - e["t"]) / 0.55
                if 0 <= u <= 1:
                    p.hop = 0.16 * 4 * u * (1 - u)
                    p.squash += -0.5 * math.sin(u * math.pi)
                elif 1 < u < 1.35:
                    p.squash += 0.6 * math.sin((u - 1) / 0.35 * math.pi)
        return p

    def highlights(self, stage, t):
        out = []
        for e in self.events:
            if e["kind"] in ("point", "zoom") and e.get("ring", e["kind"] == "point"):
                k = ramp(t, e.get("t_point", e["t"]), end_of(e))
                if k > 0:
                    out.append(highlight(stage, e["rect"], k, t, lambda fx, fy, e=e: self.to_screen(e, fx, fy)))
        return out


# Worker state (one per process).
_W = {}


def _init(out, tl):
    _W["stage"] = Stage(title=tl.get("window_title", "PeroxIDE"))
    page = f"{HERE}/build/download-page.png"
    if os.path.exists(page):
        im = Image.open(page).convert("RGBA")
        cw = _W["stage"].content[2] - _W["stage"].content[0]
        _W["page"] = im.resize((cw, round(im.height * cw / im.width)), Image.LANCZOS)
    _W["anvil"] = Anvil(height=380)
    _W["dir"] = Director(out, tl, _W["stage"])
    _W["fast"] = fast_ranges(tl)


def _render(t):
    stage, anvil, d = _W["stage"], _W["anvil"], _W["dir"]
    cam = d.camera(stage, t)
    ide = Image.open(d.ide_frame(t))

    # In a sped-up wait, the narrator keeps his own pace (he isn't sped up).
    tn = t
    for f0, f1 in _W.get("fast", ()):
        if f0 <= t < f1:
            tn = f0 + (t - f0) / SPEED

    def narrator(img, c):
        x, hop, squash = d.place(tn)
        p = d.pose(stage, c, tn, (x, FEET[1]))
        p.hop += hop
        p.squash += squash
        if hop > 0:
            p.mouth *= 0.6
        anvil.draw(img, (x, FEET[1]), p)

    layers = []
    # The download page, in a browser over the IDE, scrolling top to bottom.
    for e in d.events:
        if e["kind"] == "website" and "page" in _W:
            k = ramp(t, e["t"], e["t"] + e["dur"], 0.5)
            if k > 0:
                u = ease(min(max((t - e["t"] - 0.9) / max(e["dur"] - 1.8, 0.5), 0), 1))
                layers.append(browser(stage, _W["page"], k, u, d.tl.get("download", "")))
    # The pointer, over the narrator, under the captions.
    pos, pk, click, label = d.pointer_at(t)
    layers += [*d.highlights(stage, t), narrator, pointer(pos, pk, click, cam.zoom, label)]
    for f0, f1 in _W.get("fast", ()):
        k = ramp(t, f0, f1, 1.2)
        if k > 0:
            layers.append(caption("Building…  (sped up)", k))
    # Captions last: nothing is drawn over them.
    for e in d.events:
        if e["kind"] == "caption":
            k = ramp(t, e["t"], e["t"] + e["dur"], 0.3)
            if k > 0:
                layers.append(caption(e["text"], k))
    # The running app, in its own window over the IDE's (the camera sees it too).
    scene = []
    run = d.run_at(t)
    if run and run.t0 - 0.05 <= t <= run.t1 + RAMP:
        k = ramp(t, run.t0, run.t1, 0.25)
        path = run.frame_at(t) or run.frame_at(run.t0)
        cache = _W.setdefault("app_frames", {})
        if path not in cache:
            if len(cache) > 8:
                cache.clear()
            cache[path] = Image.open(path).convert("RGBA")
        titles = d.tl.get("app_title") or ""
        if isinstance(titles, list):
            i = d.runs.index(run)
            titles = titles[min(i, len(titles) - 1)] if titles else ""
        pic = cache[path]
        for dg in run.dialogs:
            pic = dialogs.draw(pic, dg, t, *run.size)
        scene.append(app_window(run.box, pic, k, titles, stage.s))
    img = stage.frame(ide, cam, overlays=layers, scene=scene)
    return img.tobytes()


def encode(path, frames_iter, n, audio=None):
    cmd = [FFMPEG, "-hide_banner", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24",
           "-s", f"{W}x{H}", "-r", str(FPS), "-i", "-"]
    if audio:
        cmd += ["-i", audio, "-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-ac", "2", "-shortest"]
    cmd += ["-c:v", "libx264", "-preset", "medium", "-crf", "17", "-pix_fmt", "yuv420p", path]
    p = subprocess.Popen(cmd, stdin=subprocess.PIPE)
    t0 = time.time()
    for i, buf in enumerate(frames_iter):
        p.stdin.write(buf)
        if i % 150 == 0:
            el = time.time() - t0
            print(f"  {i}/{n} frames, {el:.0f}s" + (f", ~{el / max(i, 1) * (n - i) / 60:.1f} min left" if i else ""), flush=True)
    p.stdin.close()
    p.wait()


# ── intro and outro cards ───────────────────────────────────────────────────────────

def _card_init(tl):
    _W["wall"] = wallpaper(W, H)
    _W["big"] = Anvil(height=470)
    _W["tl"] = tl


def _card(job):
    """One frame of the intro (title, the anvil hopping in and waving) or the outro
    (what's next, where to download, the anvil waving goodbye)."""
    kind, seconds, i = job
    wall, big, tl = _W["wall"], _W["big"], _W["tl"]
    f_title = ImageFont.truetype(FONT, 96, index=2)
    f_part = ImageFont.truetype(FONT, 50, index=2)
    f_small = ImageFont.truetype(FONT, 36, index=7)
    ink, accent, weak = (34, 36, 44), (194, 96, 47), (96, 102, 114)
    feet = (560, 900)
    if True:
        t = i / FPS
        img = wall.copy()
        d = ImageDraw.Draw(img)
        a = ease((t - (0.9 if kind == "intro" else 0.3)) / 0.8)
        lines = ([(tl["title"], f_title, ink), (tl["part"], f_part, accent), ("with PeroxIDE", f_small, weak)]
                 if kind == "intro" else
                 [(tl.get("next", ""), f_part, ink), ("Download PeroxIDE free", f_small, accent), (tl.get("download", ""), f_small, ink)])
        y = 400 if kind == "intro" else 420
        for text, f, col in lines:
            if not text:
                continue
            # A long title (or next part) shrinks to fit beside the narrator.
            room = W - 900 - 60
            while d.textlength(text, font=f) > room and f.size > 30:
                f = ImageFont.truetype(FONT, f.size - 4, index=2 if f in (f_title, f_part) or f.size > 40 else 7)
            layer = Image.new("RGBA", img.size, (0, 0, 0, 0))
            ImageDraw.Draw(layer).text((900, y + (1 - a) * 24), text, font=f, fill=col + (int(255 * a),))
            img.alpha_composite(layer)
            y += f.size + 34
        # The anvil: hops in (intro), then waves; talks a little as if saying hello.
        p = Pose(t=t)
        if kind == "intro":
            u = t / 0.7
            if u < 1:
                p.hop = 0.5 * (1 - u) ** 2
                p.squash = -0.4 * (1 - u)
            elif u < 1.4:
                p.squash = 0.6 * math.sin((u - 1) / 0.4 * math.pi)
        p.wave = ramp(t, 1.0, seconds - 1.2, 0.5)
        p.mouth = 0.0               # no one is speaking: the jingle plays
        p.happy_eyes = 1.0 if 2.6 < t < 3.4 else 0.0
        p.look = (0.5, -0.2)
        big.draw(img, feet, p)
        # Fade in and out.
        f = min(ease(t / 0.4), ease((seconds - t) / 0.5))
        if f < 1:
            img = Image.blend(Image.new("RGBA", img.size, (0, 0, 0, 255)), img, f)
        return img.convert("RGB").tobytes()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out")
    ap.add_argument("--jingles", required=True)
    ap.add_argument("--seconds", type=float, default=0)
    ap.add_argument("--workers", type=int, default=max(2, (os.cpu_count() or 4) - 1))
    ap.add_argument("--cards-only", action="store_true", help="remake the intro and outro, keep the main part")
    a = ap.parse_args()
    out = os.path.abspath(a.out)
    tl = json.load(open(f"{out}/timeline.json"))
    intro_s = sf.info(f"{a.jingles}/jingle-intro.wav").duration
    outro_s = sf.info(f"{a.jingles}/jingle-outro.wav").duration

    # The narration track: each segment's speech where it was recorded.
    sr = sf.info(tl["segments"][0]["audio"]).samplerate
    track = np.zeros(int((tl["end"] + 1) * sr), dtype=np.float32)
    for s in tl["segments"]:
        x, _ = sf.read(s["audio"], dtype="float32")
        i = int(s["start"] * sr)
        track[i:i + len(x)] += x[: len(track) - i]
    sf.write(f"{out}/narration.wav", track, sr)

    end = min(tl["end"], a.seconds) if a.seconds else tl["end"]
    # Waits for a build play sped up: the frames' source times, and the narration placed
    # on the finished clock.
    fast = fast_ranges(tl)
    times = source_times(end, fast)
    for f0, f1 in fast:
        print(f"sped up: {f0:.1f}–{f1:.1f} s ({f1 - f0:.1f} s → {(f1 - f0) / SPEED:.1f} s)", flush=True)
    heard = np.zeros(int((out_time(tl["end"], fast) + 1) * sr), dtype=np.float32)
    for s in tl["segments"]:
        x, _ = sf.read(s["audio"], dtype="float32")
        i = int(out_time(s["start"], fast) * sr)
        heard[i:i + len(x)] += x[: len(heard) - i]
    sf.write(f"{out}/narration-heard.wav", heard, sr)
    # The mouth, frame by frame, for checking lip-sync against the finished file.
    v = Voice(f"{out}/narration.wav")
    with open(f"{out}/mouth.txt", "w") as f:
        f.write(f"{intro_s}\n")
        f.write("\n".join(f"{v.env[min(int(round(t * FPS)), len(v.env) - 1)]:.3f}" for t in times))
    end_out = len(times) / FPS
    ff = lambda *x: subprocess.run([FFMPEG, "-hide_banner", "-loglevel", "error", "-y", *x], check=True)
    if not (a.cards_only and os.path.exists(f"{out}/part-main.mp4")):
        print(f"main: {len(times)} frames on {a.workers} workers", flush=True)
        with Pool(a.workers, initializer=_init, initargs=(out, tl)) as pool:
            encode(f"{out}/part-main-raw.mp4", pool.imap(_render, times, chunksize=8), len(times))
        ff("-i", f"{out}/part-main-raw.mp4", "-ss", "0", "-t", f"{end_out:.3f}", "-i", f"{out}/narration-heard.wav",
           "-map", "0:v", "-map", "1:a", "-c:v", "copy", "-af", "loudnorm=I=-16:TP=-1.5:LRA=11,apad",
           "-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-ac", "2", "-shortest", f"{out}/part-main.mp4")
    print("intro and outro…", flush=True)
    with Pool(a.workers, initializer=_card_init, initargs=(tl,)) as pool:
        for kind, secs in (("intro", intro_s), ("outro", outro_s)):
            n = int(secs * FPS)
            jobs = [(kind, secs, i) for i in range(n)]
            encode(f"{out}/part-{kind}.mp4", pool.imap(_card, jobs, chunksize=4), n, f"{a.jingles}/jingle-{kind}.wav")
    ff("-i", f"{out}/part-intro.mp4", "-i", f"{out}/part-main.mp4", "-i", f"{out}/part-outro.mp4",
       "-filter_complex", "[0:v][0:a][1:v][1:a][2:v][2:a]concat=n=3:v=1:a=1[v][a]",
       "-map", "[v]", "-map", "[a]", "-c:v", "libx264", "-preset", "medium", "-crf", "17", "-pix_fmt", "yuv420p",
       "-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart", f"{out}/episode.mp4")
    # Subtitles and the YouTube description (chapters from 0:00), as make_video.py made them.
    from make_video import srt, description
    heard_tl = dict(tl, end=out_time(tl["end"], fast),
                    segments=[dict(x, start=out_time(x["start"], fast)) for x in tl["segments"]])
    srt(out, heard_tl, intro_s)
    description(out, heard_tl, intro_s)
    print(f"done: {out}/episode.mp4, subtitles.srt, youtube.txt", flush=True)


if __name__ == "__main__":
    main()

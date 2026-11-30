"""Turns a recorded episode (record.py's OUT folder) into the finished video:
intro (the PeroxIDE animation, the title, the jingle) + the recording with its narration
+ outro (what's next, the jingle). Also writes subtitles (.srt).

    python make_video.py OUT [--anim ANIM_FOLDER] [--jingles JINGLE_FOLDER]

ANIM_FOLDER: frames from `cargo run -p perox-brand --release --example frames -- DIR 760 120`.
JINGLE_FOLDER: from `python jingle.py DIR`.
"""
import argparse, json, os, re, subprocess
import numpy as np
import soundfile as sf
from PIL import Image, ImageDraw, ImageFilter, ImageFont
import imageio_ffmpeg

FFMPEG = imageio_ffmpeg.get_ffmpeg_exe()
W, H, FPS = 1920, 1080, 30
BG = (15, 16, 19)
CHROME = (226, 229, 234)
RUST = (210, 108, 56)
WEAK = (150, 156, 166)
FONT = "/System/Library/Fonts/Avenir Next.ttc"


def font(size, bold=False):
    # Avenir Next: index 0 regular … pick Demi Bold for titles.
    try:
        return ImageFont.truetype(FONT, size, index=2 if bold else 7)
    except Exception:
        return ImageFont.truetype("/System/Library/Fonts/HelveticaNeue.ttc", size, index=1 if bold else 0)


def ff(*args):
    subprocess.run([FFMPEG, "-hide_banner", "-loglevel", "error", "-y", *args], check=True)


def backdrop():
    """A dark backdrop, a little lighter towards the middle."""
    y, x = np.mgrid[0:H, 0:W]
    d = np.sqrt(((x - W * 0.42) / W) ** 2 + ((y - H * 0.5) / H) ** 2)
    v = np.clip(1 - d * 1.6, 0, 1)[..., None]
    img = np.array(BG, dtype=np.float32) + v * np.array([16, 17, 22], dtype=np.float32)
    return Image.fromarray(img.astype(np.uint8))


def ease(t):
    t = min(max(t, 0.0), 1.0)
    return t * t * (3 - 2 * t)


def text_layer(lines):
    """Text lines [(text, font, colour, y)] centred at x on a transparent layer."""
    layer = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    for text, f, colour, x, y in lines:
        d.text((x, y), text, font=f, fill=colour + (255,))
    return layer


def card(frames_dir, n, draw):
    os.makedirs(frames_dir, exist_ok=True)
    for i in range(n):
        draw(i / FPS).convert("RGB").save(f"{frames_dir}/f-{i:04d}.png")


def intro(out, anim, title, part, seconds):
    bg = backdrop()
    frames = sorted(f for f in os.listdir(anim) if f.endswith(".png"))
    titles = text_layer([
        (title, font(104, True), CHROME, 960, 400),
        (part, font(50, True), RUST, 964, 540),
        ("with PeroxIDE", font(34), WEAK, 966, 620),
    ])

    # The pour takes about half the intro; the title follows it in.
    anim_s = min(5.0, seconds * 0.55)

    def draw(t):
        img = bg.copy()
        k = min(int(t / anim_s * (len(frames) - 1)), len(frames) - 1)
        art = Image.open(f"{anim}/{frames[k]}").convert("RGBA").resize((640, 640), Image.LANCZOS)
        img.paste(art, (250, 220), art)
        a = ease((t - anim_s * 0.65) / 1.0)
        if a > 0:
            layer = titles.copy()
            layer.putalpha(layer.getchannel("A").point(lambda v: int(v * a)))
            img = Image.alpha_composite(img.convert("RGBA"), layer)
        return fade(img, t, seconds)

    card(f"{out}/intro-frames", int(seconds * FPS), draw)


def outro(out, anim, next_up, seconds, download=""):
    bg = backdrop()
    frames = sorted(f for f in os.listdir(anim) if f.endswith(".png"))
    icon = Image.open(f"{anim}/{frames[-1]}").convert("RGBA").resize((380, 380), Image.LANCZOS)
    d = ImageDraw.Draw(Image.new("RGB", (1, 1)))
    lines = [(next_up, font(64, True), CHROME, 640)]
    if download:
        lines.append(("Download PeroxIDE free", font(38, True), RUST, 750))
        lines.append((download, font(36), CHROME, 805))
    else:
        lines.append(("Made with PeroxIDE", font(32), WEAK, 750))
    words = text_layer([(t, f, c, (W - d.textlength(t, font=f)) / 2, y) for t, f, c, y in lines])

    def draw(t):
        img = bg.copy().convert("RGBA")
        img.paste(icon, ((W - 380) // 2, 190), icon)
        a = ease((t - 0.4) / 0.9)
        layer = words.copy()
        layer.putalpha(layer.getchannel("A").point(lambda v: int(v * a)))
        img = Image.alpha_composite(img, layer)
        return fade(img, t, seconds)

    card(f"{out}/outro-frames", int(seconds * FPS), draw)


def description(out, tl, offset):
    """A YouTube description: summary, download link, chapters (from 0:00), tags."""
    yt = tl.get("youtube") or {}
    def mmss(t):
        t = int(t)
        return f"{t // 60}:{t % 60:02d}"
    chapters = ["0:00 Intro"]
    for s in tl["segments"]:
        if s.get("chapter"):
            chapters.append(f"{mmss(offset + s['start'])} {s['chapter']}")
    parts = [yt.get("title", f"{tl['title']}: {tl['part']}"), ""]
    if yt.get("summary"):
        parts += [yt["summary"], ""]
    if tl.get("download"):
        parts += [f"Download PeroxIDE (free, macOS, Windows, Linux): https://{tl['download']}", ""]
    parts += ["Chapters", *chapters, "",
              "PeroxIDE on GitHub: https://github.com/deveshrai/perox-tools", ""]
    voice = tl.get("voice") or {}
    ref = (voice.get("ref") or "").removesuffix(".wav")
    if ref.startswith("p") and ref[1:].isdigit():
        parts += [f"Narration: Chatterbox (Resemble AI), in a voice modelled on speaker {ref} of the "
                  "CSTR VCTK Corpus (University of Edinburgh), used under CC BY 4.0.", ""]
    if yt.get("tags"):
        parts += ["Tags: " + ", ".join(yt["tags"])]
    open(f"{out}/youtube.txt", "w").write("\n".join(parts) + "\n")


def fade(img, t, seconds, length=0.5):
    a = min(ease(t / length), ease((seconds - t) / length))
    if a >= 1:
        return img
    black = Image.new(img.mode, img.size, (0, 0, 0) + ((255,) if img.mode == "RGBA" else ()))
    return Image.blend(black, img, a)


def narration(out, tl):
    """One track: each segment's speech at the time it was recorded against."""
    sr = sf.info(tl["segments"][0]["audio"]).samplerate
    track = np.zeros(int((tl["end"] + 1) * sr), dtype=np.float32)
    for s in tl["segments"]:
        x, _ = sf.read(s["audio"], dtype="float32")
        i = int(s["start"] * sr)
        track[i:i + len(x)] += x[: len(track) - i]
    sf.write(f"{out}/narration.wav", track, sr)


def srt(out, tl, offset):
    """Subtitles: each segment split into sentences, timed by their share of its length."""
    def stamp(t):
        ms = int(round(t * 1000))
        return f"{ms // 3600000:02d}:{ms // 60000 % 60:02d}:{ms // 1000 % 60:02d},{ms % 1000:03d}"

    n, lines = 1, []
    for s in tl["segments"]:
        parts = [p.strip() for p in re.split(r"(?<=[.!?])\s+", s["say"]) if p.strip()]
        total = sum(len(p) for p in parts)
        t = offset + s["start"]
        for p in parts:
            d = s["duration"] * len(p) / total
            lines.append(f"{n}\n{stamp(t)} --> {stamp(t + d)}\n{p}\n")
            n, t = n + 1, t + d
    open(f"{out}/subtitles.srt", "w").write("\n".join(lines))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out")
    ap.add_argument("--anim", required=True)
    ap.add_argument("--jingles", required=True)
    a = ap.parse_args()
    out = os.path.abspath(a.out)
    tl = json.load(open(f"{out}/timeline.json"))
    intro_s, outro_s = sf.info(f"{a.jingles}/jingle-intro.wav").duration, sf.info(f"{a.jingles}/jingle-outro.wav").duration

    print("intro and outro…", flush=True)
    intro(out, a.anim, tl["title"], tl["part"], intro_s)
    outro(out, a.anim, tl["next"], outro_s, tl.get("download", ""))
    enc = ["-c:v", "libx264", "-preset", "slow", "-crf", "18", "-pix_fmt", "yuv420p", "-r", str(FPS)]
    aud = ["-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-ac", "2"]
    ff("-framerate", str(FPS), "-i", f"{out}/intro-frames/f-%04d.png", "-i", f"{a.jingles}/jingle-intro.wav",
       *enc, *aud, "-shortest", f"{out}/part-intro.mp4")
    ff("-framerate", str(FPS), "-i", f"{out}/outro-frames/f-%04d.png", "-i", f"{a.jingles}/jingle-outro.wav",
       *enc, *aud, "-shortest", f"{out}/part-outro.mp4")

    print("the recording…", flush=True)
    times = [tuple(map(float, l.split())) for l in open(f"{out}/frames/frames.txt") if l.strip()]
    times.sort()
    with open(f"{out}/frames.ffconcat", "w") as f:
        f.write("ffconcat version 1.0\n")
        for (n, t), nxt in zip(times, times[1:] + [(None, times[-1][1] + 1 / FPS)]):
            f.write(f"file 'frames/frame-{int(n):06d}.png'\nduration {max(nxt[1] - t, 0.001):.4f}\n")
    narration(out, tl)
    ff("-f", "concat", "-safe", "0", "-i", f"{out}/frames.ffconcat", "-i", f"{out}/narration.wav",
       "-vf", f"scale={W}:{H}:flags=lanczos,fps={FPS}",
       "-af", "loudnorm=I=-16:TP=-1.5:LRA=11,apad", *enc, *aud, "-shortest", f"{out}/part-main.mp4")

    print("joining…", flush=True)
    ff("-i", f"{out}/part-intro.mp4", "-i", f"{out}/part-main.mp4", "-i", f"{out}/part-outro.mp4",
       "-filter_complex", "[0:v][0:a][1:v][1:a][2:v][2:a]concat=n=3:v=1:a=1[v][a]",
       "-map", "[v]", "-map", "[a]", *enc, *aud, "-movflags", "+faststart", f"{out}/episode.mp4")
    srt(out, tl, intro_s)
    description(out, tl, intro_s)
    print(f"done: {out}/episode.mp4 and subtitles.srt", flush=True)


if __name__ == "__main__":
    main()

"""Checks lip-sync in a finished episode: the mouth (direct.py writes it, frame by frame,
to OUT/mouth.txt) against the sound in OUT/episode.mp4 itself.

    python check_lipsync.py OUT [--strip SECONDS]

Prints the offset at which mouth and sound line up best (in frames; a small lead, 0 or
-1, is right), how often the mouth is shut in silence and open in speech, and with
--strip writes OUT/lipsync-strip.png: Rivet's face for two seconds from SECONDS, frame by
frame, over the waveform.
"""
import argparse, subprocess, sys
import numpy as np
import soundfile as sf
import imageio_ffmpeg

FPS = 30
FF = imageio_ffmpeg.get_ffmpeg_exe()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out")
    ap.add_argument("--strip", type=float)
    ap.add_argument("--face", type=int, nargs=4, help="x0 y0 x1 y1 of the face in the frame")
    a = ap.parse_args()
    lines = open(f"{a.out}/mouth.txt").read().split("\n")
    intro = float(lines[0])
    mouth = np.array([float(x) for x in lines[1:] if x])
    wav = f"{a.out}/lipsync-audio.wav"
    subprocess.run([FF, "-loglevel", "error", "-y", "-i", f"{a.out}/episode.mp4", "-ac", "1", "-ar", "24000", wav], check=True)
    y, sr = sf.read(wav)
    hop = sr // FPS
    start = int(round(intro * FPS))
    n = min(len(mouth), len(y) // hop - start)
    rms = np.array([np.sqrt((y[(start + i) * hop:(start + i + 1) * hop] ** 2).mean()) for i in range(n)])
    m = mouth[:n]
    loud = rms / max(np.percentile(rms[rms > 1e-3], 90), 1e-6)

    def corr(lag):
        if lag >= 0:
            x, z = m[lag:], loud[: n - lag]
        else:
            x, z = m[: n + lag], loud[-lag:]
        return float(np.corrcoef(x, z)[0, 1])

    lags = {lag: corr(lag) for lag in range(-8, 9)}
    best = max(lags, key=lags.get)
    print("correlation by offset (frames; + means the mouth comes after the sound):")
    for lag in range(-4, 5):
        print(f"  {lag:+d}  {lags[lag]:.3f}{'   <- best' if lag == best else ''}")
    speaking = loud > 0.35
    # Silence away from word edges: the mouth leads each word by a frame and takes two
    # to close after it, on purpose.
    sound = loud >= 0.06
    near = np.zeros(n, bool)
    for d in range(-3, 4):
        near |= np.roll(sound, d)
    silent = ~sound & ~near
    print(f"mouth shut in silence: {np.mean(m[silent] < 0.05) * 100:.1f}% of {silent.sum()} silent frames (3+ frames from any sound)")
    print(f"mouth open in speech:  {np.mean(m[speaking] > 0.25) * 100:.1f}% of {speaking.sum()} loud frames")
    ok = best in (-1, 0) and np.mean(m[silent] < 0.05) > 0.9 and np.mean(m[speaking] > 0.25) > 0.9
    print("lip-sync:", "OK" if ok else "CHECK")

    if a.strip is not None:
        from PIL import Image, ImageDraw
        t0 = a.strip
        frames = []
        for i in range(0, 60, 3):
            t = intro + t0 + i / FPS
            p = f"{a.out}/strip-{i:02d}.png"
            subprocess.run([FF, "-loglevel", "error", "-y", "-ss", f"{t:.3f}", "-i", f"{a.out}/episode.mp4",
                            "-frames:v", "1", p], check=True)
            frames.append(Image.open(p).convert("RGB"))
        # One row of faces, every third frame, with the sound under it on the same time scale.
        box = a.face if a.face else (80, 740, 440, 980)
        crops = [f.crop(box).resize((150, 100)) for f in frames]
        sheet = Image.new("RGB", (150 * len(crops), 100 + 120), (250, 250, 250))
        for i, c in enumerate(crops):
            sheet.paste(c, (i * 150, 0))
        d = ImageDraw.Draw(sheet)
        seg = y[int((intro + t0) * sr): int((intro + t0 + 2) * sr)]
        base = 160
        step = max(len(seg) // sheet.width, 1)
        for x in range(sheet.width):
            j = x * step
            v = np.abs(seg[j: j + step]).max() if j < len(seg) else 0
            d.line((x, base - v * 55, x, base + v * 55), fill=(60, 60, 70))
        sheet.save(f"{a.out}/lipsync-strip.png")
        print(f"strip: {a.out}/lipsync-strip.png")
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()

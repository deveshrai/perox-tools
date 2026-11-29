"""The PeroxIDE jingle, synthesized (no samples, nothing licensed): a warm pad, a bell
motif, and a metallic "ting" where the pour meets the anvil. `intro` (about 7 s) and
`outro` (about 6 s), stereo 48 kHz WAV.

    python jingle.py <out folder>
"""
import sys
import numpy as np
import soundfile as sf

SR = 48_000
rng = np.random.default_rng(7)


def note(name):
    """'D4' → Hz."""
    names = {"C": -9, "D": -7, "E": -5, "F": -4, "G": -2, "A": 0, "B": 2}
    n, acc, octave = name[0], name[1:-1], int(name[-1])
    semis = names[n] + (1 if acc == "#" else -1 if acc == "b" else 0) + 12 * (octave - 4)
    return 440.0 * 2 ** (semis / 12)


def env(n, attack, release, hold=None):
    t = np.arange(n) / SR
    e = np.minimum(1.0, t / max(attack, 1e-4))
    dur = n / SR
    start = dur - release if hold is None else hold
    e *= np.where(t > start, np.exp(-(t - start) / (release / 4)), 1.0)
    return e


def pad(freqs, dur):
    """Detuned saws, gently low-passed, slow swell."""
    n = int(dur * SR)
    t = np.arange(n) / SR
    out = np.zeros(n)
    for f in freqs:
        for d in (-0.12, 0.0, 0.11):
            ph = (t * f * (1 + d / 100)) % 1.0
            out += 2 * ph - 1
    # One-pole low-pass, twice (warm).
    a = np.exp(-2 * np.pi * 1400 / SR)
    for _ in range(2):
        y = np.empty_like(out)
        acc = 0.0
        for i in range(0, n, 1):
            acc = (1 - a) * out[i] + a * acc
            y[i] = acc
        out = y
    return out / (len(freqs) * 3) * env(n, 0.9, 1.2)


def bell(f, dur, level=1.0):
    """FM bell: bright strike, long shimmer."""
    n = int(dur * SR)
    t = np.arange(n) / SR
    index = 3.2 * np.exp(-t * 5)
    y = np.sin(2 * np.pi * f * t + index * np.sin(2 * np.pi * f * 3.5 * t))
    y += 0.25 * np.sin(2 * np.pi * f * 2 * t) * np.exp(-t * 4)
    return level * y * np.exp(-t * 2.2) * env(n, 0.003, 0.3)


def ting(dur=2.5, level=0.6):
    """The anvil: inharmonic partials of struck steel."""
    n = int(dur * SR)
    t = np.arange(n) / SR
    base = 1180.0
    y = np.zeros(n)
    for ratio, amp, decay in [(1, 1, 3.0), (2.76, .55, 4.5), (5.40, .35, 6.0), (8.93, .2, 8.0), (13.3, .12, 11.0)]:
        y += amp * np.sin(2 * np.pi * base * ratio * t + rng.uniform(0, 6.28)) * np.exp(-t * decay)
    click = rng.normal(0, 1, n) * np.exp(-t * 400) * 0.3
    return level * (y / 2.2 + click) * env(n, 0.001, 0.5)


def pluck(f, dur, level=0.5):
    n = int(dur * SR)
    t = np.arange(n) / SR
    y = np.sin(2 * np.pi * f * t) + 0.3 * np.sin(4 * np.pi * f * t) * np.exp(-t * 6)
    return level * y * np.exp(-t * 3.0) * env(n, 0.005, 0.4)


def place(track, sound, at, pan=0.0):
    """Adds a mono sound to the stereo track at `at` seconds, panned -1..1."""
    i = int(at * SR)
    j = min(len(track), i + len(sound))
    left, right = np.sqrt((1 - pan) / 2), np.sqrt((1 + pan) / 2)
    track[i:j, 0] += sound[: j - i] * left
    track[i:j, 1] += sound[: j - i] * right


def reverb(x, seconds=2.2, wet=0.28):
    """Convolution with decaying noise: a soft room."""
    n = int(seconds * SR)
    t = np.arange(n) / SR
    out = np.zeros_like(x)
    for ch in range(2):
        ir = rng.normal(0, 1, n) * np.exp(-t * 3.2)
        ir[: int(0.012 * SR)] = 0  # pre-delay
        ir /= np.sqrt(np.sum(ir ** 2))
        size = 1 << int(np.ceil(np.log2(len(x) + n)))
        y = np.fft.irfft(np.fft.rfft(x[:, ch], size) * np.fft.rfft(ir, size), size)[: len(x)]
        out[:, ch] = (1 - wet) * x[:, ch] + wet * y
    return out


def master(x):
    x = reverb(x)
    peak = np.max(np.abs(x))
    x = x / peak * 0.89  # -1 dBFS
    fade = int(0.6 * SR)
    x[-fade:] *= np.linspace(1, 0, fade)[:, None] ** 2
    return x.astype(np.float32)


def intro():
    dur = 7.5
    x = np.zeros((int(dur * SR), 2))
    chords = [(0.0, ["D3", "A3", "E4", "F#4"]), (1.6, ["B2", "F#3", "D4", "A4"]),
              (3.2, ["G2", "D3", "B3", "F#4"]), (4.8, ["D3", "A3", "D4", "F#4", "A4"])]
    for i, (at, ch) in enumerate(chords):
        length = (chords[i + 1][0] - at + 0.8) if i + 1 < len(chords) else dur - at
        place(x, pad([note(n) for n in ch], length) * 0.55, at)
        place(x, pluck(note(ch[0]) / 2, 1.5, 0.35), at)
    motif = [(0.35, "A5"), (0.75, "F#5"), (1.15, "D6"), (2.05, "C#6"), (2.45, "B5"), (2.85, "A5"),
             (3.65, "B5"), (4.05, "D6"), (4.85, "F#6")]
    for k, (at, n) in enumerate(motif):
        place(x, bell(note(n), 2.6, 0.32), at, pan=(-0.35 if k % 2 else 0.35))
    # The pour lands on the anvil.
    place(x, ting(), 1.15, pan=0.1)
    place(x, ting(2.0, 0.25), 4.85, pan=-0.15)
    return master(x)


def outro():
    dur = 6.0
    x = np.zeros((int(dur * SR), 2))
    chords = [(0.0, ["G2", "D3", "B3", "F#4"]), (1.4, ["A2", "E3", "C#4", "G4"]), (2.8, ["D3", "A3", "D4", "F#4", "A4"])]
    for i, (at, ch) in enumerate(chords):
        length = (chords[i + 1][0] - at + 0.8) if i + 1 < len(chords) else dur - at
        place(x, pad([note(n) for n in ch], length) * 0.55, at)
        place(x, pluck(note(ch[0]) / 2, 1.5, 0.35), at)
    for k, (at, n) in enumerate([(0.3, "B5"), (0.7, "D6"), (1.7, "C#6"), (2.1, "E6"), (2.9, "D6"), (3.3, "A5"), (3.7, "D6")]):
        place(x, bell(note(n), 2.4, 0.3), at, pan=(-0.3 if k % 2 else 0.3))
    place(x, ting(2.2, 0.35), 2.85)
    return master(x)


if __name__ == "__main__":
    out = sys.argv[1] if len(sys.argv) > 1 else "."
    sf.write(f"{out}/jingle-intro.wav", intro(), SR)
    sf.write(f"{out}/jingle-outro.wav", outro(), SR)
    print("jingles written")

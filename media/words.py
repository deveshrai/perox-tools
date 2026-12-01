"""Word timings for an episode's narration, to set the cues: each segment's words, with
the second (into the segment) at which each is said. Run after `record.py --only-audio`.

    python words.py episodes/ep02_functions.py build/ep02 [SEGMENTS]

SEGMENTS: segment numbers, comma-separated (all by default). Uses faster-whisper
(`small.en`, downloaded on first use).
"""
import glob, importlib.util, os, sys
import numpy as np
import soundfile as sf
from scipy.signal import resample_poly
from faster_whisper import WhisperModel


def check(y, words, seg, say_as, sr=16000):
    """What to listen to again: quiet sound between words that isn't silence (the voice
    model mumbling), a long gap inside the narration, and words that aren't in the text
    (the model making one up)."""
    out = []
    hop = sr // 20
    r = np.array([np.sqrt((y[j:j + hop] ** 2).mean()) for j in range(0, len(y) - hop, hop)])
    spans = [(w.start, w.end) for w in words]
    run = 0
    for k, v in enumerate(r):
        t = k / 20
        inside = any(a - 0.1 <= t <= b + 0.1 for a, b in spans)
        run = run + 1 if (0.006 < v < 0.03 and not inside) else 0
        if run == 12:
            out.append(f"low sound, not speech, at {t - 0.55:.1f} s")
    for w0, w1 in zip(words, words[1:]):
        if w1.start - w0.end > 2.2:
            out.append(f"{w1.start - w0.end:.1f} s gap after '{w0.word.strip()}' at {w0.end:.1f} s")
    import re
    text = seg.get("spoken", seg["say"]).lower()
    for word, sound in say_as.items():
        text = text.replace(word.lower(), sound.lower())
    known = set(re.findall(r"[a-z']+", text))
    for w in words:
        bare = re.sub(r"[^a-z']", "", w.word.lower())
        if bare and len(bare) > 2 and bare not in known and not any(bare in k or k in bare for k in known):
            out.append(f"'{w.word.strip()}' at {w.start:.1f} s isn't in the text")
    return out


def main():
    spec = importlib.util.spec_from_file_location("episode", sys.argv[1])
    ep = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(ep)
    only = {int(x) for x in sys.argv[3].split(",")} if len(sys.argv) > 3 else None
    model = WhisperModel("small.en", device="cpu", compute_type="int8")
    for i, seg in enumerate(ep.SEGMENTS):
        if only is not None and i not in only:
            continue
        # The newest take (re-spoken text leaves the old one beside it).
        path = max(glob.glob(f"{sys.argv[2]}/audio/seg-{i:02d}-*.wav"), key=os.path.getmtime)
        y, sr = sf.read(path, dtype="float32")
        if y.ndim > 1:
            y = y.mean(axis=1)
        y = resample_poly(y, 16000, sr).astype(np.float32)   # whisper's rate
        parts, _ = model.transcribe(y, word_timestamps=True, language="en")
        words = [w for p in parts for w in p.words]
        print(f"--- {i:02d}  {seg['say'][:60]}")
        for warning in check(y, words, seg, getattr(ep, "SAY_AS", {})):
            print("  CHECK:", warning)
        line = ""
        for w in words:
            item = f"{w.start:.1f}{w.word}"
            if len(line) + len(item) > 100:
                print("  " + line)
                line = ""
            line += item + "  "
        print("  " + line)


if __name__ == "__main__":
    main()

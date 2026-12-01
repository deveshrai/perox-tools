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

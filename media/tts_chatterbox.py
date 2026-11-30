"""Speaks narration with Chatterbox (MIT, runs locally). Run with the Python that has
chatterbox-tts installed; record.py does:

    python tts_chatterbox.py job.json

job.json: {"ref": "voice sample.wav" or null, "exaggeration": 0.4, "cfg": 0.45,
           "items": [{"text": "…", "path": "out.wav"}, …]}

Each item is spoken a sentence at a time (the model keeps a steadier voice over short
pieces), trimmed, and joined with pauses that suit the punctuation.
"""
import json, re, sys
import numpy as np
import soundfile as sf
import torch
from chatterbox.tts import ChatterboxTTS

PAUSE = {".": 0.5, "!": 0.5, "?": 0.55, "…": 0.65, ":": 0.35}


def sentences(text):
    parts = re.split(r"(?<=[.!?…:])\s+", text.strip())
    return [p for p in parts if p]


def main():
    job = json.load(open(sys.argv[1]))
    dev = "mps" if torch.backends.mps.is_available() else ("cuda" if torch.cuda.is_available() else "cpu")
    m = ChatterboxTTS.from_pretrained(device=dev)
    if job.get("ref"):
        m.prepare_conditionals(job["ref"], exaggeration=job.get("exaggeration", 0.4))
    for n, item in enumerate(job["items"]):
        torch.manual_seed(job.get("seed", 7) + n)
        out = []
        ps = sentences(item["text"])
        for i, s in enumerate(ps):
            wav = m.generate(s, exaggeration=job.get("exaggeration", 0.4), cfg_weight=job.get("cfg", 0.45))
            wav = wav.squeeze(0).cpu().numpy()
            loud = np.flatnonzero(np.abs(wav) > 0.01)
            if len(loud):
                wav = wav[max(0, loud[0] - int(0.03 * m.sr)): loud[-1] + int(0.12 * m.sr)]
            out.append(wav)
            if i + 1 < len(ps):
                out.append(np.zeros(int(PAUSE.get(s.rstrip()[-1], 0.45) * m.sr), dtype=wav.dtype))
        sf.write(item["path"], np.concatenate(out), m.sr)
        print(f"{n + 1}/{len(job['items'])} {item['path']}", flush=True)


if __name__ == "__main__":
    main()

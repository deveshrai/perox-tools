"""Records an episode: speaks each narration segment (Kokoro, a British voice), drives
PeroxIDE over MCP while it's said (typing at a person's pace, running, showing the keys
pressed), and records the IDE's own frames. Writes OUT/frames/ (PNGs and their times),
OUT/audio/ (one WAV per segment) and OUT/timeline.json, which make_video.py turns into
the finished video.

    python record.py episodes/ep01_first_program.py OUT [--voice bm_george] [--only-audio]

Needs: a release build of PeroxIDE (cargo build --release -p peroxide), and the Kokoro
model in media/models (see README.md).
"""
import argparse, hashlib, importlib.util, json, os, shutil, subprocess, sys, time
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
PORT = 27895


# ── speech ────────────────────────────────────────────────────────────────────────

# Silence after punctuation, in seconds: the model's own pauses are short, and a calm
# explanation needs room to land.
GAPS = {".": 0.55, "!": 0.55, "?": 0.6, ":": 0.32, ";": 0.3, ",": 0.2, "…": 0.6}


def pieces(text):
    """Splits narration after each . ! ? : ; , and … (keeping the mark, so each piece is
    spoken with the right intonation), with the pause that follows it."""
    out, cur = [], ""
    i = 0
    while i < len(text):
        ch = text[i]
        cur += ch
        nxt = text[i + 1] if i + 1 < len(text) else " "
        # A mark followed by a space ends a piece (not 1.68, not e.g).
        mark = "…" if text.startswith("...", i - 2) and ch == "." else ch
        if mark in GAPS and nxt == " " and cur.strip():
            out.append((cur.strip(), GAPS[mark]))
            cur = ""
        i += 1
    if cur.strip():
        out.append((cur.strip(), GAPS["."]))
    return out


def spoken(seg, say_as):
    """What's said: the segment's `spoken` text, else its text with `SAY_AS` applied."""
    text = seg.get("spoken", seg["say"])
    if "spoken" not in seg:
        for word, sound in say_as.items():
            text = text.replace(word, sound)
    return text


def speak(segments, out, voice, speed, models, say_as):
    """Kokoro (the first pipeline): kept for comparison."""
    import numpy as np
    import soundfile as sf
    from kokoro_onnx import Kokoro
    os.makedirs(f"{out}/audio", exist_ok=True)
    k = None
    durations = []
    for i, seg in enumerate(segments):
        text = spoken(seg, say_as)
        key = hashlib.sha1(f"{voice}|{speed}|{GAPS}|{text}".encode()).hexdigest()[:12]
        path = f"{out}/audio/seg-{i:02d}-{key}.wav"
        if not os.path.exists(path):
            k = k or Kokoro(f"{models}/kokoro-v1.0.onnx", f"{models}/voices-v1.0.bin")
            parts, sr = [], 24000
            ps = pieces(text)
            for j, (piece, gap) in enumerate(ps):
                samples, sr = k.create(piece, voice=voice, speed=speed, lang="en-gb")
                loud = np.flatnonzero(np.abs(samples) > 0.01)
                if len(loud):
                    samples = samples[max(0, loud[0] - int(0.02 * sr)): loud[-1] + int(0.08 * sr)]
                parts.append(samples)
                if j + 1 < len(ps):
                    parts.append(np.zeros(int(gap * sr), dtype=samples.dtype))
            sf.write(path, np.concatenate(parts), sr)
        info = sf.info(path)
        durations.append((path, info.frames / info.samplerate))
    return durations


def speak_chatterbox(segments, out, ref, python, say_as, exaggeration=0.4, cfg=0.45):
    """Chatterbox, a natural voice that runs here. `ref`: a voice sample to speak in (or
    None for its own). Runs in `python` (the environment with chatterbox-tts)."""
    import soundfile as sf
    os.makedirs(f"{out}/audio", exist_ok=True)
    rkey = hashlib.sha1(open(ref, "rb").read()).hexdigest()[:8] if ref else "default"
    paths, todo = [], []
    for i, seg in enumerate(segments):
        text = spoken(seg, say_as)
        key = hashlib.sha1(f"cb|{rkey}|{exaggeration}|{cfg}|{text}".encode()).hexdigest()[:12]
        path = f"{out}/audio/seg-{i:02d}-{key}.wav"
        paths.append(path)
        if not os.path.exists(path):
            todo.append({"text": text, "path": path})
    if todo:
        job = f"{out}/audio/job.json"
        json.dump({"ref": ref, "exaggeration": exaggeration, "cfg": cfg, "items": todo}, open(job, "w"))
        print(f"speaking {len(todo)} segments…", flush=True)
        subprocess.run([python, f"{HERE}/tts_chatterbox.py", job], check=True)
    return [(p, sf.info(p).frames / sf.info(p).samplerate) for p in paths]


# ── the IDE ───────────────────────────────────────────────────────────────────────

class Ide:
    def __init__(self, cfg):
        self.cfg, self.sid, self.n = cfg, None, 0

    def post(self, body, timeout=300):
        token = json.load(open(f"{self.cfg}/settings.json"))["mcp"]["token"]
        req = urllib.request.Request(f"http://127.0.0.1:{PORT}/mcp", json.dumps(body).encode(), method="POST")
        req.add_header("Authorization", "Bearer " + token)
        req.add_header("Content-Type", "application/json")
        req.add_header("Accept", "application/json, text/event-stream")
        if self.sid:
            req.add_header("Mcp-Session-Id", self.sid)
        with urllib.request.urlopen(req, timeout=timeout) as r:
            self.sid = r.headers.get("Mcp-Session-Id") or self.sid
            data = r.read().decode()
            return json.loads(data) if data.strip() else None

    def connect(self):
        for _ in range(120):
            try:
                self.post({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
                    "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "record", "version": "1"}}})
                return self
            except Exception:
                time.sleep(0.5)
        raise RuntimeError("PeroxIDE didn't answer")

    def x(self, command, args=None):
        self.n += 1
        r = self.post({"jsonrpc": "2.0", "id": self.n, "method": "tools/call",
                       "params": {"name": "execute", "arguments": {"command": command, "args": args or {}}}})
        res = r["result"]
        text = res["content"][0]["text"]
        if res.get("isError"):
            raise RuntimeError(f"{command}: {text}")
        try:
            return json.loads(text)
        except ValueError:
            return text


def start_ide(out):
    cfg = f"{out}/ide-config"
    shutil.rmtree(cfg, ignore_errors=True)
    os.makedirs(cfg)
    token = hashlib.sha256(os.urandom(32)).hexdigest()
    json.dump({"mcp": {"start_on_launch": True, "connect_from": "this_computer", "port": PORT,
                       "token": token, "max_access": "execute"}, "skip_intro": True}, open(f"{cfg}/settings.json", "w"))
    env = dict(os.environ, PEROXIDE_NO_INTRO="1", PEROXIDE_CONFIG_DIR=cfg)
    proc = subprocess.Popen([f"{REPO}/target/release/peroxide"], env=env,
                            stdout=open(f"{out}/ide.log", "w"), stderr=subprocess.STDOUT)
    return proc, Ide(cfg).connect()


# ── actions ───────────────────────────────────────────────────────────────────────

def follow_rings(ide, events, elapsed):
    """After anything that can scroll the editor (a cursor move, typing past the
    bottom): a ring or zoom still showing whose target has moved since it was located
    ends now, rather than staying on the old spot."""
    if not any(e["kind"] in ("point", "zoom") and "query" in e and e["t"] + e["dur"] > elapsed() + 0.1
               for e in events):
        return
    time.sleep(0.07)   # the IDE draws the new position first
    now = elapsed()
    for e in events:
        if e["kind"] in ("point", "zoom") and "query" in e and e["t"] + e["dur"] > now + 0.1:
            try:
                r = ide.x("view.locate", e["query"])
            except RuntimeError:
                continue
            if max(abs(u - v) for u, v in zip([r["x"], r["y"], r["w"], r["h"]], e["rect"])) > 0.004:
                e["dur"] = max(0.3, now - e["t"])
                e["until"] = now   # direct.py never shows it past this, hop or not


def run_actions(ide, actions, seg_start, elapsed, work, events):
    def until(t):
        while elapsed() - seg_start < t:
            time.sleep(0.02)

    for a in actions:
        kind, *rest = a
        if kind == "cmd":
            cmd, args = rest[0], (rest[1] if len(rest) > 1 else {})
            args = json.loads(json.dumps(args).replace("{WORK}", work))
            ide.x(cmd, args)
        elif kind == "type":
            text, cps = rest[0], (rest[1] if len(rest) > 1 else 13)
            due = time.monotonic()
            for ch in text:
                ide.x("editor.type", {"text": ch})
                # A person pauses a little after a line, and types spaces quickly. Paced
                # by the clock: each call to the IDE takes time of its own.
                due += 0.35 if ch == "\n" else (0.04 if ch == " " else 1 / cps)
                time.sleep(max(0.0, due - time.monotonic()))
        elif kind == "keys":
            ide.x("demo.keys", {"keys": rest[0], "seconds": rest[1] if len(rest) > 1 else 1.6})
        elif kind == "caption":
            # Drawn by direct.py on the top layer (above the narrator), not in the IDE.
            events.append({"kind": "caption", "t": elapsed(), "dur": rest[1] if len(rest) > 1 else 4, "text": rest[0]})
        elif kind == "website":
            # The browser with the download page, scrolling, in place of the IDE.
            events.append({"kind": "website", "t": elapsed(), "dur": rest[0] if rest else 8})
        elif kind == "wait":
            time.sleep(rest[0])
        elif kind == "at":
            until(rest[0])
        elif kind == "wait_build":
            for _ in range(1200):
                if not ide.x("build.status").get("running"):
                    break
                time.sleep(0.25)
            time.sleep(rest[0] if rest else 0.8)
        elif kind == "clear":
            path = rest[0]
            n = ide.x("file.read", {"path": path})["total_lines"]
            ide.x("editor.replace", {"path": path, "start_line": 1, "start_column": 1,
                                      "end_line": n + 1, "end_column": 1, "text": ""})
        elif kind == "goto":
            ide.x("editor.goto_line", {"line": rest[0], "column": rest[1] if len(rest) > 1 else 1})
        # The narrator's cues: where things are now, for direct.py.
        elif kind in ("point", "zoom"):
            what, *more = rest
            if isinstance(what, (list, tuple)):        # (line, column, end_column)
                q = {"line": what[0]}
                if len(what) > 1:
                    q["column"] = what[1]
                if len(what) > 2:
                    q["end_column"] = what[2]
            else:
                q = {"what": what}
            r = ide.x("view.locate", q)
            e = {"kind": kind, "t": elapsed(), "rect": [r["x"], r["y"], r["w"], r["h"]], "query": q}
            if kind == "zoom":
                e["zoom"], e["dur"] = more[0], more[1]
                e["ring"] = bool(more[2]) if len(more) > 2 else False
            else:
                e["dur"] = more[0] if more else 2.5
            events.append(e)
        elif kind in ("wave", "happy"):
            events.append({"kind": kind, "t": elapsed(), "dur": rest[0] if rest else 1.5})
        elif kind == "hop":
            events.append({"kind": "hop", "t": elapsed(), "dur": 0.6})
        else:
            raise ValueError(f"unknown action {kind}")
        if kind in ("cmd", "type", "clear", "goto"):
            follow_rings(ide, events, elapsed)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("episode")
    ap.add_argument("out")
    ap.add_argument("--voice", default="bm_george")
    ap.add_argument("--speed", type=float, default=0.94)
    ap.add_argument("--models", default=f"{HERE}/models")
    ap.add_argument("--only-audio", action="store_true")
    ap.add_argument("--tts", choices=["chatterbox", "kokoro"], default="chatterbox")
    ap.add_argument("--ref", help="a voice sample for Chatterbox to speak in")
    ap.add_argument("--tts-python", default=os.environ.get("PEROX_TTS_PYTHON", f"{HERE}/.tts-venv/bin/python"))
    a = ap.parse_args()
    spec = importlib.util.spec_from_file_location("episode", a.episode)
    ep = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(ep)
    out = os.path.abspath(a.out)
    os.makedirs(out, exist_ok=True)

    if a.tts == "chatterbox":
        audio = speak_chatterbox(ep.SEGMENTS, out, a.ref, a.tts_python, getattr(ep, "SAY_AS", {}))
    else:
        audio = speak(ep.SEGMENTS, out, a.voice, a.speed, a.models, getattr(ep, "SAY_AS", {}))
    total = sum(d for _, d in audio)
    print(f"narration: {len(audio)} segments, {total / 60:.1f} min", flush=True)
    if a.only_audio:
        return

    # The episode's programs are made in a folder whose path says nothing about this
    # computer or its user: cargo prints it ("Compiling hello v0.1.0 (/path)") in the
    # Output panel as each build starts.
    work = os.environ.get("PEROX_VIDEO_WORK") or (
        "/Users/Shared/rust-from-zero" if sys.platform == "darwin" else "/tmp/rust-from-zero")
    shutil.rmtree(work, ignore_errors=True)
    os.makedirs(work)
    proc, ide = start_ide(out)
    timeline, events = [], []
    try:
        for c, args in getattr(ep, "SETUP", []):
            ide.x(c, json.loads(json.dumps(args).replace("{WORK}", work)))
        # A plain status line to start with (not the MCP server's port).
        ide.x("status.show_message", {"text": "Ready"})
        time.sleep(2.0)
        shutil.rmtree(f"{out}/frames", ignore_errors=True)
        ide.x("record.start", {"dir": f"{out}/frames", "fps": 30, "width": 1280, "height": 720})
        elapsed = lambda: ide.x("record.status")["elapsed"]
        time.sleep(1.0)
        for i, seg in enumerate(ep.SEGMENTS):
            start = elapsed()
            path, dur = audio[i]
            print(f"  {i:02d} at {start:6.1f}s ({dur:4.1f}s): {seg['say'][:60]}…", flush=True)
            run_actions(ide, seg.get("do", []), start, elapsed, work, events)
            # The narration finishes, then a breath before the next.
            while elapsed() - start < dur + seg.get("pause", 0.7):
                time.sleep(0.02)
            timeline.append({"start": start, "audio": path, "duration": dur, "say": seg["say"],
                             "chapter": seg.get("chapter")})
        time.sleep(1.0)
        end = elapsed()
        ide.x("record.stop")
        time.sleep(3.0)
    finally:
        proc.terminate()
        proc.wait()
    json.dump({"title": ep.TITLE, "part": ep.PART, "next": getattr(ep, "NEXT", ""), "end": end,
               "youtube": getattr(ep, "YOUTUBE", {}), "download": getattr(ep, "DOWNLOAD", ""),
               "window_title": getattr(ep, "WINDOW_TITLE", "PeroxIDE"),
               "voice": {"tts": a.tts, "ref": os.path.basename(a.ref) if a.ref else None},
               "segments": timeline, "events": events}, open(f"{out}/timeline.json", "w"), indent=1)
    print(f"recorded {end:.0f} s into {out}", flush=True)


if __name__ == "__main__":
    main()

"""Records an episode: speaks each narration segment (Kokoro, a British voice), drives
PeroxIDE over MCP while it's said (typing at a person's pace, running, showing the keys
pressed), and records the IDE's own frames. Writes OUT/frames/ (PNGs and their times),
OUT/audio/ (one WAV per segment) and OUT/timeline.json, which make_video.py turns into
the finished video.

    python record.py episodes/ep01_first_program.py OUT [--voice bm_george] [--only-audio]

Needs: a release build of PeroxIDE (cargo build --release -p peroxide), and the Kokoro
model in media/models (see README.md).
"""
import argparse, glob, hashlib, importlib.util, json, os, shutil, subprocess, sys, time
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
    # Apps run from this IDE record themselves (perox-ui's demo mode) and take their
    # clicks and typing from app-input.txt.
    open(f"{out}/app-input.txt", "w").close()
    shutil.rmtree(f"{out}/app", ignore_errors=True)
    # The runtime crates apps build against, by a path that names no one (cargo prints
    # it as each builds): through a link to the repo in /Users/Shared (the whole repo:
    # the crates take settings from its workspace).
    link = "/Users/Shared/peroxide-src"
    if sys.platform == "darwin" and not os.path.exists(link):
        os.symlink(REPO, link)
    sdk = f"{link}/crates"
    env = dict(os.environ, PEROXIDE_NO_INTRO="1", PEROXIDE_CONFIG_DIR=cfg, PEROXIDE_SDK=sdk,
               PEROX_DEMO_DIR=f"{out}/app", PEROX_DEMO_INPUT=f"{out}/app-input.txt",
               # Menu bars drawn in the app's window (not macOS's own, at the top of the
               # screen), so they're recorded and can be clicked.
               SLINT_NO_MUDA="1")
    proc = subprocess.Popen([f"{REPO}/target/release/peroxide"], env=env,
                            stdout=open(f"{out}/ide.log", "w"), stderr=subprocess.STDOUT)
    return proc, Ide(cfg).connect()


# ── actions ───────────────────────────────────────────────────────────────────────

class Profiler:
    """Profiles PeroxIDE all through a recording, to catch slowness and leaks while the
    videos are made: every 5 s, perf.stats (frame times, fps, memory, what asked for
    frames) and the CPU and memory of the IDE and what it started (rust-analyzer, the
    app). `summary()` lists what to look at."""

    def __init__(self, cfg, pid, elapsed):
        import threading
        self.ide = Ide(cfg).connect()
        self.pid, self.elapsed, self.samples = pid, elapsed, []
        self.stop = threading.Event()
        self.thread = threading.Thread(target=self.run, daemon=True)
        self.thread.start()

    def procs(self):
        out = subprocess.run(["ps", "-axo", "pid=,ppid=,pcpu=,rss=,comm="], capture_output=True, text=True).stdout
        rows = {}
        for line in out.splitlines():
            parts = line.split(None, 4)
            if len(parts) == 5:
                rows[int(parts[0])] = (int(parts[1]), float(parts[2]), int(parts[3]) / 1024, os.path.basename(parts[4]))
        # The IDE and everything under it.
        mine, todo = {}, [self.pid]
        while todo:
            p = todo.pop()
            if p in rows:
                mine[p] = rows[p]
                todo += [c for c, r in rows.items() if r[0] == p]
        return [{"pid": p, "cpu": r[1], "mb": round(r[2], 1), "name": r[3]} for p, r in mine.items()]

    def run(self):
        while not self.stop.wait(5.0):
            try:
                st = self.ide.x("perf.stats", {"window_s": 5})
                self.samples.append({"t": self.elapsed(), "stats": st, "procs": self.procs()})
            except Exception as e:
                self.samples.append({"t": None, "error": str(e)})

    def finish(self, out, timeline):
        self.stop.set()
        self.thread.join(timeout=10)
        summary = self.summary(timeline)
        json.dump({"samples": self.samples, "summary": summary}, open(f"{out}/profile.json", "w"), indent=1)
        print("profile:", *summary, sep="\n  ", flush=True)

    def summary(self, timeline):
        def seg(t):
            for i, s in reversed(list(enumerate(timeline))):
                if t is not None and t >= s["start"]:
                    return i
            return 0
        notes = []
        ok = [s for s in self.samples if "stats" in s]
        if not ok:
            return ["no samples"]
        p95 = [s["stats"]["frame_ms"]["p95"] for s in ok]
        mx = [(s["stats"]["frame_ms"]["max"], s["t"]) for s in ok]
        mem = [s["stats"].get("memory_mb") or 0 for s in ok]
        notes.append(f"frame time p95: median {sorted(p95)[len(p95) // 2]:.1f} ms, worst {max(p95):.1f} ms")
        for m, t in sorted(mx, reverse=True)[:5]:
            if m > 100:
                notes.append(f"SLOW frame {m:.0f} ms around {t:.0f} s (segment {seg(t)})")
        notes.append(f"IDE memory {mem[0]:.0f} → {mem[-1]:.0f} MB (max {max(mem):.0f})")
        if len(mem) > 6 and mem[-1] > mem[len(mem) // 3] * 1.5 and mem[-1] - mem[len(mem) // 3] > 150:
            notes.append("CHECK: IDE memory kept growing")
        cpu = [sum(p["cpu"] for p in s["procs"] if p["pid"] == self.pid) for s in ok]
        notes.append(f"IDE CPU: median {sorted(cpu)[len(cpu) // 2]:.0f}%, max {max(cpu):.0f}%")
        others = {}
        for s in ok:
            for p in s["procs"]:
                if p["pid"] != self.pid:
                    o = others.setdefault(p["name"], [0.0, 0.0])
                    o[0], o[1] = max(o[0], p["mb"]), max(o[1], p["cpu"])
        for name, (mb, c) in sorted(others.items(), key=lambda x: -x[1][0])[:5]:
            notes.append(f"{name}: up to {mb:.0f} MB, {c:.0f}% CPU")
        # Drawing when nothing should change.
        causes = {}
        for s in ok:
            for c in s["stats"].get("repaint_causes", []):
                causes[c["at"]] = causes.get(c["at"], 0) + c["frames"]
        top = sorted(causes.items(), key=lambda x: -x[1])[:4]
        notes.append("most repaints: " + ", ".join(f"{a} ({n})" for a, n in top))
        errs = [s for s in self.samples if "error" in s]
        if errs:
            notes.append(f"CHECK: {len(errs)} profile samples failed: {errs[0]['error'][:120]}")
        return notes


def events_runs(events):
    return [e for e in events if e["kind"] == "app_run"]


def open_dialog(events, timeout=20.0):
    """The dialog the app is waiting on (perox-ui's demo mode writes it to the run's
    dialogs.txt), and the app's size in points."""
    import dialogs
    run = events_runs(events)[-1]["dir"]
    w, h, _ = map(float, open(f"{run}/window.txt").read().split())
    for _ in range(int(timeout / 0.1)):
        ds = dialogs.read(run)
        if ds and ds[-1].t1 is None:
            return ds[-1], w, h
        time.sleep(0.1)
    raise RuntimeError("the app didn't show a dialog")


def glide_click(events, elapsed, pos, click=True):
    """The pointer glides to `pos` (fractions of the app's window) and clicks: drawn
    only (a dialog drawn by the video takes no real clicks)."""
    events.append({"kind": "mouse", "space": "app", "t": elapsed() + 0.7, "pos": list(pos)})
    time.sleep(0.75)
    if click:
        events.append({"kind": "click", "space": "app", "t": elapsed(), "pos": list(pos)})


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


def app_say(out, line):
    """Hands a line to the running app (perox-ui's demo mode reads app-input.txt)."""
    with open(f"{out}/app-input.txt", "a") as f:
        f.write(line + "\n")


FORM = {"path": None}       # the .slint file the designer actions work on (the episode's FORM)


def element_path(ide, widget):
    """`#0.1` for an element id (or a path, returned as it is), from designer.tree."""
    if widget.startswith("#"):
        return widget
    tree = ide.x("designer.tree", {"path": FORM["path"]})
    root = tree.get("tree") or tree.get("root") or tree

    def find(n):
        if n.get("id") == widget:
            return n.get("path")
        for c in n.get("children", []):
            f = find(c)
            if f:
                return f
        return None
    found = find(root)
    if not found:
        raise RuntimeError(f"no element {widget} in {FORM['path']}")
    return found


def locate_center(ide, what):
    r = ide.x("view.locate", {"what": what})
    return [r["x"] + r["w"] / 2, r["y"] + r["h"] / 2], r


def locate_element(ide, path):
    """Where an element is: on the canvas, or (menus, items: not drawn there) its row in
    the Objects tree."""
    try:
        return locate_center(ide, f"designer.element.{path}")
    except RuntimeError:
        return locate_center(ide, f"designer.object.{path}")


def run_actions(ide, actions, seg_start, elapsed, work, events, out=None):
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
                # designer.element.<id> works too: the id becomes its path.
                pre = "designer.element."
                if what.startswith(pre) and not what[len(pre):].startswith("#"):
                    what = pre + element_path(ide, what[len(pre):])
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
        # ── the running app ──
        elif kind == "wait_app":
            # The app has started when a new run folder has a frame in it.
            runs = lambda: sorted(glob.glob(f"{out}/app/run-*"))
            before = len(events_runs(events))
            for _ in range(2400):
                r = runs()
                if len(r) > before and os.path.exists(f"{r[-1]}/window.txt"):
                    events.append({"kind": "app_run", "t": elapsed(), "dir": r[-1]})
                    break
                time.sleep(0.25)
            else:
                raise RuntimeError("the app didn't start")
            time.sleep(rest[0] if rest else 0.8)
        elif kind in ("app_click_el", "app_point_el", "app_zoom_el"):
            # An element of the running app, found where the designer shows the same
            # form: its place within the form, as fractions (the app is that form).
            el, *more = rest
            el = element_path(ide, el)
            root = ide.x("view.locate", {"what": "designer.element.#"})
            r = ide.x("view.locate", {"what": f"designer.element.{el}"})
            frac = [(r["x"] - root["x"]) / root["w"], (r["y"] - root["y"]) / root["h"], r["w"] / root["w"], r["h"] / root["h"]]
            if kind == "app_click_el":
                # "left": the start of the element (a check box's box, which a layout may
                # have stretched far wider than what takes the click).
                fx = frac[0] + min(frac[2] / 2, 0.03) if (more and more[0] == "left") else frac[0] + frac[2] / 2
                # "top": near the top (a list's first row).
                fy = frac[1] + min(frac[3] / 2, 0.035) if (more and more[0] == "top") else frac[1] + frac[3] / 2
                run_actions(ide, [("app_click", fx, fy)], seg_start, elapsed, work, events, out)
            else:
                run_actions(ide, [(kind.replace("_el", ""), frac, *more)], seg_start, elapsed, work, events, out)
        # ── the system's dialogs, drawn by the video (see dialogs.py) ──
        elif kind == "app_answer":
            # A message box's button, or Cancel in a file dialog.
            import dialogs
            d, w, h = open_dialog(events)
            label = rest[0]
            rows = dialogs.rows_for(d.kind, None, []) if d.kind != "msgbox" else ()
            box = dialogs.layout(d.kind, w, h, d.labels, d.text, rows)[f"button:{label}"]
            glide_click(events, elapsed, dialogs.centre(box, w, h))
            time.sleep(0.15)
            app_say(out, "answer " + (label if d.kind == "msgbox" else "cancel"))
        elif kind == "app_save_as":
            # Save: the name typed (over the suggested one), then Save.
            import dialogs
            d, w, h = open_dialog(events)
            path, cps = rest[0].replace("{WORK}", work), (rest[1] if len(rest) > 1 else 9)
            L = dialogs.layout(d.kind, w, h, d.labels)
            glide_click(events, elapsed, dialogs.centre(L["field"], w, h))
            due = time.monotonic()
            for ch in os.path.basename(path):
                app_say(out, f"text {ch}")
                due += 1 / cps
                time.sleep(max(0.0, due - time.monotonic()))
            time.sleep(0.3)
            glide_click(events, elapsed, dialogs.centre(L[f"button:{d.labels[-1]}"], w, h))
            time.sleep(0.15)
            app_say(out, f"answer {path}")
        elif kind == "app_open_file":
            # Open (or a folder): its row picked, then Open.
            import dialogs
            d, w, h = open_dialog(events)
            path = rest[0].replace("{WORK}", work)
            rows = dialogs.rows_for(d.kind, path)
            L = dialogs.layout(d.kind, w, h, d.labels, "", rows)
            glide_click(events, elapsed, dialogs.centre(L[f"row:{os.path.basename(path)}"], w, h))
            app_say(out, f"pick {os.path.basename(path)}")
            time.sleep(0.4)
            glide_click(events, elapsed, dialogs.centre(L[f"button:{d.labels[-1]}"], w, h))
            time.sleep(0.15)
            app_say(out, f"answer {path}")
        elif kind in ("app_click", "app_move", "app_press", "app_release"):
            fx, fy = rest[0], rest[1]
            # The pointer glides there first, as a hand would, then clicks.
            events.append({"kind": "mouse", "space": "app", "t": elapsed() + 0.7, "pos": [fx, fy]})
            time.sleep(0.75)
            if kind != "app_move":
                app_say(out, f"{kind[4:]} {fx:.4f} {fy:.4f}")
                if kind == "app_click":
                    events.append({"kind": "click", "space": "app", "t": elapsed(), "pos": [fx, fy]})
        elif kind == "app_drag":
            # Press, move along the path (points, fractions), release: drawing.
            path, secs = rest[0], rest[1] if len(rest) > 1 else 1.5
            events.append({"kind": "mouse", "space": "app", "t": elapsed() + 0.7, "pos": list(path[0])})
            time.sleep(0.75)
            app_say(out, f"press {path[0][0]:.4f} {path[0][1]:.4f}")
            step = secs / max(len(path) - 1, 1)
            for x, y in path[1:]:
                time.sleep(step)
                app_say(out, f"move {x:.4f} {y:.4f}")
                events.append({"kind": "mouse", "space": "app", "t": elapsed(), "pos": [x, y], "drag": True})
            app_say(out, f"release {path[-1][0]:.4f} {path[-1][1]:.4f}")
        elif kind == "app_type":
            text, cps = rest[0], (rest[1] if len(rest) > 1 else 9)
            due = time.monotonic()
            for ch in text:
                app_say(out, f"text {ch}")
                due += 0.05 if ch == " " else 1 / cps
                time.sleep(max(0.0, due - time.monotonic()))
        elif kind == "app_key":
            app_say(out, f"key {rest[0]}")
        elif kind == "app_scroll":
            app_say(out, f"scroll {rest[0]:.4f} {rest[1]:.4f} {rest[2]}")
        elif kind in ("app_point", "app_zoom"):
            rect, *more = rest
            e = {"kind": kind[4:], "space": "app", "t": elapsed(), "rect": list(rect)}
            if kind == "app_zoom":
                e["zoom"], e["dur"] = more[0], more[1]
                e["ring"] = bool(more[2]) if len(more) > 2 else False
            else:
                e["dur"] = more[0] if more else 2.5
            events.append(e)
        # ── the designer, as a person uses it ──
        elif kind == "select":
            path = element_path(ide, rest[0])
            pos, _ = locate_element(ide, path)
            events.append({"kind": "mouse", "space": "ide", "t": elapsed() + 0.7, "pos": pos})
            time.sleep(0.75)
            events.append({"kind": "click", "space": "ide", "t": elapsed(), "pos": pos})
            ide.x("designer.select", {"path": FORM["path"], "widget": path})
            time.sleep(0.3)
        elif kind == "add_part":
            # The inspector's Add menu / Add item, on the selected menu bar or menu: the
            # new part, named, and selected. opts: id, index.
            pkind, parent, opts = rest[0], rest[1], (rest[2] if len(rest) > 2 else {})
            pos, _ = locate_center(ide, f"designer.add.{pkind}")
            events.append({"kind": "mouse", "space": "ide", "t": elapsed() + 0.7, "pos": pos})
            time.sleep(0.75)
            events.append({"kind": "click", "space": "ide", "t": elapsed(), "pos": pos})
            args = {"path": FORM["path"], "kind": pkind, "parent": element_path(ide, parent)}
            for k in ("id", "index"):
                if k in opts:
                    args[k] = opts[k]
            r = ide.x("designer.add_widget", args)
            ide.x("designer.select", {"path": FORM["path"], "widget": r["added"]})
            time.sleep(0.3)
        elif kind == "drag_widget":
            # From the palette onto an element (into it: a layout or the window), with a
            # label of what's carried; then it's there. opts: id, props, index.
            wkind, onto, opts = rest[0], rest[1], (rest[2] if len(rest) > 2 else {})
            src, _ = locate_center(ide, f"designer.palette.{wkind}")
            events.append({"kind": "mouse", "space": "ide", "t": elapsed() + 0.7, "pos": src})
            time.sleep(0.75)
            events.append({"kind": "click", "space": "ide", "t": elapsed(), "pos": src})
            target = element_path(ide, onto)
            _, r = locate_center(ide, f"designer.element.{target}")
            # Drop low in the target, where a new last child goes.
            dst = [r["x"] + r["w"] * 0.5, r["y"] + r["h"] * min(0.85, max(0.5, 1 - 12 / max(r["h"] * 720, 1)))]
            events.append({"kind": "mouse", "space": "ide", "t": elapsed() + 0.9, "pos": dst, "label": wkind})
            time.sleep(0.95)
            args = {"path": FORM["path"], "kind": wkind, "parent": target}
            for k in ("id", "props", "index"):
                if k in opts:
                    args[k] = opts[k]
            ide.x("designer.add_widget", args)
            events.append({"kind": "click", "space": "ide", "t": elapsed(), "pos": dst})
            time.sleep(0.3)
            if opts.get("select", True):
                new = element_path(ide, opts["id"]) if "id" in opts else None
                if new:
                    ide.x("designer.select", {"path": FORM["path"], "widget": new})
        elif kind == "out":
            # Past the closing brace the editor added (as a person presses ↓ then End).
            c = ide.x("editor.cursor")
            ide.x("editor.goto_line", {"line": c["line"] + 1, "column": 999})
            time.sleep(0.15)
        elif kind == "handler":
            # Double-click an element in the designer: its event wired to a Rust method,
            # shown in the code, the cursor in it.
            widget, event = rest[0], (rest[1] if len(rest) > 1 else None)
            path = element_path(ide, widget)
            pos, _ = locate_element(ide, path)
            events.append({"kind": "mouse", "space": "ide", "t": elapsed() + 0.7, "pos": pos})
            time.sleep(0.75)
            events.append({"kind": "click", "space": "ide", "t": elapsed(), "pos": pos})
            time.sleep(0.12)
            events.append({"kind": "click", "space": "ide", "t": elapsed(), "pos": pos})
            args = {"path": FORM["path"], "widget": path}
            if event:
                args["event"] = event
            ide.x("designer.go_to_handler", args)
            time.sleep(0.5)
        elif kind == "expose":
            # The <> beside a property: Rust can read and write it.
            widget, name = rest[0], rest[1]
            path = element_path(ide, widget)
            ide.x("designer.select", {"path": FORM["path"], "widget": path})
            time.sleep(0.15)
            ide.x("designer.reveal_property", {"path": FORM["path"], "name": name})
            time.sleep(0.35)
            _, r = locate_center(ide, f"designer.prop.{name}")
            pos = [r["x"] + r["w"] * 0.46, r["y"] + r["h"] / 2]
            events.append({"kind": "mouse", "space": "ide", "t": elapsed() + 0.7, "pos": pos})
            time.sleep(0.75)
            events.append({"kind": "click", "space": "ide", "t": elapsed(), "pos": pos})
            args = {"path": FORM["path"], "widget": path, "name": name}
            if len(rest) > 2:
                args["as"] = rest[2]      # the name Rust sees, if not <id>_<prop>
            ide.x("designer.expose", args)
            time.sleep(0.3)
        elif kind == "delete":
            # Select it on the canvas, press Delete: gone, children and all.
            run_actions(ide, [("select", rest[0])], seg_start, elapsed, work, events, out)
            ide.x("demo.keys", {"keys": "⌫", "seconds": 1.2})
            time.sleep(0.35)
            ide.x("designer.remove_widget", {"path": FORM["path"], "widget": element_path(ide, rest[0])})
            time.sleep(0.3)
        elif kind in ("type_prop", "set_prop"):
            widget, name, value = rest[0], rest[1], rest[2]
            path = element_path(ide, widget)
            ide.x("designer.select", {"path": FORM["path"], "widget": path})
            time.sleep(0.15)
            # Scrolled to, if it's further down the properties.
            ide.x("designer.reveal_property", {"path": FORM["path"], "name": name})
            time.sleep(0.35)
            try:
                pos, r = locate_center(ide, f"designer.prop.{name}")
                # The value field is the right part of the row.
                pos = [r["x"] + r["w"] * 0.72, pos[1]]
            except RuntimeError:
                # Scrolled out of the panel's view: towards the panel.
                pos, r = locate_center(ide, "designer.panel.properties")
                pos = [r["x"] + r["w"] * 0.72, r["y"] + r["h"] * 0.8]
            events.append({"kind": "mouse", "space": "ide", "t": elapsed() + 0.7, "pos": pos})
            time.sleep(0.75)
            events.append({"kind": "click", "space": "ide", "t": elapsed(), "pos": pos})
            if kind == "set_prop":
                ide.x("designer.set_property", {"path": FORM["path"], "widget": path, "name": name, "value": value})
            else:
                cps = rest[3] if len(rest) > 3 else 10
                due = time.monotonic()
                for i in range(1, len(value) + 1):
                    ide.x("designer.set_property", {"path": FORM["path"], "widget": path, "name": name,
                                                     "value": json.dumps(value[:i])})
                    due += 0.05 if value[i - 1] == " " else 1 / cps
                    time.sleep(max(0.0, due - time.monotonic()))
            time.sleep(0.2)
        elif kind == "mouse":
            # The pointer to something in the IDE (a view.locate key), and a click there if
            # asked (what the click does is the next action's job).
            what, click = rest[0], (len(rest) > 1 and rest[1])
            r = ide.x("view.locate", {"what": what} if isinstance(what, str) else
                      {"line": what[0], "column": what[1], "end_column": what[2] if len(what) > 2 else what[1] + 1})
            pos = [r["x"] + r["w"] / 2, r["y"] + r["h"] / 2]
            events.append({"kind": "mouse", "space": "ide", "t": elapsed() + 0.7, "pos": pos})
            time.sleep(0.75)
            if click:
                events.append({"kind": "click", "space": "ide", "t": elapsed(), "pos": pos})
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
    FORM["path"] = getattr(ep, "FORM", None)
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
            if c == "wait_build":
                # Built off camera first (a sample's dependencies), so the build on
                # camera is quick.
                for _ in range(2400):
                    if not ide.x("build.status").get("running"):
                        break
                    time.sleep(0.5)
                continue
            if c == "copy_file":
                # A file the IDE's file.write can't carry (a font, an image): copied in.
                dst = args["to"].replace("{WORK}", work)
                os.makedirs(os.path.dirname(dst), exist_ok=True)
                shutil.copyfile(args["from"], dst)
                continue
            ide.x(c, json.loads(json.dumps(args).replace("{WORK}", work)))
        # A plain status line to start with (not the MCP server's port).
        ide.x("status.show_message", {"text": "Ready"})
        time.sleep(2.0)
        shutil.rmtree(f"{out}/frames", ignore_errors=True)
        ide.x("record.start", {"dir": f"{out}/frames", "fps": 30, "width": 1280, "height": 720})
        elapsed = lambda: ide.x("record.status")["elapsed"]
        prof = Profiler(f"{out}/ide-config", proc.pid, elapsed)
        # The app records itself by the wall clock: where the IDE's recording began on it.
        wall0 = time.time() - elapsed()
        time.sleep(1.0)
        for i, seg in enumerate(ep.SEGMENTS):
            start = elapsed()
            path, dur = audio[i]
            print(f"  {i:02d} at {start:6.1f}s ({dur:4.1f}s): {seg['say'][:60]}…", flush=True)
            run_actions(ide, seg.get("do", []), start, elapsed, work, events, out)
            # The narration finishes, then a breath before the next.
            while elapsed() - start < dur + seg.get("pause", 0.7):
                time.sleep(0.02)
            timeline.append({"start": start, "audio": path, "duration": dur, "say": seg["say"],
                             "chapter": seg.get("chapter")})
        time.sleep(1.0)
        end = elapsed()
        prof.finish(out, timeline)
        ide.x("record.stop")
        time.sleep(3.0)
    finally:
        proc.terminate()
        proc.wait()
    json.dump({"title": ep.TITLE, "part": ep.PART, "next": getattr(ep, "NEXT", ""), "end": end,
               "youtube": getattr(ep, "YOUTUBE", {}), "download": getattr(ep, "DOWNLOAD", ""),
               "window_title": getattr(ep, "WINDOW_TITLE", "PeroxIDE"),
               "voice": {"tts": a.tts, "ref": os.path.basename(a.ref) if a.ref else None},
               "segments": timeline, "events": events, "wall0": wall0,
               "app_title": getattr(ep, "APP_TITLE", None)}, open(f"{out}/timeline.json", "w"), indent=1)
    print(f"recorded {end:.0f} s into {out}", flush=True)


if __name__ == "__main__":
    main()

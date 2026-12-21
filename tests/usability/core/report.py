"""One run's record: a log of findings and steps, screenshots at checkpoints, and a JSON
summary, in the run's own folder."""
import json, os, time

KINDS = ("step", "info", "warn", "gap", "fail", "complete")


class Report:
    def __init__(self, run_dir, meta):
        self.dir = run_dir
        self.meta = dict(meta, started=time.strftime("%Y-%m-%dT%H:%M:%S"))
        self.entries = []
        self.data = {}
        self.shots = []
        self.t0 = time.time()
        os.makedirs(run_dir, exist_ok=True)
        self._log = open(os.path.join(run_dir, "log.txt"), "a", encoding="utf-8")

    def log(self, kind, msg):
        t = time.time() - self.t0
        self.entries.append({"t": round(t, 1), "kind": kind, "msg": msg})
        line = f"[{t:7.1f}s] [{kind}] {msg}"
        print(line, flush=True)
        self._log.write(line + "\n"); self._log.flush()

    def step(self, msg):
        self.log("step", msg)

    def count(self, kind):
        return sum(1 for e in self.entries if e["kind"] == kind)

    def screenshot(self, session, name):
        """The IDE's own window picture (view.screenshot: no other app, no desktop),
        saved by the IDE straight into the run's folder."""
        self.n_shots = getattr(self, "n_shots", 0) + 1
        dest = os.path.join(self.dir, f"{self.n_shots:02d}-{name}.png")
        try:
            if hasattr(session.ide, "screenshot"):
                session.ide.screenshot(dest)  # on a device, copied here
            else:
                session.ide.x("view.screenshot", {"path": dest})
        except Exception as e:
            self.log("warn", f"no screenshot {name}: {e}")
            return
        # Written with the window's next frame: a moment, or longer while it's busy.
        self.shots.append(dest)
        for _ in range(100):
            if os.path.exists(dest) and os.path.getsize(dest) > 0:
                time.sleep(0.3)
                return
            time.sleep(0.2)

    def save(self, **extra):
        self.data.update(extra)
        missing = [os.path.basename(s) for s in self.shots if not os.path.exists(s)]
        for m in missing:
            self.log("warn", f"no screenshot {m}: the IDE didn't write it")
        out = dict(self.meta, took=round(time.time() - self.t0, 1), entries=self.entries,
                   screenshots=[os.path.basename(s) for s in self.shots if os.path.exists(s)],
                   counts={k: self.count(k) for k in KINDS}, **self.data)
        with open(os.path.join(self.dir, "result.json"), "w", encoding="utf-8") as f:
            json.dump(out, f, indent=1)
        return out

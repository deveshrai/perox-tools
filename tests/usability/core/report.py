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
        self._log = open(os.path.join(run_dir, "log.txt"), "a")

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
        dest = os.path.join(self.dir, f"{len(self.shots) + 1:02d}-{name}.png")
        try:
            session.ide.x("view.screenshot", {"path": dest})
        except Exception as e:
            self.log("warn", f"no screenshot {name}: {e}")
            return
        for _ in range(50):
            if os.path.exists(dest) and os.path.getsize(dest) > 0:
                time.sleep(0.3)
                self.shots.append(dest)
                return
            time.sleep(0.2)
        self.log("warn", f"no screenshot {name}: the IDE didn't write it")

    def save(self, **extra):
        self.data.update(extra)
        out = dict(self.meta, took=round(time.time() - self.t0, 1), entries=self.entries,
                   screenshots=[os.path.basename(s) for s in self.shots],
                   counts={k: self.count(k) for k in KINDS}, **self.data)
        with open(os.path.join(self.dir, "result.json"), "w") as f:
            json.dump(out, f, indent=1)
        return out

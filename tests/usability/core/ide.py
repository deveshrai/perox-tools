"""A PeroxIDE launched for one run: its own config (made fresh from the scenario), its
own MCP port, and its own process, stopped by PID at the end. MCP is only used to read
the IDE's state (where things are, what the form and buffer hold); every edit is made
with the OS's mouse and keyboard by a driver."""
import hashlib, json, os, re, shutil, subprocess, sys, time, urllib.request


class IdeError(RuntimeError):
    pass


class Ide:
    def __init__(self, repo, run_dir, port, settings, sdk, exe=None):
        self.repo, self.port, self.sdk = repo, port, sdk
        self.exe = exe or os.path.join(repo, "target", "release", "peroxide" + (".exe" if os.name == "nt" else ""))
        self.cfg = os.path.join(run_dir, "ide-config")
        self.log_path = os.path.join(run_dir, "ide.log")
        self.token = hashlib.sha256(os.urandom(32)).hexdigest()
        self.settings = settings
        self.proc, self.sid, self.n = None, None, 0
        self.times = []

    # The process

    def start(self, pidfile):
        """Starts the IDE on a fresh config. A run left behind by an earlier one (its PID
        in `pidfile`, still this IDE) is stopped first, so runs can be repeated."""
        stop_recorded(pidfile, self.exe)
        shutil.rmtree(self.cfg, ignore_errors=True)
        os.makedirs(self.cfg)
        s = dict(self.settings)
        s["mcp"] = {"start_on_launch": True, "connect_from": "this_computer", "port": self.port,
                    "token": self.token, "max_access": "execute"}
        s.setdefault("skip_intro", True)
        with open(os.path.join(self.cfg, "settings.json"), "w") as f:
            json.dump(s, f, indent=1)
        env = dict(os.environ, PEROXIDE_NO_INTRO="1", PEROXIDE_CONFIG_DIR=self.cfg, PEROXIDE_SDK=self.sdk)
        self.log = open(self.log_path, "a", encoding="utf-8")
        self.proc = subprocess.Popen([self.exe], env=env, stdout=self.log, stderr=subprocess.STDOUT)
        with open(pidfile, "w") as f:
            json.dump({"pid": self.proc.pid, "exe": self.exe}, f)
        for _ in range(240):
            try:
                self._post({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
                    "protocolVersion": "2025-06-18", "capabilities": {},
                    "clientInfo": {"name": "perox-usability", "version": "1"}}}, 5)
                break
            except Exception:
                if self.proc.poll() is not None:
                    raise IdeError(f"the IDE exited at start ({self.proc.returncode}); see {self.log_path}")
                time.sleep(0.5)
        else:
            raise IdeError("the IDE didn't answer on MCP")
        self.check_version()
        return self

    def expected_version(self):
        """The checkout's version and build letter (the workspace Cargo.toml), `0.8.5p`."""
        text = open(os.path.join(self.repo, "Cargo.toml"), encoding="utf-8").read()
        m = re.search(r'^version = "([^"]+)"', text, re.M)
        b = re.search(r'^\[workspace\.metadata\.peroxide\][^\[]*?^build = "([^"]*)"', text, re.M | re.S)
        return (m.group(1) if m else "?") + (b.group(1) if b else "")

    def check_version(self):
        """The IDE must be the checkout's build: an older binary (a rebuild that failed
        quietly) would report fixed bugs and miss new ones."""
        got = self.x("app.info").get("version")
        want = self.expected_version()
        self.version = got
        if got != want:
            self.stop()
            raise IdeError(f"the IDE is {got}, the checkout is {want}: rebuild it "
                           f"(cargo build --release -p peroxide)")

    def stop(self):
        if self.proc and self.proc.poll() is None:
            self.proc.terminate()
            try:
                self.proc.wait(20)
            except subprocess.TimeoutExpired:
                self.proc.kill()

    @property
    def pid(self):
        return self.proc.pid

    # MCP

    def _post(self, body, timeout=120):
        req = urllib.request.Request(f"http://127.0.0.1:{self.port}/mcp", json.dumps(body).encode(), method="POST")
        req.add_header("Authorization", "Bearer " + self.token)
        req.add_header("Content-Type", "application/json")
        req.add_header("Accept", "application/json, text/event-stream")
        if self.sid:
            req.add_header("Mcp-Session-Id", self.sid)
        with urllib.request.urlopen(req, timeout=timeout) as r:
            self.sid = r.headers.get("Mcp-Session-Id") or self.sid
            d = r.read().decode()
            return json.loads(d) if d.strip() else None

    def call(self, command, args=None, timeout=120):
        """(ok, value or error text)."""
        self.n += 1
        t0 = time.time()
        try:
            r = self._post({"jsonrpc": "2.0", "id": self.n, "method": "tools/call",
                            "params": {"name": "execute", "arguments": {"command": command, "args": args or {}}}}, timeout)
        except Exception as e:
            if self.proc and self.proc.poll() is not None:
                raise IdeError(f"the IDE died (exit {self.proc.returncode}) during {command}")
            raise IdeError(f"no answer in {timeout}s to {command}: {e}")
        self.times.append((command, time.time() - t0))
        if "error" in r:
            return False, r["error"].get("message")
        res = r["result"]
        text = res["content"][0]["text"] if res.get("content") else ""
        try:
            val = json.loads(text)
        except ValueError:
            val = text
        return (not res.get("isError")), val

    def x(self, command, args=None, timeout=120):
        ok, v = self.call(command, args, timeout)
        if not ok:
            raise IdeError(f"{command}: {v}")
        return v


def stop_recorded(pidfile, exe):
    """Stops the IDE an earlier run recorded, by its exact PID, if that PID is still
    that program (a PID can be reused)."""
    try:
        rec = json.load(open(pidfile))
    except (OSError, ValueError):
        return
    pid = rec.get("pid")
    if not pid or rec.get("exe") != exe or not is_program(pid, exe):
        return
    try:
        if os.name == "nt":
            subprocess.run(["taskkill", "/PID", str(pid), "/F"], capture_output=True)
        else:
            os.kill(pid, 15)
            for _ in range(40):
                if not is_program(pid, exe):
                    break
                time.sleep(0.25)
            else:
                os.kill(pid, 9)
    except OSError:
        pass
    time.sleep(1)


def is_program(pid, exe):
    if os.name == "nt":
        out = subprocess.run(["powershell", "-NoProfile", "-Command",
                              f"(Get-Process -Id {pid} -ErrorAction SilentlyContinue).Path"],
                             capture_output=True, text=True).stdout.strip()
        return os.path.normcase(out) == os.path.normcase(exe)
    out = subprocess.run(["ps", "-p", str(pid), "-o", "comm="], capture_output=True, text=True).stdout.strip()
    return bool(out) and os.path.realpath(out) == os.path.realpath(exe)

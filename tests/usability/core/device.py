"""Files on an Android device, for a run there: the made app lives in the IDE's data
folder on the device, and the suite reads and checks its files as it does on a desktop.

`install()` routes the file calls the suite makes (open, os.path.exists/isfile/isdir,
os.listdir, os.makedirs, shutil.copy2/rmtree) through `adb shell run-as` for paths under
the app's data folder; every other path is untouched. Nothing on the device is deleted:
what the suite removes is moved into a trash folder inside the app's data."""
import base64, builtins, io, os, shlex, shutil, subprocess, time

ADB = os.environ.get("PEROX_ADB") or os.path.expanduser("~/Library/Android/sdk/platform-tools/adb")
PKG = "dev.perox.peroxide"
ROOT = f"/data/user/0/{PKG}/files"
TRASH = f"{ROOT}/.usability-trash"
SERIAL = os.environ.get("PEROX_ADB_SERIAL", "")
# A display other than the phone's own (Samsung DeX on a monitor or TV, a second
# screen): its logical id, as `dumpsys activity activities` lists it ("Display #7").
DISPLAY = os.environ.get("PEROX_ADB_DISPLAY", "")


def adb(*args, input=None, timeout=120):
    """`adb [-s serial] args…`: its stdout."""
    cmd = [ADB] + (["-s", SERIAL] if SERIAL else []) + list(args)
    r = subprocess.run(cmd, input=input, capture_output=True, text=True, timeout=timeout)
    return r.stdout


def choose_serial():
    """The device to use when none is named: one on USB before one over Wi-Fi (a serial
    with a host:port, or adb's mDNS `adb-…` name), which drops more often. "" if none."""
    out = subprocess.run([ADB, "devices"], capture_output=True, text=True, timeout=60).stdout
    ready = [l.split()[0] for l in out.splitlines()[1:] if l.strip().endswith("\tdevice")]
    usb = [s for s in ready if ":" not in s and not s.startswith("adb-")]
    return (usb or ready or [""])[0]


def choose_display():
    """The screen to use when none is named: a DeX (or other external) display that's on,
    else "" for the phone's own screen. DeX may not always be there."""
    import re
    out = adb("shell", "dumpsys", "display")
    for m in re.finditer(r'mBaseDisplayInfo=DisplayInfo\{"([^"]*)", displayId (\d+)(.*)', out):
        name, did, rest = m.group(1), m.group(2), m.group(3)
        kind = re.search(r"\btype (\w+)", rest)
        state = re.search(r"\bstate (\w+)", rest)
        if did != "0" and state and state.group(1) == "ON" and (
                "dex" in name.lower() or (kind and kind.group(1) != "INTERNAL")):
            return did
    return ""


def on_device(p):
    return isinstance(p, str) and p.startswith("/data/")


def sh(script, input=None):
    """Runs `script` as the app on the device: (exit code, stdout)."""
    out = adb("shell", "run-as", PKG, "sh", "-c", shlex.quote(f"{script}; echo __rc=$?"), input=input)
    body, _, rc = out.rpartition("__rc=")
    try:
        return int(rc.strip() or 1), body
    except ValueError:
        return 1, out


def trash(p):
    sh(f'mkdir -p {TRASH} && mv {shlex.quote(p)} "{TRASH}/$(date +%s%N)-$(basename {shlex.quote(p)})"')


def pull(device_path, local_path):
    """A file of the app's (only it can read its folder) copied to `local_path`."""
    rc, out = sh(f"base64 {shlex.quote(device_path)}")
    if rc:
        raise FileNotFoundError(device_path)
    with builtins.open(local_path, "wb") as f:
        f.write(base64.b64decode("".join(out.split())))


def push(local_path, device_path):
    with builtins.open(local_path, "rb") as f:
        data = base64.b64encode(f.read()).decode()
    rc, out = sh(f"base64 -d > {shlex.quote(device_path)}", input=data + "\n")
    if rc:
        raise OSError(f"couldn't write {device_path}: {out}")


class _DevFile(io.StringIO):
    def __init__(self, path, mode):
        self.path, self.mode, self.binary = path, mode, "b" in mode
        if "r" in mode:
            rc, out = sh(f"base64 {shlex.quote(path)}")
            if rc:
                raise FileNotFoundError(path)
            self.data = base64.b64decode("".join(out.split()))
        else:
            self.data = b""
        super().__init__("" if self.binary else self.data.decode("utf-8", "replace"))

    def read(self, *a):
        return self.data if self.binary else super().read(*a)

    def write(self, s):
        if self.binary:
            self.data += s
            return len(s)
        return super().write(s)

    def close(self):
        if not self.closed and ("w" in self.mode or "a" in self.mode):
            body = self.data if self.binary else self.getvalue().encode()
            op = ">>" if "a" in self.mode else ">"
            sh(f"base64 -d {op} {shlex.quote(self.path)}", input=base64.b64encode(body).decode() + "\n")
        super().close()

    def __enter__(self):
        return self

    def __exit__(self, *a):
        self.close()


def install():
    """Routes the suite's file calls for device paths to the device (see the module)."""
    real_open = builtins.open
    p, real = os.path, {}
    for n in ("exists", "isfile", "isdir"):
        real[n] = getattr(p, n)
    real_listdir, real_makedirs = os.listdir, os.makedirs
    real_copy2, real_rmtree = shutil.copy2, shutil.rmtree

    def dev_open(path, mode="r", *a, **k):
        if on_device(path):
            return _DevFile(path, mode)
        return real_open(path, mode, *a, **k)

    def test(flag, name):
        def f(path):
            if on_device(path):
                return sh(f"test {flag} {shlex.quote(path)}")[0] == 0
            return real[name](path)
        return f

    def listdir(path="."):
        if on_device(path):
            rc, out = sh(f"ls -A {shlex.quote(path)}")
            if rc:
                raise FileNotFoundError(path)
            return [l for l in out.splitlines() if l]
        return real_listdir(path)

    def makedirs(path, mode=0o777, exist_ok=False):
        if on_device(path):
            sh(f"mkdir -p {shlex.quote(path)}")
        else:
            real_makedirs(path, mode, exist_ok)

    def copy2(src, dst, *a, **k):
        if on_device(dst) and not on_device(src):
            push(src, dst)
            return dst
        if on_device(src) and not on_device(dst):
            pull(src, dst)
            return dst
        return real_copy2(src, dst, *a, **k)

    def rmtree(path, ignore_errors=False, *a, **k):
        if on_device(path):
            if sh(f"test -e {shlex.quote(path)}")[0] == 0:
                trash(path)
            return
        return real_rmtree(path, ignore_errors, *a, **k)

    builtins.open = dev_open
    p.exists, p.isfile, p.isdir = test("-e", "exists"), test("-f", "isfile"), test("-d", "isdir")
    os.listdir, os.makedirs = listdir, makedirs
    shutil.copy2, shutil.rmtree = copy2, rmtree


def wait(cond, timeout, every=0.5):
    t = time.time()
    while time.time() - t < timeout:
        v = cond()
        if v:
            return v
        time.sleep(every)
    return None

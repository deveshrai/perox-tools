#!/usr/bin/env python3
"""The installed PeroxIDE on an Android device makes a new app and builds it there, with
its own SDK, crates and toolchain: the Android side of release-smoke.sh (which
perox-package runs after packaging on the desktops). Run after installing the APK:

    scripts/android-smoke.py [--serial S] [--port 27894] [--template records]

Exit 0 when the app built. The device is the one on USB if none is named; the screen,
DeX when it's on, else the phone's own. Reuses the usability suite's AndroidIde."""
import argparse, os, sys, tempfile, time

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(REPO, "tests", "usability"))

from core import device  # noqa: E402
from core.ide import AndroidIde, IdeError  # noqa: E402


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--serial", default=os.environ.get("PEROX_ADB_SERIAL", ""))
    ap.add_argument("--port", type=int, default=27894)
    ap.add_argument("--template", default="records")
    ap.add_argument("--timeout", type=int, default=3600, help="seconds the build may take")
    a = ap.parse_args()
    device.SERIAL = a.serial or device.choose_serial()
    if not device.SERIAL:
        sys.exit("android-smoke: no device connected (adb devices)")
    device.DISPLAY = os.environ.get("PEROX_ADB_DISPLAY", "") or device.choose_display()
    device.install()
    run = tempfile.mkdtemp(prefix="android-smoke-")
    ide = AndroidIde(REPO, run, a.port, {}, "")
    try:
        ide.start(os.path.join(run, "ide.pid.json"))
    except IdeError as e:
        sys.exit(f"android-smoke: {e}")
    path = f"{device.ROOT}/Projects/smoke-{time.strftime('%Y%m%d-%H%M%S')}"
    ok = False
    try:
        print(f"android-smoke: {device.SERIAL}: a new `{a.template}` app at {path}")
        ide.x("project.new", {"path": path, "template": a.template})
        ide.x("build.build")
        t = time.time()
        status = {}
        while time.time() - t < a.timeout:
            time.sleep(5)
            status = ide.x("build.status")
            if not status.get("running") and status.get("last", {}).get("command") == "build":
                break
        last = status.get("last", {})
        ok = bool(last.get("success")) and not last.get("stopped")
        if ok:
            print(f"android-smoke: the app built on the device in {time.time() - t:.0f}s")
        else:
            print(f"android-smoke: the app didn't build: {status}")
            for p in (ide.x("problems.list") or [])[:10]:
                print(f"  {p.get('path', '').split('/')[-1]}:{p.get('line')}: {p.get('message', '')[:200]}")
    finally:
        ide.stop()
        # Nothing on the device is deleted: the app goes to the suite's trash folder.
        if device.sh(f"test -e {path}")[0] == 0:
            device.trash(path)
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()

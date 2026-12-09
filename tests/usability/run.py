# /// script
# requires-python = ">=3.10"
# dependencies = [
#   "pyobjc-framework-Quartz; sys_platform == 'darwin'",
#   "pyobjc-framework-Cocoa; sys_platform == 'darwin'",
#   "pyobjc-framework-ApplicationServices; sys_platform == 'darwin'",
# ]
# ///
"""PeroxIDE's usability suite: each sample app made from scratch the way a person makes
it, with real mouse and keyboard input. See README.md.

  uv run tests/usability/run.py --sample word-counter
  uv run tests/usability/run.py --sample all --scenario default --scenario small
  uv run tests/usability/run.py --sample word-counter --scenario video --keep
"""
import argparse, json, os, subprocess, sys, time, traceback

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)

from core.ide import AndroidIde, Ide  # noqa: E402
from core.report import Report  # noqa: E402
from core.session import Session  # noqa: E402
from core import app as flow  # noqa: E402
from drivers import base  # noqa: E402

# The samples, in the order they're made (simplest first).
SAMPLES = ["word-counter", "barista", "nutrition-tracker", "expense-tracker", "stock-viewer",
           "weather-dashboard", "graphing-calculator", "js-pad", "stock-dashboard",
           "ai-assistant", "nozzle-designer", "pop-stencil", "point-cloud", "time-invoices", "team-kanban", "notes-vault", "music-player", "iot-dashboard", "photo-organizer", "track-explorer"]


def platform():
    return {"darwin": "mac", "win32": "windows"}.get(sys.platform, "linux")


def default_root():
    if sys.platform == "darwin":
        return os.path.expanduser("~/Library/Caches/perox-usability")
    if sys.platform == "win32":
        # Not under AppData: the Microsoft Store's Python writes there into its own
        # private copy, which the IDE (an ordinary program) never sees.
        return os.path.join(os.path.expanduser("~"), ".perox-usability")
    return os.path.expanduser("~/.cache/perox-usability")


def slintdump(path):
    if not os.path.exists(path):
        subprocess.run(["cargo", "build", "-q", "--release", "-p", "perox-slintdump"], cwd=REPO, check=True)
    return path


def main():
    # Findings can hold any character (a minus sign, a degree): never a crash on a console
    # whose code page lacks it (Windows).
    for stream in (sys.stdout, sys.stderr):
        try:
            stream.reconfigure(encoding="utf-8", errors="replace")
        except (AttributeError, ValueError):
            pass
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--sample", action="append", help="a sample under examples/ (repeatable), or all")
    ap.add_argument("--scenario", action="append", help="from scenarios.json (repeatable); default: default")
    ap.add_argument("--repeat", type=int, default=1, help="runs of each sample in each scenario")
    ap.add_argument("--pace", choices=["test", "video"], help="overrides the scenario's")
    ap.add_argument("--keep", action="store_true", help="leave the last IDE open")
    ap.add_argument("--root", default=default_root(), help="work folders, results, the IDE's pid")
    ap.add_argument("--port", type=int, default=27895, help="the test IDE's MCP port")
    ap.add_argument("--sdk", default=os.path.join(REPO, "crates"), help="PEROXIDE_SDK for new apps")
    ap.add_argument("--exe", help="the IDE (default: target/release/peroxide)")
    ap.add_argument("--list", action="store_true", help="list samples and scenarios")
    ap.add_argument("--android", metavar="SERIAL", nargs="?", const="",
                    help="run on an Android device over adb (its serial, or the only one connected)")
    ap.add_argument("--android-display", metavar="ID",
                    help="on Android: the display to use (DeX: its id in `dumpsys activity activities`)")
    ap.add_argument("--from", dest="start", choices=flow.STAGES,
                    help="start at this stage; the ones before it are copied from the sample")
    ap.add_argument("--to", dest="stop", choices=flow.STAGES, help="stop after this stage")
    ap.add_argument("--type-lines", type=int,
                    help="type this many lines of each Rust file key by key, paste the rest")
    a = ap.parse_args()
    if a.type_lines:
        from core.code import CodeTyper
        CodeTyper.TYPE_LINES = a.type_lines

    scenarios = json.load(open(os.path.join(HERE, "scenarios.json"), encoding="utf-8"))
    scenarios.pop("_doc", None)
    if a.list:
        print("samples:", ", ".join(SAMPLES))
        for k, v in scenarios.items():
            print(f"scenario {k}: {json.dumps(v)}")
        return 0
    samples = SAMPLES if not a.sample or a.sample == ["all"] else a.sample
    for name in a.scenario or ["default"]:
        if name not in scenarios:
            raise SystemExit(f"no scenario {name!r} (see --list)")

    plat = platform()
    android = a.android is not None
    if android:
        os.environ["PEROX_ADB_SERIAL"] = a.android or os.environ.get("PEROX_ADB_SERIAL", "")
        if a.android_display:
            os.environ["PEROX_ADB_DISPLAY"] = a.android_display
        from core import device
        device.SERIAL = os.environ["PEROX_ADB_SERIAL"] or device.choose_serial()
        os.environ["PEROX_ADB_SERIAL"] = device.SERIAL
        device.DISPLAY = os.environ.get("PEROX_ADB_DISPLAY", "") or device.choose_display()
        os.environ["PEROX_ADB_DISPLAY"] = device.DISPLAY
        print(f"android: device {device.SERIAL or '(none)'}, "
              f"{'display ' + device.DISPLAY if device.DISPLAY else 'its own screen'}")
        device.install()
        plat = "android"
    driver = base.get(plat)
    dump = slintdump(os.path.join(REPO, "target", "release", "slintdump" + (".exe" if os.name == "nt" else "")))
    pidfile = os.path.join(a.root, "ide.pid.json")
    os.makedirs(a.root, exist_ok=True)
    summary = []
    total = len(a.scenario or ["default"]) * len(samples) * a.repeat
    n = 0
    for scen_name in a.scenario or ["default"]:
        scen = dict(scenarios[scen_name], **{"from": a.start, "to": a.stop})
        pace = a.pace or scen.get("pace", "test")
        work = os.path.join(a.root, "work", scen_name)
        if android:
            from core import device
            work = f"{device.ROOT}/usability/work/{scen_name}"
        os.makedirs(work, exist_ok=True)
        for sample in samples:
            for rep in range(a.repeat):
                n += 1
                stamp = time.strftime("%Y%m%d-%H%M%S")
                run_dir = os.path.join(a.root, "results", plat, scen_name, sample, stamp)
                report = Report(run_dir, {"platform": plat, "scenario": scen_name, "sample": sample,
                                          "repeat": rep + 1, "pace": pace, "scenario_spec": scen})
                print(f"\n=== {n}/{total}: {sample} in {scen_name} ({pace}) -> {run_dir}", flush=True)
                settings = {"theme": scen.get("theme", "system"), "new_app_folder": work, "skip_intro": True}
                if scen.get("zoom"):
                    settings["zoom"] = scen["zoom"]
                if android:
                    # Keys come from a keyboard here (adb's): the on-screen one stays down,
                    # as for a person with a keyboard attached.
                    settings["android"] = {"on_screen_keyboard": "off"}
                ide = (AndroidIde if android else Ide)(REPO, run_dir, a.port, settings, a.sdk, a.exe)
                status = "error"
                try:
                    ide.start(pidfile)
                    report.log("info", f"PeroxIDE {ide.version}")
                    driver.zoom = scen.get("zoom") or 1.0
                    driver.attach(ide.pid)
                    s = Session(ide, driver, report, pace)
                    driver.session = s
                    flow.run_sample(s, REPO, dump, sample, scen, work)
                    status = "fail" if report.count("fail") else "pass"
                except KeyboardInterrupt:
                    report.log("fail", "interrupted")
                    driver.release_mods()
                    raise
                except Exception as e:
                    report.log("fail", f"stopped: {e}")
                    # What led there, and what's in front (a native dialog the IDE
                    # opened shows as the system's panel service).
                    try:
                        report.log("info", "last inputs: " + " | ".join(s.history))
                    except Exception:
                        pass
                    if hasattr(driver, "who_is_front"):
                        try:
                            report.log("info", driver.who_is_front())
                        except Exception:
                            pass
                    try:
                        report.screenshot(s, "stopped")
                    except Exception:
                        pass
                    # The open file as the editor has it (unsaved edits too): the IDE
                    # is closed after the run, and a form that stopped compiling is
                    # read from this.
                    try:
                        path = s.x("editor.cursor", {})["path"]
                        text = s.x("file.read", {"path": path})["text"]
                        with open(os.path.join(report.dir, "stopped-buffer.txt"), "w", encoding="utf-8") as f:
                            f.write(f"{path}\n{text}")
                        report.log("info", f"the open file ({path}) is in stopped-buffer.txt")
                    except Exception:
                        pass
                    report.data["traceback"] = traceback.format_exc()
                    driver.release_mods()
                finally:
                    out = report.save(status=status)
                    last = n == total
                    if not (a.keep and last):
                        ide.stop()
                summary.append((sample, scen_name, rep + 1, status, out["counts"], out["took"], run_dir))

    print("\n=== summary")
    for sample, scen, rep, status, counts, took, d in summary:
        print(f"{status:5} {sample:20} {scen:10} #{rep}  fail {counts['fail']}  gap {counts['gap']}  "
              f"complete {counts['complete']}  warn {counts['warn']}  {took:.0f}s  {d}")
    return 0 if all(s[3] == "pass" for s in summary) else 1


if __name__ == "__main__":
    sys.exit(main())

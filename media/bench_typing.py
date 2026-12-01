"""How fast the recording IDE takes keystrokes, with and without recording: starts its
own PeroxIDE (port 27895, as record.py does), makes a console app, and times
`editor.type` round trips. Tells whether recording slows the IDE down.

    python bench_typing.py OUT
"""
import os, statistics, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from record import start_ide  # noqa: E402


def main():
    out = os.path.abspath(sys.argv[1])
    os.makedirs(out, exist_ok=True)
    work = "/Users/Shared/rust-from-zero/bench" if sys.platform == "darwin" else "/tmp/rust-from-zero/bench"
    import shutil
    shutil.rmtree(work, ignore_errors=True)
    proc, ide = start_ide(out)
    try:
        ide.x("view.zoom", {"factor": 1.15})
        ide.x("project.new", {"path": work, "template": "console"})
        # As in an episode: inside main, a line of real code, rust-analyzer running.
        ide.x("editor.goto_line", {"line": 2, "column": 999})
        time.sleep(15)
        line = '\nprintln!("The kitchen is {} metres wide.", 4.0);'

        def bench(label, n=None):
            ts = []
            for ch in line * 2:
                t = time.monotonic()
                ide.x("editor.type", {"text": ch})
                ts.append(time.monotonic() - t)
            n = len(ts)
            print(f"{label:28s} median {statistics.median(ts) * 1000:6.1f} ms   p90 {sorted(ts)[int(n * 0.9)] * 1000:6.1f} ms", flush=True)

        bench("not recording")
        # As in an episode: a shell in the terminal panel, then Problems in front.
        ide.x("terminal.run", {"command": "PS1='MyComputer \\$ '; PROMPT='MyComputer %# '; clear"})
        ide.x("view.show", {"panel": "problems"})
        time.sleep(2)
        bench("with a terminal")
        ide.x("record.start", {"dir": f"{out}/frames", "fps": 30, "width": 1280, "height": 720})
        time.sleep(1)
        bench("recording 30 fps")
        st = ide.x("record.status")
        ide.x("record.stop")
        print("record.status:", st, flush=True)
        bench("after recording")
    finally:
        proc.terminate()
        proc.wait()
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    main()

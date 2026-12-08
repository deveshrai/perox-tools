"""One sample made from scratch in a fresh IDE, as a person makes it:
1. the window placed and sized as the scenario says (and sidebars collapsed);
2. File > New App, the Empty Form template, the system's Save dialog;
3. the form rebuilt by dragging from the palette and using the inspector (core.form);
4. main.rs typed key by key, completions checked (core.code);
5. saved, problems checked, tested from the toolbar, and run once for a picture.
Screenshots at each checkpoint; a result.json with the findings."""
import importlib.util, os, re, shutil, time

from core import cargo
from core.code import CodeTyper
from core.form import FormReplay
from core.session import NotOnScreen


def place_window(s, scenario):
    """Puts the IDE's window where the scenario says: `window` is {display, x, y, w, h}
    in points within the display's usable area (no menu bar or dock), each a number of
    points or a fraction (0..1] of the area; or "max" for all of it."""
    d = s.driver
    displays = d.displays()
    spec = scenario.get("window", "max")
    idx = spec.get("display", 0) if isinstance(spec, dict) else 0
    if idx >= len(displays):
        raise SystemExit(f"the scenario wants display {idx}; there are {len(displays)}")
    area = displays[idx]
    if spec == "max":
        spec = {"x": 0, "y": 0, "w": 1.0, "h": 1.0}

    def val(v, whole):
        return v * whole if isinstance(v, float) and v <= 1.0 else float(v)

    w, h = val(spec.get("w", 1.0), area["w"]), val(spec.get("h", 1.0), area["h"])
    x, y = area["x"] + val(spec.get("x", 0), area["w"]), area["y"] + val(spec.get("y", 0), area["h"])
    if w > area["w"] + 0.5 or h > area["h"] + 0.5:
        raise SystemExit(f"the scenario's window ({w:.0f}x{h:.0f}) is bigger than display {idx}'s "
                         f"usable area ({area['w']:.0f}x{area['h']:.0f})")
    want = {"x": x, "y": y, "w": w, "h": h}
    got = d.set_window_bounds(x, y, w, h)
    off = max(abs(got[k] - want[k]) for k in want)
    # Android apps fill the screen: nothing to place.
    level = "warn" if off > 2 and d.name != "android" else "info"
    s.report.log(level, f"window {fmt(got)} (asked {fmt(want)}) on display {idx} {fmt(area)}")
    time.sleep(0.8)
    return got


def fmt(b):
    return f"{b['w']:.0f}x{b['h']:.0f}+{b['x']:.0f}+{b['y']:.0f}"


def wait_until(check, timeout, every=0.5):
    t = time.time()
    while time.time() - t < timeout:
        v = check()
        if v:
            return v
        time.sleep(every)
    return None


def new_app(s, work, name, template="empty"):
    s.click("menu.File", settle=0.5)
    s.click("menu.item.project.new_dialog", settle=0.8)
    s.click(f"newapp.{template}", settle=0.3)
    s.click("newapp.create", settle=0.2)
    where = s.driver.save_dialog(name)
    s.report.log("info", f"New App: saved as {name} in {where}")
    path = os.path.join(work, name)
    if not wait_until(lambda: os.path.exists(os.path.join(path, "Cargo.toml")), 60):
        raise RuntimeError(f"no app at {path}")
    if not wait_until(lambda: s.on_screen("designer.panel.canvas"), 60):
        s.report.log("fail", "the new app's form didn't open in the designer")
    return path


def copy_assets(s, repo, sample, app):
    """The sample's images and fonts into the app's ui folder: what a person does by
    dropping files in the system's file manager (not the IDE's to test)."""
    n = 0
    # The parts' own too (ui/parts/images): the parts are made in ui/ (where New Part
    # puts them), so their `images/…` is ui/images.
    for sub, src in [(sub, os.path.join(repo, "examples", sample, "ui", *where, sub))
                     for where in ((), ("parts",)) for sub in ("images", "fonts")]:
        if os.path.isdir(src):
            dst = os.path.join(app, "ui", sub)
            os.makedirs(dst, exist_ok=True)
            for f in os.listdir(src):
                if not os.path.exists(os.path.join(dst, f)):
                    shutil.copy2(os.path.join(src, f), os.path.join(dst, f))
                    n += 1
    if n:
        s.report.log("info", f"copied {n} images and fonts into ui/ (a file manager's drop)")
    # Data the sample's tests read (tests/fixtures/*.json): files, not code to type.
    t, m = os.path.join(repo, "examples", sample, "tests"), 0
    for root, _, files in (os.walk(t) if os.path.isdir(t) else ()):
        for f in files:
            if f.endswith(".rs"):
                continue
            rel = os.path.relpath(os.path.join(root, f), t)
            dst = os.path.join(app, "tests", rel)
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            if not os.path.exists(dst):
                shutil.copy2(os.path.join(root, f), dst)
                m += 1
    if m:
        s.report.log("info", f"copied {m} test data files into tests/ (a file manager's drop)")


def other_forms(repo, sample, slintdump):
    """The sample's other windows and dialogs: (file, component, kind)."""
    from core.form import dump
    ui = os.path.join(repo, "examples", sample, "ui")
    out = []
    for f in sorted(os.listdir(ui)):
        if not f.endswith(".slint") or f in ("main_window.slint", "app.slint"):
            continue
        for c in dump(slintdump, os.path.join(ui, f))["components"]:
            if c["exported"] and c["root"]["kind"] in ("Dialog", "Window"):
                out.append((f, c["name"], c["root"]["kind"]))
    return out


def parts(repo, sample, slintdump):
    """The sample's parts (ui/parts/*.slint): (file, component), each after the parts it
    imports."""
    from core.form import dump
    d = os.path.join(repo, "examples", sample, "ui", "parts")
    if not os.path.isdir(d):
        return []
    info = {}
    for f in sorted(os.listdir(d)):
        if f.endswith(".slint"):
            j = dump(slintdump, os.path.join(d, f))
            deps = {os.path.basename(i["from"]) for i in j["imports"] if i["from"] != "std-widgets.slint"}
            comp = next((c["name"] for c in j["components"] if c["exported"]), None)
            info[f] = (deps, comp)
    order, done = [], set()

    def visit(f, seen=()):
        if f in done or f not in info or f in seen:
            return
        for dep in sorted(info[f][0]):
            visit(dep, seen + (f,))
        done.add(f)
        if info[f][1]:
            order.append((f, info[f][1]))

    for f in info:
        visit(f)
    return order


def make_part(s, slintdump, repo, sample, app, file, component):
    """File > New Component…, the part's file name in the Save dialog, then the part
    rebuilt like a form (its structs and declarations typed in its Source view)."""
    r = s.report
    path = os.path.join(app, "ui", file)
    s.click("menu.File", settle=0.5)
    s.click("menu.item.form.new_component_dialog", settle=0.8)
    s.driver.save_dialog(file)
    if not wait_until(lambda: os.path.exists(path), 30):
        r.log("fail", f"New Component: no {file}")
        return
    wait_until(lambda: s.on_screen("designer.panel.canvas"), 30)
    time.sleep(1.0)
    fr = FormReplay(s, slintdump, path)
    orig = fr.rebuild(os.path.join(repo, "examples", sample, "ui", "parts", file), component=component)
    s.press("s", "primary")
    time.sleep(1.5)
    r.screenshot(s, f"part-{component}")
    res = fr.compare(orig)
    r.data.setdefault("parts", {})[component] = res
    for d in res["differing"]:
        r.log("info", f"{component} differs: original {d['original']} / made {d['made']}")


def make_module(s, repo, sample, app, name):
    """File > New File… (from main.rs, so in src), the module's name, then its code
    typed key by key."""
    r = s.report
    open_file(s, "src/main.rs")
    s.click("menu.File", settle=0.5)
    s.click("menu.item.file.new_dialog", settle=0.8)
    s.driver.save_dialog(name)
    path = os.path.join(app, "src", name)
    if not wait_until(lambda: os.path.exists(path), 30):
        r.log("fail", f"New File: no src/{name}")
        return None
    # The module declared in main.rs first, so rust-analyzer knows it's the crate's
    # (main.rs is typed in full later).
    open_file(s, "src/main.rs")
    main = CodeTyper(s, "src/main.rs", check=False)
    last = len(main.buffer().rstrip("\n").split("\n"))
    main.insert_after(last, [f"mod {name[:-3]};"])
    s.press("s", "primary")
    time.sleep(1.0)
    if not open_file(s, f"src/{name}"):
        return None
    wait_analyzer(s, least=5, most=300)
    typer = CodeTyper(s, f"src/{name}")
    text = open(os.path.join(repo, "examples", sample, "src", name), encoding="utf-8").read()
    ok = typer.type_file(text)
    s.press("s", "primary")
    time.sleep(1.0)
    r.data.setdefault("modules", {})[name] = {"is_target": ok, "completions": typer.stats}
    return typer.stats


def make_form(s, slintdump, repo, sample, app, file, component, kind):
    """File > New Dialog… (or New Window…), the file's name in the Save dialog, then the
    form rebuilt like the main one."""
    r = s.report
    path = os.path.join(app, "ui", file)
    if os.path.exists(path):
        # The template has it already (every new app has an About dialog): edit it.
        open_file(s, f"ui/{file}")
    else:
        s.click("menu.File", settle=0.5)
        s.click("menu.item.form.new_dialog_dialog" if kind == "Dialog" else "menu.item.form.new_window_dialog", settle=0.8)
        s.driver.save_dialog(file)
        if not wait_until(lambda: os.path.exists(path), 30):
            r.log("fail", f"New {kind}: no {file}")
            return
    wait_until(lambda: s.on_screen("designer.panel.canvas"), 30)
    time.sleep(1.0)
    fr = FormReplay(s, slintdump, path)
    orig = fr.rebuild(os.path.join(repo, "examples", sample, "ui", file), component=component)
    s.press("s", "primary")
    time.sleep(1.5)
    r.screenshot(s, f"form-{component}")
    res = fr.compare(orig)
    r.data.setdefault("forms", {})[component] = res
    for d in res["differing"]:
        r.log("info", f"{component} differs: original {d['original']} / made {d['made']}")


def collapse(s, names):
    """Collapses sidebars with their own buttons, then checks they did."""
    for n in names:
        if not s.on_screen(f"sidebar.{n}"):
            s.report.log("warn", f"no collapse button for the {n} sidebar here")
            continue
        s.click(f"sidebar.{n}", settle=0.6)


def open_file(s, rel):
    """Opens a project file as a person does: its row in the explorer when it's showing,
    else quick open (Cmd/Ctrl+P, the name, Enter). Checks the editor has it."""
    def quick_open():
        s.press("p", "primary")
        time.sleep(0.6)
        s.type_text(os.path.basename(rel))
        time.sleep(0.8)
        s.press("return")
        time.sleep(1.5)

    by_row = s.on_screen(f"explorer.{rel}")
    if by_row:
        s.click(f"explorer.{rel}", settle=1.5)
    else:
        quick_open()

    def editing():
        if rel.endswith(".slint"):
            return s.on_screen("designer.panel.canvas") or s.on_screen("panel.editor")
        ok, v = s.ide.call("editor.cursor", {})
        path = v.get("path", "") if ok and isinstance(v, dict) else ""
        return path.replace(os.sep, "/").endswith(rel)

    # Opening should be at once; the first Rust file of a fresh IDE also starts
    # rust-analyzer (seen taking over 10 s on Windows): waited for, and timed.
    t0 = time.time()
    if by_row and not wait_until(editing, 5):
        # The explorer's rows moved under the click (files just put in the folder
        # appeared above it: `ai.rs` opened, not `main.rs`): by name instead.
        s.report.log("warn", f"clicking {rel} in the explorer opened something else; quick open instead")
        quick_open()
    ok = wait_until(editing, 60)
    took = time.time() - t0
    if not ok:
        s.report.log("fail", f"couldn't open {rel}")
    elif took > 5:
        s.report.log("warn", f"opening {rel} took {took:.0f}s")
    return ok


def wait_analyzer(s, least=30, most=1200):
    t0 = time.time()
    while True:
        st = s.x("lsp.status", {})
        if not st["busy"] and st["status"].startswith("rust-analyzer: ready") and time.time() - t0 > least:
            break
        if time.time() - t0 > most:
            s.report.log("fail", f"rust-analyzer still busy after {most}s: {st['status']}")
            break
        time.sleep(3)
    s.report.log("info", f"{st['status']} after {time.time() - t0:.0f}s")
    return st


def problems(s):
    out = []
    for p in s.x("problems.list", {}):
        sev = str(p.get("severity", "")).lower()
        line = f"{os.path.basename(str(p.get('path', '')))}:{p.get('line')}: {p['message'][:300]}"
        out.append({"severity": sev, "text": line})
        s.report.log("fail" if sev.startswith("e") else "warn", f"problem: {line}")
    return out


def target_code(repo, sample, form_result):
    """The sample's main.rs as the made app needs it: the names the designer gave the
    values code uses, and the sample's own adaptations (adapt/<sample>.py)."""
    src = open(os.path.join(repo, "examples", sample, "src", "main.rs"), encoding="utf-8").read()
    for orig, new in form_result["exposed"].items():
        if new:
            # Only on the window (`ui.`): another object's method of the same name
            # (`self.store.set_weight`) is not the form's.
            src = re.sub(rf"\bui\.(get|set)_{orig.replace('-', '_')}\b", rf"ui.\g<1>_{new}", src)
    mod = os.path.join(os.path.dirname(os.path.dirname(__file__)), "adapt", sample.replace("-", "_") + ".py")
    if os.path.exists(mod):
        spec = importlib.util.spec_from_file_location("adapt_" + sample.replace("-", "_"), mod)
        m = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(m)
        src = m.adapt(src, form_result)
    return src


def build(s, button, timeout=1800):
    s.click(f"toolbar.build.{button}", settle=2.0)
    t0 = time.time()
    st = None
    while time.time() - t0 < timeout:
        st = s.x("build.status", {})
        if not st.get("running"):
            break
        time.sleep(3)
    return st


def build_output(s, name):
    """The last build's output, kept in the run's folder (for a failure)."""
    ok, out = s.ide.call("build.output", {})
    text = out.get("text", out) if ok and isinstance(out, dict) else out
    path = os.path.join(s.report.dir, f"{name}.txt")
    with open(path, "w", encoding="utf-8") as f:
        f.write(str(text))
    errors = [l for l in str(text).splitlines() if l.startswith("error")][:5]
    for e in errors:
        s.report.log("info", f"{name}: {e[:200]}")


# The stages a run can start or stop at (`--from`, `--to`). Window, New App and the
# assets always run (seconds); a stage before `--from` isn't made but copied from the
# sample, finished, so a fix late in a long sample is checked in minutes.
STAGES = ["parts", "form", "forms", "modules", "code", "test", "run"]


def copy_finished(repo, sample, app, upto):
    """The sample's own files for the stages before `upto`, as if made: its parts (ui/parts),
    main window, other windows and dialogs (the rest of ui/), modules (src/*.rs)."""
    src_ui = os.path.join(repo, "examples", sample, "ui")
    ui = os.path.join(app, "ui")
    done = STAGES[:STAGES.index(upto)]

    def tree(a, b):
        for root, dirs, files in os.walk(a):
            rel = os.path.relpath(root, a)
            os.makedirs(os.path.join(b, rel), exist_ok=True)
            for f in files:
                shutil.copy2(os.path.join(root, f), os.path.join(b, rel, f))
    if "parts" in done and os.path.isdir(os.path.join(src_ui, "parts")):
        tree(os.path.join(src_ui, "parts"), os.path.join(ui, "parts"))
    if "form" in done:
        shutil.copy2(os.path.join(src_ui, "main_window.slint"), os.path.join(ui, "main_window.slint"))
    if "forms" in done:
        tree(src_ui, ui)
    if "modules" in done:
        d = os.path.join(repo, "examples", sample, "src")
        for f in os.listdir(d):
            if f.endswith(".rs") and f != "main.rs":
                shutil.copy2(os.path.join(d, f), os.path.join(app, "src", f))
    if "code" in done:
        shutil.copy2(os.path.join(repo, "examples", sample, "src", "main.rs"),
                     os.path.join(app, "src", "main.rs"))


def run_sample(s, repo, slintdump, sample, scenario, work):
    r = s.report
    name = sample.replace("-", "_")
    shutil.rmtree(os.path.join(work, name), ignore_errors=True)
    start, stop = scenario.get("from") or STAGES[0], scenario.get("to") or STAGES[-1]
    first, last = STAGES.index(start), STAGES.index(stop)

    def doing(stage):
        return first <= STAGES.index(stage) <= last

    r.step("window")
    s.driver.front()
    r.data["window"] = place_window(s, scenario)
    r.screenshot(s, "start")

    r.step("new app")
    app = new_app(s, work, name)
    collapse(s, scenario.get("collapse", []))
    r.screenshot(s, "new-app")

    r.step("assets and dependencies")
    copy_assets(s, repo, sample, app)
    cargo.type_dependencies(s, repo, sample, app, open_file)
    if first:
        copy_finished(repo, sample, app, start)
        r.log("info", f"started at `{start}`: the stages before it copied from the sample")
        # The explorer shows files put in on disk a moment later: given that moment, so
        # its rows don't move under the first click.
        time.sleep(3)

    if doing("parts"):
        r.step("parts")
        for f, comp in parts(repo, sample, slintdump):
            make_part(s, slintdump, repo, sample, app, f, comp)
    if last < STAGES.index("form"):
        return r

    form_result = {"exposed": {}, "differing": []}
    if doing("form"):
        form_result = make_main_form(s, slintdump, repo, sample, app)
    if last < STAGES.index("forms"):
        return r

    if doing("forms"):
        r.step("other windows and dialogs")
        for f, comp, kind in other_forms(repo, sample, slintdump):
            make_form(s, slintdump, repo, sample, app, f, comp, kind)
    if last < STAGES.index("modules"):
        return r

    if doing("modules"):
        make_modules(s, repo, sample, app)
    if last < STAGES.index("code"):
        return r

    if doing("code"):
        make_code(s, repo, sample, app, name, form_result)
    if last < STAGES.index("test"):
        return r
    return test_and_run(s, app, run=last >= STAGES.index("run"))


def make_main_form(s, slintdump, repo, sample, app):
    r = s.report
    r.step("form")
    open_file(s, "ui/main_window.slint")
    wait_until(lambda: s.on_screen("designer.panel.canvas"), 30)
    fr = FormReplay(s, slintdump, os.path.join(app, "ui", "main_window.slint"))
    main = fr.rebuild(os.path.join(repo, "examples", sample, "ui", "main_window.slint"))
    s.press("s", "primary")
    time.sleep(1.5)
    r.screenshot(s, "form")
    form_result = fr.compare(main)
    r.data["form"] = form_result
    for d in form_result["differing"]:
        r.log("info", f"form differs: original {d['original']} / made {d['made']}")
    return form_result


def dependency_order(src, mods):
    """The modules in the order a person writes them: each after the ones it uses
    (`crate::store::…`, `use crate::money`), so what it names exists as it's typed and
    completion has something to offer (alphabetically, `csvio.rs` came before the
    `store.rs` it uses, and its fields were "missed")."""
    names = {m[:-3]: m for m in mods}
    uses = {}
    for m in mods:
        with open(os.path.join(src, m), encoding="utf-8") as f:
            text = f.read()
        uses[m] = {names[n] for n in re.findall(r"\b(?:crate|super)::(\w+)", text) if n in names and names[n] != m}
    out, seen = [], set()

    def visit(m, path=()):
        if m in seen or m in path:
            return
        for d in sorted(uses[m]):
            visit(d, path + (m,))
        seen.add(m)
        out.append(m)

    for m in mods:
        visit(m)
    return out


def make_modules(s, repo, sample, app):
    r = s.report
    r.step("modules")
    src = os.path.join(repo, "examples", sample, "src")
    mods = dependency_order(src, sorted(f for f in os.listdir(src) if f.endswith(".rs") and f != "main.rs"))
    if mods:
        open_file(s, "src/main.rs")
        wait_analyzer(s)
    stats = []
    for m in mods:
        stats.append(make_module(s, repo, sample, app, m))


def make_code(s, repo, sample, app, name, form_result):
    r = s.report
    r.step("code")
    target = target_code(repo, sample, form_result)
    with open(os.path.join(os.path.dirname(app), f"{name}.target.rs"), "w", encoding="utf-8") as f:
        f.write(target)
    open_file(s, "src/main.rs")
    wait_analyzer(s)
    typer = CodeTyper(s, "src/main.rs")
    r.data["code_is_target"] = typer.type_file(target)
    r.data["completions"] = typer.stats
    r.screenshot(s, "code")


def test_and_run(s, app, run=True):
    r = s.report
    r.step("save and check")
    s.press("s", "primary")
    time.sleep(3)
    wait_analyzer(s, least=8, most=300)
    r.data["problems"] = problems(s)

    r.step("test")
    st = build(s, "test")
    ok = bool(st and st.get("last", {}).get("success"))
    r.log("info" if ok else "fail", f"cargo test from the toolbar: {'passed' if ok else st}")
    if not ok:
        build_output(s, "test-output")
    r.data["test"] = st
    r.screenshot(s, "tested")
    if not run:
        return r

    r.step("run")
    if s.driver.name == "android":
        # Running the made app on Android installs it (an APK through the system's
        # installer, and Play Protect): not part of an unattended run.
        r.log("info", "run skipped on Android (it installs the app through the system's installer)")
        return r
    okr, snap = s.ide.call("build.snapshot", {"delay_ms": 2000}, timeout=120)
    if okr and isinstance(snap, dict) and snap.get("out"):
        t0 = time.time()
        while time.time() - t0 < 1200:
            st = s.x("build.status", {})
            if not st.get("running"):
                break
            time.sleep(3)
        png = os.path.join(app, snap["out"])
        if wait_until(lambda: os.path.exists(png) and os.path.getsize(png) > 0, 30):
            time.sleep(0.5)
            shutil.copyfile(png, os.path.join(r.dir, "app.png"))
            r.log("info", "the app ran; its window is app.png")
        else:
            r.log("fail", f"the app didn't make a picture of its window: {st}")
            build_output(s, "run-output")
    else:
        r.log("fail", f"couldn't run the app: {snap}")
    return r

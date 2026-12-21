"""The sample's dependencies typed into the made app's Cargo.toml, as a person adds them:
new lines under each section (the section added at the end when the app has none), and
features the sample turns on for perox-ui added to its line. The samples' `workspace =
true` entries are written out with the workspace's version and features."""
import os, re, time

try:
    import tomllib
except ImportError:  # Python < 3.11
    tomllib = None

from core.code import CodeTyper

# What every new app already has (its own way: the SDK's paths, the pinned Slint).
KNOWN = {"perox-ui", "slint", "perox-slint"}


def toml_value(v):
    if isinstance(v, bool):
        return "true" if v else "false"
    if isinstance(v, str):
        return '"' + v.replace("\\", "\\\\").replace('"', '\\"') + '"'
    if isinstance(v, list):
        return "[" + ", ".join(toml_value(x) for x in v) + "]"
    if isinstance(v, dict):
        return "{ " + ", ".join(f"{k} = {toml_value(x)}" for k, x in v.items()) + " }"
    return str(v)


def resolve(name, spec, workspace):
    """A dependency as a standalone app writes it."""
    if isinstance(spec, dict) and spec.get("workspace"):
        base = workspace.get(name, {})
        base = {"version": base} if isinstance(base, str) else dict(base)
        merged = dict(base)
        for k, v in spec.items():
            if k == "workspace":
                continue
            if k == "features":
                merged["features"] = list(dict.fromkeys(list(base.get("features", [])) + list(v)))
            else:
                merged[k] = v
        spec = merged
    if isinstance(spec, dict) and list(spec) == ["version"]:
        spec = spec["version"]
    return f"{name} = {toml_value(spec)}"


def sections(doc):
    """(section name, {dep: spec}) for each dependency table, target ones included."""
    out = []
    for key in ("dependencies", "dev-dependencies", "build-dependencies"):
        if key in doc:
            out.append((key, doc[key]))
    for target, t in doc.get("target", {}).items():
        for key in ("dependencies", "dev-dependencies"):
            if key in t:
                out.append((f"target.{quote_target(target)}.{key}", t[key]))
    return out


def quote_target(t):
    return f"'{t}'" if not re.match(r"^[A-Za-z0-9_-]+$", t) else t


def plan(repo, sample, app):
    if tomllib is None:
        return [], {}
    root = tomllib.load(open(os.path.join(repo, "Cargo.toml"), "rb"))
    workspace = root.get("workspace", {}).get("dependencies", {})
    want = tomllib.load(open(os.path.join(repo, "examples", sample, "Cargo.toml"), "rb"))
    have = tomllib.load(open(os.path.join(app, "Cargo.toml"), "rb"))
    have_secs = dict(sections(have))
    adds = []
    for sec, deps in sections(want):
        if sec == "build-dependencies":
            continue
        lines = [resolve(n, s, workspace) for n, s in deps.items()
                 if n not in KNOWN and n not in have_secs.get(sec, {})]
        if lines:
            adds.append((sec, lines))
    # perox-ui's features.
    pu = want.get("dependencies", {}).get("perox-ui", {})
    features = pu.get("features", []) if isinstance(pu, dict) else []
    return adds, {"perox-ui": features}


def type_dependencies(s, repo, sample, app, open_file):
    adds, extra = plan(repo, sample, app)
    if not adds and not extra.get("perox-ui"):
        return
    r = s.report
    open_file(s, "Cargo.toml")
    typer = CodeTyper(s, "Cargo.toml", check=False)
    if extra.get("perox-ui"):
        lines = typer.buffer().split("\n")
        n = next((i for i, l in enumerate(lines) if l.startswith("perox-ui")), None)
        if n is not None and "features" not in lines[n]:
            typer.goto(n + 1)
            s.press("end")
            # Before the inline table's closing ` }`.
            s.press("left")
            s.press("left")
            typer.type_line(", features = [" + ", ".join(f'"{f}"' for f in extra["perox-ui"]) + "]")
            if "features" not in typer.buffer().split("\n")[n]:
                r.log("fail", "perox-ui's features weren't added to Cargo.toml")
    for sec, lines in adds:
        buf = typer.buffer().split("\n")
        header = f"[{sec}]"
        try:
            at = next(i for i, l in enumerate(buf) if l.strip() == header)
            end = at
            for i in range(at + 1, len(buf)):
                if buf[i].strip().startswith("["):
                    break
                if buf[i].strip() and not buf[i].strip().startswith("#"):
                    end = i
            typer.insert_after(end + 1, lines)
        except StopIteration:
            last = len("\n".join(buf).rstrip("\n").split("\n"))
            typer.insert_after(last, ["", header] + lines)
    s.press("s", "primary")
    time.sleep(1.0)
    r.log("info", f"typed into Cargo.toml: {sum(len(l) for _, l in adds)} dependencies"
                  + (f", perox-ui features {extra['perox-ui']}" if extra.get("perox-ui") else ""))

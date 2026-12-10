#!/usr/bin/env python3
"""The touched tier: which of check.sh's slow steps a change can reach, for
`scripts/check.sh --touched [base | --files <path>...]`, which runs those and says each other one
`untouched`. The cheap steps always run, and the whole check.sh before a push
stays the gate. Changed is every file differing from `base` (default: where
HEAD left its upstream) and every untracked one. A file reaches:

- a crate's own files: that crate and each workspace crate depending on it,
  every test binary of each, whole (cargo metadata);
- a test binary's file or folder: that binary; a crate's shared test file:
  every binary of that crate;
- the phone's site (scripts/build-web.sh: web/ but web/tests, docs/brand/, the
  script, and the crates the wasm compiles, by web/Cargo.toml's paths and
  web/src's `#[path]`s): every binary that builds the site;
- a driver in web/tests: each binary naming it, or naming a driver that
  imports it, statically or by a literal `import()`; a driver with any other
  `import()` is taken to import everything;
- a file in the folder of a script a step runs by `sh`, or of a manifest it
  names: that step; a crate such a manifest names by its path: that step;
- any other file: each binary whose sources, and each step whose command,
  name it; docs/, .github/ and *.md the cheap steps alone
  read (.github/ is how CI runs check.sh; of it the cheap `workflows` step
  alone reads anything, that its workflows parse).

A file nothing above places reaches every step: what the graph cannot prove
unaffected runs. A step running named test binaries is folded into `tests`,
which runs none docs/seams.tsv calls fragile (`--run`, below). Prints `export`
lines for check.sh to eval, the reasons on stderr.
"""
import collections
import csv
import fnmatch
import json
import os
import re
import shlex
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
QUIET = ("docs/", ".githooks/", ".github/")
# The catalog owns all Node tiers; the seek instrument is shared across crates.
EVERYTHING = {"Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "scripts/check.sh", "scripts/schedule.py", "scripts/touched.py", "web/tests/run.mjs", "crates/svrngs-node/tests/browser/load.rs"}
# A step of check.sh: its name and its command (scripts/reach.py reads them so too).
STEP = r'^(?:.*then )?step "([^"]+)"\s+(.*)$'


def run(*cmd):
    return subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, check=True).stdout


def text(path):
    try:
        return path.read_text(errors="replace")
    except (IsADirectoryError, FileNotFoundError):
        return ""


def main(base, given=None):
    if not base and given is None:
        up = subprocess.run(["git", "merge-base", "HEAD", "@{upstream}"], cwd=ROOT, capture_output=True, text=True)
        base = up.stdout.strip() or "HEAD"
    listed = given if given is not None else (run("git", "diff", "--name-only", base) + run("git", "ls-files", "--others", "--exclude-standard")).splitlines()
    files = set(filter(None, listed))
    meta = json.loads(run("cargo", "metadata", "--format-version", "1", "--no-deps"))
    home = {p["name"]: Path(p["manifest_path"]).parent.relative_to(ROOT).as_posix() for p in meta["packages"]}
    # Each test binary: (crate, name) -> its own path, its sources' text.
    bins = {}
    for p in meta["packages"]:
        targets = [t for t in p["targets"] if "test" in t["kind"]]
        owns = {t["name"]: Path(t["src_path"]) for t in targets}
        owns = {n: (s.parent if s.name == "main.rs" else s.with_suffix("")) for n, s in owns.items()}
        # A file under tests/ in no binary's own folder is every binary's
        # (common/), but in a folder one binary alone includes a file of by
        # `#[path]` (scenes' canonical/): that binary's alone.
        pathed = {}
        for t in targets:
            for f in [Path(t["src_path"]), *owns[t["name"]].glob("**/*.rs")]:
                for to in re.findall(r'#\[path = "([^"]+)"\]', text(f)):
                    pathed.setdefault((f.parent / to).resolve().parent, set()).add(t["name"])
        alone = {d: n for d, n in pathed.items() if len(n) == 1}
        loose = [f for f in (ROOT / home[p["name"]]).glob("tests/*/**/*") if not any(f.is_relative_to(o) for o in owns.values())]
        for t in targets:
            own = owns[t["name"]]
            shared = [f for f in loose if all(t["name"] in n for d, n in alone.items() if f.is_relative_to(d))]
            body = "".join(text(f) for f in [Path(t["src_path"]), *own.glob("**/*"), *shared])
            bins[(p["name"], t["name"])] = (own.relative_to(ROOT).as_posix(), body, t["test"])
    check = (ROOT / "scripts/check.sh").read_text()
    steps = dict(re.findall(STEP, check[check.index('"${1:-}" = --fast'):], re.M))  # the slow ones
    # The folder of each script a step runs by `sh` and each manifest it names
    # (`--manifest-path`): a crate or a package built there, of its own.
    homes = [(s, d) for s, cmd in steps.items() for d in re.findall(r"(?:\b(?:ba)?sh |--manifest-path )([\w.-]+(?:/[\w.-]+)*)/[\w.-]+", cmd)]
    wasm = {f"web/{p}".replace("web/../", "") for p in re.findall(r'path = "([^"]+)"', text(ROOT / "web/Cargo.toml"))}
    wasm |= {f"web/src/{p}".replace("web/src/../../", "") for f in (ROOT / "web/src").glob("*.rs") for p in re.findall(r'#\[path = "([^"]+)"\]', text(f))}
    # What the pages' types check (scripts/types.mjs): the two jsconfigs' includes.
    typed = ["jsconfig*.json"] + [g for j in ROOT.glob("jsconfig*.json") for g in re.findall(r'"([^"]+)"', text(j).split('"include"')[1])]
    site_users = {b for b, (_, body, _) in bins.items() if "build-web" in body or "site()" in body}
    # What each web/tests file reaches: each one whose name is in its text (an
    # import, a script it runs, a file it reads), or any, for an `import()`
    # its text cannot name: neither a literal, nor loaded in a page from the
    # served site (`new URL(..., app)`, `/...`), nor of a folder outside web/tests.
    catalogs = {tier: set(run("node", "web/tests/run.mjs", tier, "--list").splitlines()) for tier in ("unit", "integration")}
    tests = {d.relative_to(ROOT).as_posix(): text(d) for d in set((ROOT / "web/tests").glob("**/*")) | {ROOT / f for files in catalogs.values() for f in files} if d.is_file()}

    def unknown(f, src):
        literal = re.findall(r"""import\(\s*(new URL\(\s*)?[`'"]([^`'"]*)""", src)
        heads = [(ROOT / f).parent.joinpath(h.split("${")[0]).resolve() for u, h in literal if "${" in h and not u and not h.startswith("/")]
        return len(literal) < src.count("import(") or any(h.is_relative_to(ROOT / "web/tests") or not h.is_relative_to(ROOT) for h in heads)

    # A name as a whole word: owed.mjs is not named by borrowed.mjs.
    def names(src, f):  # the substring first: a regex for every pair took script laws from 22 s to 288 s
        name = Path(f).name
        return name in src and re.search(r"(?<![\w.-])" + re.escape(name), src) is not None

    imports = {f: ({g for g in tests if g != f and names(src, g)}, unknown(f, src)) for f, src in tests.items()}

    def reached_from(start):  # the files named, and whether it may reach any
        seen, todo, more = set(), [start], False
        while todo:
            d = todo.pop()
            if d not in seen:
                seen.add(d)
                deps, unsure = imports[d]
                todo, more = todo + list(deps), more or unsure
        return seen, more

    # Each binary's web/tests files: from the drivers it names, None for any.
    drives = {}
    for b, (_, body, _) in bins.items():
        froms = [reached_from(d) for d in tests if not d.endswith(".test.mjs") and names(body, d)]
        drives[b] = None if any(more for _, more in froms) else set().union(*(seen for seen, _ in froms))

    crates, reached, why = set(), set(), {}

    def reach(what, file, how):
        for b in what:
            if b not in reached:
                reached.add(b)
                why[b] = f"{file}: {how}"

    for f in sorted(files):
        if any(f in reached_from(d)[0] for d in catalogs["integration"]):
            reach(["page integration"], f, "its Node resource contract")
        crate = max((c for c, h in home.items() if f.startswith(h + "/")), key=lambda c: len(home[c]), default=None)
        if f in EVERYTHING or f.startswith(".cargo/"):
            reach([*bins, *steps], f, "reaches every step")
            break
        reach({s for s, d in homes if f.startswith(d + "/")}, f, "in the folder it builds")
        if f in catalogs["unit"] or f.startswith(QUIET) or (f.endswith(".md") and not f.startswith("apps/")):
            continue
        if crate and f.startswith(home[crate] + "/tests/"):
            own = [b for b, (path, _, _) in bins.items() if b[0] == crate and (f == path + ".rs" or f.startswith(path + "/"))]
            reach(own or [b for b in bins if b[0] == crate], f, "its test binary" if own else "its crate's tests")
            continue
        if crate:
            crates.add(crate)
            if any(f.startswith(w) for w in wasm):
                reach(["web rustfmt and clippy"], f, "compiled into the page's wasm")
            continue
        if f.startswith("web/tests/"):
            if f.endswith(".test.mjs"):
                continue
            named = {b for b, seen in drives.items() if seen is None or f in seen}
            laws = any(f in reached_from(d)[0] for d in tests if d.endswith(".test.mjs"))
            if named or not laws:  # a law's helper alone runs with the laws
                reach(named or site_users, f, "a driver that reaches it" if named else "nothing reaches it, so every site's")
            continue
        if f.startswith(("web/", "docs/brand/")) or f == "scripts/build-web.sh":
            reach(site_users, f, "the phone's site")
            if f.startswith(("web/src/", "web/Cargo")) or f == "scripts/build-web.sh":
                reach(["web rustfmt and clippy"], f, "the page's wasm")
            continue
        # An app is read by any binary that reads apps/, its laws by `app laws`.
        name = "apps" if f.startswith("apps/") else f
        named = {b for b, (_, body, _) in bins.items() if name in body}
        if any(name in tests[d] for d in catalogs["integration"]):
            named.add("page integration")
        named |= {s for s, cmd in re.findall(STEP, check, re.M) if f in cmd or (name == "apps" and s == "app laws")}
        if not named and not any(fnmatch.fnmatch(f, g) for g in typed):
            reach([*bins, *steps], f, "nothing places it, so every step")
            break
        reach(named, f, "names it")
    while more := {p["name"] for p in meta["packages"] if p["name"] not in crates and any(d["name"] in crates and d.get("path") for d in p["dependencies"])}:
        crates |= more
    for c in sorted(crates):
        reach([b for b in bins if b[0] == c], home[c], "its crate, or one it depends on")
    for s, d in homes:  # a crate its manifest names by path
        on = {(ROOT / d / p).resolve() for p in re.findall(r'path = "([^"]+)"', text(ROOT / d / "Cargo.toml"))}
        reach([s] if any(ROOT / home[c] in on for c in crates) else [], d, "a crate it builds on")
    for f in (f for f in sorted(files) if any(fnmatch.fnmatch(f, g) for g in typed)):
        reach(["types", "typed lint"], f, "the pages' types")
    if any(f.endswith(".rs") or f.endswith("Cargo.toml") for f in files):
        reach(["clippy"], next(f for f in sorted(files) if f.endswith((".rs", "Cargo.toml"))), "Rust")
    # The steps: one a binary in it was reached, or named; `tests` the rest.
    runs = {s: set(re.findall(r"--test (\w+)", cmd)) for s, cmd in steps.items()}
    # A step that runs a script in a test binary's own folder (the upgrade
    # gate's gate.sh) runs that binary as the script sets it up: reached as
    # the binary is, never folded into `tests`, which would run it bare.
    scripted = {s: {b for b, (path, _, _) in bins.items() if f" {path}/" in f" {cmd}"} for s, cmd in steps.items() if cmd.startswith("sh ")}
    run_ = {s for s in steps if s in reached or any(b in bins and b[1] in runs[s] for b in reached) or scripted.get(s, set()) & reached}
    # A step running named test binaries is folded into `tests`, which runs
    # their tests docs/seams.tsv does not call fragile (`deterministic`).
    folded = {s for s in run_ if runs[s]}
    gate = {b for b in bins if bins[b][2] or any(b[1] in runs[s] for s in steps)}
    plain = {b for b in gate if b in reached or any(b[1] in runs[s] for s in folded & reached)}
    # `tests`: whole crates, or one crate's binaries alone, never a mix.
    whole = crates | {b[0] for b in plain} if crates or len({b[0] for b in plain}) > 1 else set()
    pick = [f"-p {c}" for c in sorted(whole)] + ["--lib --bins"] if whole else [f"-p {b[0]}" for b in sorted(plain)][:1]
    pick += [f"--test {b[1]}" for b in sorted(gate) if (b[0] in whole if whole else b in plain)]
    run_ = run_ - folded | ({"tests"} if plain else set())
    for s in sorted(steps):
        hit = next((why[b] for b in sorted(reached, key=str) if b == s or (b in bins and b[1] in runs[s]) or b in scripted.get(s, ())), None)
        said = "folded" if s in folded else "reached" if s in run_ else "untouched"
        print(f"{said:<10} {s}{f' ({hit})' if hit and s in run_ | folded else ''}", file=sys.stderr)
    listed = "\n".join(sorted(run_))
    print(f"export SVRNGS_STEPS={shlex.quote(listed)} SVRNGS_TESTS={shlex.quote(' '.join(pick))} SVRNGS_RUN={shlex.quote('python3 scripts/touched.py --run')}")


# `--run <a step's command>`, the touched tier's: a test docs/seams.tsv calls
# fragile is not run, and is said could-not-judge, never passed (AGENTS.md 6);
# every other test the command selects runs. A Node file runs whole, or not at
# all when a row of it is fragile; a Rust test without a row runs (CHECKS.md).
def deterministic(cmd):
    with (ROOT / "docs/seams.tsv").open() as seams:
        fragile = {r[0].split(" (")[0] for r in csv.reader(seams, delimiter="\t") if r[2:3] == ["fragile"]}
    skipped, failed, ran = [], 0, []
    if cmd[0] == "node":
        ran = run(*cmd, "--list").split()
        skipped = sorted(k for k in fragile if k.split("::")[0] in ran)
        ran = [f for f in ran if f not in {k.split("::")[0] for k in skipped}]
        if ran:
            test_args = run(*cmd, "--test-args").split()
            failed = subprocess.run(["node", "--test", *test_args, *ran], cwd=ROOT).returncode
    else:
        built = subprocess.run([*cmd[:2], "--no-run", "--message-format=json-render-diagnostics", *cmd[2:]], cwd=ROOT, stdout=subprocess.PIPE, text=True)
        failed = built.returncode
        for m in (m for m in map(json.loads, built.stdout.splitlines()) if m.get("executable") and m["profile"]["test"]):
            exe, name = m["executable"], m["target"]["name"].replace("-", "_")
            listed = [t[:-6] for t in run(exe, "--list", "--format", "terse").splitlines() if t.endswith(": test")]
            mine, ran = [t for t in listed if f"{name}::{t}" in fragile], ran + listed
            skipped += [f"{name}::{t}" for t in mine]
            failed |= subprocess.run([exe, "-q", "--exact", *(a for t in mine for a in ("--skip", t))], cwd=Path(m["manifest_path"]).parent).returncode
        if "--lib" in cmd:  # the doctests: their compile_fail cases are the types' laws
            failed |= subprocess.run([*cmd[:2], "--doc", *(a for i, a in enumerate(cmd) if "-p" in cmd[i - 1:i + 1])], cwd=ROOT).returncode
    out = ROOT / "target/could-not-judge" / os.environ.get("SVRNGS_STEP", "tests")
    out.parent.mkdir(parents=True, exist_ok=True)
    out.with_suffix(".txt").write_text("".join(f"{k}\n" for k in skipped))
    if skipped:
        by = collections.Counter(k.split("::")[0] for k in skipped).most_common()
        out.with_suffix(".step").write_text(f"{len(skipped)} fragile tests by docs/seams.tsv not run ({', '.join(f'{t} {n}' for t, n in by)}), each named in {out.with_suffix('.txt')}\n")
    print("" if ran or skipped else "never-ran: the command selected no test")
    return 1 if failed or not (ran or skipped) else 0


if __name__ == "__main__":
    # `--files <path>...` plans those files as changed, for a look at a plan.
    if sys.argv[1:2] == ["--run"]:
        sys.exit(deterministic(sys.argv[2:]))
    if sys.argv[1:2] == ["--files"]:
        main("", sys.argv[2:])
    else:
        main(sys.argv[1] if len(sys.argv) > 1 else "")

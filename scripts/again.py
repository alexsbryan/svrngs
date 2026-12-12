#!/usr/bin/env python3
"""A fragile test that failed in a step is run again, alone, once
(docs/CHECKS.md, "A fragile test is run again alone").

    again.py <step> <its output> <its command...>

scripts/check.sh's `step` calls this when a step fails. Exit 0 says every
test that failed is one docs/seams.tsv calls `fragile` and each passed
alone, one at a time, with nothing beside it: the step is then
could-not-judge, each test named, never passed. Anything else exits 1 and
the step stays failed: a failure that is not cargo's list of failed tests,
a test seams.tsv does not call fragile, more than MOST failures (a break,
not a flake), or a test that fails again.

The step's own command is what runs again, so what it sets up is set up
the same. A `cargo` ahead of the real one on PATH (`--shim`, below) narrows
each `cargo test` in it to the tests that failed.
"""
import csv
import json
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# More failures than this in one step is a break, and is not run again.
MOST = 5
RERUN = re.compile(r"^error: test failed, to rerun pass `(.+)`$")
RESULT = re.compile(r"^test result: FAILED\. .*; (\d+) failed;")
# cargo's flags that say which tests run: the shim puts the failed target's in their place.
SELECTS = {"-p": 1, "--package": 1, "--test": 1, "--bin": 1, "--example": 1, "--bench": 1, "--lib": 0, "--workspace": 0, "--all": 0, "--no-fail-fast": 0, "--tests": 0}
# libtest's flags a rerun keeps: which tests are meant, not which are picked.
KEPT = {"--ignored", "--include-ignored", "--nocapture"}


def failures(text):
    """Each binary that failed in cargo's output, as (what cargo says reruns
    it, its failed tests); None where the output is not that, whole."""
    found, names, listing, counted = [], None, False, None
    for line in text.splitlines():
        said = line.strip()
        if said == "failures:":
            names, listing = [], True
            continue
        if listing and line.startswith("    ") and said:
            names.append(said)
            continue
        if listing and (said or names):
            listing = False
        if m := RESULT.match(said):
            counted = int(m[1])
        if m := RERUN.match(said):
            if not names or counted != len(names):
                return None
            found.append((shlex.split(m[1]), names))
            names = counted = None
    return found or None


def key(rerun, name):
    """The test's name in docs/seams.tsv: its target, or its crate for a unit test."""
    if "--test" in rerun:
        return f"{rerun[rerun.index('--test') + 1]}::{name}"
    if "--lib" in rerun and "-p" in rerun:
        return f"{rerun[rerun.index('-p') + 1].replace('-', '_')}::{name}"
    return None


def fragile(seams):
    return {r[0].split(" (")[0] for r in csv.reader(seams.read_text().splitlines(), delimiter="\t") if r[2:3] == ["fragile"]}


def narrowed(argv, failed):
    """The `cargo` commands a `cargo test <argv>` becomes: one for each failed
    test, alone. None where argv builds and runs nothing (`--no-run`)."""
    cut = argv.index("--") if "--" in argv else len(argv)
    head, tail = argv[:cut], argv[cut + 1:]
    if "--no-run" in head:
        return None
    kept, i = [], 0
    while i < len(head):
        if head[i] in SELECTS:
            i += 1 + SELECTS[head[i]]
        elif head[i].startswith("-"):
            # A flag and, where the next word is no flag, its value: kept as they were.
            n = 2 if i + 1 < len(head) and not head[i + 1].startswith("-") and "=" not in head[i] and head[i] not in ("--quiet", "--release", "--locked", "--offline", "--frozen", "-q") else 1
            kept += head[i:i + n]
            i += n
        else:
            i += 1  # a filter: the failed tests are named exactly instead
    args = [a for a in tail if a in KEPT]
    return [["test", *kept, *rerun, "--", *args, "--exact", name, "--test-threads=1"] for rerun, names in failed for name in names]


def shim(argv):
    real = os.environ["SVRNGS_AGAIN_CARGO"]
    runs = narrowed(argv[1:], json.loads(os.environ["SVRNGS_AGAIN"])) if argv[:1] == ["test"] else None
    if runs is None:
        os.execv(real, [real, *argv])
    return max(subprocess.run([real, *run]).returncode for run in runs)


def main(step, output, cmd, root=ROOT):
    found = failures(Path(output).read_text(errors="replace"))
    if not found:
        return 1
    keys = [key(rerun, name) for rerun, names in found for name in names]
    known = fragile(root / "docs/seams.tsv")
    solid = [k or "a test of a target seams.tsv has no name for" for k in keys if k not in known]
    if solid:
        print(f"not run again: docs/seams.tsv does not call {', '.join(solid)} fragile, so the failure stands")
        return 1
    if len(keys) > MOST:
        print(f"not run again: {len(keys)} tests failed, over the {MOST} a flake is taken for")
        return 1
    kept = root / "target/again"
    if step == "acceptance":
        first = kept / "first" / "acceptance"
        if first.exists():
            shutil.rmtree(first)
        for log in (root / "target/acceptance").rglob("*.log"):
            at = first / log.relative_to(root / "target/acceptance")
            at.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(log, at)
    print(f"run again alone, one at a time: {', '.join(keys)}", flush=True)
    # A scene's rerun starts its people afresh: the failed run's svrngs.logs, each computer's decisions, kept first.
    scenes, logs = root / "target/scenes", root / "target/again" / f"{step}-scenes"
    shutil.rmtree(logs, ignore_errors=True)
    if scenes.is_dir():
        unlogged = lambda at, names: [n for n in names if not n.endswith(".log") and not (Path(at) / n).is_dir()]
        shutil.copytree(scenes, logs, symlinks=True, ignore=unlogged)
    with tempfile.TemporaryDirectory() as ahead:
        cargo = Path(ahead) / "cargo"
        cargo.write_text(f'#!/bin/sh\nexec python3 {shlex.quote(str(Path(__file__).resolve()))} --shim "$@"\n')
        cargo.chmod(0o755)
        env = {**os.environ, "SVRNGS_AGAIN": json.dumps(found), "SVRNGS_AGAIN_CARGO": shutil.which("cargo") or "cargo", "PATH": f"{ahead}{os.pathsep}{os.environ['PATH']}"}
        if subprocess.run(cmd, env=env).returncode:
            print(f"failed again alone, so the failure stands: among {', '.join(keys)}")
            return 1
    kept.mkdir(parents=True, exist_ok=True)
    shutil.copy(output, kept / f"{step}.log")
    note = root / "target/could-not-judge" / f"{step}.step"
    note.parent.mkdir(parents=True, exist_ok=True)
    with note.open("a") as f:
        f.write(f"failed in the whole run and passed alone, so a flake to fix, not a pass: {', '.join(keys)} (the failed run's output: target/again/{step}.log)\n")
    # Each by name for the verdict's note (verdicts.py), on the run's rows: the whole run empties could-not-judge/ partway.
    if began := os.environ.get("SVRNGS_RUN_BEGAN"):
        board = root / "target/scoreboard/flaked.tsv"
        board.parent.mkdir(parents=True, exist_ok=True)
        with board.open("a") as f:
            f.writelines(f"{began}\t{step}\t{k}\n" for k in keys)
    return 0


if __name__ == "__main__":
    if sys.argv[1:2] == ["--shim"]:
        sys.exit(shim(sys.argv[2:]))
    sys.exit(main(sys.argv[1], sys.argv[2], sys.argv[3:]))

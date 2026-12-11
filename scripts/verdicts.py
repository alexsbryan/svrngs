#!/usr/bin/env python3
# A whole check's verdict, noted on the commit it ran on, and what a release
# needs of those notes (docs/DESIGN.md §7, "A computer updates only from a
# signed release"). The one home of the note's form:
#
#     <system> <host> <began> exit <exit>[; <verdict> <step>]...[; flaked <step> <test>]...
#
# a line of the commit's note in refs/notes/checks, each step one the run's
# rows on the board (target/scoreboard/runs.tsv, scripts/scoreboard.py's
# form) say did not pass: could-not-judge, failed or never-ran. Each test
# that failed in the run and passed alone is a `flaked` part, from the
# run's rows in target/scoreboard/flaked.tsv (<began> <step> <test>, the
# rerun's own); notes before 2026-12-11 name none.
#
# `note <commit> <began> <exit>`, scripts/check.sh's last act on a whole run:
# <commit> is HEAD as the run began, empty where its tree had changes then.
# The line is added only where HEAD is that commit still and its tracked and
# untracked files are unchanged, else it says none was. The note's author
# is named here, so a computer or a container with no git identity of its
# own notes too.
#
# `judge <commit>`, scripts/release.sh build's: exit 0 where the notes on
# <commit>, every refs/notes/checks* ref's, hold a whole check from macOS that
# exited 0 and one from Linux that exited 0, with no step that could not be
# judged on both. Else it says what is missing, and the command that makes
# it, and exits 1. Its laws: scripts/tests/test_verdicts.py.
# scripts/flakes.py tallies the flaked parts; it makes no release, so it is
# the check's tooling, apart from this file.
# `canonical-note` adds the three-part gate's verdict to that same commit's
# notes. `judge` also requires a complete pass from Mac and Linux.
#
# A release script (scripts/lean_check.py `release_scripts`), so it names no
# other script in its code, which would count that one as making the
# release: its words name the check as check.sh in scripts/.
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REF = "refs/notes/checks"
SYSTEMS = {"Darwin": "macOS", "Linux": "Linux"}
CANONICAL_PARTS = "fresh jump walk"


def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True)


def clean():
    status = git("status", "--porcelain", "--untracked-files=all")
    return status.returncode == 0 and not status.stdout


def append(ref, head, line):
    added = git("-c", "user.name=check.sh", "-c", "user.email=check@svrngs.invalid", "notes", "--ref", ref, "append", "-m", line, head)
    print(f"note       noted on {head[:8]} in {ref}: {line}" if added.returncode == 0 else
          f"note       no verdict noted on {head[:8]}: git notes said {added.stderr.strip()}")
    return added.returncode


def note(commit, began, exit):
    head = git("rev-parse", "HEAD").stdout.strip()
    if head != commit or not clean():
        return print(f"note       no verdict noted on {head[:8]}: a whole run notes one only on the commit it began on, with no tracked or untracked file changed from its start to its end")
    board = ROOT / "target/scoreboard/runs.tsv"
    rows = [r.split("\t") for r in board.read_text().splitlines()] if board.is_file() else []
    line = f"{SYSTEMS.get(os.uname().sysname, os.uname().sysname)} {os.uname().nodename.split('.')[0]} {began} exit {exit}"
    line += "".join(f"; {r[5]} {r[4]}" for r in rows if r[0] == began and r[5:6] != ["passed"])
    flaked = ROOT / "target/scoreboard/flaked.tsv"
    reruns = [r.split("\t") for r in flaked.read_text().splitlines()] if flaked.is_file() else []
    line += "".join(f"; flaked {r[1]} {r[2]}" for r in reruns if r[0] == began and len(r) == 3)
    append(REF, head, line)


def canonical_note(commit, began, verdict, parts):
    head = git("rev-parse", "HEAD").stdout.strip()
    if head != commit or not clean() or verdict not in {"passed", "failed", "could-not-judge", "never-ran"}:
        print(f"note       no canonical verdict noted on {head[:8]}: the commit changed, its tree differs, or {verdict} is not a verdict")
        return 1
    line = f"{SYSTEMS.get(os.uname().sysname, os.uname().sysname)} {os.uname().nodename.split('.')[0]} {began} canonical {verdict} {parts}"
    return append(REF, head, line)


def judge(commit):
    refs = git("for-each-ref", "--format=%(refname)", f"{REF}*").stdout.split()
    records = [l for ref in refs for l in git("notes", "--ref", ref, "show", commit).stdout.splitlines()]
    lines = [l for l in records if " exit " in l]
    # Each system's whole checks that exited 0, as the steps each could not judge.
    passed = {s: [{p.split(" ", 1)[1] for p in l.split("; ")[1:] if p.startswith("could-not-judge ")}
                  for l in lines if l.startswith(f"{s} ") and l.split("; ")[0].endswith(" exit 0")] for s in SYSTEMS.values()}
    if any(not mac & linux for mac in passed["macOS"] for linux in passed["Linux"]):
        canonical = {words[0] for line in records if len(words := line.split()) == 8 and words[3:] == ["canonical", "passed", *CANONICAL_PARTS.split()]}
        if set(SYSTEMS.values()) <= canonical:
            return 0
        print(f"verdicts: {commit[:8]}'s notes, {', '.join(refs)}:", *(f"  {l}" for l in records), sep="\n")
        for system in sorted(set(SYSTEMS.values()) - canonical):
            print(f"verdicts: no canonical group gate passed {CANONICAL_PARTS} on {system} for {commit[:8]}: run sh crates/svrngs/tests/canonical/gate.sh with no arguments in a clean checkout at that commit, then fetch its {REF} note here")
        return 1
    print(f"verdicts: {commit[:8]}'s notes, {', '.join(refs) or f'no {REF}* ref here'}:", *(f"  {l}" for l in lines), sep="\n")
    if not passed["macOS"]:
        print(f"verdicts: no whole check from macOS that exited 0: run check.sh in scripts/, with no arguments, on a Mac in a checkout at {commit[:8]} "
              "with no changes to tracked or untracked files")
    if not passed["Linux"]:
        print(f"verdicts: no whole check from Linux that exited 0: run the gate image in a clone at {commit[:8]} (the README in scripts/gate/), "
              f"then bring its note here: git fetch <that clone> {REF}:{REF}-<its name>")
    if passed["macOS"] and passed["Linux"]:
        both = set.union(*(mac & linux for mac in passed["macOS"] for linux in passed["Linux"]))
        print(f"verdicts: each Mac and Linux pair could judge neither of {', '.join(sorted(both))}: run the whole check again where they can be judged")
    return 1


if __name__ == "__main__":
    if sys.argv[1:2] == ["clean"]:
        if not clean():
            print("note       no commit verdict: tracked or untracked files differ from HEAD")
            sys.exit(1)
    else:
        commands = {"note": note, "judge": judge, "canonical-note": canonical_note}
        sys.exit(commands[sys.argv[1]](*sys.argv[2:]))

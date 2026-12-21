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
# <commit>, or on one with the same code (`alike`), every refs/notes/checks*
# ref's, GitHub's own among them (scripts/ci/passes.py), hold a whole check from macOS that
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
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REF = "refs/notes/checks"
SYSTEMS = {"Darwin": "macOS", "Linux": "Linux"}
CANONICAL_PARTS = "fresh jump walk"
# How each pass a release needs is made, on its commit or one with the same code.
HOW = {"macOS": "run check.sh in scripts/, with no arguments, on a Mac in a checkout of it with no changes to tracked or untracked files",
       "Linux": f"run the gate image in a clone of it (the README in scripts/gate/), then bring its note here: git fetch <that clone> {REF}:{REF}-<its name>; or push it, and GitHub's whole check notes its own",
       "canonical": f"run sh crates/svrngs/tests/canonical/gate.sh with no arguments in a clean checkout of it, then fetch its {REF} note here; on Linux, GitHub's canonical workflow does both"}
# What a release's prepare commit writes beside its version, which no check of the code reads (release.sh build does).
SAID = re.compile(r"RELEASES\.md|contract/released/[^/]+\.yaml|Cargo\.(toml|lock)")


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


def alike(one, other):
    """Whether a check of `one` is one of `other`: they differ by SAID's files alone, the two Cargo files by svrngs's version alone."""
    changed, lines = git("diff", "--name-only", "--no-renames", one, other), git("diff", "-U0", one, other, "--", "Cargo.toml", "Cargo.lock").stdout
    versions = {f"{sign}{line}" for sign, at in (("-", one), ("+", other)) for line in re.findall(r'^version = ".*"$', git("show", f"{at}:Cargo.toml").stdout, re.M)}
    return (changed.returncode == 0 and all(SAID.fullmatch(f) for f in changed.stdout.splitlines())
            and set(re.findall(r"^[-+](?![-+]).*", lines, re.M)) <= versions)


def line(system, host, began, exit):
    """The note's line for the run that began then, from the board here."""
    board = ROOT / "target/scoreboard/runs.tsv"
    rows = [r.split("\t") for r in board.read_text().splitlines()] if board.is_file() else []
    said = f"{system} {host} {began} exit {exit}" + "".join(f"; {r[5]} {r[4]}" for r in rows if r[0] == began and r[5:6] != ["passed"])
    flaked = ROOT / "target/scoreboard/flaked.tsv"
    reruns = [r.split("\t") for r in flaked.read_text().splitlines()] if flaked.is_file() else []
    return said + "".join(f"; flaked {r[1]} {r[2]}" for r in reruns if r[0] == began and len(r) == 3)


def note(commit, began, exit):
    head = git("rev-parse", "HEAD").stdout.strip()
    if head != commit or not clean():
        return print(f"note       no verdict noted on {head[:8]}: a whole run notes one only on the commit it began on, with no tracked or untracked file changed from its start to its end")
    append(REF, head, line(SYSTEMS.get(os.uname().sysname, os.uname().sysname), os.uname().nodename.split(".")[0], began, exit))


def canonical_note(commit, began, verdict, parts):
    head = git("rev-parse", "HEAD").stdout.strip()
    if head != commit or not clean() or verdict not in {"passed", "failed", "could-not-judge", "never-ran"}:
        print(f"note       no canonical verdict noted on {head[:8]}: the commit changed, its tree differs, or {verdict} is not a verdict")
        return 1
    return append(REF, head, f"{SYSTEMS.get(os.uname().sysname, os.uname().sysname)} {os.uname().nodename.split('.')[0]} {began} canonical {verdict} {parts}")


def judge(commit):
    refs = git("for-each-ref", "--format=%(refname)", f"{REF}*").stdout.split()
    noted = {l.split()[1] for ref in refs for l in git("notes", "--ref", ref, "list").stdout.splitlines()}
    same = [c for c in sorted(noted) if c == commit or alike(c, commit)]
    records = [l for ref in refs for c in same for l in git("notes", "--ref", ref, "show", c).stdout.splitlines()]
    # Each system's whole checks that exited 0, as the steps each could not judge.
    whole = {s: [{p.split(" ", 1)[1] for p in l.split("; ")[1:] if p.startswith("could-not-judge ")}
                 for l in records if l.startswith(f"{s} ") and l.split("; ")[0].endswith(" exit 0")] for s in SYSTEMS.values()}
    canonical = {l.split()[0] for l in records if l.split()[3:] == ["canonical", "passed", *CANONICAL_PARTS.split()]}
    missing = [f"no whole check from {s} that exited 0: {HOW[s]}" for s in whole if not whole[s]]
    missing += [f"no canonical group gate passed {CANONICAL_PARTS} on {s}: {HOW['canonical']}" for s in whole if s not in canonical]
    pairs = [mac & linux for mac in whole["macOS"] for linux in whole["Linux"]]
    if pairs and all(pairs):
        missing.append(f"each Mac and Linux pair could judge neither of {', '.join(sorted(set.union(*pairs)))}: run the whole check again where they can be judged")
    if missing:
        print(f"verdicts: {commit[:8]}'s notes, {', '.join(refs) or f'no {REF}* ref here'}:", *(f"  {l}" for l in records), *(f"verdicts: {m}" for m in missing), sep="\n")
    return int(bool(missing))


def clean_or_why():
    return 0 if clean() else print("note       no commit verdict: tracked or untracked files differ from HEAD") or 1


if __name__ == "__main__":
    commands = {"note": note, "judge": judge, "canonical-note": canonical_note, "clean": clean_or_why}
    sys.exit(commands[sys.argv[1]](*sys.argv[2:]))

#!/usr/bin/env python3
# The scoreboard (docs/CHECKS.md, "The scoreboard"): for each step and each
# reading of check.sh's last run in target/scoreboard/runs.tsv (check.sh's
# `step` says its columns), its seconds beside the p50 and p95 of the same
# host's earlier passing rows of that name. Past p95, or past a reading's own
# line, it warns; with fewer than 5 earlier rows there is no p95 to be past.
# Every step is said; a reading only when it warns, so a quiet run's board
# is its steps, each with its cost where its row has one: processor seconds
# and peak MiB, which rows before 2026-12-03 lack and are read without. A
# warning fails nothing: this exits 0 unless there is no file to read.
#   python3 scripts/scoreboard.py [--all] [runs.tsv]
# --all: every name this host has, readings too, with its percentiles over
# all its runs, in place of the last run's board.
import math
import sys
from pathlib import Path

RUNS = Path(__file__).resolve().parent.parent / "target/scoreboard/runs.tsv"


def percentile(seconds, q):  # nearest rank
    return sorted(seconds)[math.ceil(q * len(seconds)) - 1]


def read(path):  # each row padded to its 10 columns, an older one's cost empty
    return [(line.rstrip("\n").split("\t") + [""] * 10)[:10] for line in path.open()]


def main(args):
    path = next((Path(a) for a in args if a != "--all"), RUNS)
    if not path.is_file():
        return f"scoreboard: no {path} yet: scripts/check.sh writes a row there for each step it runs"
    rows = read(path)
    last, host = rows[-1][0], rows[-1][2]
    earlier = {}
    for run, _, at, _, name, verdict, seconds, *_ in rows:
        if at == host and verdict in ("passed", "reading") and (run != last or "--all" in args):
            earlier.setdefault(name, []).append(float(seconds))
    if "--all" in args:
        for name, past in sorted(earlier.items()):
            print(f"board      {name}: p50 {percentile(past, 0.5):g} s, p95 {percentile(past, 0.95):g} s, n {len(past)} on {host}")
    for _, _, _, load, name, verdict, seconds, line, cpu, peak in (r for r in rows if r[0] == last and "--all" not in args):
        past, took = earlier.get(name, []), float(seconds)
        said = f"no history (n {len(past)})"
        if len(past) >= 5:
            p95 = percentile(past, 0.95)
            said = f"p50 {percentile(past, 0.5):g} s, p95 {p95:g} s, n {len(past)}" + ("  WARNING past p95" if took > p95 else "")
        if line and took > float(line):
            said += f"  WARNING past its line of {line} s"
        cost = f"; cpu {cpu} s, peak {peak} MiB" if cpu and peak else ""
        if verdict != "reading" or "WARNING" in said:
            print(f"board      {name} {took:g} s: {said}; load {load}{cost}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

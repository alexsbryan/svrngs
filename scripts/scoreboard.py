#!/usr/bin/env python3
# The scoreboard (docs/CHECKS.md, "The scoreboard"): for each step and each
# reading of check.sh's last run in target/scoreboard/runs.tsv (check.sh's
# `step` says its columns), its seconds beside the p50 and p95 of the same
# host's earlier passing rows of that name. Past p95, or past a reading's own
# line, it warns; with fewer than 5 earlier rows there is no p95 to be past.
# Every step is said; a reading only when it warns, so a quiet run's board
# is its steps, each with its cost where its row has one: processor seconds,
# peak MiB and peak cores, which rows before 2026-12-03 lack and are read
# without. A warning fails nothing: this exits 0 unless there is no file to read.
#   python3 scripts/scoreboard.py [--all] [runs.tsv]
# --all: every name this host has, readings too, with its percentiles over
# all its runs, in place of the last run's board.
#   python3 scripts/scoreboard.py --peaks <samples>
# A step's peak MiB and peak cores from what check.sh's `step` sampled of it
# (`peaks`), printed for its row.
import bisect
import math
import sys
from pathlib import Path

RUNS = Path(__file__).resolve().parent.parent / "target/scoreboard/runs.tsv"


def percentile(seconds, q):  # nearest rank
    return sorted(seconds)[math.ceil(q * len(seconds)) - 1]


def read(path):  # each row padded to its 11 columns, an older one's cost empty
    return [(line.rstrip("\n").split("\t") + [""] * 11)[:11] for line in path.open()]


def cpu_seconds(time):  # ps's `time`: macOS [M]M:SS.ss, Linux [DD-]HH:MM:SS
    days, _, time = time.rpartition("-")
    return int(days or 0) * 86400 + sum(float(x) * 60**i for i, x in enumerate(reversed(time.split(":"))))


# A step's peak MiB and peak cores from its samples, check.sh's `step`'s:
# every 2 s a line `at <epoch seconds>`, then `<pid> <KiB resident> <ps
# time>` for each process of its group. Cores are processor seconds over
# seconds, each process's cumulative `time` less what it had the sample
# before (all of it, for one new since), summed, over the narrowest span
# of samples at least WINDOW s wide, so one sample's rounding is no peak
# (Linux's ps gives whole seconds). Not ps's %cpu: on macOS a decaying
# average over up to a minute and on Linux a process's whole life (ps(1)
# on each), so a step's burst reads low. A process born and ended between
# two samples goes unseen, as do a process's last 2 s, so this reads at or
# under the truth; `costs` never takes it under the step's average.
WINDOW = 10


def peaks(samples):
    ticks, now = [], {}  # [epoch seconds, KiB, cumulative processor seconds]
    for f in (line.split() for line in samples):
        if f[:1] == ["at"]:
            before, now = now, {}
            ticks.append([int(f[1]), 0, ticks[-1][2] if ticks else 0.0])
        elif len(f) == 3 and ticks:  # a line cut short as the step ended is no sample
            pid, kib, time = f
            now[pid] = cpu_seconds(time)
            ticks[-1][1] += int(kib)
            ticks[-1][2] += now[pid] - before.get(pid, 0.0)
    at, cores = [t[0] for t in ticks], 0.0
    for end, _, used in ticks:
        i = bisect.bisect_right(at, end - WINDOW) - 1
        if i >= 0:
            cores = max(cores, (used - ticks[i][2]) / (end - at[i]))
    return max((t[1] for t in ticks), default=0) // 1024, round(cores, 1)


# A step packs by what it bursts to, not its average: on 2026-12-03 `tests`
# averaged 1.2 cores and `scenes` 1.5, and packed together by those each took
# over twice its time alone (docs/CHECKS.md, "The slow steps, at once"). A row
# from before peak cores has no cost here, so a step with only such rows has
# no history and runs alone.
def costs(rows, host):
    """Each step's cost on `host`, from its rows that have one and ran
    whole, passed or could-not-judge (a failure may have ended early):
    ({name: (p95 cores, p95 MiB)}, {name: p95 seconds}), cores being its
    peak (`peaks`), never under its processor seconds over its seconds."""
    cost, took = {}, {}
    for _, _, at, _, name, verdict, seconds, _, cpu, peak, cores in rows:
        if at == host and verdict in ("passed", "could-not-judge"):
            took.setdefault(name, []).append(float(seconds))
            if cpu and peak and cores:
                cost.setdefault(name, []).append((max(float(cores), float(cpu) / max(float(seconds), 1)), float(peak)))
    p95 = {n: (percentile([c for c, _ in v], 0.95), percentile([m for _, m in v], 0.95)) for n, v in cost.items()}
    return p95, {n: percentile(v, 0.95) for n, v in took.items()}


def main(args):
    if args[:1] == ["--peaks"]:
        print(*peaks(open(args[1])))
        return 0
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
    for _, _, _, load, name, verdict, seconds, line, cpu, peak, cores in (r for r in rows if r[0] == last and "--all" not in args):
        past, took = earlier.get(name, []), float(seconds)
        said = f"no history (n {len(past)})"
        if len(past) >= 5:
            p95 = percentile(past, 0.95)
            said = f"p50 {percentile(past, 0.5):g} s, p95 {p95:g} s, n {len(past)}" + ("  WARNING past p95" if took > p95 else "")
        if line and took > float(line):
            said += f"  WARNING past its line of {line} s"
        cost = f"; cpu {cpu} s, peak {peak} MiB" + (f" and {cores} cores" if cores else "") if cpu and peak else ""
        if verdict != "reading" or "WARNING" in said:
            print(f"board      {name} {took:g} s: {said}; load {load}{cost}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

#!/usr/bin/env python3
# The slow steps of scripts/check.sh, run at once as far as this computer
# has room for them now (docs/CHECKS.md, "The slow steps, at once").
#
#     python3 scripts/schedule.py <queue>
#
# <queue> is what check.sh declared past its cheap steps, a line each, tab
# apart: `step <name> <argv...>`, `alone <name>` (run with nothing of the
# gate beside it) and `after <name> <other>` (start once <other> has ended).
#
# First each `cargo test` those commands run is built, one after another, so
# a step's cost on the board is its run, not a build. Then each step runs as
# `SVRNGS_ONE=<name> bash scripts/check.sh`, which runs that step alone with
# its limit, verdict, scoreboard row and the checks after it, in a session of
# its own; its output is printed whole when it ends. It exits 1 when any did.
#
# What a step costs has one home, the scoreboard (scoreboard.py `costs`).
# What is free is read from the whole computer each time a step could start,
# other sessions' load with it. `decide` is the one decision, pure; the rest
# is its I/O.
import ctypes
import os
import re
import shlex
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scoreboard  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
# Idle is read as processor ticks over the last TICK seconds, not the load
# average, whose 1-minute mean lags a step's start or end by about a minute
# and counts threads waiting, not cores used. A step started within SETTLE
# seconds counts at its whole cost against it: cargo's freshness check and a
# harness starting its browsers take a few seconds before it draws its share.
# And past SETTLE every running step's peak is held against the computer's
# whole, its cores and memory, for its whole run: a step's cost is its peak
# (scoreboard.py `costs`), and a reading taken in its lull, between two test
# binaries, would let in a step that then bursts beside it.
TICK = 2
SETTLE = 20


# Which of `queue`, in its order, start now: [(name, starts, why)]. `running`
# is each running step's seconds since it started, `costs` each step's
# (cores, MiB) from its history, `free` the computer's (idle cores, available
# MiB) now and `whole` its (cores, MiB) in all. A step with no history, or declared alone, runs with nothing of
# the gate beside it, and while it waits nothing starts. With nothing of the
# gate running, the first that may start does, at any load, so others' load
# alone never stops the gate.
def decide(queue, running, costs, free, whole, alone=(), after=None):
    cores, mib = free
    held = [costs[name] for name in running if name in costs]
    for name, age in running.items():
        if age < SETTLE and name in costs:
            cores, mib = cores - costs[name][0], mib - costs[name][1]
    cores = min(cores, whole[0] - sum(c for c, _ in held))
    mib = min(mib, whole[1] - sum(m for _, m in held))
    busy, said = dict(running), []
    for name in queue:
        lone = "declared alone" if name in alone else None if name in costs else "no history on this host"
        waits = [d for d in (after or {}).get(name, ()) if d in queue or d in busy]
        beside = next((n for n in busy if n in alone or n not in costs), None)
        need = costs.get(name, (0, 0))
        fits = f"needs {need[0]:.1f} cores and {need[1]:.0f} MiB; {max(cores, 0):.1f} and {max(mib, 0):.0f} free"
        if waits:
            said.append((name, False, f"waits for {waits[0]} to end"))
            continue
        if beside or (busy and lone):
            why = f"{beside} runs alone" if beside else f"{lone}, so it runs alone once {', '.join(busy)} end"
            said.append((name, False, why + ", and nothing starts meanwhile"))
            break
        if busy and (need[0] > cores or need[1] > mib):
            said.append((name, False, fits))
            continue
        said.append((name, True, fits if busy else "nothing of the gate is running, so it starts at any load" + (f" ({lone}: alone)" if lone else "")))
        busy[name] = 0
        cores, mib = cores - need[0], mib - need[1]
    return said


# Those that run alone first, as declared; then the longest first, so the
# last to end is never a long one started late.
def order(names, costs, seconds, alone=()):
    shares = {n: n in costs and n not in alone for n in names}
    return sorted(names, key=lambda n: (shares[n], -seconds.get(n, 0) if shares[n] else 0))


# Each `cargo test` a command runs, as `--no-run` takes it, once each; and
# the page, where any of them runs a test or builds it, once into `site`,
# the bytes that ship (build-web.sh's -Oz), which each step is handed
# (`handed`) in place of a build per test process (harness.rs `site`).
def builds(commands, site):
    out = []
    for said in (" ".join(argv) for argv in commands):
        page = re.search(r"cargo test|scripts/build-web\.sh(?! --lint)", said)
        made = [["scripts/build-web.sh", "--out", site]] if page else []
        for m in re.finditer(r"cargo test((?: [^&;|'\"]*)?)", said):
            args = shlex.split(m[1])
            args = args[: args.index("--")] if "--" in args else args
            made.append(["cargo", "test", "--no-run", "--quiet", *(a for a in args if a != "--quiet")])
        out += [b for b in made if b not in out]
    return out


# What a step's check.sh runs with: its name, and the page built once,
# `site`, when it was built (None when not, and each test builds its own).
def handed(name, site):
    return dict(os.environ, SVRNGS_ONE=name, **({"SVRNGS_TEST_SITE": site} if site else {}))


# (idle, all) processor ticks since boot, every core's together.
def ticks():
    if sys.platform == "darwin":
        mach = ctypes.CDLL(None)
        mach.mach_host_self.restype = ctypes.c_uint
        load, n = (ctypes.c_uint * 4)(), ctypes.c_uint(4)
        # HOST_CPU_LOAD_INFO (3): user, system, idle, nice.
        if mach.host_statistics(mach.mach_host_self(), 3, load, ctypes.byref(n)) != 0:
            raise OSError("host_statistics refused HOST_CPU_LOAD_INFO")
        return load[2], sum(load)
    cpu = [int(x) for x in Path("/proc/stat").read_text().split("\n", 1)[0].split()[1:]]
    return cpu[3] + cpu[4], sum(cpu)  # idle and iowait


# Memory to be had without pressure, and all there is, in MiB: on macOS the
# kernel's level, the percentage free it pages by, of hw.memsize; Linux's
# MemAvailable and MemTotal.
def memory_mib():
    if sys.platform == "darwin":
        level, total = (int(subprocess.check_output(["sysctl", "-n", k])) for k in ("kern.memorystatus_level", "hw.memsize"))
        return total * level / 100 / 2**20, total / 2**20
    info = Path("/proc/meminfo").read_text()
    return tuple(int(re.search(rf"{k}:\s+(\d+)", info)[1]) / 1024 for k in ("MemAvailable", "MemTotal"))


def run(path):
    steps, alone, after = {}, set(), {}
    for kind, name, *rest in (line.rstrip("\n").split("\t") for line in open(path)):
        if kind == "step":
            steps[name] = rest
        elif kind == "alone":
            alone.add(name)
        else:
            after.setdefault(name, []).append(rest[0])
    site, page = str(ROOT / f"target/web/gate-{os.getpid()}"), None
    for build in builds(steps.values(), site):
        began = time.time()
        made = subprocess.run(build, cwd=ROOT, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        page = site if site in build and made.returncode == 0 else page
        said = "built" if made.returncode == 0 else "not built, so each step that runs it says why"
        print(f"prebuild   {shlex.join(build)}: {said} ({time.time() - began:.0f} s)", flush=True)
    rows = scoreboard.read(scoreboard.RUNS) if scoreboard.RUNS.is_file() else []
    costs, seconds = scoreboard.costs(rows, os.uname().nodename.split(".")[0])
    queue, running, last, failed, said = order(list(steps), costs, seconds, alone), {}, ticks(), 0, {}
    try:
        while queue or running:
            for name, (child, began, out) in list(running.items()):
                if child.poll() is not None:
                    out.seek(0)
                    sys.stdout.write(out.read().decode(errors="replace"))
                    failed |= child.returncode != 0
                    del running[name]
            now = ticks()
            idle = os.cpu_count() * (now[0] - last[0]) / max(now[1] - last[1], 1)
            last, ages = now, {n: time.time() - began for n, (_, began, _) in running.items()}
            available, total = memory_mib()
            for name, starts, why in decide(queue, ages, costs, (idle, available), (os.cpu_count(), total), alone, after):
                if said.get(name) != re.sub(r"[\d.]+", "#", why):  # a wait is said again when its reason changes
                    said[name] = re.sub(r"[\d.]+", "#", why)
                    print(f"{'start' if starts else 'wait':<10} {name}: {why}", flush=True)
                if starts:
                    out = tempfile.TemporaryFile()
                    child = subprocess.Popen(["bash", "scripts/check.sh"], cwd=ROOT, env=handed(name, page),
                                             stdout=out, stderr=subprocess.STDOUT, start_new_session=True)
                    running[name] = (child, time.time(), out)
                    queue.remove(name)
            time.sleep(TICK if queue or running else 0)
    finally:  # ended early (TERM, a Ctrl-C): each running step's check.sh ends its own; the page goes at the end
        for child, _, _ in running.values():
            if child.poll() is None:
                os.killpg(child.pid, signal.SIGTERM)
        shutil.rmtree(site, ignore_errors=True)
    return failed


if __name__ == "__main__":
    for sig in (signal.SIGTERM, signal.SIGHUP, signal.SIGINT):
        signal.signal(sig, lambda *_: sys.exit(1))
    sys.exit(run(sys.argv[1]))

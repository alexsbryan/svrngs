"""Drive the release-mode scale instrument serially; emit one JSON row per trial."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import time


def trial(binary, test, n, rep):
    env = dict(os.environ, SVRNGS_SCALE_MEMBERS=str(n), SVRNGS_SCALE_ACTS="10000",
               SVRNGS_SCALE_ASLEEP=str(n // 5), SVRNGS_RING_MEMBERS=str(n),
               SVRNGS_RING_ASLEEP=str(n // 5), SVRNGS_RING_AWAY="0")
    started = time.monotonic()
    row = {"test": test, "n": n, "rep": rep, "start": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
           "load_start": os.getloadavg()}
    try:
        run = subprocess.run([binary, "--ignored", "--exact", "--nocapture", test],
                             env=env, text=True, stdout=subprocess.PIPE,
                             stderr=subprocess.STDOUT, timeout=240, check=False)
        output = run.stdout
        row["exit"] = run.returncode
    except subprocess.TimeoutExpired as exc:
        output = (exc.stdout or b"").decode(errors="replace")
        row["exit"] = "timeout"
    row.update(load_end=os.getloadavg(), elapsed_s=round(time.monotonic() - started, 3))
    lines = [line.split(" ", 1)[1] for line in output.splitlines()
             if line.startswith(("SCALE {", "RING {"))]
    if row["exit"] == 0 and len(lines) == 1:
        row["reading"] = json.loads(lines[0])
    else:
        row["output"] = output
    print(json.dumps(row, separators=(",", ":")), flush=True)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("binary", type=lambda s: str(Path(s).resolve(strict=True)))
    cli.add_argument("test", choices=["scale", "ring_join", "ring_lends", "ring_wake"])
    cli.add_argument("sizes", type=int, nargs="+")
    cli.add_argument("--repeats", type=int, default=3)
    args = cli.parse_args()
    for rep in range(1, args.repeats + 1):
        for n in args.sizes:
            trial(args.binary, args.test, n, rep)


if __name__ == "__main__":
    main()

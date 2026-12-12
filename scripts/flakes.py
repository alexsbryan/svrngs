#!/usr/bin/env python3
# Every flake whole checks have seen, from the `flaked <step> <test>` parts
# of the verdict notes scripts/verdicts.py writes (its header is the note's
# form), in every refs/notes/checks* ref: a Fedora's or a gate image's,
# fetched beside the Mac's, included (docs/CHECKS.md, "A fragile test is
# run again alone").
#
#     python3 scripts/flakes.py [--since <date>]
#
# Each test, its step, the runs it flaked in, the machines, and the run and
# commit it was last seen at, most often first. Its laws:
# scripts/tests/test_verdicts.py.
import sys
from collections import Counter

from verdicts import REF, git


def main(*args):
    since = args[1] if args[:1] == ("--since",) and len(args) == 2 else ""
    if args and not since:
        print("flakes: it takes nothing, or --since <date> (2026-12-01, as a note's <began> starts)")
        return 2
    tally, unnamed = {}, []
    for ref in git("for-each-ref", "--format=%(refname)", f"{REF}*").stdout.split():
        for pair in git("notes", "--ref", ref, "list").stdout.splitlines():
            blob, commit = pair.split()
            for line in git("cat-file", "-p", blob).stdout.splitlines():
                head, *parts = line.split("; ")
                words = head.split()
                if len(words) != 5 or words[3] != "exit" or words[2] < since:
                    continue
                named = [p.split(" ", 1)[1].rsplit(" ", 1) for p in parts if p.startswith("flaked ") and p.count(" ") >= 2]
                if not named:
                    unnamed += [(words[2], p.split(" ", 1)[1]) for p in parts if p.startswith("could-not-judge ")]
                for step, test in named:
                    seen = tally.setdefault((test, step), {"count": 0, "machines": set(), "last": ("", "")})
                    seen["count"] += 1
                    seen["machines"].add(f"{words[0]} {words[1]}")
                    seen["last"] = max(seen["last"], (words[2], commit[:8]))
    if not tally:
        print(f"flakes: no test named as flaked in any {REF}* note{f' since {since}' if since else ''}")
    for (test, step), seen in sorted(tally.items(), key=lambda kv: (-kv[1]["count"], kv[0])):
        print(f"{seen['count']:>4}  {test}  ({step})  on {', '.join(sorted(seen['machines']))}  last {seen['last'][0]} at {seen['last'][1]}")
    if unnamed:
        steps = Counter(step for _, step in unnamed)
        print(f"flakes: could-not-judge with no test named, {min(unnamed)[0]} to {max(unnamed)[0]}, times a step: "
              + ", ".join(f"{s} {n}" for s, n in steps.most_common())
              + " (a note before 2026-12-11 names no test; a step whose seam was not there to judge, no relay or no Podman, has none to name)")
    return 0


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:]))

#!/usr/bin/env python3
"""GitHub's own passes, noted on their commits in refs/notes/checks-github on origin, which release.sh build reads
beside a Mac's (scripts/verdicts.py holds the note's form; docs/CHECKS.md, "GitHub's passes").

    passes.py whole <run> <commit> <folder>   a whole check's, from its tier-whole-* artifacts in <folder>; with none
                                              there, as main skips it (`held`), the pull request's pass is main's too
    passes.py canonical <run> <commit>        the group gate's, which gate.sh noted here
    passes.py held <commit>                   exit 0 where the pull request that <commit> merged passed on the same code

Main's copy runs, and only on this repository's own commits (passes.yml): a fork's run could say anything.
"""
import json
import os
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import verdicts  # noqa: E402
from verdicts import ROOT, git  # noqa: E402

REF = f"{verdicts.REF}-github"


def fetched():
    git("fetch", "--quiet", "origin", f"+{REF}*:{REF}*")


def lines(commit, ref=REF):
    return git("notes", "--ref", ref, "show", commit).stdout.splitlines()


def merged(commit):
    """The head of the pull request `commit` merged, its objects here, or None."""
    api = subprocess.run(["gh", "api", f"repos/{os.environ['REPO']}/commits/{commit}/pulls"], capture_output=True, text=True)
    if api.returncode:
        sys.exit(f"passes: GitHub did not say what {commit[:8]} merged: {api.stderr.strip()}")
    for pull in json.loads(api.stdout):
        if pull.get("merge_commit_sha") == commit and pull.get("merged_at"):
            git("fetch", "--quiet", "origin", f"refs/pull/{pull['number']}/head")
            return pull["head"]["sha"]
    return None


def pass_of(commit):
    """The whole check's line `commit` takes from the pull request it merged, or None."""
    head = merged(commit)
    if not head or not verdicts.alike(head, commit):
        return None
    return next((l for l in lines(head) if l.startswith("Linux ") and l.split("; ")[0].endswith(" exit 0")), None)


def whole(run, commit, folder):
    shards = subprocess.run([ROOT / "scripts/ci/tier.sh", "shards"], capture_output=True, text=True, check=True).stdout.split()
    tiers = [Path(folder, f"tier-whole-{s}") for s in shards]
    if not any(t.is_dir() for t in tiers):
        return pass_of(commit)
    if [(t / "exit").read_text().strip() if (t / "exit").is_file() else None for t in tiers] != ["0"] * len(tiers):
        return None
    board = ROOT / "target/scoreboard"
    board.mkdir(parents=True, exist_ok=True)
    for name in ("runs.tsv", "flaked.tsv"):
        (board / name).write_text("".join((t / name).read_text() for t in tiers if (t / name).is_file()))
    # Every shard's rows bear the run's one start; an earlier run's, from the cache, bear theirs.
    began = max(r.split("\t")[0] for r in (board / "runs.tsv").read_text().splitlines())
    return verdicts.line("Linux", f"github-{run}", began, 0)


def canonical(run, commit):
    passed = [l.split() for l in lines(commit, verdicts.REF) if re.search(r" canonical passed ", l)]
    return " ".join(["Linux", f"github-{run}", *passed[-1][2:]]) if passed else None


def pushed(commit, line):
    """Notes `line`, again on what origin has now if another run's note went first."""
    for _ in range(5):
        fetched()
        if line in lines(commit):
            return print(f"passes: {commit[:8]} has it already: {line}")
        if verdicts.append(REF, commit, line):
            sys.exit(1)
        if not (push := git("push", "--quiet", "origin", f"{REF}:{REF}")).returncode:
            return None
    sys.exit(f"passes: {REF} did not push: {push.stderr.strip()}")


def main(what, *args):
    if what == "held":
        fetched()
        line = pass_of(args[0])
        print(f"passes: {args[0][:8]} " + (f"has the code of its pull request, which passed: {line}" if line else "has no pass from a pull request with its code"))
        return 0 if line else 1
    fetched()
    line = {"whole": whole, "canonical": canonical}[what](*args)
    if line is None:
        return print(f"passes: run {args[0]} is no whole pass of {args[1][:8]}, so nothing is noted")
    return pushed(args[1], line)


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:]))

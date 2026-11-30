#!/usr/bin/env python3
# What a person types and reads of the command changes only on the record
# (docs/CHECKS.md, "The interface's record"). Exit 0 holds, 1 broken.
#
# Every commit that changes a file in HELD says what changes, for whom, on a
# line of its body, `Interface: <what changes, for whom>`; one with none is
# broken, as scripts/trust_check.py holds the trust floor. Judged: the commits
# since the last release's tag (v*) that came after this file's own first
# commit, so history made before the record is not broken by it. What is not
# committed yet is judged by .githooks/commit-msg as it is made
# (`--staged <message file>`).
#
# `--page [<commit>]` prints the release's page instead: each commit since the
# last tag that changed a held file, with its `Interface:` lines, and the held
# files' diff, which scripts/release.sh shows before it signs.
import re
import subprocess
import sys
from pathlib import Path

# It judges the repository it is run in: check.sh, the hook and release.sh
# run it at the checkout's root, its laws (scripts/tests) in one made there.
ARGS = sys.argv[1:]
HELD = [
    # The verbs and flags the help says, which tests/words.rs holds the parser to.
    "crates/svrngs/src/help.txt",
    # Why the command stops, in a person's words, and each stop's exit code.
    "crates/svrngs/src/refusal.rs",
    # Why `svrngs update` stops, and whether that is exit 1 or 3.
    "crates/svrngs-node/src/update/refusal.rs",
]
SAID = re.compile(r"^Interface: \S", re.M)


def git(*args):
    return subprocess.run(["git", *args], capture_output=True, text=True)


# Each commit in `span` that changes a held file, oldest first, with its body.
def changes(*span):
    log = git("log", "--no-merges", "--reverse", "--format=%h%x00%B%x01", *span, "--", *HELD)
    if log.returncode != 0:
        sys.exit(f"interface: git log {' '.join(span)} failed, so the record could not be judged: {log.stderr.strip()}")
    return [(c, b) for c, _, b in (e.strip().partition("\x00") for e in log.stdout.split("\x01") if e.strip())]


def main():
    if ARGS[:1] == ["--staged"]:
        if git("diff", "--cached", "--quiet", "--", *HELD).returncode == 0 or SAID.search(Path(ARGS[1]).read_text()):
            return 0
        print(f"interface: this commit changes {', '.join(HELD)}, and its message has no 'Interface: <what changes, for whom>' line", file=sys.stderr)
        return 1
    commit = ARGS[1] if ARGS[:1] == ["--page"] and len(ARGS) > 1 else "HEAD"
    tag = git("describe", "--tags", "--abbrev=0", "--match", "v*", commit).stdout.strip()
    span = f"{tag}..{commit}" if tag else commit
    if ARGS[:1] == ["--page"]:
        print(f"The interface since {tag or 'the first commit'}, to {commit}: the help, and why the command and update stop.")
        for c, body in changes(span):
            print("\n".join(f"  {c} {l}" for l in body.splitlines() if SAID.match(l)) or f"  {c} gives no Interface: line")
        # With no tag, from git's empty tree: every held file is new.
        print(git("diff", "--stat", "--patch", tag or "4b825dc642cb6eb9a060e54bf8d69288fbee4904", commit, "--", *HELD).stdout or "No change to the interface.")
        return 0
    first = git("log", "--diff-filter=A", "--format=%H", commit, "--", "scripts/interface_check.py").stdout.split()
    if not first:
        print("interface: the record is not committed yet, so no commit is judged")
        return 0
    commits = changes(span, "--not", f"{first[-1]}^@")
    broken = [f"{c} changes a held file and its body gives no `Interface:` line" for c, b in commits if not SAID.search(b)]
    print(f"interface: {len(commits)} commits since {tag or 'the first'} change it" + "".join(f"\nBROKEN  {b}" for b in broken))
    return 1 if broken else 0


sys.exit(main())

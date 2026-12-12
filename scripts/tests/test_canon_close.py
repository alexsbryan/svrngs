"""Which canon areas close (scripts/canon_close.py): a repo.work.<branch> whose pull request merged or closed, a
repo.release.<tag> whose tag is on origin; no pull request, or a gh that fails, never closes. It runs the script in a
scratch git checkout with a fake `canon` and a fake `gh` first on PATH; git is real, its origin a local repo."""
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent.parent / "canon_close.py"

CANON = """#!/bin/sh
case "$1" in
  list) cat "$FAKE_DIR/list.json" ;;
  close) echo "$*" >>"$FAKE_DIR/closes"; echo "{\\"close\\": \\"$2\\"}" >>.canon/acts.jsonl ;;
esac
"""
# Answers by the branch after --head: <branch>.json is gh's output, <branch>.fail makes gh fail.
GH = """#!/bin/sh
b="$4"
[ -e "$FAKE_DIR/$b.fail" ] && { echo "gh: not logged in" >&2; exit 1; }
cat "$FAKE_DIR/$b.json" 2>/dev/null || echo "[]"
"""


# No GIT_* from outside: under the pre-commit hook GIT_INDEX_FILE would point these at the commit being made.
CLEAN = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}


def git(cwd, *args):
    return subprocess.run(["git", "-C", str(cwd), *args], check=True, capture_output=True, text=True, env=CLEAN).stdout


class CanonClose(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        self.fake, self.repo, origin = root / "fake", root / "repo", root / "origin"
        self.fake.mkdir()
        for name, body in (("canon", CANON), ("gh", GH)):
            (self.fake / name).write_text(body)
            (self.fake / name).chmod(0o755)
        for repo in (origin, self.repo):
            git(root, "init", "--quiet", str(repo))
            git(repo, "-c", "user.name=t", "-c", "user.email=t@t", "commit", "--quiet", "--allow-empty", "-m", "start")
        git(origin, "tag", "v1.22.0")
        git(self.repo, "remote", "add", "origin", str(origin))
        (self.repo / ".canon").mkdir()
        (self.repo / ".canon/acts.jsonl").write_text("{}\n")
        git(self.repo, "add", ".canon/acts.jsonl")
        git(self.repo, "-c", "user.name=t", "-c", "user.email=t@t", "commit", "--quiet", "-m", "acts")

    def areas(self, *areas):
        """A listing with one active ruling in each area, and a superseded one in repo.work.gone."""
        scopes = [[f"can-{i}", a] for i, a in enumerate(areas)] + [["can-old", "repo.work.gone"], ["can-r", "repo.rulings"]]
        commitments = [{"id": f"can-{i}", "status": {"status": "active"}} for i in range(len(areas))]
        commitments += [{"id": "can-old", "status": {"status": "superseded", "by": "can-x"}},
                        {"id": "can-r", "status": {"status": "active"}}]
        (self.fake / "list.json").write_text(json.dumps({"scopes": scopes, "commitments": commitments}))

    def pr(self, branch, state, number=7):
        url = f"https://github.com/o/r/pull/{number}"
        (self.fake / f"{branch}.json").write_text(json.dumps([{"state": state, "number": number, "url": url}]))

    def run_script(self, *args):
        env = {**CLEAN, "PATH": f"{self.fake}{os.pathsep}{os.environ['PATH']}", "FAKE_DIR": str(self.fake),
               "GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@t", "GIT_COMMITTER_NAME": "t",
               "GIT_COMMITTER_EMAIL": "t@t"}
        return subprocess.run([sys.executable, "-I", str(SCRIPT), *args], cwd=self.repo, env=env,
                              capture_output=True, text=True)

    def closes(self):
        f = self.fake / "closes"
        return f.read_text().splitlines() if f.exists() else []

    def head(self):
        return git(self.repo, "rev-parse", "HEAD")

    # Planted, watched failing: the MERGED pull request taken as open, so repo.work.done was never closed.
    def test_a_merged_pull_request_closes_its_area(self):
        self.areas("repo.work.done")
        self.pr("done", "MERGED")
        done = self.run_script()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn("closed  repo.work.done: https://github.com/o/r/pull/7 merged", done.stdout)
        self.assertEqual(self.closes(), ["close repo.work.done -m https://github.com/o/r/pull/7 merged"])

    def test_a_closed_pull_request_closes_its_area(self):
        self.areas("repo.work.dropped")
        self.pr("dropped", "CLOSED")
        done = self.run_script()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn("closed  repo.work.dropped: https://github.com/o/r/pull/7 closed", done.stdout)

    def test_no_pull_request_leaves_the_area_open_and_an_open_one_does_too(self):
        self.areas("repo.work.fresh", "repo.work.busy")
        self.pr("busy", "OPEN", 9)
        done = self.run_script()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn("open  repo.work.fresh: open, no pull request", done.stdout)
        self.assertIn("open  repo.work.busy: open, pull request #9 is open", done.stdout)
        self.assertNotIn("repo.work.gone", done.stdout)
        self.assertEqual(self.closes(), [])

    def test_gh_failing_is_could_not_judge_and_exit_1(self):
        self.areas("repo.work.unknown")
        (self.fake / "unknown.fail").touch()
        done = self.run_script()
        self.assertEqual(done.returncode, 1)
        self.assertIn("could-not-judge  repo.work.unknown: gh pr list --head unknown failed: gh: not logged in", done.stdout)
        self.assertEqual(self.closes(), [])

    def test_a_tag_on_origin_closes_its_release_area_and_one_missing_does_not(self):
        self.areas("repo.release.v1.22.0", "repo.release.v1.23.0")
        done = self.run_script()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn("closed  repo.release.v1.22.0: tag v1.22.0 is on origin", done.stdout)
        self.assertIn("open  repo.release.v1.23.0: open, tag v1.23.0 is not on origin", done.stdout)
        self.assertEqual(self.closes(), ["close repo.release.v1.22.0 -m tag v1.22.0 is on origin"])

    def test_commit_makes_no_commit_when_nothing_closed(self):
        self.areas("repo.work.fresh")
        before = self.head()
        done = self.run_script("--commit")
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(self.head(), before)

    def test_commit_commits_the_acts_alone_when_an_area_closed(self):
        self.areas("repo.work.done")
        self.pr("done", "MERGED")
        (self.repo / "other").write_text("not ours\n")
        git(self.repo, "add", "other")
        before = self.head()
        done = self.run_script("--commit")
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertNotEqual(self.head(), before)
        files = git(self.repo, "show", "--name-only", "--format=", "HEAD").split()
        self.assertEqual(files, [".canon/acts.jsonl"])


if __name__ == "__main__":
    unittest.main()

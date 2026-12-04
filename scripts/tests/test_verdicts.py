"""A whole check's verdict noted on its commit, and what a release needs of
the notes (scripts/verdicts.py), each in a repository of its own: verdicts.py
copied into it, a board of two runs, and notes planted."""
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
# Without git's own variables, as test_reach.py says why.
ENV = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
BEGAN = "2026-12-04T10:00:00Z"
ROWS = [
    # The run's: two steps passed, one could not be judged, one failed.
    (BEGAN, "tests", "passed"), (BEGAN, "keeper e2e", "could-not-judge"), (BEGAN, "browser", "failed"), (BEGAN, "reach", "passed"),
    # An earlier run's, which says nothing of this one.
    ("2026-12-03T09:00:00Z", "internet", "never-ran"),
]
SYSTEM = {"Darwin": "macOS"}.get(os.uname().sysname, os.uname().sysname)


class Verdicts(unittest.TestCase):
    def setUp(self):
        self.at = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.at)
        (self.at / "scripts").mkdir()
        shutil.copy(ROOT / "scripts/verdicts.py", self.at / "scripts/verdicts.py")
        (self.at / ".gitignore").write_text("target/\n__pycache__/\n")
        board = self.at / "target/scoreboard/runs.tsv"
        board.parent.mkdir(parents=True)
        board.write_text("".join(f"{run}\tabc\thost\t1.0\t{name}\t{verdict}\t3\n" for run, name, verdict in ROWS))
        for args in (["init", "-q"], ["add", "-A"], ["-c", "user.name=t", "-c", "user.email=t@t.invalid", "commit", "-qm", "one"]):
            self.git(*args)
        self.head = self.git("rev-parse", "HEAD")

    def git(self, *args):
        return subprocess.run(["git", *args], cwd=self.at, env=ENV, capture_output=True, text=True, check=True).stdout.strip()

    def verdicts(self, *args):
        out = subprocess.run([sys.executable, str(self.at / "scripts/verdicts.py"), *args], cwd=self.at, env=ENV, capture_output=True, text=True)
        return out.returncode, out.stdout

    def noted(self, ref="refs/notes/checks"):
        return subprocess.run(["git", "notes", "--ref", ref, "show", self.head], cwd=self.at, env=ENV, capture_output=True, text=True).stdout

    def plant(self, *lines, ref="refs/notes/checks"):
        for line in lines:
            self.git("-c", "user.name=t", "-c", "user.email=t@t.invalid", "notes", "--ref", ref, "append", "-m", line, self.head)

    def test_a_whole_run_notes_its_system_exit_and_each_step_it_did_not_pass(self):
        (self.at / "untracked").write_text("no file of the commit's, so no change to it\n")
        self.assertEqual(self.verdicts("note", self.head, BEGAN, "1")[0], 0)
        host = os.uname().nodename.split(".")[0]
        self.assertEqual(self.noted(), f"{SYSTEM} {host} {BEGAN} exit 1; could-not-judge keeper e2e; failed browser\n")
        # A second run's line is added to the note, not put in its place.
        self.verdicts("note", self.head, BEGAN, "1")
        self.assertEqual(self.noted().count(" exit 1"), 2)

    def test_a_run_whose_tree_changed_or_moved_notes_nothing_and_says_why(self):
        for began_on in ("", "0" * 40):  # changes as it began; another commit
            self.assertIn(f"no verdict noted on {self.head[:8]}: a whole run notes one only", self.verdicts("note", began_on, BEGAN, "0")[1])
        (self.at / ".gitignore").write_text("changed\n")
        self.assertIn("no verdict noted", self.verdicts("note", self.head, BEGAN, "0")[1])
        self.assertEqual(self.noted(), "")

    def test_a_release_needs_a_passing_whole_check_from_each_system(self):
        status, said = self.verdicts("judge", self.head)
        self.assertEqual(status, 1)
        self.assertIn("no whole check from macOS that exited 0", said)
        self.assertIn("no whole check from Linux that exited 0", said)
        self.plant(f"macOS mac {BEGAN} exit 0; could-not-judge keeper e2e")
        status, said = self.verdicts("judge", self.head)
        self.assertEqual(status, 1)
        self.assertNotIn("from macOS", said)
        self.assertIn("git fetch <that clone> refs/notes/checks:refs/notes/checks-<its name>", said)
        # Linux's that failed a step is none; its passing one, fetched to a ref of its own, is.
        self.plant(f"Linux box {BEGAN} exit 1; failed browser")
        self.assertEqual(self.verdicts("judge", self.head)[0], 1)
        self.plant(f"Linux box {BEGAN} exit 0; could-not-judge internet", ref="refs/notes/checks-box")
        self.assertEqual(self.verdicts("judge", self.head), (0, ""))

    def test_a_step_neither_system_could_judge_is_refused(self):
        self.plant(f"macOS mac {BEGAN} exit 0; could-not-judge internet", f"Linux box {BEGAN} exit 0; could-not-judge internet")
        status, said = self.verdicts("judge", self.head)
        self.assertEqual(status, 1)
        self.assertIn("could judge neither of internet", said)
        # One judged where the other could not: a pair holds.
        self.plant(f"Linux box {BEGAN} exit 0; could-not-judge keeper e2e")
        self.assertEqual(self.verdicts("judge", self.head)[0], 0)


if __name__ == "__main__":
    unittest.main()

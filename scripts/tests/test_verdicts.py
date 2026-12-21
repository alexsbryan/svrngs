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
        sandbox = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, sandbox)
        self.at = sandbox / "checkout"
        self.at.mkdir()
        (self.at / "scripts").mkdir()
        shutil.copy(ROOT / "scripts/verdicts.py", self.at / "scripts/verdicts.py")
        shutil.copy(ROOT / "scripts/flakes.py", self.at / "scripts/flakes.py")
        shutil.copy(ROOT / "scripts/release.sh", self.at / "scripts/release.sh")
        (self.at / "Cargo.toml").write_text('version = "0.0.0"\n')
        (self.at / ".gitignore").write_text("target/\n__pycache__/\n")
        board = self.at / "target/scoreboard/runs.tsv"
        board.parent.mkdir(parents=True)
        board.write_text("".join(f"{run}\tabc\thost\t1.0\t{name}\t{verdict}\t3\n" for run, name, verdict in ROWS))
        for args in (["init", "-q"], ["add", "-A"], ["-c", "user.name=t", "-c", "user.email=t@t.invalid", "commit", "-qm", "one"]):
            self.git(*args)
        self.head = self.git("rev-parse", "HEAD")

    def git(self, *args):
        return subprocess.run(["git", *args], cwd=self.at, env=ENV, capture_output=True, text=True, check=True).stdout.strip()

    def verdicts(self, *args, script="verdicts.py"):
        out = subprocess.run([sys.executable, str(self.at / "scripts" / script), *args], cwd=self.at, env=ENV, capture_output=True, text=True)
        return out.returncode, out.stdout

    def noted(self, ref="refs/notes/checks"):
        return subprocess.run(["git", "notes", "--ref", ref, "show", self.head], cwd=self.at, env=ENV, capture_output=True, text=True).stdout

    def plant(self, *lines, ref="refs/notes/checks", commit=None):
        for line in lines:
            self.git("-c", "user.name=t", "-c", "user.email=t@t.invalid", "notes", "--ref", ref, "append", "-m", line, commit or self.head)

    def test_a_whole_run_notes_its_system_exit_and_each_step_it_did_not_pass(self):
        self.assertEqual(self.verdicts("note", self.head, BEGAN, "1")[0], 0)
        host = os.uname().nodename.split(".")[0]
        self.assertEqual(self.noted(), f"{SYSTEM} {host} {BEGAN} exit 1; could-not-judge keeper e2e; failed browser\n")
        # A second run's line is added to the note, not put in its place.
        self.verdicts("note", self.head, BEGAN, "1")
        self.assertEqual(self.noted().count(" exit 1"), 2)

    def test_a_test_that_flaked_in_the_run_is_named_in_its_note(self):
        # The run's rerun rows, and an earlier run's, which says nothing of this one.
        (self.at / "target/scoreboard/flaked.tsv").write_text(f"{BEGAN}\tkeeper e2e\tkeeper::k::held\n2026-12-03T09:00:00Z\ttests\tplay::old\n")
        self.assertEqual(self.verdicts("note", self.head, BEGAN, "1")[0], 0)
        self.assertTrue(self.noted().endswith("; could-not-judge keeper e2e; failed browser; flaked keeper e2e keeper::k::held\n"))
        # A flaked part is not a step judge reads: the line still passes as macOS's.
        self.plant(f"macOS mac {BEGAN} exit 0; could-not-judge keeper e2e; flaked keeper e2e keeper::k::held", f"Linux box {BEGAN} exit 0; could-not-judge internet")
        self.plant(f"macOS mac {BEGAN} canonical passed fresh jump walk", f"Linux box {BEGAN} canonical passed fresh jump walk")
        self.assertEqual(self.verdicts("judge", self.head), (0, ""))

    def test_flakes_tallies_every_note_most_often_first_and_says_an_old_note_names_none(self):
        self.plant(f"macOS mac {BEGAN} exit 0; could-not-judge tests; flaked tests play::a; flaked tests play::b")
        self.git("-c", "user.name=t", "-c", "user.email=t@t.invalid", "commit", "--allow-empty", "-qm", "next")
        other = self.git("rev-parse", "HEAD")
        self.plant("Linux box 2026-12-05T08:00:00Z exit 0; could-not-judge tests; flaked tests play::a", ref="refs/notes/checks-box", commit=other)
        # An old-form note, before flakes were named, and a canonical line: neither is a flake.
        self.plant("macOS mac 2026-12-01T08:00:00Z exit 0; could-not-judge keeper e2e", f"macOS mac {BEGAN} canonical passed fresh jump walk", commit=other)
        status, said = self.verdicts(script="flakes.py")
        self.assertEqual(status, 0)
        lines = said.splitlines()
        self.assertEqual(lines[0], f"   2  play::a  (tests)  on Linux box, macOS mac  last 2026-12-05T08:00:00Z at {other[:8]}")
        self.assertEqual(lines[1], f"   1  play::b  (tests)  on macOS mac  last {BEGAN} at {self.head[:8]}")
        self.assertIn("could-not-judge with no test named, 2026-12-01T08:00:00Z to 2026-12-01T08:00:00Z, times a step: keeper e2e 1", lines[2])
        self.assertEqual(len(lines), 3)
        since = self.verdicts("--since", "2026-12-05", script="flakes.py")[1].splitlines()
        self.assertEqual(since, [f"   1  play::a  (tests)  on Linux box  last 2026-12-05T08:00:00Z at {other[:8]}"])

    def test_a_run_whose_tree_changed_or_moved_notes_nothing_and_says_why(self):
        for began_on in ("", "0" * 40):  # changes as it began; another commit
            self.assertIn(f"no verdict noted on {self.head[:8]}: a whole run notes one only", self.verdicts("note", began_on, BEGAN, "0")[1])
        (self.at / ".gitignore").write_text("changed\n")
        self.assertIn("no verdict noted", self.verdicts("note", self.head, BEGAN, "0")[1])
        self.assertEqual(self.noted(), "")

    def test_a_preexisting_untracked_file_prevents_a_commit_verdict(self):
        self.assertEqual(self.verdicts("clean")[0], 0)
        (self.at / "untracked").write_text("not in the commit\n")
        status, said = self.verdicts("clean")
        self.assertEqual(status, 1)
        self.assertIn("tracked or untracked files differ", said)
        self.assertIn("no verdict noted", self.verdicts("note", self.head, BEGAN, "0")[1])
        self.assertEqual(self.noted(), "")

    def test_an_untracked_file_created_after_the_clean_probe_prevents_a_verdict(self):
        self.assertEqual(self.verdicts("clean")[0], 0)
        (self.at / "later").write_text("not in the commit\n")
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
        self.plant(f"macOS mac {BEGAN} canonical passed fresh jump walk")
        self.plant(f"Linux box {BEGAN} canonical passed fresh jump walk", ref="refs/notes/checks-box")
        self.assertEqual(self.verdicts("judge", self.head), (0, ""))

    def test_a_step_neither_system_could_judge_is_refused(self):
        self.plant(f"macOS mac {BEGAN} exit 0; could-not-judge internet", f"Linux box {BEGAN} exit 0; could-not-judge internet")
        status, said = self.verdicts("judge", self.head)
        self.assertEqual(status, 1)
        self.assertIn("could judge neither of internet", said)
        # One judged where the other could not: a pair holds.
        self.plant(f"Linux box {BEGAN} exit 0; could-not-judge keeper e2e")
        self.plant(f"macOS mac {BEGAN} canonical passed fresh jump walk", f"Linux box {BEGAN} canonical passed fresh jump walk")
        self.assertEqual(self.verdicts("judge", self.head)[0], 0)

    def test_canonical_release_evidence_requires_all_three_parts_on_this_commit_from_both_systems(self):
        self.plant(f"macOS mac {BEGAN} exit 0", f"Linux box {BEGAN} exit 0")
        self.assertIn("no canonical group gate", self.verdicts("judge", self.head)[1])
        self.plant(f"macOS mac {BEGAN} canonical passed fresh jump walk")
        self.plant(f"Linux box {BEGAN} canonical passed fresh jump")
        self.plant(f"Linux box {BEGAN} canonical failed fresh jump walk")
        self.assertEqual(self.verdicts("judge", self.head)[0], 1)
        self.plant(f"Linux box {BEGAN} canonical passed fresh jump walk")
        self.assertEqual(self.verdicts("judge", self.head), (0, ""))
        other = self.commits({"src.rs": "changed\n"})
        self.plant(f"macOS mac {BEGAN} exit 0", f"Linux box {BEGAN} exit 0", commit=other)
        self.assertIn("no canonical group gate", self.verdicts("judge", other)[1])

    def commits(self, files):
        for name, text in files.items():
            (self.at / name).parent.mkdir(parents=True, exist_ok=True)
            (self.at / name).write_text(text)
        self.git("add", "-A")
        self.git("-c", "user.name=t", "-c", "user.email=t@t.invalid", "commit", "--allow-empty", "-qm", "next")
        return self.git("rev-parse", "HEAD")

    def test_a_pass_is_for_the_code_so_a_release_s_words_and_version_need_no_other(self):
        lock = '[[package]]\nname = "svrngs"\nversion = "{}"\n\n[[package]]\nname = "serde"\nversion = "{}"\n'
        checked = self.commits({"Cargo.lock": lock.format("0.0.0", "1.0.1"), "src.rs": "code\n"})
        # The Mac's and Linux's on two commits with the same code: together they are the release's.
        self.plant(f"macOS mac {BEGAN} exit 0", f"macOS mac {BEGAN} canonical passed fresh jump walk", commit=checked)
        merged = self.commits({})
        self.plant(f"Linux github-1 {BEGAN} exit 0", f"Linux github-1 {BEGAN} canonical passed fresh jump walk", ref="refs/notes/checks-github", commit=merged)
        release = self.commits({"RELEASES.md": "## V0.1.0\n", "contract/released/1.0.yaml": "frozen\n",
                                "Cargo.toml": 'version = "0.1.0"\n', "Cargo.lock": lock.format("0.1.0", "1.0.1")})
        self.assertEqual(self.verdicts("judge", release), (0, ""))
        for changed in ({"src.rs": "other code\n"}, {"contract/svrngs.yaml": "grown\n"}, {"notes/RELEASES.md": "not the release's\n"},
                        {"Cargo.toml": 'version = "0.1.0"\nlto = "fat"\n'}, {"Cargo.lock": lock.format("0.1.0", "1.0.2")}):
            with self.subTest(changed=changed):
                self.git("checkout", "-q", "--detach", release)
                status, said = self.verdicts("judge", self.commits(changed))
                self.assertEqual(status, 1)
                self.assertIn("no whole check from macOS", said)
                self.assertIn("no canonical group gate passed fresh jump walk on Linux", said)

    def test_canonical_note_is_bound_to_a_clean_tree_and_the_commit_at_its_start(self):
        ref = "refs/notes/checks"
        self.assertEqual(self.verdicts("canonical-note", "0" * 40, BEGAN, "passed", "fresh jump walk")[0], 1)
        self.assertEqual(self.noted(ref), "")
        self.assertEqual(self.verdicts("canonical-note", self.head, BEGAN, "passed", "fresh jump walk")[0], 0)
        self.assertIn(f"{SYSTEM} ", self.noted(ref))
        self.assertIn(f"{BEGAN} canonical passed fresh jump walk", self.noted(ref))
        (self.at / "untracked").write_text("not in the commit\n")
        self.assertEqual(self.verdicts("canonical-note", self.head, BEGAN, "passed", "fresh jump walk")[0], 1)
        self.assertEqual(self.noted(ref).count(" canonical passed fresh jump walk"), 1)

    def test_release_build_refuses_missing_canonical_evidence_before_it_builds(self):
        self.plant(f"macOS mac {BEGAN} exit 0")
        self.plant(f"Linux box {BEGAN} exit 0")
        self.git("remote", "add", "origin", ".")
        run = subprocess.run(["bash", "scripts/release.sh", "build", self.head], cwd=self.at, env=ENV, capture_output=True, text=True)
        self.assertEqual(run.returncode, 1)
        self.assertIn("canonical group gate", run.stderr)
        self.assertFalse((self.at.parent / "svrngs-release").exists())


if __name__ == "__main__":
    unittest.main()

"""GitHub's passes, noted on origin (scripts/ci/passes.py), in a clone of an origin of its own, `gh` a stand-in that
says which pull request a commit merged. Planted, each watched failing: a shard's failed exit read as a pass; a merge
whose code differs from its pull request's taking its pass."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
ENV = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
BEGAN, EARLIER = "2026-12-21T14:45:18Z", "2026-12-20T10:00:00Z"
SHARDS = ("browsers", "computers", "rest")


class Passes(unittest.TestCase):
    def setUp(self):
        self.top = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.top)
        self.at = self.top / "checkout"
        (self.at / "scripts/ci").mkdir(parents=True)
        for name in ("verdicts.py", "ci/passes.py", "ci/tier.sh"):
            shutil.copy(ROOT / "scripts" / name, self.at / "scripts" / name)
        (self.at / ".gitignore").write_text("target/\n__pycache__/\n")
        (self.at / "Cargo.toml").write_text('version = "1.0.0"\n')
        self.git("init", "-q", "-b", "main")
        subprocess.run(["git", "init", "-q", "--bare", str(self.top / "origin.git")], env=ENV, check=True)
        self.git("remote", "add", "origin", str(self.top / "origin.git"))
        self.base = self.commit("one", "code\n")
        (self.top / "bin").mkdir()
        gh = self.top / "bin/gh"
        gh.write_text(f'#!/bin/sh\ncat "{self.top}/pulls.json"\n')
        gh.chmod(0o755)
        self.pulls()

    def git(self, *args):
        who = ["-c", "user.name=t", "-c", "user.email=t@t.invalid"]
        return subprocess.run(["git", *who, *args], cwd=self.at, env=ENV, capture_output=True, text=True, check=True).stdout.strip()

    def commit(self, said, code):
        (self.at / "src.rs").write_text(code)
        self.git("add", "-A")
        self.git("commit", "-q", "--allow-empty", "-m", said)
        self.git("push", "-q", "-f", "origin", "HEAD:main")
        return self.git("rev-parse", "HEAD")

    def pulls(self, *merges):
        """Each a pull request's number, its head and the commit that merged it."""
        for number, head, _ in merges:
            self.git("push", "-q", "-f", "origin", f"{head}:refs/pull/{number}/head")
        (self.top / "pulls.json").write_text(json.dumps(
            [{"number": n, "head": {"sha": h}, "merge_commit_sha": m, "merged_at": BEGAN} for n, h, m in merges]))

    def tiers(self, **exits):
        """A run's downloaded artifacts: every shard's rows and exit, `exits` changing one's; None leaves it out."""
        folder = Path(tempfile.mkdtemp(dir=self.top))
        rows = {"browsers": [("app laws", "could-not-judge")], "computers": [("scenes", "passed")], "rest": [("tests", "could-not-judge")]}
        for shard in SHARDS:
            exit = exits.get(shard, "0")
            if exit is None:
                continue
            (folder / f"tier-whole-{shard}").mkdir()
            (folder / f"tier-whole-{shard}/exit").write_text(f"{exit}\n")
            board = [(EARLIER, "old step", "failed"), *((BEGAN, *r) for r in rows[shard])]
            (folder / f"tier-whole-{shard}/runs.tsv").write_text("".join(f"{r}\tabc\thost\t1.0\t{s}\t{v}\t3\n" for r, s, v in board))
        (folder / "tier-whole-rest" / "flaked.tsv").write_text(f"{BEGAN}\ttests\tlend::a\n")
        return folder

    def passes(self, *args):
        env = {**ENV, "PATH": f"{self.top / 'bin'}:{ENV['PATH']}", "REPO": "o/r"}
        out = subprocess.run([sys.executable, "scripts/ci/passes.py", *map(str, args)], cwd=self.at, env=env, capture_output=True, text=True)
        return out.returncode, out.stdout + out.stderr

    def noted(self, commit):
        """What origin has, not this clone."""
        out = subprocess.run(["git", "--git-dir", str(self.top / "origin.git"), "notes", "--ref", "refs/notes/checks-github", "show", commit],
                             env=ENV, capture_output=True, text=True)
        return out.stdout.splitlines()

    def test_a_whole_run_is_noted_on_origin_as_linux_s_with_what_it_could_not_judge(self):
        said = f"Linux github-7 {BEGAN} exit 0; could-not-judge app laws; could-not-judge tests; flaked tests lend::a"
        self.assertEqual(self.passes("whole", 7, self.base, self.tiers())[0], 0)
        self.assertEqual(self.noted(self.base), [said])
        # The same run again adds nothing; another clone's note, on origin since, is kept.
        self.git("update-ref", "-d", "refs/notes/checks-github")
        self.assertEqual(self.passes("whole", 7, self.base, self.tiers())[0], 0)
        self.assertEqual(self.noted(self.base), [said])

    def test_a_run_short_of_a_shard_or_with_one_failed_notes_nothing(self):
        for exits in ({"computers": "1"}, {"browsers": None}):
            with self.subTest(exits=exits):
                status, said = self.passes("whole", 7, self.base, self.tiers(**exits))
                self.assertEqual((status, self.noted(self.base)), (0, []), said)
                self.assertIn("is no whole pass", said)

    def test_main_takes_its_pull_request_s_pass_where_the_code_is_the_same_alone(self):
        head = self.commit("the pull request", "new code\n")
        empty = Path(tempfile.mkdtemp(dir=self.top))
        self.git("checkout", "-q", "--detach", self.base)
        merge = self.commit("merged (#3)", "new code\n")
        self.pulls((3, head, merge))
        self.assertEqual(self.passes("held", merge)[0], 1, "held before the pull request passed")
        self.passes("whole", 7, head, self.tiers())
        self.assertEqual(self.passes("held", merge)[0], 0)
        self.passes("whole", 8, merge, empty)
        self.assertEqual(self.noted(merge), self.noted(head))
        # Merged beside something else: main's code is not what passed.
        self.git("checkout", "-q", "--detach", self.base)
        other = self.commit("merged (#3), main having moved", "new code\nand main's\n")
        self.pulls((3, head, other))
        self.assertEqual(self.passes("held", other)[0], 1)
        self.passes("whole", 9, other, empty)
        self.assertEqual(self.noted(other), [])

    def test_the_group_gate_s_pass_is_noted_and_its_failure_is_not(self):
        note = ["notes", "--ref", "checks", "append", "-m"]
        self.git(*note, f"Linux box {BEGAN} canonical failed fresh jump walk", self.base)
        self.passes("canonical", 5, self.base)
        self.assertEqual(self.noted(self.base), [])
        self.git(*note, f"Linux box {BEGAN} canonical passed fresh jump walk", self.base)
        self.assertEqual(self.passes("canonical", 5, self.base)[0], 0)
        self.assertEqual(self.noted(self.base), [f"Linux github-5 {BEGAN} canonical passed fresh jump walk"])


if __name__ == "__main__":
    unittest.main()

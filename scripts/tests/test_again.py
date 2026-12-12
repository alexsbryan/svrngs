"""A fragile test that failed is run again alone (scripts/again.py): what it
reads of cargo's output, what it narrows a `cargo test` to, and its verdict,
with a `cargo` of the test's own that fails or passes as it is told."""
import os
import shlex
import shutil
import sys
import tempfile
import unittest
from unittest import mock
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import again  # noqa: E402

# cargo 1.90's words for two binaries that failed under --quiet --no-fail-fast.
TWO = """
failures:

---- m::bad_one stdout ----
thread 'm::bad_one' panicked at tests/a.rs:1:1:
    failures: an indented line a test printed

failures:
    m::bad_one

test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `-p svrngs --test play`

failures:
    t::unit_bad
    t::other

test result: FAILED. 0 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `-p svrngs-node --lib`
error: 2 targets failed:
    `-p svrngs --test play`
    `-p svrngs-node --lib`
"""
FAILED = [(["-p", "svrngs", "--test", "play"], ["m::bad_one"]), (["-p", "svrngs-node", "--lib"], ["t::unit_bad", "t::other"])]


class Read(unittest.TestCase):
    def test_each_failed_binary_is_read_with_its_tests(self):
        self.assertEqual(again.failures(TWO), FAILED)

    def test_output_that_is_not_cargo_s_list_is_not_read(self):
        self.assertIsNone(again.failures("failed: still running at its limit\n"))
        # A count that disagrees with the names listed: not read, so not run again.
        self.assertIsNone(again.failures(TWO.replace("1 passed; 1 failed", "1 passed; 3 failed")))

    def test_a_test_is_named_as_seams_tsv_names_it(self):
        self.assertEqual(again.key(FAILED[0][0], "m::bad_one"), "play::m::bad_one")
        self.assertEqual(again.key(FAILED[1][0], "t::unit_bad"), "svrngs_node::t::unit_bad")
        self.assertIsNone(again.key(["--bin", "svrngs"], "x"))


class Narrowed(unittest.TestCase):
    def test_a_cargo_test_becomes_one_run_for_each_failed_test(self):
        argv = ["--locked", "--quiet", "--workspace", "--test", "browser", "--features", "x", "copper", "--", "--skip", "playback::", "--ignored", "--test-threads=8"]
        self.assertEqual(
            again.narrowed(argv, FAILED[:1]),
            [["test", "--locked", "--quiet", "--features", "x", "-p", "svrngs", "--test", "play", "--", "--ignored", "--exact", "m::bad_one", "--test-threads=1"]],
        )
        self.assertEqual(len(again.narrowed(["--quiet", "--no-fail-fast"], FAILED)), 3)

    def test_a_build_alone_is_left_as_it_is(self):
        self.assertIsNone(again.narrowed(["--no-run", "-p", "svrngs"], FAILED))


class Verdict(unittest.TestCase):
    def setUp(self):
        self.at = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.at)
        (self.at / "docs").mkdir()
        (self.at / "docs/seams.tsv").write_text("play::m::bad_one\tQ\tfragile\nsvrngs_node::t::unit_bad\t-\tdeterministic\n")
        self.out = self.at / "out"
        # A `cargo` that says what it was asked and ends as CARGO_ENDS tells it.
        (self.at / "bin").mkdir()
        cargo = self.at / "bin/cargo"
        cargo.write_text(f'#!/bin/sh\necho "$@" >>{self.at}/asked\nexit ${{CARGO_ENDS:-0}}\n')
        cargo.chmod(0o755)
        self.path = os.environ["PATH"]
        os.environ["PATH"] = f"{self.at / 'bin'}{os.pathsep}{self.path}"
        self.addCleanup(os.environ.__setitem__, "PATH", self.path)
        self.addCleanup(os.environ.pop, "CARGO_ENDS", None)

    def run_again(self, text):
        self.out.write_text(text)
        return again.main("tests", self.out, ["sh", "-c", "cargo test --quiet --no-fail-fast"], root=self.at)

    def one(self):
        return TWO[:TWO.index("failures:\n    t::unit_bad")]

    def test_a_fragile_test_that_passes_alone_is_could_not_judge_and_named(self):
        stale = self.at / "target/acceptance/old/cy/svrngs.log"
        stale.parent.mkdir(parents=True)
        stale.write_text("old acceptance run\n")
        self.assertEqual(self.run_again(self.one()), 0)
        self.assertEqual((self.at / "asked").read_text(), "test --quiet -p svrngs --test play -- --exact m::bad_one --test-threads=1\n")
        self.assertIn("play::m::bad_one", (self.at / "target/could-not-judge/tests.step").read_text())
        # Not in a whole run, so no row for the verdict's note; check.sh's own run sets the variable, so it is cleared here.
        with mock.patch.dict(os.environ):
            os.environ.pop("SVRNGS_RUN_BEGAN", None)
            shutil.rmtree(self.at / "target")
            self.assertEqual(self.run_again(self.one()), 0)
            self.assertFalse((self.at / "target/scoreboard/flaked.tsv").exists())
            os.environ["SVRNGS_RUN_BEGAN"] = "2026-12-11T00:00:00Z"
            self.assertEqual(self.run_again(self.one()), 0)
        self.assertEqual((self.at / "target/scoreboard/flaked.tsv").read_text(), "2026-12-11T00:00:00Z\ttests\tplay::m::bad_one\n")
        self.assertEqual((self.at / "target/again/tests.log").read_text(), self.one())
        self.assertFalse((self.at / "target/again/first/acceptance").exists())

    def test_the_failed_run_s_computer_logs_survive_the_rerun(self):
        log = self.at / "target/acceptance/g_crash_02/cy/svrngs.log"
        log.parent.mkdir(parents=True)
        log.write_text("failed run\n")
        self.out.write_text(self.one())
        cmd = ["sh", "-c", f"printf 'rerun\\n' > {shlex.quote(str(log))}; cargo test --quiet --no-fail-fast"]
        self.assertEqual(again.main("acceptance", self.out, cmd, root=self.at), 0)
        self.assertEqual(log.read_text(), "rerun\n")
        kept = self.at / "target/again/first/acceptance/g_crash_02/cy/svrngs.log"
        self.assertEqual(kept.read_text(), "failed run\n")

    def test_the_failed_run_s_scene_logs_are_kept_before_the_rerun_writes_over_them(self):
        lin = self.at / "target/scenes/hold-chromium/lin"
        (lin / "svrngs/store").mkdir(parents=True)
        (lin / "svrngs.log").write_text("the failed run's decisions")
        (lin / "svrngs/store/blob").write_text("no log")
        self.assertEqual(self.run_again(self.one()), 0)
        kept = self.at / "target/again/tests-scenes/hold-chromium/lin"
        self.assertEqual((kept / "svrngs.log").read_text(), "the failed run's decisions")
        self.assertFalse((kept / "svrngs/store/blob").exists())

    def test_a_fragile_test_that_fails_again_stays_failed(self):
        os.environ["CARGO_ENDS"] = "101"
        self.assertEqual(self.run_again(self.one()), 1)
        self.assertFalse((self.at / "target/could-not-judge/tests.step").exists())

    def test_a_test_seams_tsv_does_not_call_fragile_is_not_run_again(self):
        self.assertEqual(self.run_again(TWO), 1)
        self.assertFalse((self.at / "asked").exists())

    def test_more_failures_than_a_flake_are_not_run_again(self):
        many = "".join(f"play::t{i}\tQ\tfragile\n" for i in range(6))
        (self.at / "docs/seams.tsv").write_text(many)
        names = "".join(f"    t{i}\n" for i in range(6))
        text = f"failures:\n{names}\ntest result: FAILED. 0 passed; 6 failed; 0 ignored;\n\nerror: test failed, to rerun pass `-p svrngs --test play`\n"
        self.assertEqual(self.run_again(text), 1)
        self.assertFalse((self.at / "asked").exists())


if __name__ == "__main__":
    unittest.main()

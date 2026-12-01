"""The interface's record (scripts/interface_check.py), judged over a
repository made here: a release tagged, then commits after it. No GIT_*
variable reaches git, so under the pre-commit hook it never writes the
index of the commit being made."""
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

CHECK = Path(__file__).resolve().parent.parent / "interface_check.py"
HELP = "crates/svrngs/src/help.txt"
REFUSAL = "crates/svrngs-node/src/update/refusal.rs"
ENV = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")} | {
    "GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@t", "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@t"}


class Record(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.root = Path(self.dir.name)
        self.git("init", "-q")
        self.commit(HELP, "the help, before the release")
        self.git("tag", "v1.0.0")

    def tearDown(self):
        self.dir.cleanup()

    def git(self, *args):
        subprocess.run(["git", "-C", str(self.root), "-c", "core.hooksPath=/dev/null", "-c", "tag.gpgSign=false",
                        "-c", "commit.gpgSign=false", *args], check=True, env=ENV, capture_output=True)

    def commit(self, path, message):
        file = self.root / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(file.read_text() + "x\n" if file.exists() else "x\n")
        self.git("add", path)
        self.git("commit", "-q", "-m", message)

    def check(self, *args):
        return subprocess.run([sys.executable, str(CHECK), *args], cwd=self.root, capture_output=True, text=True, env=ENV)

    def test_a_change_before_the_record_is_not_broken_by_it(self):
        self.commit(HELP, "a flag added, said nowhere, before the record")
        self.commit("scripts/interface_check.py", "the record")
        said = self.check()
        self.assertEqual(said.returncode, 0, said.stdout)
        self.assertIn("0 commits since v1.0.0", said.stdout)

    def test_a_change_with_its_line_holds_and_one_without_is_broken(self):
        self.commit("scripts/interface_check.py", "the record")
        self.commit(HELP, "a verb added\n\nInterface: `svrngs wave`, new, for everyone")
        self.commit("crates/svrngs/src/cli.rs", "the parser alone: not held")
        said = self.check()
        self.assertEqual(said.returncode, 0, said.stdout)
        self.assertIn("1 commits since v1.0.0", said.stdout)
        self.commit(REFUSAL, "update's words changed, said nowhere")
        said = self.check()
        self.assertEqual(said.returncode, 1, said.stdout)
        self.assertIn("gives no `Interface:` line", said.stdout)

    def test_a_change_before_the_last_release_is_not_judged_again(self):
        self.commit("scripts/interface_check.py", "the record")
        self.commit(HELP, "uncited, then released")
        self.git("tag", "v1.1.0")
        said = self.check()
        self.assertEqual(said.returncode, 0, said.stdout)
        self.assertIn("0 commits since v1.1.0", said.stdout)

    def test_a_staged_change_needs_the_line_in_its_message(self):
        (self.root / HELP).write_text("y\n")
        self.git("add", HELP)
        message = self.root / "MSG"
        message.write_text("the help changed\n")
        self.assertEqual(self.check("--staged", str(message)).returncode, 1)
        message.write_text("the help changed\n\nInterface: `--as` is said first, for everyone\n")
        self.assertEqual(self.check("--staged", str(message)).returncode, 0)

    def test_the_page_shows_each_line_and_the_diff(self):
        self.commit(HELP, "a verb added\n\nInterface: `svrngs wave`, new, for everyone")
        self.commit(HELP, "uncited")
        page = self.check("--page").stdout
        self.assertIn("Interface: `svrngs wave`, new, for everyone", page)
        self.assertIn("gives no Interface: line", page)
        self.assertIn("+x", page)


if __name__ == "__main__":
    unittest.main()

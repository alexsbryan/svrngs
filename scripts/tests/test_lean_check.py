"""What the release leaves out of the tree it builds (scripts/lean_check.py
--unshipped, which release.sh build deletes first) never holds a file the
release compiles in; and the compiler's record of what it read is refused
when it is missing or older than a file it names, never read."""
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
from lean_check import Unjudged, depinfo  # noqa: E402


def embedded():
    """The files crates/svrngs-node/build.rs reads in with include_str!
    through src/shelf.txt, by build.rs's own rule, written apart from
    lean_check.py's: each line's index.html, index.js and the files its third
    field names, in its folder under apps/."""
    listed = (ROOT / "crates/svrngs-node/src/shelf.txt").read_text().splitlines()
    for fields in (l.split("\t") for l in listed if l.strip() and not l.startswith("#")):
        _, app, beside = fields
        for f in ["index.html", "index.js", *beside.split(" ")]:
            yield f"apps/{app}/{f}"


class Unshipped(unittest.TestCase):
    def test_no_file_the_shelf_embeds_leaves_the_release_tree(self):
        out = subprocess.run([sys.executable, "-I", "scripts/lean_check.py", "--unshipped"], cwd=ROOT,
                             capture_output=True, text=True, check=True).stdout
        shelf = sorted(embedded())
        self.assertTrue(shelf, "shelf.txt lists no app")
        self.assertEqual(sorted(set(shelf) & set(out.splitlines())), [],
                         "release.sh build would delete these, and build.rs could not embed them")


class Record(unittest.TestCase):
    def test_a_record_missing_or_older_than_a_file_it_names_is_refused(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d).resolve()
            record, read = root / "deps/a-1.d", root / "src/a b.rs"
            read.parent.mkdir()
            read.write_text("")
            with self.assertRaisesRegex(Unjudged, "is missing: remove target/lean-check"):
                depinfo(record, root)
            # rustc's form: the record first, then each file it read, a
            # space in a path escaped, relative to the workspace or absolute.
            record.parent.mkdir()
            record.write_text(f"{record}: src/a\\ b.rs {root}/src/../src/a\\ b.rs\n\nsrc/a\\ b.rs:\n")
            self.assertEqual(depinfo(record, root), {read})
            later = record.stat().st_mtime + 1
            os.utime(read, (later, later))
            with self.assertRaisesRegex(Unjudged, "is older than .*a b.rs, which it names"):
                depinfo(record, root)


if __name__ == "__main__":
    unittest.main()

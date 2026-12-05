"""What the release leaves out of the tree it builds (scripts/lean_check.py
--unshipped, which release.sh build deletes first) never holds a file the
release compiles in."""
import subprocess
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent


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


if __name__ == "__main__":
    unittest.main()

"""What the release leaves out of the tree it builds (scripts/lean_check.py
--unshipped, which release.sh build deletes first) never holds a file the
release compiles in; the compiler's record of what it read is refused
when it is missing or older than a file it names, never read; and a test
starts podman only by one of PODMAN_HOMES; and a file GENERATED lists names
what makes it, which is counted wherever it lives."""
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parent.parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import lean_check  # noqa: E402
from lean_check import Unjudged, built, code, depinfo  # noqa: E402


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


class Comments(unittest.TestCase):
    def test_a_hash_drops_a_line_only_in_a_kind_where_it_starts_a_comment(self):
        self.assertEqual(code("#lent > h1 { margin: 0; }\n/* why */\n", ".css"), ["#lent > h1 { margin: 0; }"])
        self.assertEqual(code('<a href="#top">top</a>\n#x\n', ".html"), ['<a href="#top">top</a>', "#x"])
        for kind in (".yaml", ".yml", ".service", ".desktop", ".install", ".ps1", ".py", ".sh", ""):
            self.assertEqual(code("# why\nkey = 1\n", kind), ["key = 1"], kind)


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


class Built(unittest.TestCase):
    def test_a_dev_dependency_is_never_built_whatever_its_features_spell(self):
        # A `[` in a dev line's features once ended lean_check's dev section there, so a later dev crate counted.
        with tempfile.TemporaryDirectory() as d:
            root = Path(d).resolve()
            for name, manifest in {
                "app": '[package]\nname = "app"\n[dependencies]\nlib = { path = "../lib" }\n'
                       'kit = { workspace = true }\n[target.\'cfg(unix)\'.dependencies]\nnix = { path = "../nix" }\n'
                       '[dev-dependencies]\nring = { version = "1", features = ["ring"] }\nfirm = { path = "../firm" }\n',
                "lib": '[package]\nname = "lib"\n', "kit": '[package]\nname = "kit"\n',
                "nix": '[package]\nname = "nix"\n', "firm": '[package]\nname = "firm"\n',
            }.items():
                (root / name).mkdir()
                (root / name / "Cargo.toml").write_text(manifest)
            self.assertEqual(sorted(p.name for p in built([root / "app"], {"kit": root / "kit"})),
                             ["app", "kit", "lib", "nix"])


# A container's conmon leaves `oom` in the folder podman started in, a test's being in the checkout (Fedora gate,
# 2026-12-05): a test starts podman by one of these, each in a folder of its own. The product's one podman is
# svrngs-keeper's `Program`, given its folder by type (apps/svrngs-keeper/src/podman.rs).
PODMAN_HOMES = {"crates/svrngs-node/tests/common/podman.rs", "apps/holyarrs/check/podman.mjs"}
PODMAN_START = re.compile(r'\bCommand\s*::\s*new\s*\(\s*"podman"'
                          r'|\b(?:execFile|execFileSync|spawn|spawnSync|exec|execSync)\s*\(\s*[\'"`]podman\b')


def podman_starts(root, rels):
    for rel in rels:
        f = root / rel
        if rel in PODMAN_HOMES or f.suffix not in {".rs", ".js", ".mjs"} or not f.is_file():
            continue
        text = f.read_text(errors="replace")
        for site in PODMAN_START.finditer(text):
            yield f"{rel}:{text.count(chr(10), 0, site.start()) + 1}: {site[0]}"


class Podman(unittest.TestCase):
    def test_a_test_starts_podman_only_in_a_folder_of_its_own(self):
        listed = subprocess.run(["git", "ls-files", "-co", "--exclude-standard", "crates", "apps", "web"], cwd=ROOT,
                                capture_output=True, text=True, check=True).stdout.splitlines()
        self.assertEqual(list(podman_starts(ROOT, listed)), [],
                         f"start podman by {' or '.join(sorted(PODMAN_HOMES))}: its conmon may leave `oom` where it started")

    def test_each_bare_start_is_found_and_the_homes_are_not(self):
        bare = {"a.rs": 'let _ = std::process::Command::new( "podman").arg("ps");',
                "b.rs": 'tokio::process::Command::new("podman")',
                "c.mjs": "execFileSync('podman', ['start', pod]);",
                "d.js": "spawn(`podman`, args)",
                "e.mjs": 'spawnSync("podman", ["logs", name])'}
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            for rel, text in {**bare, **{home: 'Command::new("podman")' for home in PODMAN_HOMES},
                              "f.rs": 'Path::new(dir).join("podman")'}.items():
                (root / rel).parent.mkdir(parents=True, exist_ok=True)
                (root / rel).write_text(text)
            found = [s.split(":")[0] for s in podman_starts(root, [*bare, *PODMAN_HOMES, "f.rs"])]
        self.assertEqual(found, list(bare))


class Generated(unittest.TestCase):
    """A file GENERATED lists is not counted, so it names what makes it: a file or folder here, counted wherever it
    lives, or another project's release (ruling B; svrn-docs INTERFACE.md §15.5). Planted, watched failing in
    lean_check.py's own run: web/lend.js listed as made by hand."""

    def setUp(self):
        # lean_check reads its root from its first argument, which under unittest is a test's name.
        root = mock.patch.object(lean_check, "ROOT", ROOT)
        root.start()
        self.addCleanup(root.stop)

    def test_a_file_listed_as_made_by_hand_is_broken(self):
        with mock.patch.dict(lean_check.GENERATED, {"web/lend.js": ("by hand", "")}):
            unmade = lean_check.makers()[1]
        self.assertEqual(len(unmade), 1, unmade)
        self.assertIn("web/lend.js as made by 'by hand'", unmade[0])
        self.assertEqual(lean_check.makers()[1], [], "every row GENERATED holds names what makes it")

    def test_the_gate_s_own_rule_is_counted_and_the_rest_of_its_tooling_is_not(self):
        # Planted, watched failing: RULES taken out of lean_check.py, which then counted no line of the rule.
        scripts = lean_check.release_scripts()
        self.assertIn("scripts/contract_rule.py", scripts)
        self.assertNotIn("scripts/contract.py", scripts)

    def test_a_generator_named_here_is_counted_wherever_it_lives(self):
        self.assertFalse(lean_check.made("xtask/src/main.rs"))
        with mock.patch.dict(lean_check.GENERATED, {"web/lend.js": ("xtask/src", "by a task")}):
            self.assertTrue(lean_check.made("xtask/src/main.rs"))
            self.assertFalse(lean_check.made("xtask/srcs.rs"))


if __name__ == "__main__":
    unittest.main()

"""What runs each ignored test and builds each crate (scripts/reach.py): each
refusal planted in a tree of its own, a git repository with one crate and a
check.sh, and the tree with none of them held."""
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

# check.sh names this module in script laws; keep the seam inventory's plants in it.
from scripts.tests.test_seams_check import Seams  # noqa: F401

ROOT = Path(__file__).resolve().parent.parent.parent
# Without git's own variables: a hook exports GIT_INDEX_FILE, the index of
# the commit being made, which git in the tree here would otherwise read.
ENV = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
CHECK = """step "named"    cargo test -p a --test t -- --ignored --exact named_one scenes::chromium
step "plain"    cargo test -p a --test t not_ignored_here
"""
TESTS = """
#[test]
#[ignore = "run by name by scripts/check.sh: named"]
fn named_one() {}

mod scenes {
    #[test]
    #[ignore = "run by name by scripts/check.sh: named, by its module"]
    fn chromium() {}
}

#[test]
#[ignore = "a process of its own: the test below starts it"]
fn helper() {}

#[test]
fn starts_it() { let _ = ["--exact", "helper"]; }

#[test]
#[ignore = "beside `starts_it`, which the gate runs: its long run"]
fn soak() {}

#[test]
#[ignore = "an instrument: measures"]
fn measure() {}

#[test]
#[ignore = "run on demand by gates/release.sh: before a release"]
fn on_call() {}
"""


def reached(tree):
    """reach.py's exit and its BROKEN lines, over `tree`: {path: text}."""
    with tempfile.TemporaryDirectory() as at:
        for path, text in tree.items():
            (Path(at) / path).parent.mkdir(parents=True, exist_ok=True)
            (Path(at) / path).write_text(text)
        subprocess.run(["git", "init", "-q", at], env=ENV, check=True)
        subprocess.run(["git", "-C", at, "add", "-A"], env=ENV, check=True)
        out = subprocess.run([sys.executable, str(ROOT / "scripts/reach.py"), at], env=ENV, capture_output=True, text=True)
        return out.returncode, [l for l in out.stdout.splitlines() if l.startswith("BROKEN")]


def tree(**changes):
    base = {"Cargo.toml": '[workspace]\nmembers = ["crates/a"]\n', "crates/a/Cargo.toml": "[package]\n",
            "crates/a/tests/t.rs": TESTS, "scripts/check.sh": CHECK,
            "gates/release.sh": "cargo test -p a --test t -- --ignored --exact on_call\n"}
    return {**base, **changes}


class Reach(unittest.TestCase):
    def test_a_tree_whose_every_ignored_test_holds_its_reason_holds(self):
        self.assertEqual(reached(tree()), (0, []))

    def test_an_ignored_test_no_step_names_is_refused(self):
        status, broken = reached(tree(**{"scripts/check.sh": CHECK.replace(" named_one", "")}))
        self.assertEqual(status, 1)
        self.assertEqual(len(broken), 1)
        self.assertIn("t.rs:3: named_one: no step of scripts/check.sh names it", broken[0])

    def test_a_name_another_test_shares_is_named_only_with_its_module(self):
        both = TESTS + '\nmod other {\n    #[test]\n    #[ignore = "run by name by scripts/check.sh: named"]\n    fn chromium() {}\n}\n'
        status, broken = reached(tree(**{"crates/a/tests/t.rs": both}))
        self.assertEqual(status, 1)
        self.assertEqual([b.split(": ")[0] for b in broken], ["BROKEN  crates/a/tests/t.rs:33"])

    def test_a_step_that_names_it_without_ignored_is_refused(self):
        status, broken = reached(tree(**{"scripts/check.sh": CHECK.replace("--ignored ", "")}))
        self.assertEqual(status, 1)
        self.assertTrue(all("never with --ignored" in b for b in broken), broken)

    def test_by_hand_and_no_reason_and_a_reason_outside_the_table_are_refused(self):
        for reason, said in (('"by hand on Linux"', '"by hand" is no reason'), (None, "it gives no reason"),
                             ('"run it when you like"', "opens as no row of WHY")):
            attribute = f"#[ignore = {reason}]" if reason else "#[ignore]"
            status, broken = reached(tree(**{"crates/a/tests/t.rs": TESTS + f"\n#[test]\n{attribute}\nfn other() {{}}\n"}))
            self.assertEqual(status, 1, reason)
            self.assertEqual(len(broken), 1, broken)
            self.assertIn(said, broken[0])

    def test_each_rule_refuses_what_it_does_not_hold(self):
        for old, new, said in (('"--exact", "helper"', '"--exact"', "no test of its crate starts it"),
                               ("beside `starts_it`", "beside `measure`", "is no test of its crate the gate runs"),
                               ("on demand by gates/release.sh", "on demand by gates/other.sh", "no tracked file naming it")):
            status, broken = reached(tree(**{"crates/a/tests/t.rs": TESTS.replace(old, new)}))
            self.assertEqual(status, 1, old)
            self.assertIn(said, broken[0])

    def test_a_crate_no_step_builds_is_refused_and_one_a_step_names_holds(self):
        stray = "spikes/z/crate/Cargo.toml"
        status, broken = reached(tree(**{stray: "[package]\n"}))
        self.assertEqual(status, 1)
        self.assertEqual(broken, [f"BROKEN  {stray}: no step of scripts/check.sh builds it and it is no member of the workspace, so it breaks unseen: "
                                  "build it in a step whose command names its folder (`web rustfmt and clippy` for a crate, `doc bundle` for a package), or remove it"])
        built = CHECK + 'step "z" env CARGO_TARGET_DIR=target/z cargo check --locked --manifest-path spikes/z/crate/Cargo.toml\n'
        self.assertEqual(reached(tree(**{stray: "[package]\n", "scripts/check.sh": built})), (0, []))
        # Named by a file a step runs, as web/tests/run.mjs names resolver/.
        runs = CHECK + 'step "laws" node scripts/run.mjs\n'
        self.assertEqual(reached(tree(**{"r/package.json": "{}", "scripts/check.sh": runs, "scripts/run.mjs": "['r/']"})), (0, []))
        self.assertEqual(reached(tree(**{"web/vendor/x/package.json": "{}", "a/node_modules/y/package.json": "{}"})), (0, []))

    def test_a_crate_built_elsewhere_holds_only_in_its_named_folder(self):
        named = "apps/iroh-device-esp32/Cargo.toml"
        self.assertEqual(reached(tree(**{named: "[package]\n"})), (0, []))
        for unnamed in ("apps/iroh-device-esp32x/Cargo.toml", "apps/iroh-device-esp32/inner/Cargo.toml"):
            status, broken = reached(tree(**{unnamed: "[package]\n"}))
            self.assertEqual(status, 1, unnamed)
            self.assertIn(f"{unnamed}: no step of scripts/check.sh builds it", broken[0])

    def test_a_crate_built_elsewhere_locks_the_wire_at_the_workspace_s_versions(self):
        def lock(**versions):
            return "".join(f'[[package]]\nname = "{n}"\nversion = "{v}"\n\n' for n, v in versions.items())
        ours = lock(iroh="1.4.2", **{"noq-proto": "1.4.0", "serde": "1.0.1"})
        device = {"apps/iroh-device-esp32/Cargo.toml": "[package]\n", "Cargo.lock": ours}
        same = lock(iroh="1.4.2", **{"noq-proto": "1.4.0", "serde": "1.0.9"})
        self.assertEqual(reached(tree(**device, **{"apps/iroh-device-esp32/Cargo.lock": same})), (0, []))
        off = lock(iroh="1.4.1", **{"noq-proto": "1.4.0"})
        status, broken = reached(tree(**device, **{"apps/iroh-device-esp32/Cargo.lock": off}))
        self.assertEqual(status, 1)
        self.assertEqual(broken, ["BROKEN  apps/iroh-device-esp32/Cargo.lock: iroh 1.4.1, where the workspace locks 1.4.2, so the "
                                  "device and svrngs may not speak one iroh: in apps/iroh-device-esp32, run "
                                  "`cargo update -p iroh --precise 1.4.2`"])

    def test_a_file_a_step_only_names_runs_nothing(self):
        # A step whose message names docs/seams.tsv, a file naming the test,
        # with --ignored for another test: the named file runs nothing.
        names = CHECK.replace(" named_one", "").replace('step "named"    ', 'step "named"    sh -c "echo see docs/seams.tsv"; ')
        status, broken = reached(tree(**{"scripts/check.sh": names, "docs/seams.tsv": "t::named_one\tX\tfragile\n"}))
        self.assertEqual(status, 1)
        self.assertEqual(len(broken), 1, broken)
        self.assertIn("t.rs:3: named_one: no step of scripts/check.sh names it", broken[0])

    def test_a_known_failure_holds_only_with_its_row(self):
        failing = TESTS + '\n#[test]\n#[ignore = "known failure: watched wrong"]\nfn wrong() {}\n'
        status, broken = reached(tree(**{"crates/a/tests/t.rs": failing}))
        self.assertEqual(status, 1)
        self.assertIn("no row of docs/seams.tsv names it `ignored`", broken[0])
        row = "t::wrong\tX\tignored\tstate\tits claim\tstays\tnone\n"
        self.assertEqual(reached(tree(**{"crates/a/tests/t.rs": failing, "docs/seams.tsv": row})), (0, []))

    def test_a_new_door_test_needs_a_current_seam_row(self):
        header = "test\tseams\tnow\tclaim kind\tclaim\tmoves to\tharness missing\n"
        source = "#[tokio::test]\nasync fn borrowed_lend_opens() {}\n"
        status, broken = reached(tree(**{
            "docs/seams.tsv": header,
            "crates/svrngs-node/tests/door/borrow.rs": source,
        }))
        self.assertEqual(status, 1)
        self.assertEqual(len(broken), 1, broken)
        self.assertIn("door::borrow::borrowed_lend_opens: no current row", broken[0])


if __name__ == "__main__":
    unittest.main()

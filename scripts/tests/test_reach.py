"""What runs each ignored test and builds each crate (scripts/reach.py): each
refusal planted in a tree of its own, a git repository with one crate, a
check.sh and a recorded run, and the tree with none of them held."""
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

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
#[ignore = "run by demo/runs/x/run.py: its run"]
fn recorded() {}

#[test]
#[ignore = "beside `starts_it`, which the gate runs: its long run"]
fn soak() {}

#[test]
#[ignore = "an instrument: measures"]
fn measure() {}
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
            "crates/a/tests/t.rs": TESTS, "scripts/check.sh": CHECK, "demo/runs/x/run.py": "run(['--exact', 'recorded'])\n"}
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
                               ("demo/runs/x/run.py", "demo/runs/y/run.py", "is no file naming it"),
                               ("beside `starts_it`", "beside `measure`", "is no test of its crate the gate runs")):
            status, broken = reached(tree(**{"crates/a/tests/t.rs": TESTS.replace(old, new)}))
            self.assertEqual(status, 1, old)
            self.assertIn(said, broken[0])

    def test_a_crate_no_step_builds_is_refused_and_one_a_step_names_holds(self):
        stray = "demo/runs/z/crate/Cargo.toml"
        status, broken = reached(tree(**{stray: "[package]\n"}))
        self.assertEqual(status, 1)
        self.assertEqual(broken, [f"BROKEN  {stray}: no step of scripts/check.sh builds it and it is no member of the workspace, so it breaks unseen: "
                                  "build it in a step whose command names its folder (`phone tunnel` for a crate, `doc bundle` for a package), or remove it"])
        built = CHECK + 'step "z" env CARGO_TARGET_DIR=target/z cargo check --locked --manifest-path demo/runs/z/crate/Cargo.toml\n'
        self.assertEqual(reached(tree(**{stray: "[package]\n", "scripts/check.sh": built})), (0, []))
        # Named by a file a step runs, as web/tests/run.mjs names resolver/.
        runs = CHECK + 'step "laws" node scripts/run.mjs\n'
        self.assertEqual(reached(tree(**{"r/package.json": "{}", "scripts/check.sh": runs, "scripts/run.mjs": "['r/']"})), (0, []))
        self.assertEqual(reached(tree(**{"web/vendor/x/package.json": "{}", "a/node_modules/y/package.json": "{}"})), (0, []))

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

    def test_a_known_failure_on_one_system_holds_only_with_its_row(self):
        # Asserted on Linux, ignored on a Mac alone, as rustfmt lays it out:
        # its row names the Mac.
        failing = TESTS + '\n#[test]\n#[cfg_attr(\n    target_os = "macos",\n    ignore = "known failure: a Mac\'s words"\n)]\nfn wrong() {}\n'
        status, broken = reached(tree(**{"crates/a/tests/t.rs": failing}))
        self.assertEqual(status, 1)
        self.assertIn("wrong: no row of docs/seams.tsv names it `ignored`", broken[0])
        row = "t::wrong (on a Mac)\tX\tignored\tstate\tits claim\tstays\tnone\n"
        self.assertEqual(reached(tree(**{"crates/a/tests/t.rs": failing, "docs/seams.tsv": row})), (0, []))
        unknown = failing.replace("known failure", "watched")
        self.assertIn('"watched: a Mac\'s words" opens as no row of WHY', reached(tree(**{"crates/a/tests/t.rs": unknown}))[1][0])

    def test_a_linux_claim_holds_only_ignored_off_linux_alone_with_its_row(self):
        claim = TESTS + '\n#[test]\n#[cfg_attr(\n    not(target_os = "linux"),\n    ignore = "a Linux claim: systemd\'s"\n)]\nfn bounds() {}\n'
        row = "t::bounds (off Linux)\tX\tignored\tstate\tits claim\tstays\tnone\n"
        self.assertIn("bounds: no row of docs/seams.tsv names it `ignored`", reached(tree(**{"crates/a/tests/t.rs": claim}))[1][0])
        self.assertEqual(reached(tree(**{"crates/a/tests/t.rs": claim, "docs/seams.tsv": row})), (0, []))
        # Ignored everywhere, or on Linux, nothing runs it: refused.
        for cond in ('#[ignore = "a Linux claim: systemd\'s"]', '#[cfg_attr(target_os = "linux", ignore = "a Linux claim: systemd\'s")]'):
            wrong = TESTS + f'\n#[test]\n{cond}\nfn bounds() {{}}\n'
            status, broken = reached(tree(**{"crates/a/tests/t.rs": wrong, "docs/seams.tsv": row}))
            self.assertEqual(status, 1, cond)
            self.assertIn("a Linux claim is ignored off Linux alone", broken[0])


if __name__ == "__main__":
    unittest.main()

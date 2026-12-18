"""The touched tier's plans (scripts/touched.py), each for a change set whose
reach is known: what it runs, and above all what it may not skip. A step
running named test binaries is folded into `tests`, which runs their tests
docs/seams.tsv does not call fragile, so a plan names binaries, not steps."""
import subprocess
import sys
import tempfile
import unittest
import csv
import os
from unittest import mock
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import touched  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent.parent
# The binaries that build the phone's site (harness.rs `site`).
SITE = {"browser", "conformance", "join_page", "pages", "scenes"}
EVERY = {"acceptance", "app laws", "canon's page", "clippy", "doc bundle", "gate image", "mac images", "mac upgrade", "page integration", "podman forwarder", "tests", "typed lint", "types",
         "upgrade", "web rustfmt and clippy"}


def plan(*files):
    """The steps planned for `files`, and the `tests` selector."""
    out = subprocess.run([sys.executable, "scripts/touched.py", "--files", *files], cwd=ROOT,
                         capture_output=True, text=True, check=True).stdout
    steps, tests = subprocess.run(
        ["bash", "-c", 'set -e; eval "$1"; printf "%s\\0%s" "$SVRNGS_STEPS" "$SVRNGS_TESTS"', "bash", out],
        cwd=ROOT, capture_output=True, text=True, check=True,
    ).stdout.split("\0")
    return set(filter(None, steps.split("\n"))), tests


def binaries(tests):
    return {t.strip() for t in tests.split("--test ")[1:]}


class Plans(unittest.TestCase):
    def test_a_driver_reaches_the_binary_naming_it_alone(self):
        self.assertEqual(plan("web/tests/keeps-going.mjs"), ({"tests"}, "-p svrngs-node --test browser"))

    def test_a_helper_every_driver_reaches_reaches_every_binary_driving_them(self):
        steps, tests = plan("web/tests/page.mjs")
        self.assertIn("tests", steps)
        self.assertLessEqual(SITE, binaries(tests))

    def test_a_law_or_its_helper_is_the_cheap_tier_s(self):
        self.assertEqual(plan("web/tests/pages/enter.test.mjs", "web/tests/pages/layout.mjs"), (set(), ""))
        # One whose own import() could load anything, and only laws reach.
        self.assertEqual(plan("web/tests/pages/before.mjs"), (set(), ""))

    def test_the_phone_s_page_reaches_every_binary_building_the_site_and_the_types(self):
        steps, tests = plan("web/page/enter.js")
        self.assertEqual(steps, {"tests", "types", "typed lint"})
        self.assertLessEqual(SITE, binaries(tests))

    def test_core_reaches_its_dependents_and_the_wasm(self):
        steps, tests = plan("crates/svrngs-core/src/pass.rs")
        self.assertEqual(steps, {"web rustfmt and clippy", "clippy", "tests", "upgrade", "acceptance"})
        self.assertTrue(tests.startswith("-p iroh-device -p iroh-device-linux -p svrngs -p svrngs-core -p svrngs-db -p svrngs-node -p svrngs-runtime --lib --bins --test"))
        self.assertLessEqual(SITE | {"canaries", "scale", "carried"}, binaries(tests))

    def test_the_command_s_crate_leaves_the_node_s_binaries_out(self):
        steps, tests = plan("crates/svrngs/src/main.rs")
        self.assertEqual(binaries(tests) & {"browser", "canaries", "conformance", "carried"}, set())
        self.assertTrue(tests.startswith("-p svrngs --lib --bins --test"))
        self.assertLessEqual({"scenes", "verbs", "internet"}, binaries(tests))

    # The upgrade gate is a script in its test binary's folder (gate.sh sets
    # the key and builds the last release), so a change the binary reads
    # runs its step, and `tests` never runs the binary bare. Planted,
    # watched failing: the step reached only by gate.sh's own path.
    def test_the_updater_reaches_the_upgrade_gate_by_its_script(self):
        steps, tests = plan("crates/svrngs-node/src/update.rs")
        self.assertIn("upgrade", steps)
        self.assertNotIn("upgrade", binaries(tests))

    def test_a_test_file_reaches_its_binary_alone(self):
        self.assertEqual(plan("crates/svrngs-node/tests/browser/keep_going.rs"), ({"tests", "clippy"}, "-p svrngs-node --test browser"))
        self.assertEqual(plan("crates/svrngs/tests/scenes/main.rs"), ({"tests", "clippy"}, "-p svrngs --test scenes"))
        self.assertEqual(plan("crates/svrngs-node/tests/carried.rs"), ({"tests", "clippy"}, "-p svrngs-node --test carried"))
        self.assertEqual(plan("crates/svrngs-node/tests/seek_judgment.rs"), ({"tests", "clippy"}, "-p svrngs-node --test seek_judgment"))

    # A crate or a package of its own reaches the step that builds it, by its
    # folder. Planted, watched failing: the folder left to the cheap steps.
    def test_a_crate_of_its_own_reaches_the_step_that_builds_it(self):
        self.assertIn("doc bundle", plan("apps/doc/bundle/entry.js")[0])
        self.assertIn("canon's page", plan("apps/house-rules/build/src/lib.rs")[0])

    def test_what_the_cheap_steps_alone_read_reaches_no_slow_one(self):
        self.assertEqual(plan("docs/DESIGN.md", "scripts/lean_check.py", ".github/workflows/check.yml"), (set(), ""))

    def test_node_resource_suites_and_their_helper_reach_node_integration(self):
        for path in ["web/tests/resolver.integration.test.mjs", "web/tests/page-server.integration.test.mjs", "web/tests/resolver-fixture.mjs"]:
            with self.subTest(path=path):
                self.assertEqual(plan(path), ({"page integration"}, ""))

    def test_resolver_sources_reach_the_real_store_contract(self):
        for path in ["resolver/handler.mjs", "resolver/store.mjs"]:
            with self.subTest(path=path):
                self.assertEqual(plan(path), ({"page integration"}, ""))

    def test_pure_question_contracts_do_not_require_native_binaries(self):
        self.assertEqual(plan("web/tests/question.test.mjs"), (set(), ""))
        self.assertEqual(plan("resolver/adapter.test.mjs"), (set(), ""))

    def test_shared_catalog_and_seek_instrument_keep_the_conservative_gate(self):
        for path in ["web/tests/run.mjs", "crates/svrngs-node/tests/browser/load.rs"]:
            with self.subTest(path=path):
                self.assertEqual(plan(path), plan("Cargo.lock"))

    def test_the_gate_itself_and_a_file_nothing_places_run_every_step(self):
        for path in ["scripts/check.sh", "Cargo.lock", "notes-nothing-names.txt"]:
            with self.subTest(path=path):
                steps, tests = plan(path)
                self.assertEqual(steps, EVERY)
                self.assertTrue(tests.startswith("-p give-fold -p house-rules-reader -p iroh-device -p model-adapter -p svrngs -p svrngs-contract -p svrngs-core -p svrngs-db -p svrngs-keeper -p svrngs-kx -p svrngs-node -p svrngs-runtime --lib --bins"))
                self.assertLessEqual(SITE | {"canaries", "scale", "internet", "cases"}, binaries(tests))
                self.assertNotIn("xenia", binaries(tests))  # no step of the gate runs it
        self.assertLessEqual(SITE, binaries(plan("web/tests/nothing-names-this.mjs")[1]))

    def test_the_plan_is_shell_quotable_with_a_step_s_apostrophe(self):
        self.assertIn("canon's page", plan("scripts/release.sh")[0])


class NodeRun(unittest.TestCase):
    def test_preview_s_browser_journey_is_not_in_the_touched_tier(self):
        with (ROOT / "docs/seams.tsv").open() as seam_file:
            fragile = {row[0].split(" (")[0] for row in csv.reader(seam_file, delimiter="\t") if row[2:3] == ["fragile"]}
        self.assertTrue("apps/preview.test.mjs" in fragile, "the browser preview must be fragile")

    def test_touched_node_tests_use_the_catalog_s_test_timeout(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / "docs").mkdir()
            (root / "docs/seams.tsv").write_text("test\tseams\tnow\n")
            def catalog(*args):
                return "web/tests/a.integration.test.mjs\n" if args[-1] == "--list" else "--test-timeout=240000\n"

            with mock.patch.object(touched, "ROOT", root), \
                    mock.patch.object(touched, "run", side_effect=catalog), \
                    mock.patch.object(touched.subprocess, "run", return_value=subprocess.CompletedProcess([], 0)) as child:
                self.assertEqual(touched.deterministic(["node", "web/tests/run.mjs", "integration"]), 0)
            child.assert_called_once_with(
                ["node", "--test", "--test-timeout=240000", "web/tests/a.integration.test.mjs"], cwd=root,
            )


class GateImage(unittest.TestCase):
    def test_touched_tier_reports_the_image_check_unjudged_without_starting_a_computer(self):
        with tempfile.TemporaryDirectory() as d:
            env = dict(os.environ, SVRNGS_RUN="python3 scripts/touched.py --run", SVRNGS_STEP="gate image")
            ran = subprocess.run(
                [sys.executable, str(ROOT / "crates/svrngs-node/tests/keeper_gate.py"), "--image"],
                cwd=d, env=env, capture_output=True, text=True,
            )
            self.assertEqual(ran.returncode, 0, ran.stderr)
            self.assertIn("touched tier", (Path(d) / "target/could-not-judge/gate image.step").read_text())


if __name__ == "__main__":
    unittest.main()

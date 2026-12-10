"""The seam inventory refuses unknown verdicts and unmapped live tests."""

import tempfile
import unittest
from pathlib import Path

from scripts.seams_check import check


HEADER = "test\tseams\tnow\tclaim kind\tclaim\tmoves to\tharness missing\n"
ROW = "door::borrow::opens\tQP\tfragile\tseam\ta borrowed lend opens\tstays\tnone\n"


def tree(rows=ROW, source="#[tokio::test]\nasync fn opens() {}\n"):
    tmp = tempfile.TemporaryDirectory()
    root = Path(tmp.name)
    (root / "docs").mkdir()
    (root / "docs/seams.tsv").write_text(HEADER + rows)
    door = root / "crates/svrngs-node/tests/door"
    door.mkdir(parents=True)
    (door / "borrow.rs").write_text(source)
    return tmp, root


class Seams(unittest.TestCase):
    def test_a_current_door_test_has_one_classification(self):
        tmp, root = tree()
        with tmp:
            self.assertEqual(check(root), [])

    def test_an_unknown_status_is_refused(self):
        tmp, root = tree(ROW.replace("\tfragile\t", "\tTAKE01\t"))
        with tmp:
            self.assertIn("unknown now 'TAKE01'", "\n".join(check(root)))

    def test_a_current_test_without_a_row_is_refused(self):
        tmp, root = tree(rows="")
        with tmp:
            self.assertIn("door::borrow::opens: no current row", "\n".join(check(root)))

    def test_a_live_row_without_a_test_is_refused(self):
        tmp, root = tree(source="// no test here\n")
        with tmp:
            self.assertIn("door::borrow::opens: no current test", "\n".join(check(root)))

    def test_a_moved_row_does_not_claim_a_current_test(self):
        tmp, root = tree(rows=ROW.replace("\tfragile\t", "\tmoved\t"), source="// retired\n")
        with tmp:
            self.assertEqual(check(root), [])

    def test_a_duplicate_name_is_refused(self):
        tmp, root = tree(rows=ROW + ROW)
        with tmp:
            self.assertIn("duplicate test", "\n".join(check(root)))

    def test_an_update_test_without_a_row_is_refused(self):
        tmp, root = tree()
        with tmp:
            update = root / "crates/svrngs-node/tests/update.rs"
            update.write_text("#[test]\nfn refuses_unsigned_release() {}\n")
            self.assertIn("update::refuses_unsigned_release: no current row", "\n".join(check(root)))
            with (root / "docs/seams.tsv").open("a") as seams:
                seams.write("update::refuses_unsigned_release\t-\tdeterministic\tdecision\tunsigned release refused\tdone\tnone\n")
            self.assertEqual(check(root), [])

    def test_a_single_file_target_and_multiline_attribute_need_a_row(self):
        tmp, root = tree()
        with tmp:
            answers = root / "crates/svrngs-node/tests/answers.rs"
            answers.write_text(
                '#[test]\n#[expect(\n    clippy::disallowed_methods,\n    reason = "local fixture"\n)]\nfn keeps_its_bytes() {}\n'
            )
            self.assertIn("answers::keeps_its_bytes: no current row", "\n".join(check(root)))
            with (root / "docs/seams.tsv").open("a") as seams:
                seams.write("answers::keeps_its_bytes\t-\tdeterministic\tbytes\tkeeps bytes\tstays\tnone\n")
            self.assertEqual(check(root), [])

    def test_an_imported_test_needs_its_compiled_name(self):
        tmp, root = tree()
        with tmp:
            answers = root / "crates/svrngs-node/tests/answers.rs"
            answers.write_text('#[path = "shared/check.rs"]\nmod check;\n')
            helper = answers.parent / "shared/check.rs"
            helper.parent.mkdir()
            helper.write_text("#[test]\nfn keeps_bytes() {}\n")
            self.assertIn("answers::check::keeps_bytes: no current row", "\n".join(check(root)))
            with (root / "docs/seams.tsv").open("a") as seams:
                seams.write("answers::check::keeps_bytes\t-\tdeterministic\tbytes\tkeeps bytes\tstays\tnone\n")
            self.assertEqual(check(root), [])

    def test_a_multiline_tokio_test_attribute_needs_a_row(self):
        tmp, root = tree()
        with tmp:
            answers = root / "crates/svrngs-node/tests/answers.rs"
            answers.write_text('#[tokio::test(\n    flavor = "multi_thread"\n)]\nasync fn joins() {}\n')
            self.assertIn("answers::joins: no current row", "\n".join(check(root)))
            with (root / "docs/seams.tsv").open("a") as seams:
                seams.write("answers::joins\t-\tdeterministic\tjoin\tjoins\tstays\tnone\n")
            self.assertEqual(check(root), [])

    def test_a_verbs_module_test_needs_its_compiled_name(self):
        tmp, root = tree()
        with tmp:
            verbs = root / "crates/svrngs/tests/verbs"
            verbs.mkdir(parents=True)
            (verbs / "main.rs").write_text("mod share;\n")
            (verbs / "share.rs").write_text("#[test]\nfn review() {}\n")
            self.assertIn("verbs::share::review: no current row", "\n".join(check(root)))
            with (root / "docs/seams.tsv").open("a") as seams:
                seams.write("verbs::share::review\t-\tdeterministic\tdecision\treview\tstays\tnone\n")
            self.assertEqual(check(root), [])

    def test_an_inline_module_test_needs_its_compiled_name(self):
        tmp, root = tree()
        with tmp:
            removal = root / "crates/svrngs-node/tests/removal.rs"
            removal.write_text("mod leave_race {\n    #[test]\n    fn heals() {}\n}\n")
            self.assertIn("removal::leave_race::heals: no current row", "\n".join(check(root)))
            with (root / "docs/seams.tsv").open("a") as seams:
                seams.write("removal::leave_race::heals\t-\tdeterministic\tstate\theals\tstays\tnone\n")
            self.assertEqual(check(root), [])

    def test_a_browser_engine_macro_needs_each_case(self):
        tmp, root = tree()
        with tmp:
            browser = root / "crates/svrngs-node/tests/browser"
            browser.mkdir(parents=True)
            (browser / "main.rs").write_text("mod hold;\n")
            (browser / "hold.rs").write_text("in_both_engines!(held);\n")
            broken = "\n".join(check(root))
            for engine in ("chromium", "webkit"):
                self.assertIn(f"browser::hold::held::{engine}: no current row", broken)
            with (root / "docs/seams.tsv").open("a") as seams:
                for engine in ("chromium", "webkit"):
                    seams.write(f"browser::hold::held::{engine}\tB\tfragile\tseam\theld\tstays\tnone\n")
            self.assertEqual(check(root), [])

    def test_a_conformance_inline_macro_needs_each_case(self):
        tmp, root = tree()
        with tmp:
            source = root / "crates/svrngs-node/tests/conformance.rs"
            source.write_text("mod seeks {\n    in_both_engines!(a_seek);\n}\n")
            broken = "\n".join(check(root))
            for engine in ("chromium", "webkit"):
                self.assertIn(f"conformance::seeks::a_seek::{engine}: no current row", broken)
            with (root / "docs/seams.tsv").open("a") as seams:
                for engine in ("chromium", "webkit"):
                    seams.write(f"conformance::seeks::a_seek::{engine}\tB\tfragile\tseam\ta seek\tstays\tnone\n")
            self.assertEqual(check(root), [])

    def test_a_scene_macro_needs_its_chromium_case(self):
        tmp, root = tree()
        with tmp:
            scenes = root / "crates/svrngs/tests/scenes"
            scenes.mkdir(parents=True)
            (scenes / "main.rs").write_text("mod films;\n")
            (scenes / "films.rs").write_text("scene!(films);\n")
            self.assertIn("scenes::films::films::chromium: no current row", "\n".join(check(root)))
            with (root / "docs/seams.tsv").open("a") as seams:
                seams.write("scenes::films::films::chromium\tB\tfragile\tseam\ta film\tstays\tnone\n")
            self.assertEqual(check(root), [])

    def test_a_scene_with_a_registered_body_needs_its_chromium_case(self):
        tmp, root = tree()
        with tmp:
            scenes = root / "crates/svrngs/tests/scenes"
            scenes.mkdir(parents=True)
            (scenes / "main.rs").write_text("mod films;\n")
            (scenes / "films.rs").write_text("scene!(films => { answer().await });\n")
            self.assertIn("scenes::films::films::chromium: no current row", "\n".join(check(root)))
            with (root / "docs/seams.tsv").open("a") as seams:
                seams.write("scenes::films::films::chromium\tB\tfragile\tseam\ta film\tstays\tnone\n")
            self.assertEqual(check(root), [])

    def test_a_join_page_engine_macro_needs_its_case(self):
        tmp, root = tree()
        with tmp:
            page = root / "crates/svrngs/tests/join_page.rs"
            page.parent.mkdir(parents=True)
            page.write_text("in_webkit!(joins);\n")
            self.assertIn("join_page::joins::webkit: no current row", "\n".join(check(root)))
            with (root / "docs/seams.tsv").open("a") as seams:
                seams.write("join_page::joins::webkit\tB\tfragile\tseam\tjoins\tstays\tnone\n")
            self.assertEqual(check(root), [])

    def test_a_pages_engine_macro_needs_its_case(self):
        tmp, root = tree()
        with tmp:
            pages = root / "crates/svrngs/tests/pages"
            pages.mkdir(parents=True)
            (pages / "main.rs").write_text("mod acts;\n")
            (pages / "acts.rs").write_text("in_webkit!(carried);\n")
            self.assertIn("pages::acts::carried::webkit: no current row", "\n".join(check(root)))
            with (root / "docs/seams.tsv").open("a") as seams:
                seams.write("pages::acts::carried::webkit\tB\tfragile\tseam\tcarried\tstays\tnone\n")
            self.assertEqual(check(root), [])

    def test_upgrade_engine_cases_each_need_a_row(self):
        tmp, root = tree()
        with tmp:
            journey = root / "crates/svrngs/tests/upgrade/journey.rs"
            journey.parent.mkdir(parents=True)
            journey.write_text("in_both_engines!(a_journey);\n")
            broken = "\n".join(check(root))
            self.assertIn("upgrade::journey::a_journey::chromium: no current row", broken)
            self.assertIn("upgrade::journey::a_journey::webkit: no current row", broken)
            with (root / "docs/seams.tsv").open("a") as seams:
                for engine in ("chromium", "webkit"):
                    seams.write(f"upgrade::journey::a_journey::{engine}\tB\tfragile\tseam\tbrowser journey\tdone\tnone\n")
            self.assertEqual(check(root), [])

    def test_acceptance_helper_and_scenario_each_need_a_row(self):
        tmp, root = tree()
        with tmp:
            acceptance = root / "crates/svrngs/tests/acceptance"
            acceptance.mkdir(parents=True)
            (acceptance / "main.rs").write_text(
                '#[test]\n#[ignore = "a process of its own"]\nfn svrngs_here() {}\n'
            )
            (acceptance / "controller.rs").write_text(
                '#[tokio::test(flavor = "multi_thread")]\nasync fn stops_a_program() {}\n'
            )
            broken = "\n".join(check(root))
            self.assertIn("acceptance::svrngs_here: no current row", broken)
            self.assertIn("acceptance::controller::stops_a_program: no current row", broken)
            with (root / "docs/seams.tsv").open("a") as seams:
                seams.write("acceptance::svrngs_here\tX\tignored\tharness\truns a binary\tdone\tnone\n")
                seams.write("acceptance::controller::stops_a_program\tP\tfragile\tseam\tstops a program\tdone\tnone\n")
            self.assertEqual(check(root), [])

    def test_an_apps_catalog_file_needs_a_current_aggregate_row(self):
        tmp, root = tree()
        with tmp:
            app = root / "apps/new/part.test.mjs"
            app.parent.mkdir(parents=True)
            app.write_text("import test from 'node:test';\ntest('works', () => {});\n")
            self.assertIn(
                "apps/new/part.test.mjs: no current file row",
                "\n".join(check(root)),
            )
            with (root / "docs/seams.tsv").open("a") as seams:
                seams.write("apps/new/part.test.mjs (1)\t-\tdeterministic\tdecision\tworks\tdone\tnone\n")
            self.assertEqual(check(root), [])

    def test_a_moved_app_row_does_not_cover_the_catalog_file(self):
        tmp, root = tree()
        with tmp:
            app = root / "apps/new/part.test.mjs"
            app.parent.mkdir(parents=True)
            app.write_text("import test from 'node:test';\ntest('works', () => {});\n")
            with (root / "docs/seams.tsv").open("a") as seams:
                seams.write("apps/new/part.test.mjs (1)\t-\tmoved\tdecision\told test\telsewhere\tnone\n")
            self.assertIn(
                "apps/new/part.test.mjs: no current file row",
                "\n".join(check(root)),
            )


if __name__ == "__main__":
    unittest.main()

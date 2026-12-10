"""A pull request's report (scripts/pr_report.py), over inline rows,
lean_check output, lockfiles and ui-diff summaries: an absence is said,
never read as a pass, and each thing the operator says yes to is named.
It runs no git."""
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import pr_report as r  # noqa: E402


def row(name, verdict="passed", seconds=3, began="2026-12-05T21:16:26Z"):
    return [began, "f02b84b20", "mac", "3.10", name, verdict, str(seconds), "", "", "", ""]


LEAN = """Lines of code that ship or make the release, and the most each may have:
  the core (svrngs-core)     3,571   most   3,571
  all code but JavaScript   40,185   most  40,182
  JavaScript                11,884   most  11,884
  the check's tooling        1,405   not counted (scripts/, apart from what makes the release)
"""


class Verdicts(unittest.TestCase):
    def test_only_the_last_run_counts_and_readings_are_not_steps(self):
        rows = [row("lint", "failed", began="2026-12-04T00:00:00Z"), row("lint"),
                ["2026-12-05T21:16:26Z", "x", "mac", "1", "ceiling idle round", "reading", "0.02", "", "", "", ""]]
        self.assertEqual([x[4] for x in r.latest(rows)], ["lint"])

    def test_a_tier_given_without_runs_never_ran_and_one_not_given_is_said_so(self):
        self.assertEqual(r.tier_verdict(True, None, None), ("never-ran", "no runs.tsv"))
        self.assertEqual(r.tier_verdict(True, [], 0)[0], "never-ran")
        self.assertEqual(r.tier_verdict(False, None, None)[0], r.UNRUN)

    def test_no_exit_is_could_not_judge_never_passed(self):
        self.assertEqual(r.tier_verdict(True, [row("lint")], None)[0], "could-not-judge")
        self.assertEqual(r.tier_verdict(True, [row("lint", "failed")], None)[0], "failed")

    def test_an_exit_and_rows_that_disagree_fail_and_say_why(self):
        verdict, why = r.tier_verdict(True, [row("lint")], 1)
        self.assertEqual(verdict, "failed")
        self.assertIn("outside a step", why)
        verdict, why = r.tier_verdict(True, [row("lint", "never-ran")], 0)
        self.assertEqual(verdict, "failed")
        self.assertIn("1 step failed", why)

    def test_could_not_judge_passes_and_stays_visible(self):
        steps = [row("lint"), row("tests", "could-not-judge", 133)]
        self.assertEqual(r.tier_verdict(True, steps, 0), ("passed", ""))
        text = "\n".join(r.verdicts([("touched", True, steps, 0)]))
        self.assertIn("| touched | passed | 0 | 1 | 0 | 0 | 1 |", text)
        self.assertIn("could-not-judge: `tests` (133 s)", text)

    def test_each_step_not_passed_is_named_with_its_seconds(self):
        text = "\n".join(r.verdicts([("fast", True, [row("lint", "failed", 4)], 1),
                                     ("whole", False, None, None)]))
        self.assertIn("- fast: **failed** `lint` (4 s)", text)
        self.assertIn("| whole | not run on this push |", text)


class Budget(unittest.TestCase):
    def test_caps_read_from_lean_output(self):
        caps, why = r.lean_counts(LEAN)
        self.assertIsNone(why)
        self.assertEqual(caps["all code but JavaScript"], (40185, 40182))
        self.assertNotIn("the check's tooling", caps)
        self.assertEqual(r.over(caps), [("all code but JavaScript", 3)])

    def test_unread_lean_output_gives_its_reason(self):
        self.assertEqual(r.lean_counts("")[1], "it holds no count of lines")
        _, why = r.lean_counts("COULD-NOT-JUDGE  what ships, so no line was counted: no record\n")
        self.assertEqual(why, "what ships, so no line was counted: no record")

    def test_a_head_over_its_cap_needs_a_yes_and_a_missing_side_is_said(self):
        text = "\n".join(r.budget((None, "no lean_check output given"), r.lean_counts(LEAN), []))
        self.assertIn("The budget on the base could not be read: no lean_check output given.", text)
        self.assertIn("| all code but JavaScript | missing | 40,185 | - | 40,182 **over by 3: needs the operator's yes to raise** |", text)

    def test_a_changed_cap_in_budget_is_said(self):
        base = r.budget_of('X = 1\nBUDGET = {\n    "js": 100,\n    ".": 50,\n}\n')
        head = r.budget_of('BUDGET = {"js": 120, ".": 50, "swift": 1}\n')
        self.assertEqual(base, {"js": 100, ".": 50})
        changes = r.cap_changes(base, head)
        self.assertEqual(changes, [("JavaScript", 99, 119), ("Swift", None, 0)])
        self.assertIn("JavaScript, most 99 → 119", "\n".join(r.budget(r.lean_counts(LEAN), r.lean_counts(LEAN), changes)))
        self.assertIsNone(r.budget_of("BUDGET = compute()\n"))

    def test_a_raise_is_a_higher_cap_or_one_taken_away(self):
        changes = [("JavaScript", 99, 119), ("Swift", None, 0), ("the core", 50, 40), ("all code", 10, None)]
        self.assertEqual(r.raises(changes), [("JavaScript", 99, 119), ("all code", 10, None)])


CARGO = '[[package]]\nname = "{0}"\nversion = "1.0.0"\n\n'


def npm(*names):
    return json.dumps({"lockfileVersion": 3, "packages": {"": {"name": "root"}, **{
        f"node_modules/{n}": {"version": "1.0.0"} for n in names}, "node_modules/a/node_modules/@x/y": {}}})


class NeedsYes(unittest.TestCase):
    FLOOR = "page home web/index.html <meta content=\n  script-src 'self'\n"

    def show(self, files):
        return lambda side, path: files.get((side, path))

    def test_added_dependency_names_from_both_lockfiles(self):
        self.assertEqual(r.added_names("Cargo.lock", CARGO.format("a"), CARGO.format("a") + CARGO.format("b")), ["b"])
        self.assertEqual(r.added_names("web/package-lock.json", npm("a"), npm("a", "c")), ["c"])
        self.assertEqual(r.added_names("Cargo.lock", None, CARGO.format("z")), ["z"])
        self.assertEqual(r.added_names("Cargo.lock", CARGO.format("z"), None), [])
        self.assertIn("@x/y", r.npm_names(npm()))

    def test_each_thing_the_operator_says_yes_to(self):
        files = {("base", "scripts/trust_floor.txt"): self.FLOOR, ("head", "scripts/trust_floor.txt"): self.FLOOR,
                 ("base", "web/index.html"): "<meta content=\"script-src 'self'\">",
                 ("head", "web/index.html"): "<meta content=\"script-src 'self' 'unsafe-inline'\">",
                 ("base", "crates/svrngs-node/src/door.rs"): "fn a() {}\n",
                 ("head", "crates/svrngs-node/src/door.rs"): "let s = TcpListener::bind(at)?;\n",
                 ("base", "Cargo.lock"): CARGO.format("a"), ("head", "Cargo.lock"): CARGO.format("a") + CARGO.format("b")}
        changed = {"web/index.html", "crates/svrngs-node/src/door.rs", "Cargo.lock", "docs/DESIGN.md",
                   ".canon/acts.jsonl", "README.md"}
        yes = r.needs_yes(changed, self.show(files), [("JavaScript", 99, 119)], [("Swift", 2)])
        self.assertEqual(yes, [
            "the trust floor: page `home`'s policy in `web/index.html` changes",
            "the trust floor: a listener's lines in `crates/svrngs-node/src/door.rs` change: + `let s = TcpListener::bind(at)?;`",
            "a cap raise: JavaScript, most 99 → 119",
            "a cap raise: Swift is over by 2",
            "`docs/DESIGN.md` changes",
            "the house's record: `.canon/acts.jsonl` change",
            "new dependencies in `Cargo.lock`: b",
        ])

    def test_a_policy_file_touched_elsewhere_and_an_untouched_tree_need_nothing(self):
        same = "<meta content=\"script-src 'self'\">"
        files = {("base", "scripts/trust_floor.txt"): self.FLOOR, ("head", "scripts/trust_floor.txt"): self.FLOOR,
                 ("base", "web/index.html"): same, ("head", "web/index.html"): same + "\n<p>more</p>"}
        self.assertEqual(r.needs_yes({"web/index.html"}, self.show(files), [], []), [])
        self.assertEqual(r.yes_section([], None), ["## Needs your yes", "", "Nothing."])
        self.assertIn("Could not judge what changes: no diff.", r.yes_section([], "no diff"))

    def test_the_floor_itself(self):
        yes = r.needs_yes({"scripts/trust_floor.txt"}, self.show({}), [], [])
        self.assertEqual(len(yes), 1)
        self.assertIn("`scripts/trust_floor.txt` changes", yes[0])


SUMMARY = {"scale": "house", "views": {"1-overview": "All your groups", "4-join": "Join a group"},
           "a11y": {"unnamed": "controls with no name"},
           "before": {"counts": {"1-overview": {"words": 10, "a11y": {"unnamed": 0}}, "4-join": {"words": 3}}},
           "after": {"counts": {"1-overview": {"words": 12, "a11y": {"unnamed": 1}}, "4-join": {"words": 3}}},
           "regressions": [{"view": "1-overview", "field": "unnamed", "before": 0, "after": 1}], "unjudged": []}


class Renders(unittest.TestCase):
    def test_regressions_first_then_changed_views_then_the_summary_a_level_down(self):
        text = "\n".join(r.renders("ignored", SUMMARY, "## Home page, before and after\n\n| view |\n", ["1-overview"]))
        self.assertIn("**Assistive technology is given less in 1 place:** All your groups, controls with no name 0 → 1", text)
        self.assertIn("**All your groups**", text)
        self.assertIn("| ![before](ui/house/before/1-overview.png) | ![after](ui/house/after/1-overview.png) |", text)
        self.assertNotIn("4-join.png", text)
        self.assertIn("### Home page, before and after", text)

    def test_a_view_is_changed_by_its_pictures_bytes_not_its_counts(self):
        with tempfile.TemporaryDirectory() as d:
            for side, view, data in (("before", "1-overview", b"a"), ("after", "1-overview", b"a"),
                                     ("before", "4-join", b"a"), ("after", "4-join", b"b"), ("after", "4-make", b"c")):
                (Path(d) / side).mkdir(exist_ok=True)
                (Path(d) / side / f"{view}.png").write_bytes(data)
            views = {"1-overview": "", "4-join": "", "4-make": "", "4-open": ""}
            self.assertEqual(r.changed_pictures(d, views), ["4-join", "4-make"])

    def test_no_changed_view_is_said(self):
        self.assertEqual(r.pictures("house", {}, []), ["Every view looks the same before and after."])

    def test_an_unread_summary_is_said(self):
        self.assertEqual(r.renders("large", "no summary.json in x", None)[-1], "Could not be read: no summary.json in x.")


class Brief(unittest.TestCase):
    def test_the_comment_is_the_first_line_and_pictures_alone(self):
        text = "\n".join(r.brief("**Everything passed.**", [("house", SUMMARY["views"], ["4-join"]),
                                                               ("large", SUMMARY["views"], [])]))
        self.assertTrue(text.startswith("**Everything passed.**"))
        self.assertIn("![after](ui/house/after/4-join.png)", text)
        self.assertIn("<details><summary>At the large scale: 0 views changed</summary>", text)
        self.assertNotIn("Line budget", text)

    def test_no_render_is_said_and_an_unread_one_too(self):
        self.assertEqual(r.brief("x", [])[-1], "This push changes no file the home page is drawn from.")
        self.assertIn("Could not be read: no summary.json in y.", r.brief("x", ["no summary.json in y"]))


class Headline(unittest.TestCase):
    def test_everything_passed_only_when_it_did(self):
        tiers = [("fast", True, [row("lint")], 0), ("whole", False, None, None)]
        self.assertEqual(r.headline(tiers, [], None, False, 0),
                         "**Everything passed; nothing needs your yes.** (whole not run on this push)")

    def test_failures_absences_and_asks_are_each_said(self):
        tiers = [("fast", True, [row("lint", "failed")], 1), ("touched", True, None, None),
                 ("whole", True, [row("tests")], 1)]
        line = r.headline(tiers, ["a cap raise: JavaScript", "a cap raise: Swift", "`docs/DESIGN.md` changes"], None, True, 1)
        self.assertEqual(line, "**1 step failed or never ran; touched never-ran; whole failed outside a step; "
                               "assistive technology given less in 1 place; the line budget could not be read; "
                               "needs your yes: a cap raise, `docs/DESIGN.md` changes.**")


class Earlier(unittest.TestCase):
    E = {"whole": ("0123456789abcdef", "success", "https://example.test/run/1", 3)}

    def test_a_tier_not_run_says_its_last_verdict_and_how_far_back(self):
        text = "\n".join(r.verdicts([("whole", False, None, None)], self.E))
        self.assertIn("| whole | not run on this push; passed on [`0123456`](https://example.test/run/1), "
                      "3 commits back |", text)
        line = r.headline([("fast", True, [row("lint")], 0), ("whole", False, None, None)], [], None, False, 0, self.E)
        self.assertEqual(line, "**Everything passed; nothing needs your yes.** (whole not run on this push; "
                               "passed on [`0123456`](https://example.test/run/1), 3 commits back; "
                               "the `whole-check` label runs it on this one)")

    def test_none_earlier_says_how_it_comes(self):
        line = r.headline([("whole", False, None, None)], [], None, False, 0, {})
        self.assertIn("(whole not run on this push; the `whole-check` label runs it)", line)

    def test_a_run_that_did_not_pass_is_never_said_passed(self):
        self.assertTrue(r.earlier_said(("ab", "failure", "u", 1)).startswith("failed on"))
        self.assertTrue(r.earlier_said(("ab", "timed_out", "u", 0)).startswith("timed out on"))
        self.assertIn("this commit", r.earlier_said(("ab", "failure", "u", 0)))
        self.assertIn("an earlier commit", r.earlier_said(("ab", "success", "u", None)))


class Arguments(unittest.TestCase):
    def test_earlier_names_a_known_tier_its_commit_and_how_it_ended(self):
        got = r.parse(["--base", "a", "--head", "b", "--earlier", "whole=abc:success:https://x/1"]).earlier
        self.assertEqual(got, {"whole": ("abc", "success", "https://x/1")})
        for bad in (["--earlier", "slow=abc:success:u"], ["--earlier", "whole=abc"], ["--earlier", "whole=:success:u"]):
            with self.assertRaises(SystemExit), open("/dev/null", "w") as quiet:
                stderr, sys.stderr = sys.stderr, quiet
                try:
                    r.parse(["--base", "a", "--head", "b", *bad])
                finally:
                    sys.stderr = stderr

    def test_a_tier_must_be_named_once_and_known(self):
        self.assertEqual(r.parse(["--base", "a", "--head", "b", "--tier", "fast=d"]).tier, {"fast": "d"})
        for bad in (["--tier", "slow=d"], ["--tier", "fast"], ["--tier", "fast=d", "--tier", "fast=e"], []):
            with self.assertRaises(SystemExit), open("/dev/null", "w") as quiet:
                stderr, sys.stderr = sys.stderr, quiet
                try:
                    r.parse(["--base", "a", *([] if bad == [] else ["--head", "b"]), *bad])
                finally:
                    sys.stderr = stderr


if __name__ == "__main__":
    unittest.main()

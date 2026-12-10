"""Which issues a release ships (scripts/release_issues.py), over inline issues as GitHub's GraphQL gives them: one
closed by what the release holds ships, one closed by hand is listed, never guessed at. It runs no git and no gh."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import release_issues as r  # noqa: E402


def issue(number, closer=None, reason="COMPLETED", milestone=None, kind="PullRequest"):
    sha = {"mergeCommit": {"oid": closer}} if kind == "PullRequest" else {"oid": closer}
    by = {"__typename": kind, **sha}
    events = [{"closer": by if closer else None}]
    return {"number": number, "state": "CLOSED", "stateReason": reason, "milestone": milestone and {"title": milestone},
            "timelineItems": {"nodes": events}}


class Previous(unittest.TestCase):
    def test_the_release_before_is_by_version_not_by_name(self):
        tags = ["v1.9.0", "v1.10.0", "v1.21.1", "v1.21.0", "keep-me", "v1.22.0"]
        self.assertEqual(r.previous("v1.21.1", tags), "v1.21.0")
        self.assertEqual(r.previous("v1.21.0", tags), "v1.10.0")
        self.assertEqual(r.previous("v1.9.0", tags), None)


class Shipped(unittest.TestCase):
    # Planted, watched failing: `holds` ignored, so #3, closed by a commit the release does not hold, shipped too.
    def test_an_issue_ships_where_the_release_holds_what_closed_it(self):
        issues = [issue(41, "aaa"), issue(3, "old"), issue(25, "bbb", kind="Commit")]
        ships, _ = r.shipped(issues, "V1.22.0", lambda sha: sha in {"aaa", "bbb"})
        self.assertEqual(ships, [25, 41])

    def test_one_closed_by_hand_is_listed_until_a_person_places_it(self):
        issues = [issue(6), issue(7, milestone="V1.18.0")]
        self.assertEqual(r.shipped(issues, "V1.22.0", lambda sha: True), ([], [6]))

    def test_not_planned_ships_nothing_and_one_marked_already_is_left(self):
        issues = [issue(8, "aaa", reason="NOT_PLANNED"), issue(9, "aaa", milestone="V1.22.0")]
        self.assertEqual(r.shipped(issues, "V1.22.0", lambda sha: True), ([], []))

    def test_an_issue_closed_with_no_event_read_is_by_hand(self):
        lone = {"number": 5, "stateReason": "COMPLETED", "milestone": None, "timelineItems": {"nodes": []}}
        self.assertEqual(r.shipped([lone], "V1.22.0", lambda sha: True), ([], [5]))


class InMain(unittest.TestCase):
    # Planted, watched failing: `released` ignored, so #25, whose fix V1.19.0 holds, was said to wait on a release.
    def test_closed_by_what_main_holds_and_no_release_waits(self):
        on_main, released = (lambda sha: sha in {"new", "old"}), (lambda sha: sha == "old")
        self.assertTrue(r.waiting(issue(41, "new"), on_main, released))
        self.assertFalse(r.waiting(issue(25, "old"), on_main, released))

    # Off main: a fix merged to a feature or v2 branch, which main does not hold.
    def test_by_hand_not_planned_reopened_or_off_main_does_not(self):
        on_main = lambda sha: sha == "new"  # noqa: E731
        never = lambda sha: False  # noqa: E731
        self.assertFalse(r.waiting(issue(6), on_main, never))
        self.assertFalse(r.waiting(issue(8, "new", reason="NOT_PLANNED"), on_main, never))
        self.assertFalse(r.waiting({**issue(9, "new"), "state": "OPEN", "stateReason": "REOPENED"}, on_main, never))
        self.assertFalse(r.waiting(issue(10, "branch"), on_main, never))


class Told(unittest.TestCase):
    def test_the_comment_names_the_release_and_its_page(self):
        url = "https://github.com/alexsbryan/svrngs/releases/tag/v1.22.0"
        self.assertEqual(r.told("V1.22.0", url), f"This shipped in V1.22.0: {url}")


if __name__ == "__main__":
    unittest.main()

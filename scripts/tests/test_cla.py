"""Who a pull request still needs a signature from, and how one is kept (scripts/cla.py), over a GitHub kept in memory:
it calls no gh."""
import base64
import contextlib
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import cla  # noqa: E402

ANN, BEN = {"id": 1, "login": "ann"}, {"id": 2, "login": "ben"}
OWNER = {"id": 9, "login": "alexsbryan"}


class GitHub:
    """What cla.api answers: one open pull request, its commits and comments, and the signatures file."""

    def __init__(self, opener, authors, signed=(), races=0):
        self.pull = {"number": 7, "user": opener, "head": {"sha": "a" * 40}}
        self.commits = [{"sha": f"{i:040x}", "author": author} for i, author in enumerate(authors)]
        self.signed, self.version, self.races = list(signed), 0, races
        self.comments, self.statuses, self.asked = [], [], []

    def __call__(self, path, *args, body=None):
        self.asked.append((path, args))
        path = path.removeprefix("repos/o/r/")
        if path.startswith("contents/"):
            if body is None:
                text = json.dumps({"signedContributors": self.signed})
                return {"content": base64.b64encode(text.encode()).decode(), "sha": str(self.version)}
            if self.races:
                self.races, self.version = self.races - 1, self.version + 1
                self.signed.append({"id": 100 + self.version, "name": "another"})
            if body["sha"] != str(self.version):
                raise cla.Refused("409")
            self.signed = json.loads(base64.b64decode(body["content"]))["signedContributors"]
        elif path == "pulls":
            return [self.pull]
        elif path == "pulls/7":
            return self.pull
        elif path.startswith("pulls/7/commits"):
            return [self.commits]
        elif path.startswith("statuses/"):
            self.statuses.append(body)
        elif path.startswith("issues/comments/"):
            self.comments[int(path.rsplit("/", 1)[1])]["body"] = body["body"]
        elif body is None:
            return [self.comments]
        else:
            bot = {"login": "github-actions[bot]"}
            self.comments.append({"id": len(self.comments), "user": bot, "body": body["body"]})
        return None


class Cla(unittest.TestCase):
    def run_on(self, github, event):
        with tempfile.NamedTemporaryFile("w", suffix=".json") as file:
            json.dump({"repository": {"full_name": "o/r", "id": 5}, **event}, file)
            file.flush()
            with (mock.patch.dict("os.environ", GITHUB_EVENT_PATH=file.name), mock.patch.object(cla, "api", github),
                  contextlib.redirect_stdout(io.StringIO())):
                cla.main()

    def check(self, github):
        run = {"head_sha": "a" * 40, "head_branch": "fix", "head_repository": {"owner": {"login": "ann"}}}
        self.run_on(github, {"workflow_run": run})
        return github.statuses[-1]

    def comment(self, github, who, body=cla.PHRASE):
        said = {"id": 3, "user": who, "body": body, "created_at": "2026-12-21T00:00:00Z"}
        self.run_on(github, {"comment": said, "issue": {"number": 7}})
        return github.statuses[-1]

    # Planted, watched failing: the opener left out of `missing`, so a commit under the maintainer's email passed alone.
    def test_whoever_opened_it_is_asked_whatever_name_its_commits_carry(self):
        github = GitHub(ANN, [OWNER])
        self.assertEqual(self.check(github)["state"], "failure")
        self.assertIn("@ann", github.comments[0]["body"])
        self.assertNotIn("alexsbryan to sign", github.comments[0]["body"])

    def test_each_author_is_asked_and_a_signature_answers_for_its_own_account(self):
        github = GitHub(ANN, [ANN, BEN], signed=[{"id": 1, "name": "ann-before-a-rename"}])
        self.assertEqual(self.check(github)["description"], "Not signed yet: @ben")
        self.assertEqual(self.comment(github, BEN)["state"], "success")
        self.assertEqual([entry["id"] for entry in github.signed], [1, 2])
        self.assertEqual(len(github.comments), 1)
        self.assertIn("Everyone in this pull request has signed", github.comments[0]["body"])

    def test_only_the_exact_words_sign(self):
        github = GitHub(ANN, [ANN])
        self.assertEqual(self.comment(github, ANN, f"No: {cla.PHRASE}")["state"], "failure")
        self.assertEqual(github.signed, [])

    def test_a_commit_of_no_account_is_not_signed(self):
        github = GitHub(OWNER, [None])
        self.assertEqual(self.check(github)["state"], "failure")
        self.assertIn("ties no account to `000000000000`", github.comments[0]["body"])

    def test_the_maintainers_own_pull_request_is_passed_without_a_comment(self):
        github = GitHub(OWNER, [OWNER])
        self.assertEqual(self.check(github)["state"], "success")
        self.assertEqual(github.comments, [])

    # Planted, watched failing: one try alone, so the second of two signing at once was lost.
    def test_two_signing_at_once_are_both_kept(self):
        github = GitHub(ANN, [ANN], races=2)
        self.assertEqual(self.comment(github, ANN)["state"], "success")
        self.assertEqual([entry["id"] for entry in github.signed], [101, 102, 1])

    def test_more_commits_than_github_lists_is_never_passed(self):
        self.assertEqual(self.check(GitHub(OWNER, [OWNER] * cla.LISTED))["state"], "failure")

    def test_a_run_of_a_head_pushed_over_judges_nothing(self):
        github = GitHub(ANN, [ANN])
        github.pull["head"]["sha"] = "b" * 40
        run = {"head_sha": "a" * 40, "head_branch": "fix", "head_repository": {"owner": {"login": "ann"}}}
        self.run_on(github, {"workflow_run": run})
        self.assertEqual(github.statuses, [])


if __name__ == "__main__":
    unittest.main()

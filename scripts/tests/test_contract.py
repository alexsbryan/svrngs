"""The app contract's releases (scripts/contract.py, with svrngs's own rule, scripts/contract_rule.py), judged over a
repository made here: a document released as 1.0, under contract/released/ there, then changes. Each plant below is a
check's, watched failing (docs/CHECKS.md, "The app contract's releases"). oasdiff runs for real, as the gate image
pins it. No GIT_* variable reaches git, so under the pre-commit hook it never writes the index of the commit made."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

CHECK = Path(__file__).resolve().parent.parent / "contract.py"
DOC, RELEASED = "contract/svrngs.yaml", "contract/released/1.0.yaml"
ENV = {k: v for k, v in os.environ.items() if not k.startswith(("GIT_", "SVRNGS_STEP"))} | {
    "GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@t", "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@t"}
# A small contract in svrngs's shapes: a folder call's answer, a lent service's request and answer, an open set of
# refusal words in a header and a body, x-svrngs-append's JSON in a header, and one piece deprecated.
RELEASE = """openapi: 3.1.1
info:
  title: a contract for the gate's laws
  version: "1.0"
paths:
  /svrngs/acts:
    get:
      operationId: readActs
      responses:
        "200":
          description: The entries.
          content:
            application/json:
              schema: { type: array, items: { $ref: "#/components/schemas/Entry" } }
        default: { $ref: "#/components/responses/Refused" }
  /v1/folders:
    get:
      operationId: folders
      deprecated: true
      x-svrngs-deprecated:
        since: "2026-10-10"
        migration: Read each group's folders from GET /v1/groups.
      responses:
        default: { $ref: "#/components/responses/Refused" }
webhooks:
  lentRequest:
    post:
      operationId: lentRequest
      parameters:
        - $ref: "#/components/parameters/Person"
        - $ref: "#/components/parameters/Key"
      responses:
        default:
          description: The service's answer.
          headers:
            x-svrngs-append: { $ref: "#/components/headers/Append" }
components:
  schemas:
    Kind:
      type: string
      x-extensible-enum: [away, pass, limit]
    Entry:
      type: object
      required: [by, at]
      properties:
        by: { type: string }
        at: { type: integer }
    AppendAct:
      type: object
      required: [op]
      properties:
        op: { type: object }
        corrects: { type: string }
  parameters:
    Person: { name: x-svrngs-person, in: header, required: true, schema: { type: string } }
    Key: { name: x-svrngs-key, in: header, required: true, schema: { type: string } }
  headers:
    Refused: { required: true, schema: { $ref: "#/components/schemas/Kind" } }
    Append:
      content:
        application/json:
          schema: { type: array, items: { $ref: "#/components/schemas/AppendAct" } }
  responses:
    Refused:
      description: svrngs held the line.
      headers:
        x-svrngs-refused: { $ref: "#/components/headers/Refused" }
      content:
        application/json:
          schema:
            type: object
            required: [error, kind]
            properties:
              error: { type: string }
              kind: { $ref: "#/components/schemas/Kind" }
"""
# Each change, as (what it was, what it is) in RELEASE.
KEY_OPTIONAL = ("Key: { name: x-svrngs-key, in: header, required: true", "Key: { name: x-svrngs-key, in: header, required: false")
PERSON_RENAMED = ("name: x-svrngs-person", "name: x-svrngs-persona")
REFUSED_DROPPED = ('      headers:\n        x-svrngs-refused: { $ref: "#/components/headers/Refused" }\n', "")
AT_RETYPED = ("at: { type: integer }", "at: { type: string }")
BY_REMOVED = ("required: [by, at]\n      properties:\n        by: { type: string }\n", "required: [at]\n      properties:\n")
WORD_REMOVED = ("[away, pass, limit]", "[away, limit]")
WORD_ADDED = ("[away, pass, limit]", "[away, pass, limit, gone]")
WHY_REQUIRED = ("required: [op]", "required: [op, why]")
WHY_OPTIONAL = ("corrects: { type: string }", "corrects: { type: string }\n        why: { type: string }")
CORRECTS_BOUNDED = ("corrects: { type: string }", "corrects: { type: string, maxLength: 64 }")
NO_MIGRATION = ("        migration: Read each group's folders from GET /v1/groups.\n", "")


class Cases(unittest.TestCase):
    def test_only_the_exact_set_of_exercised_operations_passes(self):
        with tempfile.TemporaryDirectory() as at:
            root = Path(at)
            (root / "contract").mkdir()
            receipts = root / "cases"
            receipts.mkdir()
            path = {"get": {"operationId": "read", "deprecated": True}, "parameters": []}
            hook = {"post": {"operationId": "request"}}

            def check(status, message):
                doc = {"paths": {"/read": path}, "webhooks": {"service": hook}}
                (root / "contract/svrngs.json").write_text(json.dumps(doc))
                run = subprocess.run([sys.executable, CHECK, "--cases", receipts], cwd=root, env=ENV,
                                     text=True, capture_output=True)
                self.assertEqual(run.returncode, status, run.stdout + run.stderr)
                self.assertIn(message, run.stdout)

            (receipts / "read").touch()
            (receipts / "request").write_text("case.rs:1")
            check(1, "missing ['read']")
            (receipts / "read").write_text("case.rs:2")
            check(0, "2 exercised")
            (receipts / "request").rename(receipts / "stale")
            check(1, "missing ['request'], unknown ['stale']")
            (receipts / "stale").unlink()
            hook["post"]["operationId"] = "read"
            check(1, "repeated ids ['read']")
            (receipts / "read").unlink()
            path.clear()
            hook.clear()
            check(1, "0 exercised")


class Releases(unittest.TestCase):
    def setUp(self):
        if not shutil.which("oasdiff"):
            self.fail("oasdiff is not installed here, and these laws run it: brew install oasdiff (1.43.0)")
        self.dir = tempfile.TemporaryDirectory()
        self.root = Path(self.dir.name)
        (self.root / "contract/released").mkdir(parents=True)
        self.git("init", "-q")
        self.write(RELEASE)
        (self.root / RELEASED).write_text(RELEASE)
        self.commit("the app contract, released as 1.0")
        self.release = self.git("rev-parse", "HEAD").stdout.strip()

    def tearDown(self):
        self.dir.cleanup()

    # Back to the release, as though nothing came after it.
    def reset(self):
        self.git("reset", "-q", "--hard", self.release)

    def git(self, *args):
        return subprocess.run(["git", "-C", str(self.root), "-c", "core.hooksPath=/dev/null", "-c", "commit.gpgSign=false",
                               *args], check=True, env=ENV, capture_output=True, text=True)

    def write(self, text, *changes, version=None):
        for was, now in changes:
            self.assertIn(was, text)
            text = text.replace(was, now)
        (self.root / DOC).write_text(text.replace('version: "1.0"', f'version: "{version}"') if version else text)

    def commit(self, message):
        self.git("add", "-A")
        self.git("commit", "-q", "--allow-empty", "-m", message)

    def check(self, *args, env=ENV):
        return subprocess.run([sys.executable, str(CHECK), *args], cwd=self.root, capture_output=True, text=True, env=env)

    def holds(self, *words):
        said = self.check()
        self.assertEqual(said.returncode, 0, said.stdout + said.stderr)
        for w in words:
            self.assertIn(w, said.stdout)
        return said.stdout

    def broken(self, *words):
        said = self.check()
        self.assertEqual(said.returncode, 1, said.stdout + said.stderr)
        for w in words:
            self.assertIn(w, said.stdout)
        return said.stdout

    def test_the_released_document_holds_as_it_is(self):
        self.assertNotIn("BROKEN", self.holds("released 1.0; the document says 1.0"))

    def test_a_released_document_is_never_edited_moved_or_taken_out(self):
        (self.root / RELEASED).write_text(RELEASE + "# a comment\n")
        self.broken("contract/released/1.0.yaml is not as")
        self.commit("released/1.0.yaml edited")
        self.broken("contract/released/1.0.yaml is not as")
        (self.root / RELEASED).write_text(RELEASE)
        self.commit("released/1.0.yaml as released again")
        self.holds()
        self.git("mv", RELEASED, "contract/released/v1.yaml")
        self.commit("released/1.0.yaml renamed")
        self.broken("contract/released/1.0.yaml is not as", "v1.yaml is not named <major>.<revision>.yaml")
        self.git("rm", "-q", "contract/released/v1.yaml")
        self.commit("released/1.0.yaml taken out")
        self.broken("contract/released/1.0.yaml is not as")

    def test_the_number_moves_with_the_document_one_revision_at_a_time(self):
        self.write(RELEASE, WHY_OPTIONAL)
        self.commit("a changed document still saying the released number\n\nInterface: growth, `why` on an append")
        self.broken("it says 1.0 and is not that released document: it says 1.1 or 2.0")
        self.write(RELEASE, WHY_OPTIONAL, version="1.2")
        self.commit("a revision skipped\n\nInterface: growth, `why` on an append")
        self.broken("it is not 1.0, so it says 1.1, or 2.0 for a break; it says 1.2")
        self.write(RELEASE, WHY_OPTIONAL, version="1.1")
        self.commit("the next revision\n\nInterface: growth, `why` on an append")
        self.holds("the document says 1.1")

    def test_oasdiff_finds_a_break_of_what_was_promised(self):
        for plant in (KEY_OPTIONAL, PERSON_RENAMED, REFUSED_DROPPED, AT_RETYPED):
            with self.subTest(plant=plant[1][:40]):
                self.write(RELEASE, plant, version="1.1")
                self.commit("a break that says it grew\n\nInterface: growth, for everyone")
                self.broken("it breaks what 1.0 promised, and no commit since says `Interface: break`: oasdiff:")
                self.reset()

    def test_svrngs_rule_finds_a_break_in_a_header_s_value_which_oasdiff_does_not(self):
        for plant, words in ((WORD_REMOVED, "x-svrngs-refused: its x-extensible-enum deleted pass"),
                             (WHY_REQUIRED, "x-svrngs-append: its required added why")):
            with self.subTest(plant=words):
                self.write(RELEASE, plant, version="1.1")
                self.commit("a header's value narrowed\n\nInterface: growth, for every service")
                self.broken(f"no commit since says `Interface: break`: {words}")
                self.reset()
        self.write(RELEASE, WORD_ADDED, WHY_OPTIONAL, version="1.1")
        self.commit("a word and an optional field\n\nInterface: growth, `gone` and `why`")
        self.assertNotIn("x-svrngs", self.holds())
        self.reset()
        self.write(RELEASE, CORRECTS_BOUNDED, version="1.1")
        self.commit("a header's value bounded\n\nInterface: growth, `corrects` is at most 64")
        self.holds("COULD-NOT-JUDGE  x-svrngs-append: its maxLength changed, which svrngs's rule cannot classify")

    def test_a_break_is_said_and_takes_the_next_major_which_nothing_else_does(self):
        self.write(RELEASE, BY_REMOVED, version="1.1")
        self.commit("a removed field whose line says growth\n\nInterface: growth, `by` goes")
        self.broken("no commit since says `Interface: break`: oasdiff:")
        self.commit("a break, said\n\nInterface: break, `by` goes, for every app reading entries")
        self.broken("a break takes the next major, and the major moves on nothing else: since 1.0 it breaks, and says 1.1")
        self.write(RELEASE, BY_REMOVED, version="2.0")
        self.commit("the next major\n\nInterface: break, `by` goes")
        self.holds("the document says 2.0")
        self.reset()
        self.write(RELEASE, WHY_OPTIONAL, version="2.0")
        self.commit("a new major that breaks nothing\n\nInterface: growth, `why` on an append")
        self.broken("since 1.0 it breaks nothing, and says 2.0")

    def test_each_commit_that_changes_the_document_says_its_class(self):
        self.write(RELEASE, WHY_OPTIONAL, version="1.1")
        self.commit("an optional field, said nowhere")
        self.broken("changes the document since 1.0, and its body has no `Interface:")
        self.git("commit", "-q", "--amend", "-m", "an optional field\n\nInterface: growth, `why` on an append")
        self.holds()
        self.write(RELEASE, WHY_OPTIONAL, BY_REMOVED, version="2.0")
        said = self.holds("COULD-NOT-JUDGE  it breaks what 1.0 promised")
        self.assertNotIn("BROKEN", said, "a change not committed yet is judged by its commit")

    def test_a_deprecation_mark_carries_its_since_and_migration(self):
        self.write(RELEASE, NO_MIGRATION, version="1.1")
        self.commit("a mark with no migration note\n\nInterface: growth, for everyone")
        self.broken("#/paths//v1/folders/get is marked deprecated without `since` and `migration`")

    def test_nothing_is_promised_until_1_0_is_frozen(self):
        self.git("rm", "-q", RELEASED)
        self.git("commit", "-q", "--amend", "-m", "the app contract, unreleased")
        self.write(RELEASE, version="0.3")
        said = self.holds("COULD-NOT-JUDGE  nothing is released")
        self.assertNotIn("BROKEN", said)
        self.write(RELEASE)
        self.broken("it says 1.0, and until 1.0 is released it says 0.<revision>")
        self.write(RELEASE, version="0.3")
        frozen = self.check("--freeze")
        self.assertEqual(frozen.returncode, 1, frozen.stdout)
        self.assertIn("it says 0.3, and 1.0 is next", frozen.stdout)
        self.write(RELEASE)
        frozen = self.check("--freeze")
        self.assertEqual(frozen.returncode, 0, frozen.stdout)
        self.assertEqual((self.root / RELEASED).read_text(), RELEASE)
        self.assertIn("is this document already", self.check("--freeze").stdout)
        self.commit("the app contract, released as 1.0")
        self.holds("released 1.0; the document says 1.0")
        self.write(RELEASE, WHY_OPTIONAL, version="1.2")
        self.assertIn("it says 1.2, and 1.1 or 2.0 is next", self.check("--freeze").stdout)

    def test_without_oasdiff_it_never_ran(self):
        bare = self.root / "bin"
        bare.mkdir()
        (bare / "git").symlink_to(shutil.which("git"))
        env = ENV | {"PATH": str(bare)}
        said = self.check(env=env)
        self.assertEqual(said.returncode, 3, said.stdout)
        self.assertIn("NEVER-RAN  oasdiff is not installed here", said.stdout)
        said = self.check(env=env | {"SVRNGS_STEP": "contract history"})
        self.assertEqual(said.returncode, 0, said.stdout)
        self.assertIn("oasdiff is not installed", (self.root / "target/never-ran/contract history.step").read_text())


if __name__ == "__main__":
    unittest.main()

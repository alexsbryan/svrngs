#!/usr/bin/env python3
"""Whether everyone in a pull request has signed CLA.md, and the signatures (CONTRIBUTING.md, Licensing).

`cla.py`, run by .github/workflows/cla.yml from main's checkout, reads the event GitHub started it with. As the check
of a pull request starts or ends, it sets the commit status `cla` on its head, and asks each person who has not
signed, in one comment it keeps up to date. As someone comments PHRASE on a pull request, it writes their signature
to signatures/version1/cla.json on the branch `cla-signatures`, then judges that pull request again.

Asked of: who opened the pull request, and each commit's author, as GitHub names them by account. A commit's author
is only its email's word, so whoever opened it is always asked. A commit GitHub ties to no account is not signed.
It runs nothing of a pull request's, and reads its text as text.
"""
import base64
import json
import os
import subprocess
import sys

PHRASE = "I have read the CLA Document and I hereby sign the CLA"
EXEMPT = {"alexsbryan", "dependabot[bot]", "github-actions[bot]"}
BRANCH, STORE = "cla-signatures", "signatures/version1/cla.json"
MARK = "<!-- svrngs cla -->"
# GitHub lists no more of a pull request's commits than this.
LISTED = 250


class Refused(Exception):
    """GitHub's refusal of a call, in its words."""


def api(path, *args, body=None):
    """GitHub's answer to `gh api <path>`, read as JSON; `body` is sent as JSON."""
    sent = ["--input", "-"] if body is not None else []
    done = subprocess.run(["gh", "api", path, *args, *sent], capture_output=True, text=True,
                          input=json.dumps(body) if body is not None else None)
    if done.returncode != 0:
        raise Refused(f"gh api {path}: {done.stderr.strip()}")
    return json.loads(done.stdout or "null")


def pages(path):
    """Every item of a list GitHub gives in pages."""
    return [item for page in api(path, "--paginate", "--slurp") for item in page]


def missing(opener, commits, signed):
    """Who has not signed: accounts by login, and the short ids of commits GitHub ties to no account."""
    people = {opener["id"]: opener["login"]}
    unknown = []
    for commit in commits:
        author = commit.get("author")
        if author:
            people[author["id"]] = author["login"]
        else:
            unknown.append(commit["sha"][:12])
    ids = {entry["id"] for entry in signed}
    return sorted(login for i, login in people.items() if i not in ids and login not in EXEMPT), unknown


def words(repo, unsigned, unknown):
    """The comment on a pull request: what is asked, of whom; or that everyone has signed."""
    if not unsigned and not unknown:
        return "Everyone in this pull request has signed the CLA. Thank you."
    said = []
    if unsigned:
        said.append(f"""Thanks for the pull request. Before it can be merged, we need {', '.join('@' + u for u in unsigned)} to sign the \
[Contributor License Agreement](https://github.com/{repo}/blob/main/CLA.md). You keep your copyright; the project \
stays open source. It takes one reply and covers all your later pull requests.

**To sign, comment here with exactly:**

> {PHRASE}

Contributing for a company? Have it sign the Entity agreement in the same document instead.""")
    if unknown:
        said.append(f"""GitHub ties no account to {', '.join(f'`{c}`' for c in unknown)}, so nobody can sign for \
them. Add that commit's email to its author's GitHub account, then comment `recheck`.""")
    return "\n\n".join(said)


def signatures(repo):
    """The signatures kept, and the id of the file version read, which a write must name."""
    kept = api(f"repos/{repo}/contents/{STORE}?ref={BRANCH}")
    return json.loads(base64.b64decode(kept["content"]))["signedContributors"], kept["sha"]


def sign(repo, event):
    """Writes the commenter's signature. Two at once: the later write is refused, reads again and is made then."""
    comment, tries = event["comment"], 5
    who = comment["user"]
    for left in reversed(range(tries)):
        signed, version = signatures(repo)
        if any(entry["id"] == who["id"] for entry in signed):
            print(f"{who['login']} had signed already")
            return
        signed.append({"name": who["login"], "id": who["id"], "comment_id": comment["id"],
                       "created_at": comment["created_at"], "repoId": event["repository"]["id"],
                       "pullRequestNo": event["issue"]["number"]})
        text = json.dumps({"signedContributors": signed}, indent=2) + "\n"
        try:
            api(f"repos/{repo}/contents/{STORE}", "-X", "PUT", body={
                "message": f"{who['login']} signed the CLA in #{event['issue']['number']}", "branch": BRANCH,
                "sha": version, "content": base64.b64encode(text.encode()).decode()})
            print(f"{who['login']} signed")
            return
        except Refused as why:
            print(f"not written, {left} tries left: {why}")
    raise Refused(f"{who['login']}'s signature was not written in {tries} tries: ask them to comment it again")


def judge(repo, pull):
    """Sets the status `cla` on `pull`'s head, and says who is asked in its one comment."""
    number, head = pull["number"], pull["head"]["sha"]
    commits = pages(f"repos/{repo}/pulls/{number}/commits?per_page=100")
    unsigned, unknown = missing(pull["user"], commits, signatures(repo)[0])
    whole = len(commits) < LISTED
    waiting = [f"@{login}" for login in unsigned] + unknown
    said = "Not signed yet: " + ", ".join(waiting) if waiting else "Everyone has signed"
    if not whole:
        said = f"GitHub lists only {LISTED} commits: split this pull request, or check the rest by hand"
    good = whole and not waiting
    api(f"repos/{repo}/statuses/{head}", body={
        "state": "success" if good else "failure", "context": "cla", "description": said[:140],
        "target_url": f"https://github.com/{repo}/blob/main/CLA.md"})
    print(f"#{number} at {head[:12]}: {said}")
    ours = [c for c in pages(f"repos/{repo}/issues/{number}/comments?per_page=100")
            if c["user"]["login"] == "github-actions[bot]" and c["body"].startswith(MARK)]
    body = {"body": f"{MARK}\n{words(repo, unsigned, unknown)}"}
    if ours and ours[0]["body"] != body["body"]:
        api(f"repos/{repo}/issues/comments/{ours[0]['id']}", "-X", "PATCH", body=body)
    elif waiting and not ours:
        api(f"repos/{repo}/issues/{number}/comments", body=body)


def pull_of(repo, run):
    """The open pull request whose head is `run`'s, a fork's too, by its owner and branch; None where there is none."""
    head = f"{run['head_repository']['owner']['login']}:{run['head_branch']}"
    found = api(f"repos/{repo}/pulls", "-X", "GET", "-f", "state=open", "-f", f"head={head}")
    return next((pull for pull in found if pull["head"]["sha"] == run["head_sha"]), None)


def main():
    with open(os.environ["GITHUB_EVENT_PATH"], encoding="utf-8") as file:
        event = json.load(file)
    repo = event["repository"]["full_name"]
    if "workflow_run" in event:
        pull = pull_of(repo, event["workflow_run"])
        if pull is None:
            print(f"no open pull request has {event['workflow_run']['head_sha'][:12]} as its head now")
            return
    else:
        if event["comment"]["body"].strip() == PHRASE:
            sign(repo, event)
        pull = api(f"repos/{repo}/pulls/{event['issue']['number']}")
    judge(repo, pull)


if __name__ == "__main__":
    try:
        main()
    except Refused as why:
        sys.exit(f"cla: {why}")

#!/usr/bin/env python3
"""Each issue a release ships, marked with it (docs/DESIGN.md §7, `scripts/release.sh`, step 2).

An issue closed as done by a pull request or a commit that the release's tag holds, and the tag before it does not,
goes in the milestone named as the release ("V1.22.0"), made closed with the release's page as its description, and
is told once, in a comment, where to get it. One closed with nothing named as what closed it (closed by hand) is
listed for a person to place, never guessed at. An issue already in the release's milestone is left as it is, so a
run again changes nothing.

`release_issues.py <tag> [--plan]`: .github/workflows/release-issues.yml runs it when a release is published, or
for a tag asked by workflow_dispatch. `--plan` says what it would do and does nothing. It reads git and GitHub
through `gh`, from a checkout holding every tag.
"""
import json
import re
import subprocess
import sys

REPO = "alexsbryan/svrngs"
VERSION = re.compile(r"^v(\d+)\.(\d+)\.(\d+)$")
CLOSED = """query($after: String) { repository(owner: "alexsbryan", name: "svrngs") {
  issues(states: CLOSED, first: 100, after: $after) { pageInfo { hasNextPage endCursor } nodes {
    number stateReason milestone { title }
    timelineItems(itemTypes: [CLOSED_EVENT], last: 1) { nodes { ... on ClosedEvent { closer {
      __typename ... on PullRequest { mergeCommit { oid } } ... on Commit { oid } } } } } } } } }"""


def run(*args):
    """A command's output; a failure stops the run with what it said."""
    done = subprocess.run(args, capture_output=True, text=True)
    if done.returncode != 0:
        sys.exit(f"release_issues: {' '.join(args[:3])} failed: {done.stderr.strip()}")
    return done.stdout


def previous(tag, tags):
    """The release before `tag` by version, among tags named v<major>.<minor>.<patch>; None for the first."""
    key = lambda t: tuple(map(int, VERSION.match(t).groups()))  # noqa: E731
    earlier = [t for t in tags if VERSION.match(t) and key(t) < key(tag)]
    return max(earlier, key=key, default=None)


def closer(issue):
    """The commit that closed `issue`: a pull request's merge or a commit's own; None when it was closed by hand."""
    events = issue["timelineItems"]["nodes"]
    by = (events[-1].get("closer") or {}) if events else {}
    return (by.get("mergeCommit") or {}).get("oid") or by.get("oid")


def shipped(issues, title, holds):
    """The issues this release ships and those to place by hand, each a list of numbers, from closed `issues`.

    `holds(sha)` is whether the release holds the commit and the one before does not. Closed as not planned or a
    duplicate ships nothing; one in this release's milestone already is done.
    """
    ships, by_hand = [], []
    for issue in issues:
        if issue["stateReason"] != "COMPLETED" or (issue["milestone"] or {}).get("title") == title:
            continue
        sha = closer(issue)
        if sha is None:
            if not issue["milestone"]:  # placed by hand already, in whichever release a person chose
                by_hand.append(issue["number"])
        elif holds(sha):
            ships.append(issue["number"])
    return sorted(ships), sorted(by_hand)


def told(title, url):
    """The comment an issue is told, once."""
    return f"This shipped in {title}: {url}"


def held_by(tag, before):
    """Whether a commit is in `tag` and not in `before`, by git; a commit git does not hold is not."""
    def within(ref, sha):
        return subprocess.run(["git", "merge-base", "--is-ancestor", sha, ref], capture_output=True).returncode == 0
    return lambda sha: within(tag, sha) and not (before and within(before, sha))


def closed_issues():
    """Every closed issue, a page of 100 at a time."""
    issues, after = [], None
    while True:
        args = ["gh", "api", "graphql", "-f", f"query={CLOSED}"] + (["-f", f"after={after}"] if after else [])
        page = json.loads(run(*args))["data"]["repository"]["issues"]
        issues += page["nodes"]
        if not page["pageInfo"]["hasNextPage"]:
            return issues
        after = page["pageInfo"]["endCursor"]


def milestone(title, url):
    """The number of the milestone named `title`, made closed if there is none."""
    have = json.loads(run("gh", "api", "--paginate", f"repos/{REPO}/milestones?state=all&per_page=100"))
    found = [m["number"] for m in have if m["title"] == title]
    if found:
        return found[0]
    made = run("gh", "api", f"repos/{REPO}/milestones", "-f", f"title={title}", "-f", "state=closed",
               "-f", f"description=Released: {url}")
    return json.loads(made)["number"]


def main(tag, plan=False):
    if not VERSION.match(tag):
        sys.exit(f"release_issues: {tag} is not a release's tag, such as v1.21.1")
    tags = run("git", "tag", "--list", "v*").split()
    if tag not in tags:
        sys.exit(f"release_issues: git holds no tag {tag}: run it in a checkout fetched with every tag")
    before = previous(tag, tags)
    title, url = f"V{tag[1:]}", f"https://github.com/{REPO}/releases/tag/{tag}"
    ships, by_hand = shipped(closed_issues(), title, held_by(tag, before))
    print(f"{title}, after {before or 'no release'}: ships {', '.join(f'#{n}' for n in ships) or 'no issue'}")
    if by_hand:
        print(f"closed by hand, so not placed: {', '.join(f'#{n}' for n in by_hand)}; put each in its release's "
              "milestone on GitHub")
    if plan or not ships:
        return 0
    number = milestone(title, url)
    for n in ships:
        run("gh", "api", "-X", "PATCH", f"repos/{REPO}/issues/{n}", "-F", f"milestone={number}")
        run("gh", "api", f"repos/{REPO}/issues/{n}/comments", "-f", f"body={told(title, url)}")
        print(f"#{n}: in {title}, told")
    return 0


if __name__ == "__main__":
    flags = [a for a in sys.argv[1:] if a.startswith("--")]
    names = [a for a in sys.argv[1:] if not a.startswith("--")]
    if len(names) != 1 or set(flags) - {"--plan"}:
        sys.exit("usage: release_issues.py <tag> [--plan]")
    sys.exit(main(names[0], plan="--plan" in flags))

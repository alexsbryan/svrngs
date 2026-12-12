#!/usr/bin/env python3
# Close each canon area whose work has ended, one `canon close` act an area: release.sh publish's last step (DESIGN §7).
#
# A ruling that lasts for one piece of work lives in an area of its own: `work.<branch>` for a branch's (cap raises,
# plans of record), `release.<tag>` for a release's approvals; standing rules stay in `repo.rulings`, never touched
# here. An area is open while any ruling in it is live (active or proposed) in `canon list --json`, unless that
# listing marks it closed. A `work.<branch>` has ended when GitHub has a pull request from that branch and every one
# is merged or closed; with none it stays open, since a fresh branch at main's tip is an ancestor of main too. A
# `release.<tag>` has ended when the tag is on origin. An absence is never taken as ended.
#
# One line an area: `closed`, `open` with why, `could-not-judge` (gh, git or canon could not say) or `failed` (canon
# close refused); exit 1 on either of the last two. `--commit` commits .canon/acts.jsonl alone and whole (ruling
# can-e31fb15779ff), only when an area closed. It works in the checkout it runs in; RUST_LOG=debug traces each branch.
import json
import logging
import os
import subprocess
import sys

ACTS = ".canon/acts.jsonl"
LIVE = ("active", "proposed")
log = logging.getLogger("canon_close")


def run(*args):
    """(ok, stdout, stderr) of a command; a missing program is not ok, never raised."""
    try:
        done = subprocess.run(args, capture_output=True, text=True)
    except OSError as e:
        log.debug("%s did not start: %s", args[0], e)
        return False, "", str(e)
    log.debug("%s exited %d", " ".join(args[:4]), done.returncode)
    return done.returncode == 0, done.stdout, done.stderr.strip()


def open_areas(listing):
    """The work.* and release.* areas with a live ruling, sorted, less any the listing marks closed."""
    status = {c["id"]: c.get("status", {}).get("status") for c in listing.get("commitments", [])}
    # Once `canon close` lands its listing may name closed areas; until then liveness alone decides.
    marked = {a if isinstance(a, str) else a[-1] for a in listing.get("closed", [])}
    areas = set()
    for ruling, area in listing.get("scopes", []):
        if not area.startswith(("work.", "release.")):
            continue
        if area in marked:
            log.debug("%s: marked closed by the listing", area)
        elif status.get(ruling) in LIVE:
            log.debug("%s: %s is %s, so the area is open", area, ruling, status.get(ruling))
            areas.add(area)
        else:
            log.debug("%s: %s is %s, not live", area, ruling, status.get(ruling))
    return sorted(areas)


def judge_work(branch):
    """("closed"|"open"|"could-not-judge", why) for work.<branch>, from its pull requests on GitHub."""
    ok, out, err = run("gh", "pr", "list", "--head", branch, "--state", "all", "--json", "state,number,url")
    if not ok:
        return "could-not-judge", f"gh pr list --head {branch} failed: {err or 'no message'}"
    try:
        prs = json.loads(out)
    except ValueError:
        return "could-not-judge", f"gh pr list --head {branch} gave no JSON"
    if not prs:
        log.debug("work.%s: no pull request", branch)
        return "open", "open, no pull request"
    still = [p for p in prs if p["state"] not in ("MERGED", "CLOSED")]
    if still:
        log.debug("work.%s: #%s is %s", branch, still[0]["number"], still[0]["state"])
        return "open", f"open, pull request #{still[0]['number']} is {still[0]['state'].lower()}"
    # The merged one says where the work went; with none merged, any closed one says it stopped.
    pr = next((p for p in prs if p["state"] == "MERGED"), prs[0])
    log.debug("work.%s: every pull request ended, #%s %s", branch, pr["number"], pr["state"])
    return "closed", f"{pr['url']} {pr['state'].lower()}"


def judge_release(tag):
    """("closed"|"open"|"could-not-judge", why) for release.<tag>, from origin's tags."""
    ok, out, err = run("git", "ls-remote", "--tags", "origin", f"refs/tags/{tag}")
    if not ok:
        return "could-not-judge", f"git ls-remote --tags origin failed: {err or 'no message'}"
    if out.strip():
        log.debug("release.%s: the tag is on origin", tag)
        return "closed", f"tag {tag} is on origin"
    log.debug("release.%s: origin has no such tag", tag)
    return "open", f"open, tag {tag} is not on origin"


def main(argv):
    logging.basicConfig(format="canon_close: %(message)s",
                        level=logging.DEBUG if any(w in os.environ.get("RUST_LOG", "") for w in ("debug", "trace"))
                        else logging.WARNING)
    commit = argv == ["--commit"]
    if argv and not commit:
        sys.exit("usage: canon_close.py [--commit]")
    ok, out, err = run("canon", "list", "--json")
    try:
        areas = open_areas(json.loads(out)) if ok else None
    except (ValueError, KeyError, TypeError) as e:
        areas, err = None, f"its JSON did not parse ({e!r})"
    if areas is None:
        print(f"could-not-judge  canon areas: canon list --json failed: {err or 'no message'}")
        return 1
    log.debug("open areas: %s", areas)
    unjudged, closed = False, []
    for area in areas:
        kind, name = area.split(".", 1)
        verdict, why = judge_work(name) if kind == "work" else judge_release(name)
        if verdict == "closed":
            done, _, err = run("canon", "close", area, "-m", why)
            if not done:
                verdict, why, unjudged = "failed", f"canon close refused: {err or 'no message'}", True
            else:
                closed.append((area, why))
        unjudged |= verdict == "could-not-judge"
        print(f"{verdict}  {area}: {why}")
    if commit and closed:
        body = "\n".join(f"{area}: {why}" for area, why in closed)
        done, _, err = run("git", "commit", "--quiet", "-m", f"canon: close {', '.join(a for a, _ in closed)}",
                           "-m", f"scripts/canon_close.py --commit, the work having ended:\n{body}", "--", ACTS)
        if not done:
            print(f"failed  commit: git commit -- {ACTS}: {err or 'no message'}")
            return 1
    elif commit:
        log.debug("nothing closed, so no commit")
    return 1 if unjudged else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

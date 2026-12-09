#!/usr/bin/env python3
# The one report a pull request's reviewer reads before pulling its branch
# (docs/CHECKS.md, "Commands and ownership"): each tier's verdicts, the line
# budget on both sides, what needs the operator's yes, and the home page
# before and after. Data in, markdown out; it judges nothing itself that a
# check already judges, so it imports or reads each check's own rules.
#   python3 scripts/pr_report.py --base <sha> --head <sha> [--tier <name>=<dir>]...
#       [--lean-base <file>] [--lean-head <file>] [--renders <dir>]... [--brief] > report.md
# --brief: the pull request's comment, the first line and the pictures alone;
# without it, everything, for the run's page.
# --tier fast|touched|whole=<dir>: that tier's runs.tsv (check.sh's rows) and
# `exit` (check.sh's exit code). --earlier whole=<sha>:<conclusion>:<url>:
# a tier not run on this push, as it last ended on this pull request (the
# workflow reads GitHub's check runs). --lean-base/--lean-head: lean_check.py's
# stdout on each tree. --renders: a ui-diff out dir (compare.mjs), its
# summary.md, summary.json, before/ and after/. Changed files are
# `git diff --name-only <base>...<head>` in this checkout.
# Exits 0 whenever it wrote a report, whatever the report says (the
# workflow's own jobs carry pass and fail); 2 on bad arguments.
import argparse
import ast
import json
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lean_check  # noqa: E402  LABEL: each cap's name as lean_check prints it
import trust_check  # noqa: E402  which files hold a page's policy or a listener
from scoreboard import read as read_runs  # noqa: E402  runs.tsv's columns

ROOT = Path(__file__).resolve().parent.parent
TIERS = ("fast", "touched", "whole")
UNRUN = "not run on this push"
# How a tier not run on this push comes (check.yml's plan job).
LABEL = "whole-check"
ENDED = {"success": "passed", "failure": "failed", "timed_out": "timed out"}
BAD = ("failed", "never-ran")


# --- Verdicts -------------------------------------------------------------

def latest(rows):
    """The steps of the run that began last: a runs.tsv may hold earlier
    runs (check.sh appends), and only this push's are its verdicts. Its
    `reading` rows are timings, not steps (docs/CHECKS.md, "The scoreboard")."""
    if not rows:
        return []
    began = max(r[0] for r in rows)
    return [r for r in rows if r[0] == began and r[5] != "reading"]


def tier_verdict(given, steps, code):
    """(verdict, why) for one tier. `given`: its dir was named; `steps`:
    its run's rows, None with no runs.tsv; `code`: check.sh's exit, None
    when unrecorded. A tier never defaults to passed: no rows is never-ran,
    no exit could-not-judge, and an exit and rows that disagree say so."""
    if not given:
        return UNRUN, ""
    if steps is None:
        return "never-ran", "no runs.tsv"
    if not steps:
        return "never-ran", "its runs.tsv holds no step"
    bad = sum(r[5] in BAD for r in steps)
    if code is None:
        return ("failed" if bad else "could-not-judge"), "no exit code recorded"
    if code != 0:
        return "failed", "" if bad else f"exit {code}, yet no step's row failed: check.sh failed outside a step (its log says where)"
    if bad:
        return "failed", f"exit 0, yet {bad} step{'s' * (bad != 1)} failed or never ran"
    return "passed", ""


def earlier_said(e):
    """A tier's last verdict on this pull request: (sha, conclusion, url,
    commits back or None when unknown). A conclusion not in ENDED is said
    as GitHub gave it, never as passed."""
    sha, conclusion, url, back = e
    where = ("this commit" if back == 0 else "an earlier commit" if back is None
             else f"{back} commit{'s' * (back != 1)} back")
    return f"{ENDED.get(conclusion, conclusion)} on [`{sha[:7]}`]({url}), {where}"


def unrun_said(name, earlier):
    e = earlier.get(name)
    return f"{UNRUN}; {earlier_said(e)}" if e else UNRUN


def verdicts(tiers, earlier=None):
    """tiers: [(name, given, steps, code)]; earlier: {name: (sha,
    conclusion, url, back)} for a tier not run here. The section's markdown."""
    earlier = earlier or {}
    out = ["## Verdicts", "", "| tier | verdict | exit | passed | failed | never-ran | could-not-judge |",
           "|---|---|--:|--:|--:|--:|--:|"]
    notes, lists = [], []
    for name, given, steps, code in tiers:
        verdict, why = tier_verdict(given, steps, code)
        if verdict == UNRUN or not steps:
            said = unrun_said(name, earlier) if verdict == UNRUN else verdict
            out.append(f"| {name} | {said} | {'-' if code is None else code} | - | - | - | - |")
        else:
            n = Counter(r[5] for r in steps)
            out.append(f"| {name} | {verdict} | {'none recorded' if code is None else code} | "
                       + " | ".join(str(n[v]) for v in ("passed", "failed", "never-ran", "could-not-judge")) + " |")
        if why:
            notes.append(f"- {name}: {why}")
        for r in steps or []:
            if r[5] in BAD:
                lists.append(f"- {name}: **{r[5]}** `{r[4]}` ({r[6]} s)")
        unjudged = [f"`{r[4]}` ({r[6]} s)" for r in steps or [] if r[5] == "could-not-judge"]
        if unjudged:
            lists.append(f"- {name}: could-not-judge: {', '.join(unjudged)}")
    return out + ([""] + notes if notes else []) + ([""] + lists if lists else [])


# --- Line budget ------------------------------------------------------------

CAP_LINE = re.compile(r"^  (.+?)\s+([\d,]+)\s+most\s+([\d,]+)$")


def lean_counts(text):
    """({label: (lines, most)}, why unread or None) from lean_check.py's
    stdout: each cap's line as main() prints it, `most` being the cap less
    one. Its COULD-NOT-JUDGE line, or no cap line at all, is a reason."""
    caps = {m[1]: (int(m[2].replace(",", "")), int(m[3].replace(",", "")))
            for m in map(CAP_LINE.match, text.splitlines()) if m}
    unread = next((l.split("  ", 1)[1] for l in text.splitlines() if l.startswith("COULD-NOT-JUDGE")), None)
    if unread or not caps:
        return caps, unread or "it holds no count of lines"
    return caps, None


def budget_of(source):
    """lean_check.py's BUDGET, read from its source as a literal, so a
    tree's own caps are read without running it. None when not found."""
    try:
        for node in ast.parse(source).body:
            if isinstance(node, ast.Assign) and any(getattr(t, "id", "") == "BUDGET" for t in node.targets):
                return ast.literal_eval(node.value)
    except (SyntaxError, ValueError):
        pass
    return None


def cap_changes(base, head):
    """Each rung whose cap differs, as (label, base most, head most), None
    for a side without it; most is cap less one, as lean_check prints."""
    label = lambda k: lean_check.LABEL.get(k, k)  # noqa: E731
    return [(label(k), base.get(k) and base[k] - 1, head.get(k) and head[k] - 1)
            for k in sorted(set(base) | set(head)) if base.get(k) != head.get(k)]


def raises(changes):
    """The cap changes the operator says yes to. A cap taken away lets its
    rung grow without end, so it is a raise; a new rung's cap limits what
    was unlimited, and a lowered one less, so neither is."""
    return [c for c in changes if c[1] is not None and (c[2] is None or c[2] > c[1])]


def over(caps):
    return [(label, n - most) for label, (n, most) in caps.items() if n > most]


def budget(base, head, changes):
    """base, head: (caps, why unread) or (None, why the file is missing).
    changes: cap_changes' list, or a reason string when BUDGET was unread."""
    out = ["## Line budget", ""]
    (bcaps, bwhy), (hcaps, hwhy) = base, head
    for side, why in (("base", bwhy), ("head", hwhy)):
        if why:
            out.append(f"The budget on the {side} could not be read: {why}.")
    if bwhy or hwhy:
        out.append("")
    labels = list(dict.fromkeys([*(hcaps or {}), *(bcaps or {})]))
    if labels:
        out += ["| cap | base | head | change | most |", "|---|--:|--:|--:|--:|"]
        for label in labels:
            b, h = (bcaps or {}).get(label), (hcaps or {}).get(label)
            change = f"{h[0] - b[0]:+,}" if b and h else "-"
            note = f" **over by {h[0] - h[1]:,}: needs the operator's yes to raise**" if h and h[0] > h[1] else ""
            most = f"{(h or b)[1]:,}" + (f" (was {b[1]:,})" if b and h and b[1] != h[1] else "")
            out.append(f"| {label} | {f'{b[0]:,}' if b else 'missing'} | {f'{h[0]:,}' if h else 'missing'} | {change} | {most}{note} |")
        out.append("")
    if isinstance(changes, str):
        out.append(f"Whether this changes a cap could not be judged: {changes}.")
    elif changes:
        out += [f"This changes a cap in scripts/lean_check.py's BUDGET: {label}, most "
                f"{'no cap' if b is None else f'{b:,}'} → {'no cap' if h is None else f'{h:,}'}." for label, b, h in changes]
    else:
        out.append("No cap in scripts/lean_check.py's BUDGET changes.")
    return out


# --- Needs your yes ---------------------------------------------------------

def cargo_names(text):
    return set(re.findall(r'^name = "([^"]+)"$', text, re.M))


def npm_names(text):
    """Each package a package-lock.json installs, by its own name (an alias's
    `name` field, else its path past the last node_modules/)."""
    data = json.loads(text)
    if "packages" in data:
        return {v.get("name") or k.rsplit("node_modules/", 1)[1]
                for k, v in data["packages"].items() if "node_modules/" in k}
    names, todo = set(), [data.get("dependencies", {})]  # lockfileVersion 1
    while todo:
        for k, v in todo.pop().items():
            names.add(k)
            todo.append(v.get("dependencies", {}))
    return names


LOCKS = {"Cargo.lock": cargo_names, "package-lock.json": npm_names}


def added_names(path, base, head):
    """Names `path`'s head text installs that its base text does not; base
    None is a lockfile new here, head None one removed."""
    read = LOCKS[Path(path).name]
    return sorted(read(head) - read(base or "")) if head is not None and base != head else []


def needs_yes(changed, show, raised, overs):
    """What the operator says yes to, each a line. changed: the files the
    change touches; show(side, path): a file's text on "base" or "head",
    None where absent; raised: cap changes that raise; overs: (label, by)."""
    yes = []
    if trust_check.FLOOR in changed:
        yes.append(f"the trust floor: `{trust_check.FLOOR}` changes (its reason is its commit's `Trust floor:` line)")
    pages = [trust_check.floor(show(s, trust_check.FLOOR) or "")[0] for s in ("base", "head")]
    for name in sorted(set(pages[0]) & set(pages[1])):
        (bfile, banchor, _), (hfile, hanchor, _) = pages[0][name], pages[1][name]
        if {bfile, hfile} & set(changed) and (trust_check.policy(show("base", bfile) or "", banchor)
                                              != trust_check.policy(show("head", hfile) or "", hanchor)):
            yes.append(f"the trust floor: page `{name}`'s policy in `{hfile}` changes")
    for f in sorted(f for f in changed if trust_check.listener(f)):
        was, now = (Counter(trust_check.binds(f, show(s, f) or "")) for s in ("base", "head"))
        lines = [f"+ `{l.split(': ', 1)[1]}`" for l in (now - was).elements()]
        lines += [f"- `{l.split(': ', 1)[1]}`" for l in (was - now).elements()]
        if lines:
            yes.append(f"the trust floor: a listener's lines in `{f}` change: {'; '.join(lines)}")
    yes += [f"a cap raise: {label}, most {b:,} → {'no cap' if h is None else f'{h:,}'}" for label, b, h in raised]
    yes += [f"a cap raise: {label} is over by {by:,}" for label, by in overs]
    if "docs/DESIGN.md" in changed:
        yes.append("`docs/DESIGN.md` changes")
    canon = [f for f in changed if f.startswith(".canon/")]
    if canon:
        yes.append(f"the house's record: {', '.join(f'`{f}`' for f in canon)} change")
    for f in sorted(f for f in changed if Path(f).name in LOCKS):
        try:
            names = added_names(f, show("base", f), show("head", f))
        except (json.JSONDecodeError, AttributeError) as e:
            yes.append(f"new dependencies in `{f}` could not be read: {e}")
            continue
        if names:
            yes.append(f"new dependencies in `{f}`: {', '.join(names)}")
    return yes


def yes_section(yes, unread):
    out = ["## Needs your yes", ""]
    if unread:
        out.append(f"Could not judge what changes: {unread}.")
    return out + ([f"- {y}" for y in yes] or ([] if unread else ["Nothing."]))


# --- UI -----------------------------------------------------------------------

def changed_pictures(d, views):
    """The views whose picture differs, byte for byte, before to after, or
    is on one side only: the page draws the same fixture the same way, so
    equal bytes are an unchanged view (run 48220018473: all 26 equal)."""
    side = lambda s, v: (Path(d) / s / f"{v}.png").read_bytes() if (Path(d) / s / f"{v}.png").is_file() else None  # noqa: E731
    return [v for v in views if side("before", v) != side("after", v)]


def pictures(scale, views, changed):
    """Each changed view as its title over its two pictures side by side."""
    if not changed:
        return ["Every view looks the same before and after."]
    out = []
    for v in changed:
        out += [f"**{views.get(v, v)}**", "", "| before | after |", "|---|---|",
                f"| ![before](ui/{scale}/before/{v}.png) | ![after](ui/{scale}/after/{v}.png) |", ""]
    return out[:-1]


def renders(scale, summary, markdown, changed=()):
    """One ui-diff out dir's part: its a11y regressions stated plainly, the
    pictures of each view that looks different, then its summary.md one
    heading level down. summary: summary.json's data, or why it is unread;
    scale: the dir's name, where summary.json names none."""
    if isinstance(summary, str):
        return [f"### {scale}", "", f"Could not be read: {summary}."]
    scale = summary.get("scale", scale)
    out = [f"### {scale}", ""]
    views = summary.get("views", {})
    regressions, words = summary.get("regressions", []), summary.get("a11y", {})
    if regressions:
        out.append(f"**Assistive technology is given less in {len(regressions)} place{'s' * (len(regressions) != 1)}:** "
                   + "; ".join(f"{views.get(r['view'], r['view'])}, {words.get(r['field'], r['field'])} {r['before']} → {r['after']}" for r in regressions))
    else:
        out.append("No view gives assistive technology less than before.")
    out += [""] + pictures(scale, views, list(changed))
    if markdown is None:
        return out + ["", "summary.md could not be read."]
    return out + [""] + [f"#{l}" if l.startswith("#") else l for l in markdown.rstrip("\n").splitlines()]


def brief(headline_line, shown):
    """The pull request's comment: the one line of what stands, then the
    home page before and after, pictures only; the rest is on the run's page.
    shown: (scale, views, changed) per out dir read, or why one is unread."""
    out = [headline_line, "", "## The home page, before and after", ""]
    if not shown:
        return out + ["This push changes no file the home page is drawn from."]
    for i, s in enumerate(shown):
        if isinstance(s, str):
            out += [f"Could not be read: {s}.", ""]
            continue
        scale, views, changed = s
        body = pictures(scale, views, changed)
        if i == 0:
            out += body + [""]
        else:
            out += [f"<details><summary>At the {scale} scale: {len(changed)} view{'s' * (len(changed) != 1)} changed</summary>",
                    ""] + body + ["", "</details>", ""]
    return out


# --- The report ---------------------------------------------------------------

def headline(tiers, yes, unread_changes, budget_unread, regressions, earlier=None):
    """The one line a reviewer reads first: what failed, what needs a yes,
    what could not be judged, else that everything that ran passed."""
    said, failing = [], []
    for name, given, steps, code in tiers:
        verdict, _ = tier_verdict(given, steps, code)
        bad = [r[4] for r in steps or [] if r[5] in BAD]
        if bad:
            failing += bad
        elif verdict in ("failed", "never-ran", "could-not-judge"):
            said.append(f"{name} {verdict}" if verdict != "failed" else f"{name} failed outside a step")
    if failing:
        said.insert(0, f"{len(failing)} step{'s' * (len(failing) != 1)} failed or never ran")
    if regressions:
        said.append(f"assistive technology given less in {regressions} place{'s' * (regressions != 1)}")
    if budget_unread:
        said.append("the line budget could not be read")
    if unread_changes:
        said.append("what needs your yes could not be judged")
    elif yes:
        said.append(f"needs your yes: {', '.join(dict.fromkeys(y.split(': ')[0] for y in yes))}")
    unrun = [n for n, given, _, _ in tiers if not given]
    if earlier is None:
        tail = f" ({', '.join(unrun)} {UNRUN})" if unrun else ""
    else:
        # The whole check runs once a pull request is ready and then when a
        # maintainer asks for it, so the reviewer reads how old its verdict is.
        how = (f"the `{LABEL}` label runs it on this one" if any(n in earlier for n in unrun)
               else f"the `{LABEL}` label runs it")
        tail = f" ({'; '.join(f'{n} {unrun_said(n, earlier)}' for n in unrun)}; {how})" if unrun else ""
    said = "; ".join(said)
    return f"**{said[:1].upper()}{said[1:]}.**{tail}" if said else f"**Everything passed; nothing needs your yes.**{tail}"


def git(*args):
    r = subprocess.run(["git", "-C", str(ROOT), *args], capture_output=True, text=True)
    return r.stdout if r.returncode == 0 else None


def read_text(path):
    return Path(path).read_text() if path and Path(path).is_file() else None


def load_tier(name, d):
    if d is None:
        return name, False, None, None
    d = Path(d)
    runs = d / "runs.tsv"
    steps = latest(read_runs(runs)) if runs.is_file() else None
    text = read_text(d / "exit")
    code = int(text.strip()) if text and text.strip().lstrip("-").isdigit() else None
    return name, True, steps, code


def report(args):
    tiers = [load_tier(t, args.tier.get(t)) for t in TIERS]
    resolved = {s: (git("rev-parse", "--verify", "--quiet", f"{sha}^{{commit}}") or "").strip() for s, sha in
                (("base", args.base), ("head", args.head))}
    show = lambda side, path: git("show", f"{resolved[side]}:{path}") if resolved[side] else None  # noqa: E731
    unread = next((f"{side} `{sha}` names no commit here" for side, sha in (("base", args.base), ("head", args.head))
                   if not resolved[side]), None)
    diff = None if unread else git("diff", "--name-only", f"{resolved['base']}...{resolved['head']}")
    if diff is None and not unread:
        unread = f"`git diff --name-only {args.base}...{args.head}` failed (is the history fetched whole?)"
    changed = (diff or "").split()

    lean = []
    for path in (args.lean_base, args.lean_head):
        text = read_text(path)
        lean.append(lean_counts(text) if text is not None else (None, f"no lean_check output {'given' if not path else f'at {path}'}"))
    budgets = [budget_of(show(s, "scripts/lean_check.py") or "") for s in ("base", "head")]
    changes = (cap_changes(*budgets) if None not in budgets
               else f"BUDGET in scripts/lean_check.py could not be read on the {'base' if budgets[0] is None else 'head'}")
    raised = raises(changes) if isinstance(changes, list) else []
    overs = over(lean[1][0] or {})
    yes = needs_yes(set(changed), show, raised, overs) if not unread else needs_yes(set(), show, raised, overs)

    ui, regressions, shown = [], 0, []
    for d in args.renders:
        d = Path(d)
        text = read_text(d / "summary.json")
        try:
            summary = json.loads(text) if text is not None else f"no summary.json in {d}"
        except json.JSONDecodeError as e:
            summary = f"{d}/summary.json is not JSON: {e}"
        regressions += len(summary.get("regressions", [])) if isinstance(summary, dict) else 0
        try:
            views = summary.get("views", {}) if isinstance(summary, dict) else {}
            changed = changed_pictures(d, views)
            ui += renders(d.name, summary, read_text(d / "summary.md"), changed) + [""]
            shown.append((summary.get("scale", d.name), views, changed) if isinstance(summary, dict) else summary)
        except (KeyError, TypeError, AttributeError) as e:
            why = f"{d}/summary.json is not as compare.mjs writes it ({e!r})"
            ui += renders(d.name, why, None) + [""]
            shown.append(why)
    ui = ["## UI", ""] + (ui or ["No render of the home page on this push.", ""])

    budget_unread = bool(lean[0][1] or lean[1][1])
    earlier = {}
    for name, (sha, conclusion, url) in args.earlier.items():
        back = git("rev-list", "--count", f"{sha}..{resolved['head']}") if resolved["head"] else None
        earlier[name] = (sha, conclusion, url, int(back) if back and back.strip().isdigit() else None)
    first = headline(tiers, yes, unread, budget_unread, regressions, earlier)
    if args.brief:
        return "\n".join(brief(first, shown)) + "\n"
    lines = [first, ""]
    lines += verdicts(tiers, earlier) + [""]
    lines += budget(lean[0], lean[1], changes) + [""]
    lines += yes_section(yes, unread) + [""]
    lines += ui
    head = resolved["head"] or args.head
    lines += ["---", "", f"Head `{head}`. The same here: `scripts/check.sh --fast`; `scripts/check.sh --touched {args.base}`; "
              f"`SCALE=house node web/tests/ui-diff/compare.mjs {args.base} {args.head}` (or `SCALE=large`)."]
    return "\n".join(lines) + "\n"


def parse(argv):
    p = argparse.ArgumentParser(description="A pull request's report, as markdown on stdout.")
    p.add_argument("--base", required=True)
    p.add_argument("--head", required=True)
    p.add_argument("--tier", action="append", default=[], metavar="NAME=DIR")
    p.add_argument("--lean-base")
    p.add_argument("--lean-head")
    p.add_argument("--renders", action="append", default=[], metavar="DIR")
    p.add_argument("--earlier", action="append", default=[], metavar="NAME=SHA:CONCLUSION:URL")
    p.add_argument("--brief", action="store_true", help="the comment: the line of what stands and the pictures")
    args = p.parse_args(argv)
    tiers = {}
    for t in args.tier:
        name, eq, d = t.partition("=")
        if not eq or name not in TIERS or not d:
            p.error(f"--tier {t}: say <name>=<dir>, the name one of {', '.join(TIERS)}")
        if name in tiers:
            p.error(f"--tier {name} is given twice")
        tiers[name] = d
    args.tier = tiers
    earlier = {}
    for e in args.earlier:
        name, eq, rest = e.partition("=")
        sha, _, rest = rest.partition(":")
        conclusion, _, url = rest.partition(":")
        if not eq or name not in TIERS or not (sha and conclusion and url):
            p.error(f"--earlier {e}: say <tier>=<sha>:<conclusion>:<url>")
        earlier[name] = (sha, conclusion, url)
    args.earlier = earlier
    return args


if __name__ == "__main__":
    sys.stdout.write(report(parse(sys.argv[1:])))

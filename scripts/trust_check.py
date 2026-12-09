#!/usr/bin/env python3
# svrngs never widens what runs as you, or what can reach you, silently (svrn-docs
# rings/current/WHAT_RUNS_AS_YOU.md §1, §4). Exit 0 holds, 1 broken.
#
# scripts/trust_floor.txt is the one home for what a page or a socket may do;
# its head says how it reads. This gate fails on:
# 1. 'unsafe-eval' in any policy, served or pinned;
# 2. a script-src or worker-src, or the directive standing in for it, holding
#    'unsafe-inline' or anything unquoted: *, data:, blob:, a scheme or a host;
# 3. 'wasm-unsafe-eval' in a carried page's policy (svrn-docs rings/ralph/next/canon/CHARTER.md);
# 4. a served policy differing from its pinned form, token by token; a pinned
#    widening with no reason. A new page is pinned by whoever adds it: this
#    gate finds a new listener by its code, not a new page;
# 5. a line that binds a socket and that the floor does not name, or one it
#    names that is gone;
# 6. a behavioural gate the floor names whose test is gone, or ignored;
# 7. the floor changed in a commit whose body has no `Trust floor:` line, or
#    changed and not committed, so no reason can be read. During a commit (git
#    sets GIT_INDEX_FILE for its hooks) a change staged whole is the commit's,
#    its reason in a message no pre-commit step can read: this step says
#    could-not-judge, and .githooks/commit-msg judges the message.
import os, re, subprocess, sys
from collections import Counter
from pathlib import Path

from lean_check import ROOT, TEST_FILE

FLOOR = "scripts/trust_floor.txt"
BINDS = re.compile(r"TcpListener::bind|UdpSocket::bind|\.bind\(|\.bind_addr\(|Server::spawn\(|UNSPECIFIED|0\.0\.0\.0|\[::\]")


def git(*args):
    return subprocess.run(["git", "-C", str(ROOT), *args], capture_output=True, text=True)


def read(file):
    return (ROOT / file).read_text() if (ROOT / file).is_file() else ""


# The one string literal after `anchor` in `text`, in either quote (oxfmt
# writes JavaScript's single, .oxfmtrc.json), Rust's line continuations
# joined, as directives: each name to its tokens, sorted. None when the
# anchor is not there exactly once. Pure, so scripts/pr_report.py reads a
# page's policy on both sides of a change by this one rule.
def policy(text, anchor):
    literal = text.count(anchor) == 1 and re.match(r'\s*(["\'])((?:(?!\1)[^\\]|\\.)*)\1', text.split(anchor, 1)[1], re.S)
    found = literal and re.sub(r"\\\n\s*", "", literal.group(2))
    return found and {d.split()[0]: sorted(d.split()[1:]) for d in re.split(r"[;,]", found) if d.strip()}


def served(file, anchor):
    return policy(read(file), anchor)


# Rules 1-3, over one policy's directives: 'unsafe-eval' anywhere, and in a
# carried page 'wasm-unsafe-eval'. A worker's scripts fall back to child-src,
# then to the scripts', which fall back to default-src.
def widenings(name, d):
    out = [f"{name}: {k} holds {t}" for k, v in d.items() for t in v
           if t == "'unsafe-eval'" or (t == "'wasm-unsafe-eval'" and name.startswith("carried"))]
    script = d.get("script-src", d.get("default-src"))
    for k, v in (("script-src", script), ("worker-src", d.get("worker-src", d.get("child-src", script)))):
        out += [f"{name}: its {k} holds {t}" for t in v or [] if t == "'unsafe-inline'" or not t.startswith("'")]
    return out


# The floor's text, read: each page's (file, anchor, pinned directives),
# each listener's line, each gate's (file, test), and each line written
# wrong. scripts/pr_report.py reads which files hold a page's policy here.
def floor(text):
    broken, pages, listens, gates = [], {}, Counter(), []
    for n, line in enumerate(text.splitlines(), 1):
        body, _, why = (s.strip() for s in line.partition(" | "))
        if line.startswith("  ") and body:
            pages[page][2][body.split()[0]] = sorted(body.split()[1:])
            broken += [f"{FLOOR}:{n}: {body} widens with no reason given"] if not why and set(body.split()[1:]) - {"'self'", "'none'"} else []
        elif body.startswith("page "):
            _, page, file, anchor = body.split(" ", 3)
            pages[page] = (file, anchor, {})
        elif body.startswith(("listen ", "gate ")) and why:
            listens.update([body[7:]]) if body.startswith("listen ") else gates.append(body[5:].split())
        elif body and not body.startswith("#"):
            broken.append(f"{FLOOR}:{n}: not a page, a directive, a listener or a gate with its reason")
    return pages, listens, gates, broken


# Product source, where a line binding a socket is a listener.
def listener(path):
    return bool(re.match(r"(crates/[\w-]+|web)/src/.*\.rs$", path)) and not TEST_FILE.search(path)


# Each line of a listener's `text` that binds a socket, as the floor names
# one: `<path>: <line>`.
def binds(path, text):
    return [f"{path}: {s.strip()}" for s in text.splitlines() if BINDS.search(s) and not s.strip().startswith("//")]


def main():
    pages, listens, gates, broken = floor(read(FLOOR))
    for name, (file, anchor, pinned) in pages.items():
        got = served(file, anchor)
        broken += widenings(name, pinned) + widenings(f"{name} as served", got or {})
        broken += [f"{name}: {file} holds no one policy after `{anchor}`, so it could not be judged"] if not got else [
            f"{name}: {file} serves `{k} {' '.join(got.get(k, ['(absent)']))}`, the floor `{' '.join(pinned.get(k, ['(absent)']))}`"
            for k in sorted(set(got) | set(pinned)) if got.get(k) != pinned.get(k)]
    tracked = git("ls-files", "-co", "--exclude-standard").stdout.split()
    sites = Counter(s for f in tracked if listener(f) for s in binds(f, read(f)))
    broken += [f"{s}: binds a socket the floor does not name" for s in sites - listens]
    broken += [f"{FLOOR} names `{s}`, which no code holds now" for s in listens - sites]
    broken += [f"{file}: the gate `{test}` is gone or ignored, which widens the floor" for file, test in gates if not (m := re.search(
        rf"((?:#\[[^\]]*\]\s*)+)(?:pub\s+)?(?:async\s+)?fn {test}\(", read(file))) or "test" not in m[1] or "ignore" in m[1]]
    log = git("log", "--no-merges", "--format=%h%x00%B%x01", "--", FLOOR)
    status = git("status", "--porcelain", "--", FLOOR).stdout
    unjudged = ROOT / "target/could-not-judge" / f"{os.environ.get('SVRNGS_STEP', 'trust floor')}.step"
    unjudged.unlink(missing_ok=True)
    if log.returncode == 0 and os.environ.get("GIT_INDEX_FILE") and status[:2] in ("M ", "A "):
        unjudged.parent.mkdir(parents=True, exist_ok=True)
        unjudged.write_text(f"{FLOOR}'s change, staged whole, is judged by .githooks/commit-msg, which refuses a message with no `Trust floor:` line\n")
    elif log.returncode != 0 or status:
        broken.append(f"{FLOOR} is not committed here, so whether its change gives a reason could not be judged")
    broken += [f"{c} changed {FLOOR} and its body gives no `Trust floor:` reason" for c, _, b in
               (e.strip().partition("\x00") for e in log.stdout.split("\x01") if e.strip()) if not re.search(r"^Trust floor: \S", b, re.M)]
    print(f"trust floor: {len(pages)} policies, {sum(listens.values())} listeners, {len(gates)} gates" + "".join(f"\nBROKEN  {b}" for b in broken))
    return 1 if broken else 0


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
# The app contract's releases, held (docs/CHECKS.md, "The app contract's releases"; svrn-docs
# rings/current/INTERFACE.md §15.2, §15.3, §15.5). Exit 0 holds, 1 broken; never-ran and could-not-judge are said,
# and noted where check.sh's step reads them. Judged where it is run, as interface_check.py is.
#
# - Each released document is frozen as contract/released/<major>.<revision>.yaml: every file ever added there is
#   here, byte for byte as added.
# - contract/svrngs.yaml says the last released number while it is that document, byte for byte, and otherwise the
#   next: one revision past it, or the next major. Until 1.0 is released it says 0.<revision>.
# - Against the released document before its own number, oasdiff's `breaking` errors and svrngs's own rule
#   (contract_rule.py) find a break. A break is said on an `Interface: break` line and takes the next major, and the
#   major moves on nothing else. Each commit since that release that changes the document says its class on a line
#   of its body, `Interface: <growth|fix|break> <what changes, for whom>`.
# - Each piece marked `deprecated: true` carries `x-svrngs-deprecated`, with its `since` and its `migration`.
#
# oasdiff reads the YAML too, as JSON (`flatten`), so no YAML library is needed; absent, or ended early, it is
# never-ran. `--freeze` writes the document to contract/released/ as its number, where that follows the last
# released, 1.0 first; a release is built only from a commit whose document is frozen (release.sh build).
import json
import os
import re
import subprocess
import sys
from pathlib import Path

from contract_rule import headers

DOC, RELEASED = "contract/svrngs.yaml", Path("contract/released")
SAID = re.compile(r"^Interface: (growth|fix|break)\b", re.M)
BROKEN, UNJUDGED, UNRAN = [], [], []


def out(*args):
    return subprocess.run(args, capture_output=True)


def number(text):
    m = re.fullmatch(r"(0|[1-9]\d*)\.(0|[1-9]\d*)", str(text))
    return (int(m[1]), int(m[2])) if m else None


def say(n):
    return "%d.%d" % n


# What may follow `last`: one revision past it, or the next major, which a break takes; with none, 1.0.
def follows(last):
    return [(last[0], last[1] + 1), (last[0] + 1, 0)] if last else [(1, 0)]


# The released documents' numbers, oldest first.
def released():
    return sorted(n for p in RELEASED.glob("*.yaml") if (n := number(p.stem)))


# oasdiff's JSON for `args`, or None where it is not installed or ended early, which is said as never-ran.
def oasdiff(*args):
    try:
        ran = out("oasdiff", *args, "--format", "json")
    except FileNotFoundError:
        UNRAN.append("oasdiff is not installed here: brew install oasdiff, 1.43.0, as the gate image pins it")
        return None
    if ran.returncode:
        UNRAN.append(f"oasdiff {args[0]} ended early: {ran.stderr.decode().strip()}")
        return None
    return json.loads(ran.stdout)


# Each file ever added under contract/released/, by the commit that first added it.
def releases():
    log = out("git", "log", "--reverse", "--no-renames", "--diff-filter=A", "--format=%x00%H", "--name-only", "--",
              str(RELEASED))
    if log.returncode:
        UNRAN.append(f"git log failed, so what was released is unknown: {log.stderr.decode().strip()}")
    added = {}
    for commit, *paths in (entry.split() for entry in log.stdout.decode().split("\0")[1:]):
        added.update({path: commit for path in paths if path not in added})
    return added


# Each place a piece is marked deprecated without both `since` and `migration` in its `x-svrngs-deprecated`.
def unmarked(node, at="#"):
    node = dict(enumerate(node)) if isinstance(node, list) else node
    if not isinstance(node, dict):
        return
    said = node.get("x-svrngs-deprecated")
    if node.get("deprecated") is True and not (isinstance(said, dict) and said.get("since") and said.get("migration")):
        yield at
    for key, value in node.items():
        yield from unmarked(value, f"{at}/{key}")


# The document's change since `base`, the last released before its number `v`: its class, and the lines that say it.
def change(base, v, added):
    old = f"{RELEASED}/{say(base)}.yaml"
    breaking, diff = oasdiff("breaking", old, DOC), oasdiff("diff", old, DOC)
    if old not in added:
        UNJUDGED.append(f"{old} is not committed, so which commits came after it is unknown")
        return
    log = out("git", "log", "--no-merges", "--format=%h%x00%B%x01", f"{added[old]}..HEAD", "--", DOC)
    commits = [entry.strip().partition("\0")[::2] for entry in log.stdout.decode().split("\x01") if entry.strip()]
    BROKEN.extend(f"{c} changes the document since {say(base)}, and its body has no `Interface: <growth|fix|break> "
                  "<what changes, for whom>` line" for c, body in commits if not SAID.search(body))
    said = {word for _, body in commits for word in SAID.findall(body)}
    if breaking is None or diff is None:
        return
    # A header in many operations is judged in each: said once.
    judged = dict.fromkeys(headers({part: diff.get(part, {}) for part in ("paths", "webhooks")}))
    breaks = [f"oasdiff: {c['text']}" for c in breaking if c["level"] == 3]
    breaks += [words for verdict, words in judged if verdict == "break"]
    if "break" not in said:
        UNJUDGED.extend(words for verdict, words in judged if verdict != "break")
        # A change not committed yet has no body to say it: its commit is judged.
        committed = Path(DOC).read_bytes() == out("git", "show", f"HEAD:{DOC}").stdout
        (BROKEN if committed else UNJUDGED).extend(
            f"it breaks what {say(base)} promised, and no commit since says `Interface: break`: {b}" for b in breaks)
    broke = bool(breaks) or "break" in said
    if broke != (v[0] > base[0]):
        BROKEN.append(f"a break takes the next major, and the major moves on nothing else: since {say(base)} it "
                      f"{'breaks' if broke else 'breaks nothing'}, and says {say(v)}")


def gate():
    BROKEN.extend(f"{p} is not named <major>.<revision>.yaml" for p in RELEASED.glob("*")
                  if p.suffix != ".yaml" or not number(p.stem))
    added = releases()
    for path, commit in added.items():
        if not Path(path).is_file() or Path(path).read_bytes() != out("git", "show", f"{commit}:{path}").stdout:
            BROKEN.append(f"{path} is not as {commit[:8]} released it: a released document is never edited or moved")
    held = out("git", "ls-tree", "-r", "--name-only", "HEAD", "--", str(RELEASED)).stdout.decode().split()
    UNJUDGED.extend(f"{path} has no commit that added it here (a shallow clone?), so whether it changed is unknown"
                    for path in held if path not in added)
    head, numbers = oasdiff("flatten", DOC), released()
    v, last = head and number(head["info"]["version"]), numbers[-1] if numbers else None
    print(f"contract: released {', '.join(map(say, numbers)) or 'nothing'}; the document says {say(v) if v else '?'}")
    if head:
        BROKEN.extend(f"{at} is marked deprecated without `since` and `migration`: write its migration before the "
                      "mark ships" for at in unmarked(head))
    if head and not v:
        BROKEN.append(f"its info.version, {head['info']['version']!r}, is not <major>.<revision>")
    elif v and not last:
        UNJUDGED.append("nothing is released, so nothing is promised yet: contract.py --freeze makes 1.0")
        if v[0]:
            BROKEN.append(f"it says {say(v)}, and until 1.0 is released it says 0.<revision>")
    elif v and v in numbers and (v != last or Path(DOC).read_bytes() != (RELEASED / f"{say(v)}.yaml").read_bytes()):
        BROKEN.append(f"it says {say(v)} and is not that released document: it says {' or '.join(map(say, follows(last)))}")
    elif v and v not in numbers and v not in follows(last):
        BROKEN.append(f"it is not {say(last)}, so it says {say(follows(last)[0])}, or {say(follows(last)[1])} for a "
                      f"break; it says {say(v)}")
    base = max((n for n in numbers if n < v), default=None) if v else None
    if base:
        change(base, v, added)
    step = os.environ.get("SVRNGS_STEP")
    for verdict, said in (("never-ran", UNRAN), ("could-not-judge", UNJUDGED)):
        if said and step:
            Path("target", verdict).mkdir(parents=True, exist_ok=True)
            Path("target", verdict, f"{step}.step").write_text("; ".join(said) + "\n")
        print("".join(f"{verdict.upper()}  {words}\n" for words in said), end="")
    print("".join(f"BROKEN  {words}\n" for words in BROKEN), end="")
    if BROKEN:
        return 1
    # Alone, a step that never ran exits 3, as advisories.py's does; under check.sh its note says so.
    return 3 if UNRAN and not step else 0


def freeze():
    head = oasdiff("flatten", DOC)
    if not head:
        print(f"contract: nothing frozen: {UNRAN[0]}")
        return 1
    said, numbers = head["info"]["version"], released()
    to, next_ = RELEASED / f"{said}.yaml", follows(numbers[-1] if numbers else None)
    if to.exists():
        same = to.read_bytes() == Path(DOC).read_bytes()
        print(f"contract: {to} is " + ("this document already" if same else "another document, and a number names one"))
        return 0 if same else 1
    if number(said) not in next_:
        print(f"contract: nothing frozen: it says {said}, and {' or '.join(map(say, next_))} is next: set info.version "
              "to it, then cargo xtask contract")
        return 1
    RELEASED.mkdir(exist_ok=True)
    to.write_bytes(Path(DOC).read_bytes())
    print(f"contract: frozen as {to}; commit it with the document")
    return 0


def cases(directory):
    """Each named assertion leaves a file only on success, including those for retired routes still served."""
    doc = json.loads(Path("contract/svrngs.json").read_text())
    verbs = {"get", "post", "put", "delete", "patch", "head", "options", "trace"}
    expected = [op["operationId"] for section in ("paths", "webhooks")
                for item in doc[section].values() for verb, op in item.items() if verb in verbs]
    ran = {f.name for f in directory.iterdir() if f.is_file() and f.stat().st_size}
    missing, extra = set(expected) - ran, ran - set(expected)
    duplicates = {op for op in expected if expected.count(op) > 1}
    print(f"contract cases: {len(ran)} exercised, missing {sorted(missing)}, unknown {sorted(extra)}, repeated ids {sorted(duplicates)}")
    return int(not expected or bool(missing or extra or duplicates))


if __name__ == "__main__":
    if sys.argv[1:2] == ["--cases"]:
        sys.exit(cases(Path(sys.argv[2])))
    sys.exit(freeze() if sys.argv[1:] == ["--freeze"] else gate())

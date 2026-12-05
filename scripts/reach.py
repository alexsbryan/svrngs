#!/usr/bin/env python3
"""What runs each ignored test and builds each crate of this tree (docs/CHECKS.md,
"What the gate reaches"). Exit 0 holds, 1 broken.

1. Every `#[ignore]` in a tracked .rs file, on every system or on one,
   gives a reason that opens as a row of `WHY` does, and its rule holds:
   `WHY` is the one closed set of why a test is ignored. A reason opening
   with none of them, and one that says "by hand", is refused, since a
   test nothing runs fails unseen.
2. Every Cargo.toml and package.json, but under a vendor/ or node_modules/,
   is a member of the workspace or in a folder a step of scripts/check.sh
   names, in its command or a file the command runs, which builds it: a
   crate of its own that no step built broke three ways unseen
   (demo/runs/phone-tunnel, e1ce2353).

Its laws: scripts/tests/test_reach.py, which plants each refusal.
"""
import collections
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from touched import STEP  # noqa: E402  a step of check.sh, as the touched tier reads it

ROOT = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parent.parent
# An ignore on one system alone, `#[cfg_attr(target_os = "macos", ignore = ..)]`, is one too,
# its condition kept (`cond`).
IGNORE = re.compile(r'^[ \t]*#\[(?:cfg_attr\((?P<cond>(?:[^,()"]|\((?:[^()]|\([^()]*\))*\)|"[^"]*")*),\s*)?'
                    r'ignore(?:\s*=\s*"(?P<reason>(?:\\.|[^"\\])*)")?(?:,?\s*\))?\]', re.M)
FIX = "give it a reason that opens as a row of WHY in scripts/reach.py does"


class Tree:
    """This tree's tracked files, its Rust sources' text, and check.sh's steps."""

    def __init__(self):
        out = subprocess.run(["git", "-C", str(ROOT), "ls-files", "-z"], capture_output=True, check=True).stdout
        self.files = [p for p in out.decode().split("\0") if p]
        self.rust = {f: (ROOT / f).read_text(errors="replace") for f in self.files if f.endswith(".rs") and (ROOT / f).is_file()}
        self.defined = collections.Counter(n for text in self.rust.values() for n in re.findall(r"\bfn (\w+)", text))
        # What each step of check.sh says: its command, and each script of
        # this tree it runs, tracked and a program by its suffix. A file a step
        # only names, such as docs/seams.tsv in its message or a log under
        # target/, runs nothing: read, every test it names counted as run.
        runs = {f for f in self.files if f.endswith((".py", ".sh", ".mjs"))}
        self.said = {s: c + "".join((ROOT / f).read_text(errors="replace") for f in re.findall(r"[\w.-]+(?:/[\w.-]+)+", c) if f in runs and (ROOT / f).is_file())
                     for s, c in re.findall(STEP, (ROOT / "scripts/check.sh").read_text(), re.M)}
        self.tests = list(self.ignored())
        self.skipped = {t.fn for t in self.tests}

    def ignored(self):
        Test = collections.namedtuple("Test", "file line fn reason mods cond")
        for f, text in self.rust.items():
            for m in IGNORE.finditer(text):
                fn = re.compile(r"\bfn (\w+)").search(text, m.end())
                yield Test(f, text.count("\n", 0, m.start()) + 1, fn[1], m["reason"], re.findall(r"^\s*mod (\w+) \{", text[:m.start()], re.M)[-1:],
                           re.sub(r"\s", "", m["cond"] or ""))

    def crate(self, test):
        """The Rust sources of the crate a test is in."""
        home = next((p for p in Path(test.file).parents if (ROOT / p / "Cargo.toml").is_file()), Path("."))
        return [t for f, t in self.rust.items() if home == Path(".") or Path(f).is_relative_to(home)]

    def names(self, text, test):
        """Whether `text` names the test: by its name, qualified with its file or module where another fn has its name."""
        for q in re.findall(rf"(?<![\w:])((?:\w+::)*){test.fn}(?![\w:])", text):
            if self.defined[test.fn] < 2 or set(q.split("::")) & {Path(test.file).stem, *test.mods}:
                return True
        return False


def by_check(tree, test):
    named = [s for s, said in tree.said.items() if tree.names(said, test)]
    if not named:
        return "no step of scripts/check.sh names it, nor a file one runs, so nothing runs it: name it in a step's command, as `group of 25` names its tests"
    if not any(re.search(r"--(include-)?ignored\b", tree.said[s]) for s in named):
        return f"`{named[0]}` names it but never with --ignored, so libtest skips it: add --ignored to that command"


def by_a_test(tree, test):
    if not any(f'"{test.fn}"' in text for text in tree.crate(test)):
        return f'no test of its crate starts it, as none names "{test.fn}": start it from the test it serves, or remove it'


def by_a_run(tree, test):
    driver = re.match(r"run by (demo/runs/[^\s,:;]+)", test.reason)[1]
    binary = test.file.split("/tests/")[-1].split("/")[0].removesuffix(".rs")
    if not (ROOT / driver).is_file() or not re.search(rf"\b({test.fn}|{binary})\b", (ROOT / driver).read_text(errors="replace")):
        return f"{driver} is no file naming it or its test binary, so no recorded run runs it: name the driver that does"


def beside(tree, test):
    other = re.match(r"beside `(\w+)`", test.reason)
    if not other or other[1] in tree.skipped or not any(re.search(rf"\bfn {other[1]}\b", t) for t in tree.crate(test)):
        return "the test it is beside, named in backticks, is no test of its crate the gate runs: name that test, or another row of WHY"


def unrowed(test):
    seams = ROOT / "docs/seams.tsv"
    rows = [r.split("\t") for r in seams.read_text().splitlines()] if seams.is_file() else []
    if not any(r[0].split(" (")[0].split("::")[-1] == test.fn and r[2:3] == ["ignored"] for r in rows):
        return 'no row of docs/seams.tsv names it `ignored`: add its row (docs/CHECKS.md, "A known failure")'


def known(tree, test):
    if (no := unrowed(test)):
        return no
    print(f"known failure  {test.file}:{test.line}: {test.fn}, said here until its fix drops the mark")


def linux_s(tree, test):
    """A claim of Linux's own, ignored elsewhere alone: Linux's steps run it."""
    if test.cond != 'not(target_os="linux")':
        return 'a Linux claim is ignored off Linux alone: #[cfg_attr(not(target_os = "linux"), ignore = "a Linux claim: ...")]'
    return unrowed(test)


# Why a test is ignored, by how its reason opens, and the rule that holds
# it: None where it holds, else what does not and the fix. Closed: a reason
# opening otherwise is refused.
WHY = {
    "run by name by scripts/check.sh": by_check,
    "a process of its own": by_a_test,
    "run by demo/runs/": by_a_run,
    "beside `": beside,
    "an instrument": lambda tree, test: None,
    "fixture generator": lambda tree, test: None,
    "known failure": known,
    "a Linux claim": linux_s,
}


def refused(tree, test):
    if test.reason is None:
        return f"it gives no reason: {FIX}"
    if "by hand" in test.reason:
        return f'"by hand" is no reason, since what no step runs fails unseen: run it by name in a step of scripts/check.sh (the gate image\'s, where it needs Linux), or {FIX}'
    rule = next((r for opening, r in WHY.items() if test.reason.startswith(opening)), None)
    return rule(tree, test) if rule else f'"{test.reason}" opens as no row of WHY: {FIX}'


def strays(tree):
    members = set(re.findall(r'"([^"]+)"', re.search(r"^members = \[(.*?)\]", (ROOT / "Cargo.toml").read_text(), re.M | re.S)[1]))
    for f in tree.files:
        folder = Path(f).parent
        if Path(f).name not in ("Cargo.toml", "package.json") or {"vendor", "node_modules"} & set(folder.parts):
            continue
        built = any(re.search(rf"(?<![\w./-]){re.escape(folder.as_posix())}/", said) for said in tree.said.values())
        if folder != Path(".") and folder.as_posix() not in members and not built:
            yield (f"{f}: no step of scripts/check.sh builds it and it is no member of the workspace, so it breaks unseen: "
                   f"build it in a step whose command names its folder (`phone tunnel` for a crate, `doc bundle` for a package), or remove it")


def main():
    tree = Tree()
    broken = [f"{t.file}:{t.line}: {t.fn}: {why}" for t in tree.tests if (why := refused(tree, t))]
    broken += strays(tree)
    for b in broken:
        print(f"BROKEN  {b}")
    print(f"{len(tree.tests)} ignored tests and every crate and package: {len(broken)} unreached" if broken else
          f"{len(tree.tests)} ignored tests, each run or ignored for a reason that holds; every crate and package built")
    return 1 if broken else 0


if __name__ == "__main__":
    sys.exit(main())

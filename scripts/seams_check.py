#!/usr/bin/env python3
"""Hold the seam map's verdicts and exact names in selected integration targets."""

import collections
import csv
import re
import sys
from pathlib import Path


ROOT = Path(__file__).resolve().parent.parent
HEADER = ["test", "seams", "now", "claim kind", "claim", "moves to", "harness missing"]
NOW = {"fragile", "deterministic", "ignored", "moved"}
TEST = re.compile(
    r"^[ \t]*#\[(?:tokio::)?test(?:\([^]]*\))?\]"
    r"(?:\s*#\[[^]]*\])*\s*"
    r"(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+(\w+)",
    re.M,
)
SINGLE_TARGETS = {
    "svrngs-node": "answers availability_plan carried folders group_not_mesh lend_origin room scale surface".split(),
    "svrngs": "check flags mine new share words".split(),
}


UPGRADE_ENGINE = re.compile(
    r"^[ \t]*in_(both_engines|chromium)!\(\s*(?:///[^\n]*\n\s*)*(\w+)\s*\);",
    re.M,
)


def tree_tests(root, target, directory):
    """Names of explicit tests in a target with one source module per file."""
    directory = root / directory
    if not directory.is_dir():
        return {}
    found = {}
    for path in sorted(directory.rglob("*.rs")):
        source = path.read_text()
        part = path.relative_to(directory).with_suffix("")
        modules = list(part.parts)
        if modules[-1] in ("main", "mod"):
            modules.pop()
        for match in TEST.finditer(source):
            name = target + "::" + "::".join([*modules, match[1]])
            found[name] = f"{path.relative_to(root)}:{source.count(chr(10), 0, match.start()) + 1}"
    return found


def door_tests(root):
    return tree_tests(root, "door", "crates/svrngs-node/tests/door")


def acceptance_tests(root):
    return tree_tests(root, "acceptance", "crates/svrngs/tests/acceptance")


def upgrade_tests(root):
    """The upgrade target's direct tests and its known browser-engine macros."""
    found = tree_tests(root, "upgrade", "crates/svrngs/tests/upgrade")
    path = root / "crates/svrngs/tests/upgrade/journey.rs"
    if path.is_file():
        source = path.read_text()
        for match in UPGRADE_ENGINE.finditer(source):
            engines = ("chromium", "webkit") if match[1] == "both_engines" else ("chromium",)
            for engine in engines:
                name = f"upgrade::journey::{match[2]}::{engine}"
                found[name] = f"{path.relative_to(root)}:{source.count(chr(10), 0, match.start()) + 1}"
    return found


def update_tests(root):
    """The update target has one source file; its signing helper has no tests."""
    path = root / "crates/svrngs-node/tests/update.rs"
    if not path.is_file():
        return {}
    source = path.read_text()
    return {
        f"update::{match[1]}": f"{path.relative_to(root)}:{source.count(chr(10), 0, match.start()) + 1}"
        for match in TEST.finditer(source)
    }


def single_file_tests(root, crate, target):
    path = root / "crates" / crate / "tests" / f"{target}.rs"
    if not path.is_file():
        return {}
    source = path.read_text()
    found = {f"{target}::{match[1]}": f"{path.relative_to(root)}:{source.count(chr(10), 0, match.start()) + 1}"
             for match in TEST.finditer(source)}
    for rel, module in re.findall(r'#\[path = "([^"]+)"\]\s*mod (\w+);', source):
        helper = path.parent / rel
        if helper.is_file():
            body = helper.read_text()
            found.update({f"{target}::{module}::{match[1]}": f"{helper.relative_to(root)}:{body.count(chr(10), 0, match.start()) + 1}"
                          for match in TEST.finditer(body)})
    return found


def app_test_files(root):
    """The apps tier's file catalog, as run.mjs selects *.test.mjs under apps."""
    apps = root / "apps"
    return {str(path.relative_to(root)) for path in apps.rglob("*.test.mjs")} if apps.is_dir() else set()


def check(root=ROOT):
    seams = root / "docs/seams.tsv"
    if not seams.is_file():
        return ["docs/seams.tsv: missing seam inventory"]
    with seams.open(newline="") as source:
        reader = csv.reader(source, delimiter="\t")
        header = next(reader, [])
        rows = list(reader)
    broken = []
    if header != HEADER:
        broken.append(f"docs/seams.tsv: columns {header!r}, expected {HEADER!r}")
        return broken
    names = collections.Counter()
    current = {name: set() for name in ("door", "update", "upgrade", "acceptance", *sum(SINGLE_TARGETS.values(), []))}
    current_apps = set()
    for line, row in enumerate(rows, 2):
        if len(row) != len(HEADER):
            broken.append(f"docs/seams.tsv:{line}: {len(row)} columns, expected {len(HEADER)}")
            continue
        name, _, now, *_ = row
        names[name] += 1
        if now not in NOW:
            broken.append(f"docs/seams.tsv:{line}: {name}: unknown now {now!r}")
        target = name.split("::", 1)[0]
        if target in current and now != "moved":
            current[target].add(name)
        if name.startswith("apps/") and ".test.mjs" in name and now != "moved":
            current_apps.add(name.split(" (", 1)[0])
    for name, count in names.items():
        if count > 1:
            broken.append(f"docs/seams.tsv: {name}: duplicate test ({count} rows)")
    targets = [
        ("door", door_tests(root)),
        ("update", update_tests(root)),
        ("upgrade", upgrade_tests(root)),
        ("acceptance", acceptance_tests(root)),
        *((target, single_file_tests(root, crate, target)) for crate, names in SINGLE_TARGETS.items() for target in names),
    ]
    for target, actual in targets:
        for name in sorted(actual.keys() - current[target]):
            broken.append(f"{actual[name]}: {name}: no current row in docs/seams.tsv")
        for name in sorted(current[target] - actual.keys()):
            broken.append(f"docs/seams.tsv: {name}: no current test in {target} target")
    actual_apps = app_test_files(root)
    for name in sorted(actual_apps - current_apps):
        broken.append(f"{name}: no current file row in docs/seams.tsv")
    for name in sorted(current_apps - actual_apps):
        broken.append(f"docs/seams.tsv: {name}: no current apps catalog file")
    return broken


def main():
    root = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT
    broken = check(root)
    for issue in broken:
        print(f"BROKEN  {issue}")
    print(f"seam inventory: {len(broken)} broken")
    return 1 if broken else 0


if __name__ == "__main__":
    sys.exit(main())

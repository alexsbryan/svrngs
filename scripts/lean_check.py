#!/usr/bin/env python3
import ast
import functools
import json
import re
import subprocess
import sys
import tomllib
from pathlib import Path

TEST_FILE = re.compile(r"(^|/)tests?(_\w+)?\.rs$|_tests?\.rs$")
ROOT = Path(sys.argv[1]) if sys.argv[1:] and not sys.argv[1].startswith("--") else Path(__file__).resolve().parent.parent
FOREIGN = re.compile(r'^name = "(commonwealth-[\w-]+|sovereign-[\w-]+|oicp-[\w-]+|kernel-types|oplog(-types)?|corpus-engine|host-kit|mesh-[\w-]+)"$', re.M)
UNSAFE_HOMES = {"crates/svrngs-node/src/uid.rs"}
PLAN_PURE = {"crates/svrngs-node/src/plan.rs", "crates/svrngs-node/src/plan/words.rs"}
KEEPER = "apps/svrngs-keeper/src"
KEEP_PURE = {f"{KEEPER}/keep.rs": "", f"{KEEPER}/keep/render.rs": 'include_str!("../launchd.plist")'}
PLAN_IO = re.compile(
    r"\b(?:async|await|SystemTime|Instant|SystemRandom|Command)\b"
    r"|\b(?:fs|io|net|env|process|thread|time|rand|tokio|reqwest|run)\s*(?:::|[,}])"
    r"|\b(?:include_bytes|include_str|env|option_env|print|println|eprint|eprintln)\s*!"
    r"|\bjob\s*::\s*(?!Keep\b)\w+"
)
NODE_COMMAND = {
    "job.rs": 'Command::new("/usr/bin/systemctl").args(["--user","show","-p",asked,"--",unit])',
    "home.rs": "Command::new(opener);",
    "network.rs": 'Command::new("/usr/sbin/scutil");',
    "update.rs": 'Command::new("tar")',
}
# The node's executors, moved to Keeper (its keep/ and launchctl.rs), held to the calls they had in the node.
KEEPER_COMMAND = {
    "keep/systemd.rs": ('Command::new("/usr/bin/systemctl").arg("--user")', 'Command::new("/usr/bin/journalctl")'),
    "launchctl.rs": 'Command::new("/bin/launchctl").args(args)',
}
PROCESS_SIGNAL = re.compile(r'\b(?:pidfd_send_signal|kill_process(?:_group)?)\b|\bkill\s*\(|\bCommand\s*::\s*new\s*\(\s*"(?:[^"\n]*/)?kill"')
EXEMPT = re.compile(r"\b(allow|expect|warn)\s*\(([^()]*[,\s])?unsafe_code\b")
IO_DEPS = {"tokio", "async-std", "smol", "iroh", "reqwest", "hyper", "axum", "tower",
           "rusqlite", "sqlx", "notify", "mio"}
BUDGET = {
    # Main's 3,643 and record-bounds' 484 (canon can-835d411b7d42, amended as can-26844eb26924): 4,127.
    # A line held to one exchange's budget, a folder's change split into lines that fit, 22 approved on 2026-12-14: 4,149.
    "crates/svrngs-core": 4150,
    # Main's 44,257 (its cap 44,260: #47, #49, a restarted peer's redial) and broadcast's 1,298 over their merge base,
    # within its approved +1,302 on 470243d29 and +16 of 2026-12-10 (the silent rest, the pace's ceiling): 45,555.
    # #52's approved 20 and the 3 its base held under the cap, lost in that merge: 45,578.
    # A lend following the program Keeper kept carried to svrngs's job, 8: 45,586.
    # Record-bounds' 684 (canon can-835d411b7d42, amended as can-26844eb26924): 46,270.
    # An economizing pass after #61 put main at 46,276: synced.rs's two sleep-or-pending blocks became select! `if` guards: 46,267.
    # An edit that loses its path to a head already recorded, kept as the group's when sent, 2: 46,269.
    # #59's one fetch of a hash at a time, 18, merged beside it: main counts 46,287.
    # App contract 1.0 and 1.1 (can-54110b8a884c), slices A0 to A10 merged over that, 576: 46,863, in the pool.
    # A device lent by its ticket (#58), 547 over main's 45,440 at its base, merged over that, 546: 47,409.
    # A debug build reads the page's files as asked, and a release's module table is made from their folders, 79: 47,488.
    # Release closing canon's ended areas (2e4887da1), 114 under the old cap's slack, kept in the merge with origin: 47,602.
    # Shared app records, fetch guards, upstream targets and loopback bindings (#64) cut 4 from 47,602.
    # The Android release changes in #65 cut 2 more, to 47,596.
    # Locked writes, exact receipts and Keeper ownership, 279 approved after cutting 36 on 2026-12-13, take 47,596 to 47,875.
    # Four folder faults (a file still being written, a line too long to send, an unwatched new directory, a linked
    # directory), 54 approved on 2026-12-14 after cutting 26: 47,929.
    # House access demo 1, a per-person allowance of answer bytes at the door, 184 approved on 2026-12-17 after cutting
    # 52 (its own first draft 43, the usage thread to one match 9): 48,113.
    # The refusal's kind returned beside its words, 5 fewer: 48,108.
    # House access demos 1 and 2 (screen sharing, declared model terms), 128 of the 270 approved on 2026-12-17: 48,236.
    # Demo 3's governed exact commands at the door and apps/airlock-sim, the other 142: 48,378.
    # Demo 3's makerspace approval: canon 0.8.0's institution reader for a house's room, eudoxia composing it with the
    # lender's, a listed key and a raw port refused on a governed lend; 297 approved on 2026-12-17 after cutting 4: 48,675.
    # The stall at a command's handoff: the use and a governed command judged again once the connection is open, a cut
    # after it said as sent, and the test's pause; 103 of the 270 approved on 2026-12-17: 48,778.
    # The handoff bound to its target (port and approved program), and a lost reply after it said as of unknown outcome,
    # 8 more of the 270: 48,786.
    # A service's own description read at share (RFC 8631 service-desc), its readings in its words and units, and its
    # lender's allowances and required houses chosen with the yes; 103 more of the 270: 48,889.
    # House rules' page reads the commands room as the door does: the reader's room, each approval approved, waiting or
    # ended, which in_force is now made from; 26 more of the 270: 48,915.
    # A share's conditions on what its service reads chosen with its yes, as its allowances are, refused on a reading it
    # doesn't declare; 4 more of the 270 (244 used): 48,919.
    # A governed lend's request to each house it requires, on its lender's own page (door.rs `request`): 22 more of the
    # 270 (266 used): 48,941.
    # The request's people with their names, for its lender alone to choose by (house-review at aa7954544): 3 more of
    # the 270 (269 used): 48,944.
    # A newcomer's lending made plain (UX walk, 2026-12-17): only its lender puts an approval forward, under their own
    # key, and its people are named; the lend page says what each house agreed. 65 more, approved by the operator
    # 2026-12-17 ("fix the UI issues now"); 51 used, the rest given back: 48,995.
    # A house that can't approve commands says why, by cause, on its page and on the lend's page that asked it, which
    # then offers no request to copy. 4 more, approved by the operator 2026-12-18 after a pass that cut 7 (the
    # keyless check folded into the key's, the causes' words kept to a line): 48,999.
    # A friend told what they were given and have left, by person and never another's (svrn-docs GIVE_BUT_BOUNDED A):
    # 48, approved by the operator 2026-12-18, after tightening the first working version's 59: 49,047.
    # Each person's use of an allowance in its lender's own list (GIVE_BUT_BOUNDED B): 20 of the 24 approved by the
    # operator 2026-12-18, the rest given back: 49,067.
    # A lend can end, by every way in, changed on its page and by `share --for` (GIVE_BUT_BOUNDED C): 46, approved by
    # the operator 2026-12-18, after tightening the first working version's 48: 49,113.
    # The yes carries the bounds: the review's one sentence, its token, the end checked with the yes (GIVE_BUT_BOUNDED
    # D): 29, approved by the operator 2026-12-18, after a tightening pass: 49,142.
    # Shared names reuse the change path. Its trace now lives with each change.
    # The operator approved up to 130 above main on 2026-12-18. Home device support and shared styles use 129.
    # Reusing the edit path for expiry and removing the duplicate scan and two-column layout leave 126 above main.
    # The lender path on the command line: `share --each`, `--at-least`, `--more-than`, and what a service says of
    # itself read as the page reads it: 58, approved by the operator 2026-12-18, after tightening the first 93: with
    # the 126 above, 49,326.
    # A player's part turned away by a busy holder asked again once rested, +9 approved by the operator 2026-12-20
    # after the economizing pass cut 1 (852d596a3): 49,335.
    # The starter pack: Money, Events, Movie Night and Magnets leave the binary (146 lines of their pages and styles)
    # for the release's signed get/pack.json, read from svrngs's page where none is kept; +42 approved by the operator
    # 2026-12-20 after the economizing pass cut 59 from its first working version: 49,377.
    ".": 49378,
    # Main's 12,387 and record-bounds' 23, the paced rows: 12,410; the app contract's 21: 12,431.
    # A device lent by its ticket's 3: 12,434.
    # House access demos 1 and 2, the declared terms on the sharing page, 44 approved on 2026-12-17: 12,478.
    # An allowance of 0, blank or not a number refused on the page, Remove limit its own press: 8 of the 44 approved
    # by the operator on 2026-12-17 for the House rules page and screen: 12,486.
    # The share's review offering those terms and the lend's conditions in the service's units, 35 more of the 44
    # after cutting 13 (a reformatted constant, a refusal's call, the review's helpers): 12,521.
    # House rules' page says the house's commands room as the door's reader reads it: how it approves, each approval
    # waiting or approved in the house's words, Agree, Object and withdrawing; the last of the 44 and 48 of the 60 approved on 2026-12-17
    # for the House rules piece, after cutting 12 (the who-has-a-say and uncounted lines built before their element,
    # the section reusing the proposed list): 12,570.
    # The same condition inputs at a share's review, posted with its yes (house-review: an owner active at the first
    # request); 9 more of the 60 (57 used): 12,579.
    # Each ID in an approval also given whole, as two can share an ending (house-review at f62511f12): 1 more, 58 used.
    # The lend page's request to copy, and House rules' request box: shown in words, proposed, then put before the house
    # by a second press (D, approved 2026-12-17 at ~25): 71, the last 2 of the 60 and 25 approved, and 44 more: 12,651.
    # Who and which commands ticked by the lender, none to begin, and one press per approval put before the house
    # (house-review at aa7954544): 23 more: 12,674. The 44 and 23 approved by the operator at the end, 2026-12-17.
    # A governed lend's request copied one person at a time, so only whom it asks about crosses into the house's app
    # (house-review): 2 more, approved by the operator 2026-12-17: 12,676.
    # The same UX walk's fixes, names and Full IDs in House rules, what was agreed on the lend page, the found list
    # ordered: 39 more, approved by the operator 2026-12-17; 38 used, the rest given back: 12,714.
    # The lend's page says a house can't approve now, in the reader's words: 2 more, approved by the operator
    # 2026-12-18: 12,716.
    # What a friend has left on both pages' lines, and the message to copy once it is used (GIVE_BUT_BOUNDED A): 25,
    # approved by the operator 2026-12-18, after tightening the first working version's 29: 12,741.
    # The lender's row saying who has used it all, and each person's use on the lend's page (GIVE_BUT_BOUNDED B): 18
    # of the 20 approved by the operator 2026-12-18, the rest given back: 12,759.
    # A lend's end on a friend's line and its lender's row and page: add, change, lend again (GIVE_BUT_BOUNDED C): 31,
    # approved by the operator 2026-12-18, after tightening the 35 that first passed the typed lint: 12,790.
    # How many at a time, each person's amount and the end chosen before the first press (GIVE_BUT_BOUNDED D): 15,
    # approved by the operator 2026-12-18, after a tightening pass: 12,805.
    # Share reuses the lender and group places share their props. Three lines returned.
    # Shared names use the same namesake order as People, the group filter and a single grouping pass.
    # Paste, device review and browsing on both pages use 122 of 130 above main, approved 2026-12-18.
    # One finder, one home for machine-wide controls and discarding late reviews leave 119 above main.
    # Money at Splitwise's lean core (canon work.lean-apps): its pass cut 16, edit, delete, dates and exact splits add
    # 81, 65 of the operator's +300 for Money and Events: 12,989.
    # Events at Luma's lean core: its pass cut 18, a start, calendar file, details, edits, cancel (shown to an older
    # copy too) and a map link add 145, 127 more: 13,116, +192 of the +300 for both apps.
    # The starter pack: Money's 531, Events' 639, Movie Night's 209 and Magnets' 414 leave the binary, 1,793 off;
    # Add an app's words without the pack, 2, paid by the shelf's unlisted words named once: 11,323.
    "js": 11324,
    "swift": 1,
}
CODE = {".rs", ".ts", ".py", ".sh"}
BUILT_FROM = ("apps/give/cards/",)
MAKES_RELEASE = ("scripts/release.sh", "scripts/build-web.sh", "scripts/build-release.sh", "scripts/arch-package.py")
# The gate's own rule for the app contract, tooling that is counted all the same (ruling B, can-1b38c6ff0615).
RULES = ("scripts/contract_rule.py",)
SHIPPED_KINDS = {".html", ".css", ".ps1", ".yaml", ".yml", ".plist", ".service", ".desktop", ".install"}
SHIPPED_PLACES = ("crates/", "web/", "resolver/", "packaging/")
# Kinds where a line opening with "#" is code: a CSS id selector, an HTML or plist line; it hid 46 of look.css's rules.
# Rust's #[...] lines are still dropped: counting them would move the core's count past its cap, the operator's call.
HASH_IS_CODE = {".css", ".html", ".plist"}
BLOCK_COMMENTS = {".html": ("<!--", "-->"), ".css": ("/*", "*/"), ".ps1": ("<#", "#>")}
# Each generated file, not counted, by what makes it: a file or folder here, counted wherever it lives, or another
# project's release, `<crate> at <project> <version>`; then how (ruling B, can-1b38c6ff0615; svrn-docs INTERFACE.md §15.4).
GENERATED = {"apps/give/page/vendor/fold.js": ("apps/give/fold", "by wasm2js (apps/give/fold.test.mjs)"),
             "apps/house-rules/vendor/canon.js": ("canon-core at canon 0.8.0", "with apps/house-rules/reader, counted, by wasm2js (apps/house-rules/canon.test.mjs)"),
             "crates/svrngs-contract/src/generated.rs": ("xtask/src/contract.rs", "from contract/svrngs.yaml"),
             "crates/svrngs-node/src/home/contract.js": ("xtask/src/contract.rs", "from contract/svrngs.yaml")}
RELEASED = re.compile(r"[\w-]+ at [\w-]+ \d+\.\d+\.\d+")
RECORD = "target/lean-check"


class Unjudged(Exception):
    pass

LABEL = {"crates/svrngs-core": "the core (svrngs-core)", ".": "all code but JavaScript",
         "js": "JavaScript", "swift": "Swift"}
RUNG_KINDS = {"js": {".js", ".mjs"}, "swift": {".swift"}}


def files(base):
    r = subprocess.run(["git", "-C", str(ROOT), "ls-files", "-co", "--exclude-standard", "-z", "--",
                        base.relative_to(ROOT).as_posix()], capture_output=True)
    if r.returncode != 0:
        print(f"lean_check: {ROOT} is not a git tree, so every file counts, build output included",
              file=sys.stderr)
        return base.rglob("*")
    # An unmerged file is listed once per stage, so a count mid-merge read it three times (2026-12-10).
    return (ROOT / p for p in dict.fromkeys(r.stdout.decode().split("\0")) if p)


def code(text, suffix=""):
    if suffix in BLOCK_COMMENTS:
        start, end = BLOCK_COMMENTS[suffix]
        text = re.sub(re.escape(start) + ".*?" + re.escape(end), "", text, flags=re.S)
    line = ("//", "/*", "*") if suffix in HASH_IS_CODE else ("//", "#", "/*", "*")
    return [s for s in map(str.strip, text.splitlines()) if s and not s.startswith(line)]


def release_scripts():
    found, todo = set(), [*MAKES_RELEASE, *RULES]
    while todo:
        rel = todo.pop()
        if rel in found or not (ROOT / rel).is_file():
            continue
        found.add(rel)
        for line in code((ROOT / rel).read_text(errors="replace")):
            todo += re.findall(r"scripts/[\w./-]*\w", line)
            if rel.endswith(".py"):
                todo += [f"scripts/{m}.py" for m in re.findall(r"^(?:from|import)\s+(\w+)", line)]
    return found


def built(starts, workspace):
    """The crate folders a build of `starts` compiles: each one's dependencies and build-dependencies by path or
    workspace, on every target; never its dev-dependencies."""
    dirs, todo = set(), list(starts)
    while todo:
        d = todo.pop().resolve()
        if d in dirs or not (d / "Cargo.toml").is_file():
            continue
        dirs.add(d)
        # Read as TOML, not by pattern: a `[` in a dev line's features ended the old split there (iroh-device).
        toml = tomllib.loads((d / "Cargo.toml").read_text())
        for part in [toml, *toml.get("target", {}).values()]:
            for name, dep in {**part.get("dependencies", {}), **part.get("build-dependencies", {})}.items():
                if isinstance(dep, dict) and "path" in dep:
                    todo.append(d / dep["path"])
                elif isinstance(dep, dict) and dep.get("workspace") and name in workspace:
                    todo.append(workspace[name])
    return dirs


@functools.cache
def shipped():
    manifest = (ROOT / "Cargo.toml").read_text()
    names = {n for line in code((ROOT / "scripts/build-release.sh").read_text())
             for n in re.findall(r"(?:^|\s)-p\s+([\w-]+)", line)}
    members = re.search(r"^members\s*=\s*\[(.*?)\]", manifest, re.M | re.S)
    named = {}
    for d in re.findall(r'"([^"]+)"', members[1] if members else ""):
        if (m := re.search(r'^name\s*=\s*"([\w-]+)"', (ROOT / d / "Cargo.toml").read_text(), re.M)):
            named[m[1]] = ROOT / d
    if not names or names - named.keys():
        raise Unjudged("what the release builds can't be read (build-release.sh's -p names, each a workspace member): fix them, so what ships is counted")
    workspace = dict(re.findall(r'^([\w-]+)\s*=\s*\{[^}\n]*\bpath\s*=\s*"([^"]+)"', manifest, re.M))
    dirs = built([named[n] for n in names], {n: ROOT / w for n, w in workspace.items()})
    places = tuple(sorted(f"{d.relative_to(ROOT).as_posix()}/" for d in dirs))
    return places, compiled(sorted(names), places)


def compiled(names, places):
    ask = ["cargo", "check", "--release", "--locked", "--target-dir", RECORD, *(a for n in names for a in ("-p", n))]
    run = subprocess.run([*ask, "--message-format=json"], cwd=ROOT, capture_output=True, text=True)
    if run.returncode:
        said = run.stderr.strip().splitlines()[-1:]
        raise Unjudged(f"`{' '.join(ask)}` failed ({''.join(said)}), so what the compiler reads is unknown; run it here to see why")
    read, root = set(), ROOT.resolve()
    for unit in map(json.loads, run.stdout.splitlines()):
        place = Path(unit.get("manifest_path", "/")).parent
        if (unit["reason"] != "compiler-artifact" or unit["target"]["kind"] == ["custom-build"]
                or not place.is_relative_to(root) or f"{place.relative_to(root).as_posix()}/" not in places):
            continue
        made = [Path(f) for f in unit["filenames"] if Path(f).parent.name == "deps"]
        if len(made) != 1:
            raise Unjudged(f"cargo named {len(made)} files for {unit['target']['name']} where its dep-info would sit beside one: {unit['filenames']}")
        read |= depinfo(made[0].with_name(made[0].stem.removeprefix("lib") + ".d"), root)
    if not read:
        raise Unjudged(f"`{' '.join(ask)}` built nothing of {', '.join(places)}")
    return {p.relative_to(root).as_posix() for p in read if not p.is_relative_to(root / RECORD)}


def depinfo(record, root):
    anew = f"remove {RECORD}, then run lean_check again, which checks anew"
    if not record.is_file():
        raise Unjudged(f"{record}, the compiler's record of what it read, is missing: {anew}")
    _, _, deps = record.read_text().partition("\n")[0].partition(": ")
    named = [(root / p.replace("\\ ", " ")).resolve() for p in re.split(r"(?<!\\) ", deps.strip()) if p]
    if (stale := [p for p in named if not p.exists() or p.stat().st_mtime > record.stat().st_mtime]):
        raise Unjudged(f"{record} is older than {stale[0]}, which it names: {anew}")
    return {p for p in named if p.is_relative_to(root)}


def makers():
    """The generators GENERATED names here, and a line for each row that names none."""
    here, unmade = set(), []
    for made, (by, _) in GENERATED.items():
        if (ROOT / by).exists():
            here.add(by)
        elif not RELEASED.fullmatch(by):
            unmade.append(f"GENERATED lists {made} as made by {by!r}, no file or folder here nor `<crate> at <project> "
                          "<version>`: name what makes it, or take it out, so it is counted as written")
    return here, unmade


def made(rel):
    """Whether `rel` is a generator GENERATED names, or in one: counted wherever it lives (ruling B)."""
    return any(rel == by or rel.startswith(f"{by}/") for by in makers()[0])


def counted(base, kinds=CODE):
    scripts = release_scripts()
    places, bundled = shipped()
    apps = (*(p for p in places if p.startswith("apps/")), *BUILT_FROM)
    for f in files(base):
        rel = f.relative_to(ROOT).as_posix()
        ships = rel in bundled or rel.startswith((*SHIPPED_PLACES, *apps))
        kind = f.suffix in kinds or (kinds is CODE and ships and (f.suffix in SHIPPED_KINDS or f.name == "PKGBUILD"))
        if (not kind or not f.is_file() or "/tests/" in f"/{rel}" or "/fixtures/" in f"/{rel}"
                or "/node_modules/" in f"/{rel}" or rel in GENERATED
                or (rel.startswith("web/vendor/") and rel.endswith(".d.ts"))
                or (not made(rel) and ((rel.startswith("apps/") and not ships)
                                       or (rel.startswith("scripts/") and rel not in scripts) or rel.startswith("xtask/")))
                # The app contract, contract/svrngs.yaml, is a declaration, not code (ruling B).
                or rel.startswith(("target/", "docs/diagrams/src/", "docs/brand/src/", "contract/"))
                or re.search(r"(^|/)tests?(_\w+)?\.rs$|_tests?\.rs$|\.test\.m?js$", rel)):
            continue
        yield rel, code(f.read_text(errors="replace"), f.suffix)


def code_lines(base, kinds=CODE):
    return sum(len(lines) for _, lines in counted(base, kinds))


def unshipped():
    scripts, (places, bundled) = release_scripts(), shipped()
    apps = (*(p for p in places if p.startswith("apps/")), *BUILT_FROM)
    return sorted(rel for f in files(ROOT) if (rel := f.relative_to(ROOT).as_posix()).startswith(("scripts/", "apps/"))
                  and rel not in scripts and rel not in bundled and not rel.startswith(apps))


def tooling():
    return sum(len(code(f.read_text(errors="replace"))) for f in [*files(ROOT / "xtask"), *(ROOT / r for r in unshipped()
               if r.startswith("scripts/") and "/tests/" not in r)]
               if f.suffix in CODE | RUNG_KINDS["js"] and not made(f.relative_to(ROOT).as_posix()))


def backdoors():
    apps = tuple(p for p in shipped()[0] if p.startswith("apps/"))
    product = [*counted(ROOT, CODE | RUNG_KINDS["js"])]
    said = lambda f: json.dumps({k: v for k, v in json.loads(f.read_text()).items() if k != "description"}) \
        if f.name == "package.json" else f.read_text(errors="replace")
    product += [(rel, code(said(f))) for f in files(ROOT)
                if f.name in ("Cargo.toml", "package.json", "build.rs") and f.is_file()
                and (rel := f.relative_to(ROOT).as_posix()).startswith(("Cargo.toml", *SHIPPED_PLACES, *apps))]
    for rel, lines in product:
        if not rel.startswith("scripts/") and any("scripts/" in s for s in lines):
            yield f"{rel} names scripts/, which the budget counts only as making the release: put the code where it ships"
    for rel in sorted(release_scripts()):
        if (place := found_by_place(rel)):
            yield f"{rel} finds code by its own place ({place[:60]}): name it from the root, scripts/<file>, so the budget follows it"


def found_by_place(rel):
    text = (ROOT / rel).read_text(errors="replace")
    if rel.endswith(".py"):
        tree = ast.parse(text)
        root = "Path(__file__).resolve().parent.parent"
        for node in ast.walk(tree):
            if (isinstance(node, ast.Import) and any(a.name.split(".")[0] in ("importlib", "runpy") for a in node.names)
                    or isinstance(node, ast.ImportFrom) and (node.module or "").split(".")[0] in ("importlib", "runpy")
                    or isinstance(node, ast.Call) and isinstance(node.func, ast.Name)
                    and node.func.id in ("__import__", "exec", "eval")):
                return ast.unparse(node)
        files_ = sum(isinstance(n, ast.Name) and n.id == "__file__" for n in ast.walk(tree))
        if files_ > sum(ast.unparse(n) == root for n in ast.walk(tree) if isinstance(n, ast.Attribute)):
            return "__file__"
        return None
    for s in code(text):
        if (re.search(r'BASH_SOURCE|dirname\s+(--\s+)?"?\$\{?0\b|\$\{0[%#]|import\.meta|__dirname', s)
                and s != 'cd "$(dirname "$0")/.."'):
            return s
    return None


def process_signals(paths):
    for f in paths:
        rel = f.relative_to(ROOT).as_posix()
        if TEST_FILE.search(rel) or "/tests/" in rel:
            continue
        text = f.read_text(errors="replace")
        for site in PROCESS_SIGNAL.finditer(text):
            line = text.count("\n", 0, site.start()) + 1
            yield f"{rel}:{line}: direct process signaling ({site[0]}), use only keeper-owned services (KEEP_IT_RUNNING_RELEASE N1)"


def main():
    broken = []
    lock = ROOT / "Cargo.lock"
    if lock.exists():
        for m in FOREIGN.finditer(lock.read_text()):
            broken.append(f"Cargo.lock names {m.group(1)}: svrngs links nothing from commonwealth-ai or sovereign")
    for crate in ("svrngs-core",):
        manifest = ROOT / "crates" / crate / "Cargo.toml"
        if manifest.exists():
            deps = re.findall(r'^([\w-]+)\s*=', manifest.read_text().split("[dependencies]", 1)[-1].split("\n[", 1)[0], re.M)
            for d in deps:
                if d.split("-")[0] in IO_DEPS or d in IO_DEPS:
                    broken.append(f"{crate} depends on {d}: the core takes no I/O dependency")
    for manifest in sorted((ROOT / "crates").glob("*/Cargo.toml")):
        crate = manifest.parent.name
        if crate != "svrngs" and re.search(r'^anyhow\s*=', manifest.read_text(), re.M):
            broken.append(f"{crate} depends on anyhow: crates carry typed errors; anyhow is the command's and the app's")
    for f in sorted([*(ROOT / "crates").glob("*/src/**/*.rs"), *(ROOT / KEEPER).rglob("*.rs")]):
        rel = f.relative_to(ROOT).as_posix()
        text = f.read_text(errors="replace")
        shared = re.search(r"Arc<\s*([\w:]+::)?(Mutex|RwLock)\s*<|Rc<\s*([\w:]+::)?RefCell\s*<", text)
        if shared and not TEST_FILE.search(rel):
            broken.append(f"{rel} shares mutable state: one owner and messages instead (RUST_ARCH §3)")
        if (rel.startswith("crates/svrngs-core/") and not TEST_FILE.search(rel)
                and re.search(r"^\s*extern\s+crate\s+std\b", text, re.M)):
            broken.append(f"{rel} links std: the core is no_std, so I/O, clocks and threads stay outside it")
        if rel.startswith("crates/svrngs-core/") and re.search(r"\basync\b|\.await\b", text):
            broken.append(f"{rel} is async: the core stays synchronous (RUST_ARCH §2, §4)")
        if rel in PLAN_PURE and (site := PLAN_IO.search(text)):
            broken.append(f"{rel} uses {site[0]}: the share planner is pure; put effects in plan/run.rs (KEEP_IT_RUNNING_RELEASE P4)")
        if rel in KEEP_PURE and (site := PLAN_IO.search(text.replace(KEEP_PURE[rel], "", 1) if KEEP_PURE[rel] else text)):
            broken.append(f"{rel} uses {site[0]}: the keep plan is pure; put effects in keep/systemd.rs or keep/launchd.rs")
        if not TEST_FILE.search(rel) and '/tests/' not in rel:
            node = rel.removeprefix("crates/svrngs-node/src/")
            kept = rel.removeprefix(f"{KEEPER}/")
            if node != rel or kept.startswith("keep") or kept == "launchctl.rs":
                code = re.sub(r"\s+", "", text)
                allowed = NODE_COMMAND.get(node, ()) if node != rel else KEEPER_COMMAND.get(kept, ())
                for call in (allowed,) if isinstance(allowed, str) else allowed:
                    code = code.replace(call, "", 1)
                if "Command::new(" in code:
                    broken.append(f"{rel}: an unlisted process call; the node may only read app jobs (KEEP_IT_RUNNING_RELEASE O3)")
    broken.extend(process_signals(sorted([*(ROOT / "crates").glob("*/src/**/*.rs"),
                                         *(ROOT / KEEPER).rglob("*.rs")])))
    core_lib = ROOT / "crates" / "svrngs-core" / "src" / "lib.rs"
    if core_lib.exists() and "#![cfg_attr(not(test), no_std)]" not in core_lib.read_text():
        broken.append("crates/svrngs-core/src/lib.rs lost #![cfg_attr(not(test), no_std)]: the core is no_std")
    roots = [*(ROOT / "crates").glob("*/src/lib.rs"), *(ROOT / "crates").glob("*/src/main.rs"),
             ROOT / "web" / "src" / "lib.rs", ROOT / KEEPER / "lib.rs"]
    for root in sorted(roots):
        if root.exists() and "#![deny(unsafe_code)]" not in root.read_text():
            broken.append(f"{root.relative_to(ROOT).as_posix()} lost #![deny(unsafe_code)]: every product crate root denies it (DESIGN §5)")
    for f in [*files(ROOT / "crates"), *files(ROOT / "web" / "src"), *files(ROOT / KEEPER)]:
        rel = f.relative_to(ROOT).as_posix()
        if f.suffix != ".rs" or not f.is_file():
            continue
        found = len(EXEMPT.findall(f.read_text(errors="replace")))
        if found > (rel in UNSAFE_HOMES):
            broken.append(f"{rel} exempts code from `unsafe_code`: svrngs's `unsafe` is one function in each of {sorted(UNSAFE_HOMES)} (DESIGN §5); write this safe")
    broken.extend(makers()[1])
    unread = None
    try:
        broken.extend(backdoors())
        print("Lines of code that ship or make the release, and the most each may have:")
        for rung, cap in BUDGET.items():
            n = code_lines(ROOT, RUNG_KINDS[rung]) if rung in RUNG_KINDS else code_lines(ROOT / rung)
            print(f"  {LABEL[rung]:<24} {n:>7,}   most {cap - 1:>7,}")
            if n >= cap:
                broken.append(f"{LABEL[rung]} has {n:,} lines of code, over the {cap - 1:,} it may have: raised only by the operator, with the reason in the commit")
        print(f"  {"the check's tooling":<24} {tooling():>7,}   not counted (scripts/ and xtask/, apart from what makes the release)")
    except Unjudged as e:
        unread = e
    for b in broken: print(f"BROKEN  {b}")
    if unread: print(f"COULD-NOT-JUDGE  what ships, so no line was counted: {unread}")
    return 1 if broken or unread else 0


if __name__ == "__main__":
    if "--unshipped" in sys.argv:
        try:
            print("\n".join(unshipped()))
        except Unjudged as unread:
            sys.exit(f"lean_check: could not judge what ships, so nothing is listed: {unread}")
        sys.exit(0)
    sys.exit(main())

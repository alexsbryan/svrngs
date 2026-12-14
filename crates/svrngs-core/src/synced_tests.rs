// SPDX-License-Identifier: AGPL-3.0-or-later
//! A folder synced both ways (sy-1): given / when / then over `admit`.
//! alex is key 1, bo key 2, cy key 3 (`tests_support::ring`).

use crate::tests_support::*;
use crate::*;

fn now(fill: u8) -> Option<(ContentHash, u64)> {
    Some((ContentHash::from_bytes([fill; 32]), 4096))
}

fn entry(k: u8, seq: u64, path: &str) -> Option<Entry> {
    Some(Entry {
        key: actor_of(&key(k)),
        seq,
        path: SyncPath::parse(path).unwrap(),
    })
}

fn synced(path: &str, now: Option<(ContentHash, u64)>, base: Option<Entry>) -> RailAct {
    RailAct::Synced {
        folder: "Shared".into(),
        changes: vec![Change {
            path: SyncPath::parse(path).unwrap(),
            now,
            base,
        }],
    }
}

/// What the record places: each file's path and hash fill, beside or not.
fn placed(ops: &[Op<SignedOp>]) -> Vec<(String, u8, bool)> {
    let mut out: Vec<(String, u8, bool)> = admitted(ops)
        .layout()
        .into_iter()
        .map(|p| (p.path.into(), p.hash.as_bytes()[0], p.beside))
        .collect();
    out.sort();
    out
}

fn at(path: &str, fill: u8) -> (String, u8, bool) {
    (path.into(), fill, false)
}

#[test]
fn an_add_then_an_edit_by_another_then_a_delete_by_a_third() {
    let mut ops = run(&key(1), 1_000, [synced("a.txt", now(7), None)]);
    assert_eq!(placed(&ops), vec![at("a.txt", 7)]);

    ops.extend(run(
        &key(2),
        1_010,
        [synced("a.txt", now(8), entry(1, 0, "a.txt"))],
    ));
    assert_eq!(
        placed(&ops),
        vec![at("a.txt", 8)],
        "the edit replaces what it names"
    );

    ops.extend(run(
        &key(3),
        1_020,
        [synced("a.txt", None, entry(2, 0, "a.txt"))],
    ));
    assert_eq!(placed(&ops), vec![], "the delete replaces the edit");
}

/// Ana's edit (alex, 8) and Bo's (bo, 9) of alex's first version, neither
/// seeing the other; which goes under the name is the key order's.
fn two_edits(path: &str) -> (Vec<Op<SignedOp>>, bool) {
    let mut ops = run(&key(1), 1_000, [synced(path, now(7), None)]);
    let ana = after(
        &key(1),
        &ops[0],
        1_010,
        synced(path, now(8), entry(1, 0, path)),
    );
    ops.push(ana);
    ops.extend(run(
        &key(2),
        1_005,
        [synced(path, now(9), entry(1, 0, path))],
    ));
    (ops, actor_of(&key(1)) < actor_of(&key(2)))
}

#[test]
fn two_edits_of_one_version_are_both_kept_the_second_beside_as_a_conflict() {
    let (ops, alex_first) = two_edits("d/a.txt");
    let want = match alex_first {
        true => vec![("d/a (conflict bo).txt".into(), 9, true), at("d/a.txt", 8)],
        false => vec![
            ("d/a (conflict alex).txt".into(), 8, true),
            at("d/a.txt", 9),
        ],
    };
    assert_eq!(
        placed(&ops),
        want,
        "neither edit saw the other: both are kept, the first by key under the name"
    );
}

#[test]
fn a_delete_beside_an_edit_of_the_same_version_keeps_the_edit() {
    let mut ops = run(&key(1), 1_000, [synced("a", now(7), None)]);
    ops.extend(run(&key(2), 1_010, [synced("a", now(8), entry(1, 0, "a"))]));
    ops.extend(run(&key(3), 1_010, [synced("a", None, entry(1, 0, "a"))]));
    assert_eq!(placed(&ops), vec![at("a", 8)]);
}

#[test]
fn deleting_the_conflict_s_copy_ends_the_conflict() {
    let (mut ops, alex_first) = two_edits("a.txt");
    let (copy, its, kept) = match alex_first {
        true => ("a (conflict bo).txt", entry(2, 0, "a.txt"), 8),
        false => ("a (conflict alex).txt", entry(1, 1, "a.txt"), 9),
    };
    ops.extend(run(&key(3), 1_020, [synced(copy, None, its)]));
    assert_eq!(placed(&ops), vec![at("a.txt", kept)]);
}

#[test]
fn a_synced_change_ships_at_its_own_line_version() {
    let op = &run(&key(1), 1_000, [synced("a", now(7), None)])[0];
    assert_eq!(op.kind.line_version(), SYNCED_LINE_VERSION);
    assert_eq!(
        SignedOp::UNDERSTANDS,
        crate::GUESTS_LINE_VERSION,
        "this build reads the original synced format and the later formats, the keeper's guest setting's the newest"
    );
}

/// **A path under a folder is named parts, and nothing else** (syp-4 c): each escaping or separator shape is refused by
/// name. Red: parse takes any text.
#[test]
fn a_path_under_a_folder_is_named_parts_and_nothing_else() {
    let refused = [
        ("", NotASyncPath::Empty),
        ("/etc/passwd", NotASyncPath::EmptyPart("/etc/passwd".into())),
        ("a//b", NotASyncPath::EmptyPart("a//b".into())),
        ("a/", NotASyncPath::EmptyPart("a/".into())),
        (".", NotASyncPath::Climbs(".".into())),
        ("..", NotASyncPath::Climbs("..".into())),
        ("../outside", NotASyncPath::Climbs("../outside".into())),
        ("a/./b", NotASyncPath::Climbs("a/./b".into())),
        ("a/../../b", NotASyncPath::Climbs("a/../../b".into())),
        ("a\\..\\b", NotASyncPath::Separator("a\\..\\b".into())),
        ("a\0b", NotASyncPath::Separator("a\0b".into())),
        ("C:/Windows", NotASyncPath::Prefix("C:/Windows".into())),
        ("c:", NotASyncPath::Prefix("c:".into())),
        ("a:b/c", NotASyncPath::Prefix("a:b/c".into())),
    ];
    for (raw, why) in refused {
        assert_eq!(SyncPath::parse(raw), Err(why), "{raw:?}");
    }
    for raw in ["a", "d/notes.txt", "a b/.hidden/c..d", "...", "ab:c/d"] {
        assert_eq!(
            SyncPath::parse(raw).map(String::from),
            Ok(raw.into()),
            "{raw:?}"
        );
    }
}

/// **An act naming a path outside the folder is no act** (syp-4 c): `../outside` is a `MalformedLine`, nothing placed.
/// Red: parse takes any text.
#[test]
fn an_act_naming_a_path_outside_the_folder_is_a_malformed_line() {
    let op = &run(&key(1), 1_000, [synced("PLACEHOLDER", now(7), None)])[0];
    let line = serde_json::to_string(op)
        .unwrap()
        .replace("PLACEHOLDER", "../outside");
    let read = serde_json::from_str::<Op<SignedOp>>(&line);
    let why = read.map(|_| ()).unwrap_err().to_string();
    assert!(
        why.contains("`../outside` is not under the folder"),
        "{why}"
    );
}

/// **An app's plugin code is never synced, in any case; its other settings are** (canon can-fa9142f80bf9). Red with
/// `never_synced` always false.
#[test]
fn an_app_s_plugin_code_is_never_synced_in_any_case_and_its_settings_are() {
    let never = |raw: &str| SyncPath::parse(raw).unwrap().never_synced();
    for raw in [
        ".obsidian/plugins/x/main.js",
        ".OBSIDIAN/Plugins/x/main.js",
        ".obsidian/themes/Minimal/theme.css",
        ".Obsidian/SNIPPETS/wide.css",
        ".obsidian/plugins",
        "Work/.obsidian/plugins/x/main.js",
    ] {
        assert!(never(raw), "{raw:?} is never synced");
    }
    for raw in [
        ".obsidian/app.json",
        ".obsidian/workspace.json",
        "notes/.obsidian/plugins.md",
        "plugins/x.js",
    ] {
        assert!(!never(raw), "{raw:?} syncs");
    }
}

/// **A conflict's name makes no part of its writer's person** (syp-4 c): a `/` in the name is in no part of its own.
/// Red with the name written as it is.
#[test]
fn a_conflict_s_name_makes_no_part_of_its_writer_s_person() {
    let path = SyncPath::parse("d/a.txt").unwrap();
    let named = super::beside(&path, &Person::parse("x/../../y").unwrap());
    assert_eq!(named.as_str(), "d/a (conflict x∕..∕..∕y).txt");
    assert_eq!(SyncPath::parse(named.as_str()), Ok(named));
}

/// alex brings Money, its page and its script in two acts, and a note
/// beside it; bo changes its script.
fn brought_then_changed() -> Vec<Op<SignedOp>> {
    let mut ops = run(
        &key(1),
        1_000,
        [
            synced("apps/Money/index.html", now(7), None),
            synced("apps/Money/app.js", now(8), None),
            synced("notes.txt", now(5), None),
        ],
    );
    let base = entry(1, 1, "apps/Money/app.js");
    ops.extend(run(
        &key(2),
        1_010,
        [synced("apps/Money/app.js", now(9), base)],
    ));
    let at = |p: &str, f| at(&format!("apps/Money/{p}"), f);
    assert_eq!(
        placed(&ops),
        [
            at("app.js", 9),
            at("index.html", 7),
            ("notes.txt".into(), 5, false)
        ]
    );
    ops
}

/// The files `fills` name, under `apps/Money/`.
fn money(fills: [(&str, u8); 2]) -> Files {
    let file = |(p, f): (&str, u8)| {
        (
            SyncPath::parse(&format!("apps/Money/{p}")).unwrap(),
            ContentHash::from_bytes([f; 32]),
        )
    };
    fills.map(file).into_iter().collect()
}

/// **An app runs as it was brought** (canon-pin (b)): after bo's change, Money runs alex's files as first placed.
/// Planted: newest hash per path runs.
#[test]
fn an_app_runs_as_it_was_brought_whoever_changes_it() {
    let runs = admitted(&brought_then_changed()).runs().clone();
    assert_eq!(
        runs.brought["Money"],
        money([("index.html", 7), ("app.js", 8)])
    );
    assert_eq!(runs.brought.len(), 1, "the note is no app's");
    // Who changed it last, by first key and name: what carried.rs `changed`
    // answers in /v1/lends, by which a page tells two of one name apart.
    let (by_key, by, _) = &runs.changed["Money"];
    assert_eq!((by_key, by), (&actor_of(&key(2)), &p("bo")));
}

/// **Who brought an app is who first placed its files**: bo's later change leaves Money alex's. Planted: `brought_by`
/// overwritten like `changed`.
#[test]
fn who_brought_an_app_is_who_first_placed_its_files() {
    let runs = admitted(&brought_then_changed()).runs().clone();
    let (by_key, by, at) = &runs.brought_by["Money"];
    assert_eq!((by_key, by), (&actor_of(&key(1)), &p("alex")));
    assert!(
        *at < runs.changed["Money"].2,
        "brought before bo changed it"
    );
}

/// The yeses `ops` hold, by kind and first key, each with whether it names
/// `files`; bo's phone (key 4) stands beside his computer.
fn said(ops: &[Op<SignedOp>], files: &Files) -> Vec<(String, String, bool)> {
    let mut seed = ring().members;
    seed.entry(p("bo")).or_default().push(actor_of(&key(4)));
    let a = admit(
        &ActSet::of(ops),
        &[],
        &Roster::new(seed),
        NS,
        &Ed25519Verifier,
    );
    let runs = a.runs().clone();
    (runs.said.iter())
        .map(|((k, who), f)| (k.clone(), who.clone(), f == files))
        .collect()
}

fn yes(files: &Files) -> RailAct {
    RailAct::Runs {
        app: "Money".into(),
        files: files.clone(),
    }
}

/// **A yes counts only from its person's own device** (WHAT_CAN_ACT_AS_YOU.md §3): cy's yes for bo counts nowhere.
/// Planted: whose from on_behalf_of.
#[test]
fn a_yes_another_computer_writes_for_someone_else_counts_nowhere() {
    let mut ops = brought_then_changed();
    let new = money([("index.html", 7), ("app.js", 9)]);
    let alex = ops[2].clone();
    ops.push(after(&key(1), &alex, 1_020, yes(&new)));
    ops.push(signed_for(NS, &key(3), 1_030, 0, yes(&new), Some("bo")));
    let only = |k: u8| (String::from("Money"), actor_of(&key(k)), true);
    assert_eq!(
        said(&ops, &new),
        [only(1)],
        "cy's computer said nothing for bo"
    );

    // Kept: bo's phone signs his own yes; whichever computer carries the
    // line, it is the phone's person's.
    ops.push(signed_for(NS, &key(4), 1_040, 0, yes(&new), None));
    let mut both = [only(1), only(2)];
    both.sort();
    assert_eq!(said(&ops, &new), both);
}

/// **A yes names only files a folder act placed** (shortfall 8): a yes to bytes no `Synced` act placed counts nowhere.
/// Planted: all named as placed.
#[test]
fn a_yes_naming_files_no_folder_placed_counts_nowhere() {
    let mut ops = brought_then_changed();
    let supplied = money([("index.html", 7), ("app.js", 0x70)]);
    ops.push(signed(&key(3), 1_030, 0, yes(&supplied)));
    let runs = admitted(&ops).runs().clone();
    assert_eq!(runs.said.len(), 0, "no folder placed cy's script");
    assert_eq!(
        runs.of("Money", &actor_of(&key(3))),
        Some(&money([("index.html", 7), ("app.js", 8)]))
    );

    let placed = money([("index.html", 7), ("app.js", 9)]);
    ops.pop();
    ops.push(signed(&key(3), 1_030, 0, yes(&placed)));
    let cy = actor_of(&key(3));
    assert_eq!(admitted(&ops).runs().of("Money", &cy), Some(&placed));
}

/// **Two people of one name keep their own yes** (WHAT_CAN_ACT_AS_YOU.md §7.4): one dee's yes never runs as the other.
/// Red at HEAD: yes kept by name.
#[test]
fn two_people_of_one_name_keep_their_own_yes() {
    let mut ops = brought_then_changed();
    let new = money([("index.html", 7), ("app.js", 9)]);
    let link = after(&key(1), &ops[2], 1_010, invite_of(&key(9), 5_000, None));
    let dee = |k: u8| redeeming(&link, "dee", &key(k), Device::Computer);
    let first = after(&key(1), &link, 1_011, dee(6));
    ops.extend([
        link.clone(),
        first.clone(),
        after(&key(1), &first, 1_012, dee(8)),
    ]);
    ops.push(signed(&key(6), 1_020, 0, yes(&new)));
    let runs = admitted(&ops).runs().clone();
    let brought = money([("index.html", 7), ("app.js", 8)]);
    let [one, other] = [6, 8].map(|k| runs.of("Money", &actor_of(&key(k))));
    assert_eq!(
        (one, other),
        (Some(&new), Some(&brought)),
        "(the first dee's, the other's)"
    );
}

/// **Only `apps` itself is the apps folder** (`SyncPath::apps_by_case`): `Apps`, `appſ` and `ap<ZWNJ>ps` are cases of
/// it.
#[test]
fn only_apps_itself_is_the_apps_folder() {
    for raw in [
        "Apps/x/index.html",
        "APPS/x",
        "appſ/x",
        "ap\u{200C}ps/x",
        "Apps",
    ] {
        assert!(SyncPath::parse(raw).unwrap().apps_by_case(), "{raw:?}");
    }
    for raw in ["apps/x/index.html", "notes/Apps/x", "Appsx/y", "ａpps/x"] {
        assert!(!SyncPath::parse(raw).unwrap().apps_by_case(), "{raw:?}");
    }
}

/// **A record holding an `Apps/` line reads whole**, never placing it nor an app. Planted: `Apps/x/index.html` then
/// `notes.md`; red: unreadable.
#[test]
fn a_record_holding_an_apps_case_line_reads_whole() {
    let acts = [
        synced("Apps/x/index.html", now(7), None),
        synced("notes.md", now(8), None),
    ];
    let line = |op: &Op<SignedOp>| serde_json::to_string(op).unwrap();
    let read: Vec<Op<SignedOp>> = (run(&key(1), 1_000, acts).iter())
        .map(|op| serde_json::from_str(&line(op)).unwrap())
        .collect();
    let a = admitted(&read);
    assert!(a.gaps().is_empty(), "{:?}", a.gaps());
    assert_eq!(placed(&read), vec![("notes.md".into(), 8, false)]);
    assert!(a.runs().brought.is_empty() && a.runs().brought_by.is_empty());
}

/// **A yes names only its own app's files** (`Runs::yes`). Planted: Money's yes naming `apps/Other/`; red with every
/// yes built.
#[test]
fn a_yes_names_only_its_own_app_s_files() {
    let other = SyncPath::parse("apps/Other/index.html").unwrap();
    let other = Files::from([(other, ContentHash::from_bytes([7; 32]))]);
    let money = money([("index.html", 7), ("app.js", 9)]);
    assert_eq!(Runs::yes("Money", money.clone()), Some(yes(&money)));
    assert_eq!(Runs::yes("Money", other), None);
    assert_eq!(Runs::yes("Money", Files::new()), None);
}

/// `n` changes of files in a tree, each replacing bo's version, as a step that rewrote them all writes.
fn rewritten(n: usize) -> Vec<Change> {
    let path = |i: usize| SyncPath::parse(&alloc::format!("d{:03}/f{i:06}.txt", i / 500)).unwrap();
    let base = |i| entry(2, 7, path(i).as_str());
    (0..n)
        .map(|i| Change {
            path: path(i),
            now: now(7),
            base: base(i),
        })
        .collect()
}

/// The author of alex's commits at the design's bounds.
fn alex<'a>(signer: &'a SigningKey, roster: &'a Roster) -> Author<'a> {
    Author {
        signer,
        roster,
        namespace: NS,
        now: 1_000,
        data_an_hour: DATA_AN_HOUR,
    }
}

/// One change of 200,000 files is lines an exchange carries, every change once in its order. Plant: one act, refused
/// as too large.
#[test]
fn a_change_of_200_000_files_is_lines_an_exchange_carries_in_its_order() {
    let (signer, roster, store) = (key(1), ring(), Memory::holding(&[]));
    let act = SyncFolder {
        folder: "Shared".into(),
        changes: rewritten(200_000),
    };
    let written = commit(&store, &act, &alex(&signer, &roster))
        .unwrap()
        .unwrap();
    let sizes: Vec<usize> = (written.lines().iter())
        .map(|l| serde_json::to_vec(l).unwrap().len())
        .collect();
    assert!(
        sizes.len() > 1 && sizes.iter().all(|b| *b <= LINE_MOST),
        "{sizes:?}"
    );
    let changes = written.lines().iter().flat_map(|l| match &l.kind.act {
        RailAct::Synced { changes, .. } => changes.clone(),
        _ => Vec::new(),
    });
    assert!(changes.eq(act.changes), "every change once, in its order");
}

/// A line longer than an exchange carries is never written: no peer would take it, nor its signer's later lines.
/// Plant: no bound.
#[test]
fn a_line_longer_than_an_exchange_carries_is_never_written() {
    let (signer, roster, store) = (key(1), ring(), Memory::holding(&[]));
    let changes = rewritten(40_000);
    let one = Batch(vec![RailAct::Synced {
        folder: "Shared".into(),
        changes,
    }]);
    let refused = commit(&store, &one, &alex(&signer, &roster)).unwrap();
    assert!(
        matches!(refused, Err(Refused::TooLarge)),
        "{:?}",
        refused.map(|r| r.lines().len())
    );
    assert_eq!(store.0.borrow().len(), 0, "nothing written");
}

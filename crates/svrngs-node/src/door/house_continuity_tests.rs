// SPDX-License-Identifier: AGPL-3.0-or-later
//! Continuity lost never certifies itself (house-review's run.sh): a group kept here, now unreadable, reads unread until
//! restored.
use super::*;

const VECTORS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../apps/canon/vendor/decide/conformance/group.json"
);

/// What the door says of one use: a permit with the group's own number, or why not.
fn said(state: &GroupState, offer: &Offer, asked: &Use) -> String {
    let value = serde_json::to_value(group::check(state, offer, asked)).unwrap();
    match value["decision"].as_str().unwrap() {
        "permit" => format!("permit(group={})", value["layers"]["group"]["at_once"]),
        _ => format!("{}({})", value["decision"], value["reason"]),
    }
}

/// house-review's matrix: intact, corrupt or missing, one or every entry shorter, cold or warm. Planted: a read error
/// reset to a first use.
#[test]
fn a_lost_group_never_loses_its_limit_to_a_shorter_record_cold_or_warm() {
    let vector: Value = serde_json::from_slice(&std::fs::read(VECTORS).unwrap()).unwrap();
    let v = &vector["vectors"][1];
    assert_eq!(v["name"], "pages.json: majority 1301/1400/1400");
    let record: Record = serde_json::from_value(v["input"]["fold"]["record"].clone()).unwrap();
    let offer: Offer = serde_json::from_value(v["input"]["offer"].clone()).unwrap();
    let asked: Use = serde_json::from_value(v["input"]["use"].clone()).unwrap();
    let root = tempfile::tempdir().unwrap();
    let mut failures = vec![];
    for trial in ["intact", "corrupt", "missing"] {
        for tail in ["last-yes-lost", "all-lost"] {
            for repeat in ["cold", "warm"] {
                let name = format!("{trial}-{tail}-{repeat}");
                let dir = root.path().join(&name);
                let mut earlier = record.clone();
                match tail {
                    "all-lost" => earlier.entries.clear(),
                    _ => drop(earlier.entries.pop()),
                }
                let answer = |rec: &Record, held: &mut Option<Kept>| {
                    said(&read(&dir, held, rec, 1500), &offer, &asked)
                };
                assert_eq!(answer(&record, &mut None), "permit(group=2)");
                let at = kept_at(&dir, &record.group, "json");
                assert!(at.exists() && kept_at(&dir, &record.group, "kept").exists());
                match trial {
                    "corrupt" => std::fs::write(&at, "{").unwrap(),
                    "missing" => std::fs::remove_file(&at).unwrap(),
                    _ => {}
                }
                let mut held = None;
                let first = answer(&earlier, &mut held);
                if repeat == "cold" {
                    held = None;
                }
                let second = answer(&earlier, &mut held);
                let want = match trial {
                    "intact" => "\"unknown\"(\"incomplete\")",
                    _ => "\"unknown\"(\"unread\")",
                };
                if first != want || second != want {
                    failures.push(format!("{name}: {first} then {second}, not {want}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A home whose rule of two Kim's yes agreed, then one chat line of Sam's: its ops, and the index the rule is whole at.
fn agreed() -> (Home, Vec<AdmittedOp>, usize) {
    let home = Home::opted_in();
    home.caution.set(Caution::Light);
    let rule = home.propose("Mira", json!({ "lend": "films", "at_once": 2 }));
    home.yes("Kim", &rule);
    let whole = home.ops.borrow().len();
    home.entry(
        "Sam",
        json!({ "kind": "chat/said", "text": "hi" }),
        home.tick(),
    );
    let ops = home.ops.borrow().clone();
    (home, ops, whole)
}

/// What Mira is told through `group` in `dir` on `ops`, `held` across reads as one owner holds it.
fn told(
    dir: &Path,
    home: &Home,
    (group, ops): (&str, &[AdmittedOp]),
    held: &mut Option<Kept>,
) -> String {
    let rec = record(group, (ops, &home.spans.borrow()[..], &[])).unwrap();
    let state = read(dir, held, &rec, home.clock.get());
    let a = answer_of(
        group::check(
            &state,
            &offer(&server()),
            &use_of(&server(), member("Mira-key")),
        ),
        false,
        None,
    );
    match a.verdict {
        Verdict::Permitted => format!("limit {:?}", a.offer.and_then(|o| o.limit)),
        v => format!("{v:?}"),
    }
}

const TWO: &str = "limit Some(2)";
const UNREAD: &str = "Unknown(Unread)";

/// Each of `reads` told cold (a restart before each) and warm (one owner throughout), both alike.
fn cold_and_warm(dir: &Path, home: &Home, ops: &[AdmittedOp], reads: usize) -> [Vec<String>; 2] {
    let mut held = None;
    let warm = (0..reads)
        .map(|_| told(dir, home, (GROUP, ops), &mut held))
        .collect();
    let cold = (0..reads)
        .map(|_| told(dir, home, (GROUP, ops), &mut None))
        .collect();
    [cold, warm]
}

/// Corrupt or missing, the record shorter, rules left or none: unread, cold and warm, nothing written. Planted: `shut`
/// by the record's writers.
#[test]
fn a_corrupt_or_missing_file_with_a_shorter_record_stays_unread_cold_and_warm() {
    let (home, ops, whole) = agreed();
    // Shorter by its last yes; by every rule (Sam's chat line alone); by everything.
    let chat = [ops[whole].clone()];
    for (shorter, what) in [
        (&ops[..whole - 1], "a yes"),
        (&chat[..], "every rule"),
        (&[][..], "everything"),
    ] {
        for harm in ["corrupt", "missing"] {
            let dir = tempfile::tempdir().unwrap();
            assert_eq!(told(dir.path(), &home, (GROUP, &ops), &mut None), TWO);
            let file = kept_at(dir.path(), GROUP, "json");
            match harm {
                "corrupt" => std::fs::write(&file, "{").unwrap(),
                _ => std::fs::remove_file(&file).unwrap(),
            }
            let before = std::fs::read(&file).ok();
            for (n, way) in cold_and_warm(dir.path(), &home, shorter, 3)
                .iter()
                .enumerate()
            {
                assert_eq!(
                    way,
                    &[UNREAD; 3],
                    "{harm}, short of {what}, {}",
                    ["cold", "warm"][n]
                );
            }
            assert_eq!(
                std::fs::read(&file).ok(),
                before,
                "{harm}, short of {what}: nothing written"
            );
        }
    }
}

/// Continuity lost in one group: another in the same folder answers as ever. Planted: one file for every group.
#[test]
fn another_group_is_untouched_by_one_lost() {
    let (home, ops, _) = agreed();
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(told(dir.path(), &home, (GROUP, &ops), &mut None), TWO);
    assert_eq!(told(dir.path(), &home, ("terrace", &ops), &mut None), TWO);
    std::fs::write(kept_at(dir.path(), GROUP, "json"), "{").unwrap();
    assert_eq!(
        told(dir.path(), &home, (GROUP, &ops[..1]), &mut None),
        UNREAD
    );
    let mut held = None;
    for _ in 0..2 {
        assert_eq!(told(dir.path(), &home, ("terrace", &ops), &mut held), TWO);
        assert_eq!(told(dir.path(), &home, ("terrace", &ops), &mut None), TWO);
    }
}

/// Two checkpoints of one group: kept after the rule was agreed, and after Sam's line. Their files' bytes, each pair.
fn checkpoints(
    dir: &Path,
    home: &Home,
    ops: &[AdmittedOp],
    whole: usize,
) -> [(Vec<u8>, Vec<u8>); 2] {
    let files = || {
        let at = |ext| std::fs::read(kept_at(dir, GROUP, ext)).unwrap();
        (at("kept"), at("json"))
    };
    assert_eq!(told(dir, home, (GROUP, &ops[..whole]), &mut None), TWO);
    let one = files();
    assert_eq!(told(dir, home, (GROUP, ops), &mut None), TWO);
    let two = files();
    assert_ne!(one, two, "Sam's line is learned");
    [one, two]
}

/// A crash between the writes, either order, or an older file: unread on a shorter record; once, then whole, on all of
/// it. Planted: no digest.
#[test]
fn a_crash_between_mark_and_file_or_an_older_file_never_certifies_a_shorter_record() {
    let (home, ops, whole) = agreed();
    for case in ["mark then file", "file then mark", "older file, newer mark"] {
        let dir = tempfile::tempdir().unwrap();
        let [one, two] = checkpoints(dir.path(), &home, &ops, whole);
        let put = |(mark, file): (&[u8], &[u8])| {
            std::fs::write(kept_at(dir.path(), GROUP, "kept"), mark).unwrap();
            std::fs::write(kept_at(dir.path(), GROUP, "json"), file).unwrap();
        };
        let pair = match case {
            // keep writes the mark first: a crash after it leaves the new mark over the old file.
            "mark then file" => (&two.0[..], &one.1[..]),
            "file then mark" => (&one.0[..], &two.1[..]),
            _ => (&two.0[..], &one.1[..]),
        };
        put(pair);
        // Short of Sam's line, which the newer of the two saw.
        for (n, way) in cold_and_warm(dir.path(), &home, &ops[..whole], 3)
            .iter()
            .enumerate()
        {
            assert_eq!(
                way,
                &[UNREAD; 3],
                "{case}, shorter, {}",
                ["cold", "warm"][n]
            );
        }
        put(pair);
        let mut held = None;
        let reads: Vec<_> = (0..3)
            .map(|_| told(dir.path(), &home, (GROUP, &ops), &mut held))
            .collect();
        assert_eq!(
            reads,
            [UNREAD, TWO, TWO],
            "{case}, whole: restored once, then read"
        );
    }
}

/// The good file put back resumes at once; a mark that doesn't verify never does. Planted: a mark read without its
/// digest checked.
#[test]
fn restoring_the_good_file_resumes_and_a_mark_that_does_not_verify_never_does() {
    let (home, ops, _) = agreed();
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(told(dir.path(), &home, (GROUP, &ops), &mut None), TWO);
    let file = kept_at(dir.path(), GROUP, "json");
    let good = std::fs::read(&file).unwrap();
    std::fs::write(&file, "{").unwrap();
    assert_eq!(
        told(dir.path(), &home, (GROUP, &ops[..1]), &mut None),
        UNREAD
    );
    std::fs::write(&file, &good).unwrap();
    assert_eq!(
        told(dir.path(), &home, (GROUP, &ops[..1]), &mut None),
        "Unknown(Incomplete)",
        "restored, still shorter"
    );
    assert_eq!(
        told(dir.path(), &home, (GROUP, &ops), &mut None),
        TWO,
        "restored, whole"
    );
    // A mark whose learned no longer matches its digest: lost, and no record restores it.
    let mark = kept_at(dir.path(), GROUP, "kept");
    let mut forged: Value = serde_json::from_slice(&std::fs::read(&mark).unwrap()).unwrap();
    forged["learned"]["heads"] = json!({});
    std::fs::write(&mark, serde_json::to_vec(&forged).unwrap()).unwrap();
    for way in cold_and_warm(dir.path(), &home, &ops, 3) {
        assert_eq!(way, [UNREAD; 3], "a mark that doesn't verify");
    }
    // An empty mark, as this branch once wrote: known, committing to nothing.
    std::fs::write(&mark, "").unwrap();
    assert_eq!(
        told(dir.path(), &home, (GROUP, &ops), &mut None),
        UNREAD,
        "an empty mark"
    );
    // The file with no mark at all: known here once, nothing to check it by.
    std::fs::remove_file(&mark).unwrap();
    assert_eq!(
        told(dir.path(), &home, (GROUP, &ops), &mut None),
        UNREAD,
        "a file, no mark"
    );
}

/// What is kept is the mark first, then the file, each synced, and the mark verifies alone. Planted: the file alone.
#[test]
fn the_mark_commits_to_the_version_and_digest_of_what_was_learned() {
    let (home, ops, whole) = agreed();
    let dir = tempfile::tempdir().unwrap();
    let [(one, _), (two, file)] = checkpoints(dir.path(), &home, &ops, whole);
    let (one, two) = (
        read_mark(GROUP, &one).unwrap(),
        read_mark(GROUP, &two).unwrap(),
    );
    assert_eq!(two.version, one.version + 1);
    let learned: Learned = serde_json::from_slice(&file).unwrap();
    assert_eq!(two.learned, learned);
    assert!(
        read_mark("terrace", &mark_of(GROUP, &two)).is_err(),
        "another group's mark"
    );
    // A group no rule writer was seen in keeps nothing: what it learned decides nothing.
    let quiet = tempfile::tempdir().unwrap();
    let chat = [ops[whole].clone()];
    assert_eq!(
        told(quiet.path(), &home, (GROUP, &chat), &mut None),
        "limit Some(5)"
    );
    assert!(!quiet.path().join("house").exists());
}

/// house-review's recovery order: repaired on the whole record, then restarted on a shorter one, never permits; nor
/// when cut. Planted: older.
#[test]
fn a_repair_keeps_what_both_files_and_the_record_verified_before_a_shorter_record_comes() {
    let (home, ops, whole) = agreed();
    let all = [
        "corrupt",
        "missing",
        "mark then file",
        "file then mark",
        "older file, newer mark",
    ];
    for (case, cut) in all.iter().flat_map(|c| [(*c, false), (*c, true)]) {
        let dir = tempfile::tempdir().unwrap();
        let [one, two] = checkpoints(dir.path(), &home, &ops, whole);
        let (mark, file) = (
            kept_at(dir.path(), GROUP, "kept"),
            kept_at(dir.path(), GROUP, "json"),
        );
        match case {
            "corrupt" => std::fs::write(&file, "{").unwrap(),
            "missing" => std::fs::remove_file(&file).unwrap(),
            "file then mark" => std::fs::write(&mark, &one.0).unwrap(),
            _ => std::fs::write(&file, &one.1).unwrap(),
        }
        let before = std::fs::read(&file).ok();
        assert_eq!(
            told(dir.path(), &home, (GROUP, &ops), &mut None),
            UNREAD,
            "{case}: repaired, still unread"
        );
        let repaired = read_mark(GROUP, &std::fs::read(&mark).unwrap()).unwrap();
        assert!(
            repaired
                .learned
                .heads
                .values()
                .all(|h| two.1.windows(h.1.len()).any(|w| w == h.1.as_bytes())),
            "{case}: covers the newer"
        );
        if cut {
            // The repair stopped after its mark: the file as it was.
            match &before {
                Some(b) => std::fs::write(&file, b).unwrap(),
                None => drop(std::fs::remove_file(&file)),
            }
        }
        for way in cold_and_warm(dir.path(), &home, &ops[..whole], 2) {
            assert!(
                way.iter().all(|a| a.starts_with("Unknown")),
                "{case}, cut {cut}: shorter after a repair: {way:?}"
            );
        }
        let mut held = None;
        let reads: Vec<_> = (0..3)
            .map(|_| told(dir.path(), &home, (GROUP, &ops), &mut held))
            .collect();
        assert_eq!(
            reads.last().map(String::as_str),
            Some(TWO),
            "{case}, cut {cut}: whole again: {reads:?}"
        );
    }
}

/// house-review's fork.sh: a copy holding one branch of a fork seen, no fork told, is as undecided, cold or warm.
/// Planted: fa24c9a's Learned.
#[test]
fn a_copy_dropping_one_branch_of_a_fork_seen_never_resolves_it() {
    let vector: Value = serde_json::from_slice(&std::fs::read(VECTORS).unwrap()).unwrap();
    let name = "entries.json: gaps::a_fork_that_decides_a_rule_holds_only_that_rule_in_either_order: decided 1";
    let v = (vector["vectors"].as_array().unwrap().iter())
        .find(|v| v["name"] == name)
        .unwrap();
    let rec: Record = serde_json::from_value(v["input"]["fold"]["record"].clone()).unwrap();
    let offer: Offer = serde_json::from_value(v["input"]["offer"].clone()).unwrap();
    let asked: Use = serde_json::from_value(v["input"]["use"].clone()).unwrap();
    let at = v["input"]["fold"]["at"].as_i64().unwrap();
    let root = tempfile::tempdir().unwrap();
    for lose in ["06", "07"] {
        for cold in [true, false] {
            let dir = root.path().join(format!("{lose}-{cold}"));
            let answer = |held: &mut Option<Kept>, r: &Record| {
                said(&read(&dir, held, r, at), &offer, &asked)
            };
            let mut held = None;
            assert_eq!(answer(&mut held, &rec), "\"unknown\"(\"unsure\")");
            let mut half = rec.clone();
            half.gaps.clear();
            half.entries.retain(|e| !e.id.ends_with(lose));
            if cold {
                held = None;
            }
            let partial = answer(&mut held, &half);
            assert!(
                partial.starts_with("\"unknown\""),
                "without {lose}, cold {cold}: {partial}"
            );
            if cold {
                held = None;
            }
            assert_eq!(
                answer(&mut held, &rec),
                "\"unknown\"(\"unsure\")",
                "whole again"
            );
        }
    }
}

/// repair-fork.sh and annotation.sh: an old mark over a newer file keeps its fork, no body. Planted: merged() without
/// forks, or copying bodies.
#[test]
fn a_repair_keeps_a_fork_only_the_newer_copy_saw() {
    let vector: Value = serde_json::from_slice(&std::fs::read(VECTORS).unwrap()).unwrap();
    let name = "entries.json: gaps::a_fork_that_decides_a_rule_holds_only_that_rule_in_either_order: decided 1";
    let v = (vector["vectors"].as_array().unwrap().iter())
        .find(|v| v["name"] == name)
        .unwrap();
    let rec: Record = serde_json::from_value(v["input"]["fold"]["record"].clone()).unwrap();
    let offer: Offer = serde_json::from_value(v["input"]["offer"].clone()).unwrap();
    let asked: Use = serde_json::from_value(v["input"]["use"].clone()).unwrap();
    let at = v["input"]["fold"]["at"].as_i64().unwrap();
    let root = tempfile::tempdir().unwrap();
    for lose in ["06", "07"] {
        for cold in [true, false] {
            let dir = root.path().join(format!("{lose}-{cold}"));
            let answer = |held: &mut Option<Kept>, r: &Record| {
                said(&read(&dir, held, r, at), &offer, &asked)
            };
            let mut half = rec.clone();
            half.gaps.clear();
            half.entries.retain(|e| !e.id.ends_with(lose));
            let mut held = None;
            assert!(
                answer(&mut held, &half).starts_with("permit("),
                "one branch alone"
            );
            let mark = kept_at(&dir, &rec.group, "kept");
            let old = std::fs::read(&mark).unwrap();
            assert_eq!(answer(&mut held, &rec), "\"unknown\"(\"unsure\")");
            std::fs::write(&mark, old).unwrap();
            let mut held = None;
            assert_eq!(
                answer(&mut held, &half),
                "\"unknown\"(\"unread\")",
                "the old mark over the newer file"
            );
            if cold {
                held = None;
            }
            let after = answer(&mut held, &half);
            assert!(
                after.starts_with("\"unknown\""),
                "without {lose}, cold {cold}, repaired: {after}"
            );
            // What the door now takes as verified holds the branch only the unverified file held as seen, its body
            // never (house-review's annotation.sh).
            if let Found::Whole(at) = found(&dir, &rec.group) {
                let lines: Vec<_> = (at.learned.forks.values())
                    .flat_map(|at| at.values().flatten())
                    .filter(|(id, _)| id.ends_with(lose))
                    .collect();
                assert!(
                    !lines.is_empty() && lines.iter().all(|(_, body)| body.is_none()),
                    "{lose}: {lines:?}"
                );
            }
        }
    }
}

/// first-sync.sh: a data dir that can't be opened to sync keeps nothing until it opens. Planted: `!house.is_dir()`.
#[cfg(unix)]
#[test]
fn a_failed_first_folder_sync_is_tried_again_never_skipped() {
    use std::os::unix::fs::PermissionsExt;
    let vector: Value = serde_json::from_slice(&std::fs::read(VECTORS).unwrap()).unwrap();
    let v = &vector["vectors"][1];
    assert_eq!(v["name"], "pages.json: majority 1301/1400/1400");
    let rec: Record = serde_json::from_value(v["input"]["fold"]["record"].clone()).unwrap();
    let offer: Offer = serde_json::from_value(v["input"]["offer"].clone()).unwrap();
    let asked: Use = serde_json::from_value(v["input"]["use"].clone()).unwrap();
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("first-sync");
    std::fs::create_dir(&dir).unwrap();
    let files = || {
        let at = |ext| kept_at(&dir, &rec.group, ext).exists();
        (dir.join("house").is_dir(), at("kept"), at("json"))
    };
    let mut held = None;
    let mut answer = || said(&read(&dir, &mut held, &rec, 1500), &offer, &asked);
    let mode = |m| std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(m)).unwrap();
    mode(0o300);
    if std::fs::File::open(&dir).is_ok() {
        mode(0o700);
        eprintln!("skipped: the data dir opens without read permission here (root?)");
        return;
    }
    for attempt in ["first", "retry"] {
        assert_eq!(answer(), "\"unknown\"(\"unread\")", "{attempt}");
        assert_eq!(files(), (true, false, false), "{attempt}: nothing kept");
    }
    mode(0o700);
    assert_eq!(answer(), "permit(group=2)");
    assert!(matches!(found(&dir, &rec.group), Found::Whole(_)));
}

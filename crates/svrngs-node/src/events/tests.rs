// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use crate::door::Using;
use crate::lend::Hold;

fn shelf() -> LendName {
    LendName::parse("jellyfin").unwrap()
}

fn svrngs(version: &str) -> Svrngs {
    let (version, pid, exe) = (version.into(), 1, None);
    Svrngs { version, pid, exe }
}

/// What is kept in `dir`, each event's name, and its lend's state.
fn said(dir: &Path) -> Vec<(String, serde_json::Value)> {
    let kept = read(dir).into_iter();
    kept.map(|e| (e["event"].as_str().unwrap().to_string(), e["state"].clone()))
        .collect()
}

/// **The door's verdict on a lend is kept as it changes, never for each
/// judgment**: held, then open, then held again, judged many times each,
/// is three events, in order, by the one thread that holds the last state
/// (door/usage.rs); and a node started again reads that last state back,
/// so the same verdict after its start is kept again by none. Planted,
/// each watched failing: `Last::changed` answering true always (eight
/// events, not three); `Last::read` starting empty (four after the start
/// again, not three).
#[tokio::test]
async fn a_lend_s_verdict_is_kept_once_each_time_it_changes() {
    let root = tempfile::tempdir().unwrap();
    let held = Opens::Held(Hold::Unapproved);
    let judged = [held, held, held, Opens::Open, Opens::Open, held, held];
    let (using, ended) = Using::spawn_at(root.path());
    for state in judged {
        using.1.kept(Event::Verdict {
            lend: shelf(),
            state,
        });
    }
    drop((using, ended));
    let (using, ended) = Using::spawn_at(root.path());
    using.1.kept(Event::Verdict {
        lend: shelf(),
        state: held,
    });
    drop((using, ended));
    let held = serde_json::json!({ "held": "unapproved" });
    let verdict = |state| ("verdict".to_string(), state);
    let states = [verdict(held.clone()), verdict("open".into()), verdict(held)];
    assert_eq!(said(root.path()), states);
}

/// **What a friend's lend answered is kept as it changes**: opened, then
/// refused, is one refusal kept after the opening, however often each is
/// answered, with the refusal's kind; the same label on another lender's
/// computer is its own. Planted, watched failing: a borrowed event's key
/// left out of whose state it is (`Last::changed` keyed by lend alone: the
/// other lender's refusal read as no change).
#[tokio::test]
async fn a_friend_s_lend_refused_after_it_opened_is_kept_once() {
    let root = tempfile::tempdir().unwrap();
    let got = |key: &str, state| Event::Borrowed {
        lender: Some("ada".into()),
        key: key.into(),
        lend: Some(shelf()),
        label: "l1abc".into(),
        state,
    };
    let refused = || Got::Refused(LendRefusal::Away);
    let (using, ended) = Using::spawn_at(root.path());
    for state in [Got::Opened, Got::Opened, refused(), refused(), refused()] {
        using.1.kept(got("k1", state));
    }
    using.1.kept(got("k2", refused()));
    drop((using, ended));
    let kept = read(root.path());
    let states: Vec<_> = (kept.iter())
        .map(|e| (e["key"].as_str(), e["state"].clone()))
        .collect();
    let words = serde_json::json!({ "refused": "away" });
    let opened = serde_json::json!("opened");
    let want = [
        (Some("k1"), opened),
        (Some("k1"), words.clone()),
        (Some("k2"), words),
    ];
    assert_eq!(states, want);
    assert!(kept
        .iter()
        .all(|e| e["event"] == "borrowed" && e["lender"] == "ada"));
}

/// **What is kept stays within its bound**: past [`MOST`] the file becomes
/// the one before it, which drops the one before that, so the two hold at
/// most twice [`MOST`], the newest last. Planted, watched failing: the
/// file never made the one before (one file of 2.5 MiB, past its bound).
#[test]
fn what_is_kept_holds_to_its_bound_and_drops_the_oldest() {
    let root = tempfile::tempdir().unwrap();
    let start = |n: usize| Event::Start {
        svrngs: svrngs(&format!("{n:0>80}")),
        dir: "d".into(),
    };
    let line = serde_json::to_string(&Kept {
        at: Some(1),
        event: &start(0),
    })
    .unwrap()
    .len()
        + 1;
    let written = (5 * MOST as usize / 2) / line;
    for n in 0..written {
        keep(root.path(), &start(n));
    }
    let size = |f| std::fs::metadata(root.path().join(f)).unwrap().len();
    assert!(
        size(FILE) <= MOST && size(OLD) <= MOST,
        "{} {}",
        size(FILE),
        size(OLD)
    );
    let kept = read(root.path());
    assert!(kept.len() < written, "the oldest dropped");
    let last = kept.last().unwrap()["version"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(last, format!("{:0>80}", written - 1));
}

/// **Writers at once lose no line as the file becomes the one before**:
/// the file one line short of its bound, eight threads writing fifty
/// lines each at once make it the one before once, and every line is
/// kept, the one before whole. Planted, watched failing: each writer
/// locking the file it opened, not [`LOCK`] (the code before it), so one
/// that opened it before another made it the one before measured that,
/// full, and made the new file the one before in its place.
#[test]
fn writers_at_once_lose_no_line_as_the_file_becomes_the_one_before() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    let start = |n: usize| Event::Start {
        svrngs: svrngs(&n.to_string()),
        dir: "d".repeat(100),
    };
    let line = |n| {
        serde_json::to_string(&Kept {
            at: Some(1),
            event: &start(n),
        })
        .unwrap()
            + "\n"
    };
    let before = MOST as usize / line(0).len();
    let full: String = (0..before).map(|_| line(0)).collect();
    std::fs::write(dir.join(FILE), full).unwrap();
    let all = std::sync::Barrier::new(8);
    std::thread::scope(|s| {
        for t in 0..8 {
            let all = &all;
            s.spawn(move || {
                all.wait();
                (0..50).for_each(|n| keep(dir, &start(1000 + 50 * t + n)));
            });
        }
    });
    assert_eq!(read(dir).len(), before + 400);
    let old = std::fs::read_to_string(dir.join(OLD)).unwrap();
    assert!(old.starts_with(&line(0)) && old.lines().count() >= before);
}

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
    let kept = read(dir).0.into_iter();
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
    let kept = read(root.path()).0;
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
    let (kept, unread) = read(root.path());
    assert_eq!(unread, 0);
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
    let (kept, unread) = read(dir);
    assert_eq!((kept.len(), unread), (before + 400, 0));
    let old = std::fs::read_to_string(dir.join(OLD)).unwrap();
    assert!(old.starts_with(&line(0)) && old.lines().count() >= before);
}

/// **`GET /v1/events?lend=` is what is kept of that lend, oldest first,
/// with every start**, which dates the releases that ran: a friend's lend
/// by its name too, and one kept with no name by its label; with no
/// `lend`, all of it; and a line that is no event is counted, never
/// passed over unsaid. Planted, each watched failing: the filter left off
/// (the other lend's verdict answered too); the label left out of it (the
/// nameless friend's lend not found).
#[tokio::test]
async fn the_events_of_one_lend_are_asked_by_its_name() {
    use tower::ServiceExt;
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    keep(
        dir,
        &Event::Start {
            svrngs: svrngs("1.18.0 (fa31ef2d)"),
            dir: "d".into(),
        },
    );
    let held = Opens::Held(Hold::Unapproved);
    keep(
        dir,
        &Event::Verdict {
            lend: shelf(),
            state: held,
        },
    );
    let other = LendName::parse("model").unwrap();
    keep(
        dir,
        &Event::Verdict {
            lend: other,
            state: Opens::Open,
        },
    );
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(dir.join(FILE))
        .unwrap();
    file.write_all(b"{\"at\":1,\"event\":\"verd\n").unwrap();
    keep(
        dir,
        &Event::Verdict {
            lend: shelf(),
            state: Opens::Open,
        },
    );
    let borrowed = |lend, label: &str| Event::Borrowed {
        lender: None,
        key: "k1".into(),
        lend,
        label: label.into(),
        state: Got::Opened,
    };
    keep(dir, &borrowed(Some(shelf()), "l1abc"));
    keep(dir, &borrowed(None, "l1xyz"));
    let ask = |uri: &str| {
        let req = axum::http::Request::get(uri)
            .body(axum::body::Body::empty())
            .unwrap();
        router(dir.to_path_buf()).oneshot(req)
    };
    let answer = ask("/v1/events?lend=jellyfin").await.unwrap();
    let body = axum::body::to_bytes(answer.into_body(), usize::MAX)
        .await
        .unwrap();
    let told: serde_json::Value = serde_json::from_slice(&body).unwrap();
    println!("{}", serde_json::to_string_pretty(&told).unwrap());
    let events = told["events"].as_array().unwrap();
    let named: Vec<_> = (events.iter())
        .map(|e| (e["event"].as_str(), e["lend"].as_str()))
        .collect();
    let jellyfin = (Some("verdict"), Some("jellyfin"));
    let friend_s = (Some("borrowed"), Some("jellyfin"));
    assert_eq!(named, [(Some("start"), None), jellyfin, jellyfin, friend_s]);
    assert_eq!(
        events[1]["state"],
        serde_json::json!({ "held": "unapproved" })
    );
    assert_eq!(told["unread"], 1);
    let all = ask("/v1/events").await.unwrap();
    let body = axum::body::to_bytes(all.into_body(), usize::MAX)
        .await
        .unwrap();
    let all: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(all["events"].as_array().unwrap().len(), 6);
    let nameless = ask("/v1/events?lend=l1xyz").await.unwrap();
    let body = axum::body::to_bytes(nameless.into_body(), usize::MAX)
        .await
        .unwrap();
    let nameless: serde_json::Value = serde_json::from_slice(&body).unwrap();
    let nameless = &nameless["events"].as_array().unwrap()[1];
    assert_eq!(nameless["label"], "l1xyz", "{nameless}");
}

#![allow(clippy::disallowed_methods, reason = "a test dials what it runs")]
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The door's rules, one at a time; `tests/door/` runs them through the
//! door between two nodes.

use super::*;
use crate::lend::Raw;
use eudoxia_community::binding;

fn map(pairs: &[(&str, &str)]) -> HeaderMap {
    let mut h = HeaderMap::new();
    for (n, v) in pairs {
        h.append(
            HeaderName::try_from(*n).unwrap(),
            HeaderValue::try_from(*v).unwrap(),
        );
    }
    h
}

fn identity() -> Identity {
    vec![
        (
            HeaderName::from_static(PERSON_HEADER),
            HeaderValue::from_static("bo"),
        ),
        (
            HeaderName::from_static(KEY_HEADER),
            HeaderValue::from_static("0b0b"),
        ),
        (
            HeaderName::from_static(USER_HEADER),
            HeaderValue::from_static("bo-0b0b"),
        ),
        (
            HeaderName::from_static(DEVICE_HEADER),
            HeaderValue::from_static("0b0c"),
        ),
    ]
}

fn values<'a>(h: &'a HeaderMap, name: &str) -> Vec<&'a str> {
    h.get_all(name)
        .iter()
        .map(|v| v.to_str().unwrap())
        .collect()
}

/// Upstream's `compare_name`: three spellings (iroh_identity_forward.rs:653-662) compare as the declared name; hyper
/// refuses two first (`tests/door/`).
#[test]
fn a_name_compares_case_padding_and_control_byte_blind() {
    for spelling in ["AUTHORIZATION", "  authorization  ", "Authoriz\u{7f}ation"] {
        assert_eq!(compare_name(spelling), "authorization", "{spelling:?}");
    }
}

/// Everything under the prefix goes, the door's own pair left; a secret's name displaces the client's copy. Failing
/// input: a client `x-svrngs-person`.
#[test]
fn the_client_s_identity_and_secret_names_are_displaced() {
    let mut h = map(&[
        ("x-svrngs-person", "forged"),
        ("X-SVRNGS-KEY", "forged"),
        ("x-svrngs-user", "ana"),
        ("x-svrngs-anything", "nope"),
        ("authorization", "the-viewers"),
        ("range", "bytes=0-9"),
        ("cookie", "c"),
    ]);
    let secret = [(
        HeaderName::from_static("authorization"),
        HeaderValue::from_static("the-holders"),
    )];
    let displaced = rewrite_headers(&mut h, identity(), &secret);
    assert_eq!(displaced, 5);
    assert_eq!(values(&h, PERSON_HEADER), ["bo"]);
    assert_eq!(values(&h, KEY_HEADER), ["0b0b"]);
    assert_eq!(values(&h, USER_HEADER), ["bo-0b0b"]);
    assert!(values(&h, "x-svrngs-anything").is_empty());
    assert_eq!(values(&h, "authorization"), ["the-holders"]);
    assert_eq!(values(&h, "range"), ["bytes=0-9"]);
    assert_eq!(values(&h, "cookie"), ["c"]);
}

/// Two keys are two accounts though their people share a name; an app's own `ana` is neither (moved from the Jellyfin
/// middleware's `viewer.rs`).
#[test]
fn each_key_names_an_account_of_its_own() {
    let name = |raw: &str, key: &str| user_name(&Person::parse(raw).unwrap(), key);
    let (a, b) = (name("Ana", &"ab".repeat(32)), name("Ana", &"cd".repeat(32)));
    assert_eq!(a, "Ana-abababababababab");
    assert_ne!(a, b);
    assert_ne!(name("ana", &"ab".repeat(32)), "ana");
    assert_eq!(
        name("Ana/<Ben>_%", &"ab".repeat(32)),
        "AnaBen-abababababababab"
    );
    assert_eq!(
        name("Zoë O'Neil.2", &"ab".repeat(32)),
        "ZoONeil.2-abababababababab"
    );
    assert_eq!(
        name("イチロー", &"ab".repeat(32)),
        "person-abababababababab"
    );
}

/// Hop-by-hop headers stop at the door, with any `Connection` names.
#[test]
fn hop_by_hop_headers_stop_at_the_door() {
    let mut h = map(&[
        ("connection", "keep-alive, x-private"),
        ("keep-alive", "timeout=5"),
        ("x-private", "1"),
        ("upgrade", "websocket"),
        ("if-range", "\"etag\""),
    ]);
    assert_eq!(strip_hop_by_hop(&mut h), 4);
    assert_eq!(values(&h, "if-range"), ["\"etag\""]);
}

/// A response header holding the secret is dropped; the rest pass.
#[test]
fn a_response_header_echoing_the_secret_is_dropped() {
    let mut h = map(&[
        ("x-echo", "seen MediaBrowser Token=\"k\" here"),
        ("content-range", "bytes 0-9/10"),
    ]);
    let secret = [(
        HeaderName::from_static("authorization"),
        HeaderValue::from_static("MediaBrowser Token=\"k\""),
    )];
    assert_eq!(drop_echoed_secret(&mut h, &secret), ["x-echo"]);
    assert_eq!(values(&h, "content-range"), ["bytes 0-9/10"]);
}

#[test]
fn a_path_that_can_step_out_is_seen() {
    for bad in [
        "/lend/a/../b",
        "/lend/a/%2e%2e/b",
        "/lend/a/x%2Fy",
        "/lend/%2E/",
    ] {
        assert!(can_step_out(bad), "{bad}");
    }
    assert!(!can_step_out("/lend/a/b..c/d"));
}

#[test]
fn the_first_segment_names_the_lend_and_the_rest_is_the_service_s() {
    assert_eq!(
        split_lend("/lend/shelf/web/index.html"),
        Some(("shelf", "/web/index.html".into()))
    );
    assert_eq!(split_lend("/lend/shelf"), Some(("shelf", "/".into())));
    assert_eq!(split_lend("/lend/shelf/"), Some(("shelf", "/".into())));
    assert_eq!(split_lend("/other"), None);
}

/// A clock before 1970 is no time, never 0 (#203): as 0, every lapsed pass opened a lend. Planted: `unix_secs` reading
/// it as 0.
#[test]
fn a_clock_before_1970_is_no_time() {
    let before = std::time::UNIX_EPOCH - Duration::from_secs(1);
    assert_eq!(unix_secs(before), None);
    assert_eq!(
        unix_secs(std::time::UNIX_EPOCH + Duration::from_secs(7)),
        Some(7)
    );
}

/// A kept local count survives the writer's restart, an unanswered request apart from an empty ledger. Planted: the
/// body's bytes left off the count.
#[tokio::test]
async fn shared_http_usage_is_kept_across_restarts() {
    let dir = tempfile::tempdir().unwrap();
    let (first, ended) = usage::Usage::spawn(Some(dir.path().to_path_buf()));
    let ask = asked_of_you(&feed::Feed::new(first.clone()), "model").begun();
    ask.asked.fetch_add(7, Ordering::Relaxed);
    ask.answered.store(11, Ordering::Relaxed);
    drop(ask);
    let before = first.read().await.unwrap();
    let row = &before.lends["model"];
    assert_eq!(
        (row.requests, row.errors, row.in_bytes, row.out_bytes),
        (1, 1, 7, 11)
    );
    assert!(before.since > 0);
    drop((first, ended));
    let (again, _ended) = usage::Usage::spawn(Some(dir.path().to_path_buf()));
    let after = again.read().await.unwrap();
    let row = &after.lends["model"];
    assert_eq!(
        (row.requests, row.errors, row.in_bytes, row.out_bytes),
        (1, 1, 7, 11)
    );
    assert_eq!(after.since, before.since);
    let other = tempfile::tempdir().unwrap();
    std::fs::create_dir(other.path().join("usage.sqlite")).unwrap();
    let (unreadable, _ended) = usage::Usage::spawn(Some(other.path().to_path_buf()));
    assert!(unreadable.read().await.is_err(), "a directory is no ledger");
}

/// An ask is an error in the kept count unless answered under 400, svrngs's own 502 included. Planted: the line at 500;
/// an ask cut counted as none.
#[tokio::test]
async fn an_ask_is_an_error_in_the_count_unless_answered_under_400() {
    let (usage, _ended) = usage::Usage::spawn(None);
    let answered = |status| Some(feed::Outcome::Answered { status });
    let ended = [
        (None, 1),
        (answered(200), 0),
        (answered(399), 0),
        (answered(400), 1),
        (answered(502), 1),
    ];
    let feed = feed::Feed::new(usage.clone());
    for (n, (outcome, error)) in ended.into_iter().enumerate() {
        let mut ask = asked_of_you(&feed, &format!("lend-{n}")).begun();
        ask.outcome = outcome.unwrap_or(ask.outcome);
        drop(ask);
        let read = usage.read().await.unwrap();
        let row = &read.lends[&format!("lend-{n}")];
        assert_eq!((row.requests, row.errors), (1, error), "{outcome:?}");
    }
}

/// An ask of `lend` by another computer, of nobody the door knows, not yet
/// begun.
fn asked_of_you(feed: &feed::Feed, lend: &str) -> feed::Ask {
    feed.ask(feed::Direction::AskedOfYou, None, lend.into(), None)
}

/// The feed's next line to a listener, as JSON; a hang is the test
/// runner's to end, never a time here.
async fn line(heard: &mut Body) -> serde_json::Value {
    let frame = heard.frame().await.expect("the feed is open").unwrap();
    let line = frame.into_data().unwrap();
    assert_eq!(line.last(), Some(&b'\n'), "a line each");
    serde_json::from_slice(&line).unwrap()
}

/// The kept totals count only asks the door carried for another computer, not refusals or sent asks. Planted: an
/// unbegun ask counted; a sent ask counted.
#[tokio::test]
async fn the_totals_count_only_asks_the_door_carried_for_another_computer() {
    let (usage, _ended) = usage::Usage::spawn(None);
    let feed = feed::Feed::new(usage.clone());
    let mut carried = asked_of_you(&feed, "model").begun();
    carried.outcome = feed::Outcome::Answered { status: 200 };
    drop(carried);
    let mut refused = asked_of_you(&feed, "model");
    refused.outcome = feed::Outcome::Refused {
        refusal: Kind::Full,
    };
    drop(refused);
    drop(
        feed.ask(feed::Direction::YouAsked, None, "model".into(), None)
            .begun(),
    );
    let read = usage.read().await.unwrap();
    let row = &read.lends["model"];
    assert_eq!((row.requests, row.errors, read.lends.len()), (1, 0, 1));
}

/// An event says who, which lend, when, how much and how it ended, never what. Planted: a path field; a refusal by its
/// `Debug` name; in/out unturned.
#[tokio::test]
async fn an_event_says_who_which_lend_and_how_it_ended_and_never_what() {
    let (usage, _ended) = usage::Usage::spawn(None);
    let feed = feed::Feed::new(usage);
    let mut heard = feed::heard(State(feed.clone())).await.into_body();
    let key = PersonKey("k1".into());
    let ana = (String::from("House"), Person::parse("Ana").unwrap(), key);
    let mut ask = (feed.ask(feed::Direction::AskedOfYou, Some(ana), "trees".into(), None)).begun();
    ask.outcome = feed::Outcome::Answered { status: 200 };
    ask.asked.store(412, Ordering::Relaxed);
    ask.answered.store(1_203_441, Ordering::Relaxed);
    drop(ask);
    let (began, ended) = (line(&mut heard).await, line(&mut heard).await);
    let at = began["at"].as_str().unwrap();
    let read = chrono::DateTime::parse_from_rfc3339(at).expect("RFC 3339");
    assert!(
        at.ends_with('Z') && at.len() == "2026-12-03T19:04:05.123Z".len(),
        "{at}"
    );
    assert_eq!(
        read.timestamp_subsec_millis(),
        at[20..23].parse::<u32>().unwrap()
    );
    assert_eq!(
        began,
        serde_json::json!({ "id": 0, "at": at, "direction": "asked-of-you", "person": { "name": "Ana", "key": "k1" },
            "group": "House", "lend": "trees", "state": "began", "path": "unknown" })
    );
    let ms = ended["ms"].as_u64().expect("how long, in milliseconds");
    assert_eq!(
        ended,
        serde_json::json!({ "id": 0, "at": at, "direction": "asked-of-you", "person": { "name": "Ana", "key": "k1" },
            "group": "House", "lend": "trees", "state": "ended", "outcome": "answered", "status": 200,
            "in": 412, "out": 1_203_441, "ms": ms, "path": "unknown" })
    );
    // How each other ask ends: its one detail, and nothing more.
    let why = "asleep";
    let ends = [
        (
            feed::Outcome::Refused {
                refusal: Kind::Full,
            },
            Some(("refusal", "full")),
        ),
        (feed::Outcome::Cut, None),
        (feed::Outcome::Unreached { why }, Some(("why", "asleep"))),
    ];
    for (n, (outcome, detail)) in (1..).zip(ends) {
        let mut ask = feed
            .ask(feed::Direction::YouAsked, None, "trees".into(), None)
            .begun();
        ask.outcome = outcome;
        ask.asked.store(3, Ordering::Relaxed);
        ask.answered.store(5, Ordering::Relaxed);
        drop(ask);
        let (began, ended) = (line(&mut heard).await, line(&mut heard).await);
        assert_eq!(
            began,
            serde_json::json!({ "id": n, "at": began["at"], "direction": "you-asked", "person": null,
                "lend": "trees", "state": "began", "path": "unknown" })
        );
        let mut said = serde_json::json!({ "id": n, "at": began["at"], "direction": "you-asked", "person": null,
            "lend": "trees", "state": "ended", "outcome": outcome_name(&outcome), "in": 5, "out": 3,
            "ms": ended["ms"], "path": "unknown" });
        if let Some((name, value)) = detail {
            said[name] = value.into();
        }
        assert_eq!(ended, said, "{outcome:?}");
    }
    let mut refused = asked_of_you(&feed, "trees");
    refused.outcome = feed::Outcome::Refused {
        refusal: Kind::Unlent,
    };
    drop(refused);
    let once = line(&mut heard).await;
    assert_eq!(
        once,
        serde_json::json!({ "id": 4, "at": once["at"], "direction": "asked-of-you", "person": null, "lend": "trees",
            "state": "ended", "outcome": "refused", "refusal": "unlent", "in": 0, "out": 0, "ms": 0, "path": "unknown" })
    );
}

/// A refusal kind reads back from its one spelling only (`lend_refusals!`). Planted: two kinds given one word; a
/// non-kind read as `Away`; any case read.
#[test]
fn a_refusal_s_kind_is_read_back_from_its_one_spelling_and_no_other_word() {
    for kind in Kind::ALL {
        let read = Kind::read(kind.as_str().as_bytes());
        assert_eq!(read.map(Kind::as_str), Some(kind.as_str()));
        assert_eq!(read.map(|k| format!("{k:?}")), Some(format!("{kind:?}")));
    }
    let spelt: std::collections::BTreeSet<&str> =
        Kind::ALL.iter().map(|kind| kind.as_str()).collect();
    assert_eq!(
        spelt.len(),
        Kind::ALL.len(),
        "each kind's own word: {spelt:?}"
    );
    assert!(
        spelt.contains("using") && spelt.contains("away"),
        "{spelt:?}"
    );
    for word in ["", "Using", "using ", "busy", "full-up"] {
        let read = Kind::read(word.as_bytes());
        assert!(read.is_none(), "{word:?} is no kind, read as {read:?}");
    }
}

/// An outcome's name on the wire, said here apart from the code that
/// spells it.
/// Planted: `unready` without the approval; `Page` keeping no first time.
#[tokio::test]
async fn a_page_s_503_is_said_since_it_began_under_the_approval_it_was_seen_under() {
    let (using, _ended) = Using::spawn(None);
    let approval = |socket: u64| -> lend::Approved {
        let approved =
            serde_json::json!({ "sockets": [socket], "processes": [[1, 1]], "at": "127.0.0.1" });
        serde_json::from_value(approved).unwrap()
    };
    let (seen, anew) = (approval(1), approval(2));
    let shelf = || LendName::parse("shelf").unwrap();
    let page = |said| drop(using.0.send(Use::Page(shelf(), said)));
    let since = |approved: Option<&lend::Approved>| using.unready(shelf(), approved.cloned());
    assert_eq!(since(Some(&seen)).await, None, "never opened");
    page(Some(seen.clone()));
    let began = since(Some(&seen)).await;
    assert!(began.is_some());
    tokio::time::sleep(Duration::from_millis(1100)).await;
    page(Some(seen.clone()));
    assert_eq!(
        since(Some(&seen)).await,
        began,
        "said again, the same since"
    );
    assert_eq!(since(Some(&anew)).await, None, "approved anew");
    assert_eq!(since(None).await, None, "no approval is no 503");
    page(None);
    assert_eq!(since(Some(&seen)).await, None, "it answered");
}

fn outcome_name(outcome: &feed::Outcome) -> &'static str {
    match outcome {
        feed::Outcome::Answered { .. } => "answered",
        feed::Outcome::Refused { .. } => "refused",
        feed::Outcome::Cut => "cut",
        feed::Outcome::Unreached { .. } => "unreached",
    }
}

/// A listener that falls behind is told how many events it missed, never a silent gap, and hears on from the oldest
/// kept. Planted: the count swallowed.
#[tokio::test]
async fn a_listener_that_fell_behind_is_told_how_many_events_it_missed() {
    let (usage, _ended) = usage::Usage::spawn(None);
    let feed = feed::Feed::new(usage);
    let mut heard = feed::heard(State(feed.clone())).await.into_body();
    for _ in 0..feed::KEPT + 14 {
        drop(asked_of_you(&feed, "trees"));
    }
    assert_eq!(line(&mut heard).await, serde_json::json!({ "missed": 14 }));
    assert_eq!(line(&mut heard).await["id"], 14);
}

/// A kept count stops touching its file once its end drops, as the node drops it; a thread outliving the node wrote
/// mid-copy (verbs/leave.rs).
#[test]
fn a_kept_count_ends_with_its_end() {
    const ASKED: u64 = 500;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("usage.sqlite");
    let (usage, ended) = usage::Usage::spawn(Some(dir.path().to_path_buf()));
    // A request is counted as an ask begins ([`feed::Ask::begun`]), the count's one feed; each ask is held past the
    // end, so only its beginning is asked.
    let feed = feed::Feed::new(usage);
    let begun = |_| asked_of_you(&feed, "model").begun();
    let asks: Vec<feed::Ask> = (0..ASKED).map(begun).collect();
    drop(ended);
    let requests = || -> u64 {
        let db = rusqlite::Connection::open(&file).unwrap();
        db.query_row("SELECT requests FROM usage WHERE lend = 'model'", [], |r| {
            r.get(0)
        })
        .unwrap()
    };
    assert_eq!(
        requests(),
        ASKED,
        "every count asked before its end is written by then"
    );
    let held: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert_eq!(
        held,
        ["usage.sqlite"],
        "its file closed, no journal beside it"
    );
    drop((begun(ASKED), asks));
    assert_eq!(
        requests(),
        ASKED,
        "a count asked after its end writes nothing"
    );
}

/// A lend's service is told the browser's scheme: http where svrngs serves the lend (`*.localhost`, room addresses),
/// https at a page host. Red: dd7721c7.
#[test]
fn the_scheme_told_is_the_one_the_browser_used() {
    for (host, scheme) in [
        ("umfrj1nx.localhost:6473", "http"),
        ("192.168.1.20:7123", "http"),
        ("[fd12:3456::20]:7123", "http"),
        ("umfrj1nx.svrnme.sh", "https"),
        ("umfrj1nx.group.example:8443", "https"),
    ] {
        assert_eq!(scheme_of(host), scheme, "{host}");
    }
}

/// On port 80 a service's own address names no port, so a redirect on `http://localhost/` stays on the lend. Planted:
/// `own_address` naming `:80`.
#[test]
fn port_80_names_no_port() {
    let port = |n| NonZeroU16::new(n).unwrap();
    assert_eq!(own_address(port(80)), "localhost");
    assert_eq!(own_address(port(8096)), "localhost:8096");
    let path = |url, at: u16| LendPath::parse(url, port(at), None).map(|p| p.location([]));
    assert_eq!(
        path("http://localhost/session/new", 80).unwrap(),
        "/session/new"
    );
    assert_eq!(path("http://127.0.0.1:80/x", 80).unwrap(), "/x");
    assert!(path("http://localhost.evil.example/x", 80).is_err());
    assert!(path("http://localhost/x", 8096).is_err());
}

/// The rule of [`admit`] row by row (CAPABILITY_CONNECTIONS_PLAN.md §2; CONTRACTS.md §6.7). Planted: `sends` in `admit`
/// true for any app.
#[test]
fn admit_is_the_rule_for_every_request_naming_another_app() {
    use Asked::{Read, Send, Write};
    let own = Label::of(&[1; 32], "shelf");
    let other = Label::of(&[2; 32], "picks");
    let carried = Label::carried("Taste", "the-group-s-id-0123");
    let refused = Err(rules::Refusal::ReadOnly);
    // The lender's door decides under its own key: a real one.
    let node = ed25519_dalek::SigningKey::from_bytes(&[7; 32])
        .verifying_key()
        .to_bytes();
    for (app, asked, readers, holder, want) in [
        (None, Write, false, false, Ok(Admit::Own)),
        (None, Write, true, false, Ok(Admit::Own)),
        (None, Read, true, false, Ok(Admit::Own)),
        (Some(&own), Write, true, false, Ok(Admit::Own)),
        (Some(&own), Read, false, false, Ok(Admit::Own)),
        (Some(&other), Read, true, false, Ok(Admit::Readers)),
        (Some(&other), Read, false, false, Ok(Admit::Bare)),
        (Some(&other), Write, true, false, refused),
        (Some(&other), Write, false, false, refused),
        (Some(&carried), Send, true, false, Ok(Admit::Readers)),
        (Some(&carried), Send, false, false, Ok(Admit::Bare)),
        (Some(&carried), Write, true, false, refused),
        (Some(&carried), Send, true, true, refused),
        (Some(&carried), Read, true, true, Ok(Admit::Readers)),
        (Some(&other), Send, true, false, refused),
        (Some(&other), Send, false, true, refused),
    ] {
        assert_eq!(
            {
                let carried = app.is_some_and(|a| matches!(a.whose(), Whose::Carried));
                let app = app.map(Label::as_str);
                rules::admit(&node, own.as_str(), app, asked, (readers, holder, carried))
            },
            want,
            "{app:?} {asked:?} {readers} {holder}"
        );
    }
}

// The door's decisions once judged only via two nodes, here on explicit inputs; what only a crossing shows stays in
// `tests/door/` (docs/seams.tsv).

fn key(seed: u8) -> crate::SigningKey {
    crate::SigningKey::from_bytes(&[seed; 32])
}

fn actor(seed: u8) -> String {
    crate::actor_of(&key(seed))
}

/// A lend on a port, lent to `groups`, as a declaration reads.
fn port_lend(name: &str, groups: &[&str]) -> Lend {
    Lend {
        name: LendName::parse(name).unwrap(),
        source: Source::Port(NonZeroU16::new(8096).unwrap()),
        kind: lend::Program::parse("k").unwrap(),
        terms: crate::lend::Terms {
            since: None,
            for_programs: false,
            display: None,
            tells_origin: false,
            audience: lend::Audience::Selected(groups.iter().map(|g| g.to_string()).collect()),
            keys: Vec::new(),
            limit: NonZeroU16::new(3),
            refused: Vec::new(),
            upload: None,
            allowances: Vec::new(),
            declares: Default::default(),
            conditions: Vec::new(),
            ends: None,
            governed: None,
            reads: Vec::new(),
            sign_in_with_svrngs: None,
            asks: None,
            sends: Vec::new(),
            drops: Vec::new(),
            approved: None,
            keep: None,
            follows: None,
            links: None,
            source: None,
            part_of: None,
            usual: None,
            revision: None,
        },
    }
}

/// The groups a computer whose key is `me` holds, each seeded with its
/// people and their keys, on a rail of its own in a tempdir.
type People<'a> = &'a [(&'a str, &'a [u8])];

fn held(me: u8, groups: &[(&str, People)]) -> (tempfile::TempDir, RingRail) {
    let dir = tempfile::tempdir().unwrap();
    let rail = RingRail::new(dir.path(), Arc::new(key(me)));
    for (group, people) in groups {
        let people = people.iter().map(|(p, keys)| {
            let keys = keys.iter().map(|k| actor(*k)).collect();
            (Person::parse(p).unwrap(), keys)
        });
        rail.set_seed(group, &crate::Roster::new(people.collect()))
            .unwrap();
    }
    (dir, rail)
}

/// `said` written to `group` by the rail's own key: its first line's id and
/// time.
fn wrote<C: svrngs_core::Command>(rail: &RingRail, group: &str, said: &C) -> (crate::OpId, i64)
where
    C::Refusal: std::fmt::Debug,
{
    let recorded = rail.commit(group, said).unwrap().unwrap();
    let line = &recorded.lines()[0];
    (line.id.clone(), line.ts_unix)
}

/// svrngs's own answer as the door marks it: its status, its kind and its
/// words.
fn said(r: &Response) -> (u16, Option<&str>, Option<&str>) {
    let kind = r.headers().get(REFUSED_HEADER).map(|v| v.to_str().unwrap());
    let words = r.extensions().get::<Words>().map(|w| w.0.as_str());
    (r.status().as_u16(), kind, words)
}

/// A client's forged door headers and the names of credentials the door fills never reach the service. Planted:
/// `rewrite_headers` stripping none.
#[test]
fn a_client_s_forged_door_headers_and_credential_names_never_reach_the_service() {
    let mut h = map(&[
        ("x-svrngs-app", "forged"),
        ("x-svrngs-group", "yard"),
        ("x-svrngs-pass", "a-pass"),
        ("x-svrngs-link", "a-link"),
        ("x-api-key", "the-page-s-own"),
        ("AUTHORIZATION", "viewer-upper"),
    ]);
    let readers = [(
        HeaderName::from_static("x-api-key"),
        HeaderValue::from_static("immich-api-key-for-apps"),
    )];
    assert_eq!(rewrite_headers(&mut h, identity(), &readers), 5);
    for gone in [
        "x-svrngs-app",
        "x-svrngs-group",
        "x-svrngs-pass",
        "x-svrngs-link",
    ] {
        assert!(values(&h, gone).is_empty(), "{gone}");
    }
    assert_eq!(values(&h, "x-api-key"), ["immich-api-key-for-apps"]);
    assert_eq!(
        values(&h, "authorization"),
        ["viewer-upper"],
        "no secret declares it"
    );
    let secret = [(
        HeaderName::from_static("authorization"),
        HeaderValue::from_static(r#"MediaBrowser Token="a-key-1234""#),
    )];
    rewrite_headers(&mut h, identity(), &secret);
    assert_eq!(
        values(&h, "authorization"),
        [r#"MediaBrowser Token="a-key-1234""#],
        "the lend's credential displaces the client's, verbatim"
    );
}

/// A GET naming a protocol asks a switch, read as a write, only with `Connection: Upgrade`. Planted: `upgrade_of`
/// ignoring `Connection`.
#[test]
fn only_a_connection_naming_upgrade_asks_to_switch_protocols() {
    let mut bare = map(&[("upgrade", "websocket")]);
    assert_eq!(upgrade_of(&bare), None);
    strip_hop_by_hop(&mut bare);
    assert!(values(&bare, "upgrade").is_empty());
    let asked = map(&[("connection", "Upgrade, close"), ("upgrade", "websocket")]);
    assert_eq!(upgrade_of(&asked).unwrap(), "websocket");
}

/// A lend's secret is read from its store at each ask and sent verbatim, quotes and inner space kept. Planted:
/// `secret_headers` trimming quotes.
#[test]
fn a_secret_is_read_from_its_store_at_each_ask_and_sent_verbatim() {
    let dir = tempfile::tempdir().unwrap();
    let picky = LendName::parse("picky").unwrap();
    assert!(secret_headers(dir.path(), &picky).is_empty());
    crate::declared::write_declared_in(dir.path(), "X-Emby-Token", "the-holders-key").unwrap();
    let sent = secret_headers(dir.path(), &picky);
    assert_eq!(sent.len(), 1);
    assert_eq!(
        (sent[0].0.as_str(), sent[0].1.as_bytes()),
        ("x-emby-token", &b"the-holders-key"[..])
    );
    let quoted = r#"MediaBrowser Token="a-key-1234""#;
    crate::declared::write_declared_in(dir.path(), "authorization", quoted).unwrap();
    let sent = secret_headers(dir.path(), &picky);
    let auth = sent.iter().find(|(n, _)| n == "authorization").unwrap();
    assert_eq!(auth.1.as_bytes(), quoted.as_bytes());
}

/// Each answer svrngs makes in a lend's place is marked its own, by kind, in header and body (tests/door at 5e20d0b3).
/// Planted: `said` setting no header.
#[tokio::test]
async fn svrngs_s_own_answers_are_marked_by_kind_in_header_and_body() {
    for (answer, status, kind) in [
        (refuse(Kind::Unlent, "nothing"), 404, "unlent"),
        (refuse(Kind::Kept, "kept back"), 403, "kept"),
        (refuse(Kind::Path, "steps out"), 400, "path"),
        (refuse(Kind::Away, "asleep"), 502, "away"),
        (refuse(Kind::Closed, "not yours"), 403, "closed"),
        (refuse(Kind::Fault, "unreadable"), 500, "fault"),
        (gone(), 403, "removed"),
    ] {
        assert_eq!(said(&answer).0, status, "{kind}");
        assert_eq!(said(&answer).1, Some(kind));
        if kind == "removed" {
            assert!(said(&answer)
                .2
                .unwrap()
                .starts_with("You are no longer in this group"));
        }
        let body = axum::body::to_bytes(answer.into_body(), usize::MAX)
            .await
            .unwrap();
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["kind"], kind, "{body}");
    }
}

/// Only a lend that signs in with svrngs is told the browser's origin; a client-typed value is displaced. Planted:
/// `tell_origin` telling every lend.
#[test]
fn only_a_lend_that_signs_in_is_told_the_browser_s_origin() {
    for (host, signs_in, told) in [
        ("umfrj1nx.localhost:6473", true, Some("http")),
        ("umfrj1nx.svrngs.example", true, Some("https")),
        ("192.168.1.20:7123", true, Some("http")),
        ("umfrj1nx.localhost:6473", false, None),
    ] {
        let mut h = map(&[
            ("host", host),
            ("x-forwarded-host", "evil.example"),
            ("x-forwarded-proto", "https"),
        ]);
        tell_origin(&mut h, signs_in);
        let want_host: Vec<&str> = told.map(|_| host).into_iter().collect();
        assert_eq!(
            values(&h, "x-forwarded-host"),
            want_host,
            "{host} {signs_in}"
        );
        let want_proto: Vec<&str> = told.into_iter().collect();
        assert_eq!(
            values(&h, "x-forwarded-proto"),
            want_proto,
            "{host} {signs_in}"
        );
    }
}

/// A request from the lend's own pages is told the service's own address as `Origin`; others left as sent. Planted:
/// `own_origin` comparing host and port.
#[test]
fn the_lend_s_own_origin_is_told_as_the_service_s_own_address() {
    let lend = port_lend("shelf", &["house"]);
    let label = Label::of(&[1; 32], "shelf");
    let port = |n| NonZeroU16::new(n).unwrap();
    for (origin, at, told) in [
        (
            format!("http://{label}.localhost:6473"),
            8096,
            "http://localhost:8096".to_string(),
        ),
        (
            format!("https://{label}.svrngs.example"),
            80,
            "http://localhost".to_string(),
        ),
        (
            "http://picks.localhost:6473".into(),
            8096,
            "http://picks.localhost:6473".into(),
        ),
    ] {
        let mut h = map(&[("origin", &origin)]);
        own_origin(&mut h, &label, (&lend, port(at)));
        assert_eq!(values(&h, "origin"), [told.as_str()], "{origin}");
    }
}

/// A service's redirect to its own address becomes a path on the lend; `//` or `/\` after it is another host's, left as
/// sent. Planted: no such check.
#[test]
fn a_redirect_off_the_lend_s_origin_is_never_made_a_path() {
    let port = NonZeroU16::new(8096).unwrap();
    let path = |url: &str| LendPath::parse(url, port, None).map(|p| p.location([]));
    assert_eq!(
        path("http://localhost:8096/landed?x=1").unwrap(),
        "/landed?x=1"
    );
    for off in ["//evil.example/cb", "/\\evil.example/cb"] {
        let sent = format!("http://localhost:8096{off}");
        assert_eq!(
            path(&sent).err(),
            Some("would send you to another address"),
            "{sent}"
        );
    }
}

/// The mixed-version fence on what is lent: an ask unmarked, older, or unreadable is not scope-aware; 5 and later are.
/// Planted: 4 read as aware.
#[test]
fn a_list_ask_is_scope_aware_only_marked_at_5_or_later() {
    for (marker, aware) in [
        (None, false),
        (Some("4"), false),
        (Some("five"), false),
        (Some("5"), true),
        (Some("6"), true),
    ] {
        let mut h = HeaderMap::new();
        if let Some(m) = marker {
            h.insert(crate::version::SCOPE_HEADER, HeaderValue::from_static(m));
        }
        assert_eq!(scope_aware(&h), aware, "{marker:?}");
    }
}

/// Past the others' limit while its lender keeps a place, the count agrees with its number (LENDER_HOLD §3.6). Planted:
/// "1 others".
#[test]
fn past_the_others_limit_the_lenders_place_is_said_in_agreement() {
    let shelf = port_lend("shelf", &["house"]);
    let limit = |n| NonZeroU16::new(n).unwrap();
    assert_eq!(
        busy_words(&shelf, 1, limit(1), Some("ada")),
        "shelf is lent to 2 people at once. ada is using one place and 1 other person the rest: try again when one stops."
    );
    let two = busy_words(&shelf, 2, limit(2), Some("ada"));
    assert!(
        two.contains("ada is using one place and 2 others the rest"),
        "{two}"
    );
}

/// A newcomer past the limit is told why, how many, and that the number is the lender's choice, in a 503 marked `full`.
/// Planted: "people" said of one.
#[tokio::test]
async fn a_newcomer_past_the_limit_is_told_the_number_and_whose_it_is() {
    let shelf = port_lend("shelf", &["house"]);
    let limit = |n| NonZeroU16::new(n).unwrap();
    let words = busy_words(&shelf, 3, limit(3), None);
    assert!(
        words.starts_with("shelf is lent to 3 people at once, and 3 are using it now"),
        "{words}"
    );
    assert!(words.ends_with(
        "That number is the choice of the person who lends it, and they can change it."
    ));
    let one = busy_words(&shelf, 1, limit(1), None);
    assert!(
        one.starts_with("shelf is lent to 1 person at once, and 1 is using it now"),
        "{one}"
    );
    let answer = busy(&shelf, 3, limit(3), None);
    assert_eq!(said(&answer).0, 503);
    assert_eq!(said(&answer).1, Some("full"));
    let body = axum::body::to_bytes(answer.into_body(), usize::MAX)
        .await
        .unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        (body["using"].as_u64(), body["limit"].as_u64()),
        (Some(3), Some(3))
    );
}

/// A guest is told as their host's guest, with an account no member's can be; a member as themselves. Planted:
/// `told_as` leaving off `.guest`.
#[test]
fn a_guest_is_told_as_their_host_s_guest_with_an_account_of_their_own() {
    let [sam, kim, bo] = ["Sam", "Kim", "bo"].map(|p| Person::parse(p).unwrap());
    let key = actor(9);
    let (told, user) = told_as(&sam, Some(&kim), &key);
    assert_eq!(told, "Sam (Kim's guest)");
    assert_eq!(user, format!("Sam-{}.guest", &key[..16]));
    assert!(!told.contains(&actor(1)) && !user.contains(&actor(1)));
    let (told, user) = told_as(&bo, None, &actor(2));
    assert_eq!((told.as_str(), user), ("bo", user_name(&bo, &actor(2))));
}

const HOUSE: &str = "house";

/// Kim's house as Kim's computer, the lender, holds it: Alex keeps it, Kim
/// (key 1) and Bo (key 2) stand in it.
fn kims_house() -> (tempfile::TempDir, RingRail) {
    held(
        1,
        &[(HOUSE, &[("Alex", &[7]), ("Kim", &[1]), ("Bo", &[2])])],
    )
}

/// Kim has Sam (visit key 9) over until `until`, the visit opening each
/// lender's lends `opens` names: its id and time.
fn sams_visit(rail: &RingRail, until: i64, opens: &[(u8, &str)]) -> (crate::OpId, i64) {
    let mut named = std::collections::BTreeMap::<String, std::collections::BTreeSet<String>>::new();
    for (lender, lend) in opens {
        named
            .entry(actor(*lender))
            .or_default()
            .insert(lend.to_string());
    }
    let visit = crate::Visit {
        guest: Person::parse("Sam").unwrap(),
        key: actor(9),
        opens: named,
        until,
        consent: svrngs_core::tests_support::consent(
            &crate::SigningKey::from_bytes(&[9; 32]),
            &crate::actor_of(rail.signer()),
        ),
        under: None,
    };
    let act = crate::RailAct::Visit(visit);
    wrote(rail, HOUSE, &svrngs_core::tests_support::Fixture { act })
}

/// `guest_of` at `now` on the visit Kim's rail holds now, from the door
/// whose key is `me`: who is let in, or the refusal's kind and words.
fn guest_at(rail: &RingRail, me: u8, lend: &Lend, now: i64) -> Result<String, (String, String)> {
    let visit = rail.visit_anywhere(&actor(9)).expect("the visit is held");
    let label = lend.label(&key(me).verifying_key().to_bytes());
    match guest_of(rail, visit, &actor(9), (&label, Some(lend)), now) {
        Ok((group, host, guest)) => Ok(format!("{guest} in {group}, {host}'s")),
        Err(r) => {
            let (_, kind, words) = said(&r);
            Err((kind.unwrap().to_string(), words.unwrap().to_string()))
        }
    }
}

/// A guest is let in only to their host's lend the visit names, in a reached group, while the visit is on (#214).
/// Planted: `guest_of` ignoring `stopped`.
#[test]
fn a_guest_is_let_in_only_to_their_host_s_named_lend_while_the_visit_is_on() {
    let (_dir, kims) = kims_house();
    let until = unix_now().unwrap() + 24 * 3600;
    let (visit, at) = sams_visit(&kims, until, &[(1, "jellyfin"), (2, "jellyfin")]);
    let jellyfin = port_lend("jellyfin", &[HOUSE]);
    let sam = Ok("Sam in house, Kim's".to_string());
    let closed = |w: &str| Err(("closed".to_string(), w.to_string()));
    let ended = |w: &str| Err(("ended".to_string(), w.to_string()));
    assert_eq!(guest_at(&kims, 1, &jellyfin, at), sam);
    assert_eq!(
        guest_at(&kims, 1, &jellyfin, at - 60),
        sam,
        "timed a minute ahead"
    );
    assert_eq!(
        guest_at(&kims, 2, &jellyfin, at),
        closed("jellyfin is not Kim's to open to you"),
        "Bo's door"
    );
    assert_eq!(
        guest_at(&kims, 1, &port_lend("films", &[HOUSE]), at),
        closed("Kim did not open films to you")
    );
    let carried = Lend::carried("jellyfin", HOUSE).unwrap();
    let theirs = guest_at(&kims, 1, &carried, at).unwrap_err();
    assert!(
        theirs.1.ends_with("is not Kim's to open to you"),
        "{theirs:?}"
    );
    assert_eq!(
        guest_at(&kims, 1, &port_lend("jellyfin", &["yard"]), at),
        closed("jellyfin is no longer lent to your visit's group")
    );
    assert_eq!(
        guest_at(&kims, 1, &jellyfin, until),
        ended("your visit with Kim is over: its time is up")
    );
    let act = crate::RailAct::Correct {
        corrects: visit,
        replacement: None,
    };
    let (_, stopped) = wrote(&kims, HOUSE, &svrngs_core::tests_support::Fixture { act });
    assert_eq!(
        guest_at(&kims, 1, &jellyfin, stopped - 1),
        sam,
        "before its Stop"
    );
    assert_eq!(
        guest_at(&kims, 1, &jellyfin, stopped),
        ended("Kim ended your visit")
    );

    let (_dir, kims) = kims_house();
    sams_visit(&kims, until, &[(1, "jellyfin")]);
    let (_, left) = wrote(&kims, HOUSE, &crate::Leave(actor(1)));
    assert_eq!(
        guest_at(&kims, 1, &jellyfin, left),
        ended("Kim is no longer a member, so your visit ended")
    );
}

/// The withdrawal sweep and a guest's redemption ask [`guest_of`] again at the door's clock. Planted: `guest_admitted`
/// answering true for any visit.
#[test]
fn a_guest_is_admitted_again_by_the_one_decision_that_let_them_in() {
    let (_dir, kims) = kims_house();
    sams_visit(&kims, unix_now().unwrap() + 24 * 3600, &[(1, "radio")]);
    assert!(guest_admitted(
        &kims,
        &actor(9),
        &port_lend("radio", &[HOUSE])
    ));
    assert!(!guest_admitted(&kims, &actor(9), &port_lend("radio", &[])));
    assert!(!guest_admitted(
        &kims,
        &actor(5),
        &port_lend("radio", &[HOUSE])
    ));
}

/// A lend reaches a member only through a group it is lent to that both lender and member stand in. Planted: `reached`
/// not asking `stands_here`.
#[test]
fn a_lend_reaches_a_member_only_through_a_group_both_stand_in() {
    let (ada_bo, ada_cy): (People, People) = (
        &[("ada", &[1]), ("bo", &[2])],
        &[("ada", &[1]), ("cy", &[3])],
    );
    let (_dir, a) = held(
        1,
        &[
            (HOUSE, ada_bo),
            ("trip", ada_bo),
            ("yard", ada_cy),
            ("bos", &[("bo", &[2])]),
        ],
    );
    let through = |lend: &Lend, who: u8| {
        member_for(&a, lend, &actor(who)).map(|(g, m)| format!("{} in {g}", m.person))
    };
    let yard = port_lend("shelf", &["yard"]);
    assert_eq!(through(&yard, 2), None, "lent to yard alone");
    assert_eq!(through(&yard, 3).as_deref(), Some("cy in yard"));
    let both = port_lend("shelf", &[HOUSE, "yard"]);
    assert_eq!(through(&both, 2).as_deref(), Some("bo in house"));
    let told: Vec<String> = (a.namespaces().unwrap().into_iter())
        .filter(|g| reached(&a, &both, g) && a.standing(g).is_ok_and(|s| s.names(&actor(2))))
        .collect();
    assert_eq!(told, [HOUSE], "the groups whose page bo's request is told");
    assert!(stands_here(&a, HOUSE) && !stands_here(&a, "bos"));
    let bos = port_lend("shelf", &["bos"]);
    assert!(!reached(&a, &bos, "bos"));
    assert_eq!(
        through(&bos, 2),
        None,
        "a group the lender does not stand in"
    );
    a.set_seed(
        "club",
        &crate::Roster::new(
            ada_bo
                .iter()
                .map(|(p, k)| {
                    (
                        Person::parse(p).unwrap(),
                        k.iter().map(|k| actor(*k)).collect(),
                    )
                })
                .collect(),
        ),
    )
    .unwrap();
    assert_eq!(
        through(&yard, 2),
        None,
        "a third group joined widens nothing"
    );
}

/// A service is told in `x-svrngs-pages` each reached group's page the asking device stands in, `none` for no page, so
/// app links open on a phone.
#[test]
fn a_service_is_told_the_page_of_each_group_its_asker_stands_in() {
    let (ada_bo, ada): (People, People) = (&[("ada", &[1]), ("bo", &[2])], &[("ada", &[1])]);
    let (_dir, a) = held(1, &[(HOUSE, ada_bo), ("dweb", ada), ("trip", ada_bo)]);
    let page = "https://group.example:8443/";
    let origin = svrngs_core::link::Origin::parse(page).unwrap();
    crate::group::write_origin(&a.group_dir(HOUSE).unwrap(), &origin).unwrap();
    let app = port_lend("app", &[HOUSE, "dweb"]);
    let told = |who: u8| {
        let value = pages(&a, &DeviceKey(actor(who)), &app);
        value.map(|v| v.to_str().unwrap().to_string())
    };
    assert_eq!(
        told(1),
        Some(format!("dweb=none {HOUSE}={page}")),
        "the computer, in both groups the lend reaches"
    );
    assert_eq!(
        told(2),
        Some(format!("{HOUSE}={page}")),
        "bo's phone, in the house alone"
    );
}

/// One person's two devices are one person to a lend: each key resolves to the person's first key. Planted:
/// `member_for` answering the device's own key.
#[test]
fn one_person_s_two_devices_resolve_to_one_person_key() {
    let (_dir, a) = held(1, &[(HOUSE, &[("ada", &[1]), ("bo", &[2, 6])])]);
    let shelf = port_lend("shelf", &[HOUSE]);
    for device in [2, 6] {
        let (_, member) = member_for(&a, &shelf, &actor(device)).unwrap();
        assert_eq!(member.person_key, actor(2), "device {device}");
        assert_eq!(member.person.as_str(), "bo");
    }
    let mut counts = Counts::default();
    let mut one = port_lend("one", &[HOUSE]);
    one.terms.limit = NonZeroU16::new(1);
    let t0 = now();
    for device in [2, 6] {
        let (_, member) = member_for(&a, &one, &actor(device)).unwrap();
        let verdict = counts.ask((&one, None), &member.person_key, Whereabouts::Away, t0);
        assert!(
            matches!(verdict, Verdict::In { .. }),
            "device {device}: {verdict:?}"
        );
    }
}

/// An app reading past its rate is refused before counting, in words, with `Retry-After`; a person's own read is never
/// rate-held. Paused clock: a count.
#[tokio::test(start_paused = true)]
async fn an_app_past_its_rate_is_refused_with_the_words_and_when_to_read_again() {
    let shelf = port_lend("shelf", &["house"]);
    let app = Label::of(&[1; 32], "page");
    let using = Using::spawn(None).0;
    let (mut taken, mut refused) = (0u64, None);
    while refused.is_none() && taken <= u64::from(READS_A_MINUTE) {
        let (verdict, held) = using
            .ask((&shelf, None), &actor(7), Whereabouts::Away, Some(&app))
            .await
            .unwrap();
        match verdict {
            Verdict::In { .. } => taken += 1,
            Verdict::TooFast(wait) => refused = Some((wait, held.is_none())),
            other => panic!("read {taken}: {other:?}"),
        }
    }
    assert_eq!(
        taken,
        u64::from(READS_A_MINUTE),
        "the burst at once, no more"
    );
    let Some((wait, unheld)) = refused else {
        panic!("never refused: {taken} taken")
    };
    assert!(unheld && wait > Duration::ZERO, "{wait:?}");
    let own = using
        .ask((&shelf, None), &actor(7), Whereabouts::Away, None)
        .await;
    assert!(
        matches!(own, Some((Verdict::In { .. }, Some(_)))),
        "a person's own read is not an app's"
    );

    let cy = Person::parse("cy").ok();
    let answer = read_too_fast(cy, &shelf, Duration::from_millis(100));
    assert_eq!((said(&answer).0, said(&answer).1), (429, Some("limit")));
    assert_eq!(answer.headers()[header::RETRY_AFTER], "1");
    assert_eq!(
        said(&answer).2,
        Some("This app is reading shelf faster than an app may, about 600 times a minute, because cy’s computer serves it. It can read again in 1 second. Read once and keep the answer, rather than on a timer.")
    );
    let answer = read_too_fast(None, &shelf, Duration::from_millis(2_500));
    assert_eq!(answer.headers()[header::RETRY_AFTER], "3");
    assert!(said(&answer)
        .2
        .is_some_and(|w| w
            .contains("because the lender’s computer serves it. It can read again in 3 seconds.")));
}

/// The socket `id` alone on a share's port, on 127.0.0.1, in cgroup 4.
fn alone(id: u64) -> binding::Read {
    binding::Read {
        boot: None,
        lasting: true,
        sockets: vec![binding::Socket {
            id,
            cgroup: Some(4),
            holders: Default::default(),
            at: std::net::Ipv4Addr::LOCALHOST.into(),
            dual: false,
            peer: binding::Peer::Unread,
        }],
        unlisted: false,
    }
}

/// What the door writes to a share's port is what its lender approved (SHARE_BINDING §5.2). Planted: a failed read
/// carried as approved.
#[test]
fn what_the_door_writes_to_a_share_s_port_is_what_its_lender_approved() {
    use crate::uid::Unread;
    use bound::Unsent;
    use eudoxia_community::binding::{Read, Took};
    let dir = tempfile::tempdir().unwrap();
    let decided = |lend: &Lend, read| bound::decided(dir.path(), lend, read);
    let mut shelf = Lend::carried("books", "house").unwrap();
    shelf.source = Source::Port(std::num::NonZeroU16::new(9001).unwrap());
    let held = |h| Err(Unsent::Held(h));
    assert_eq!(
        decided(&shelf, Ok((alone(1), Took::Cgroup(4)))),
        held(Hold::Unapproved)
    );
    shelf.terms.approved = binding::approve(&alone(1), None).ok();
    assert_eq!(decided(&shelf, Ok((alone(1), Took::Cgroup(4)))), Ok(()));
    assert_eq!(decided(&shelf, Ok((alone(1), Took::Datagram))), Ok(()));
    assert_eq!(
        decided(&shelf, Ok((alone(2), Took::Cgroup(4)))),
        held(Hold::Another)
    );
    assert_eq!(
        decided(&shelf, Ok((alone(1), Took::Cgroup(5)))),
        held(Hold::Another)
    );
    let empty = Read {
        sockets: Vec::new(),
        ..alone(1)
    };
    assert_eq!(
        decided(&shelf, Ok((empty, Took::Datagram))),
        Err(Unsent::Away)
    );
    let failed = Err(Unread::Failed("this computer's sockets can't be listed"));
    assert_eq!(decided(&shelf, failed), held(Hold::Unjudged));
    assert_eq!(decided(&shelf, Err(Unread::NoReader)), held(Hold::Unjudged));
}

/// A program not approved, once seen, holds a UDP share in its file until its lender approves again
/// (SHARE_BINDING_REVIEWS §6 #3, §7 #1).
#[test]
fn a_hold_is_kept_in_the_lend_s_file_until_its_lender_approves_again() {
    use bound::Unsent;
    use eudoxia_community::binding::Took;
    let dir = tempfile::tempdir().unwrap();
    let mut shelf = Lend::carried("books", "house").unwrap();
    shelf.source = Source::Raw(Raw::Udp, std::num::NonZeroU16::new(9001).unwrap());
    shelf.terms.approved = binding::approve(&alone(1), None).ok();
    crate::lend::declare(dir.path(), &shelf, None).unwrap();
    let now = || crate::lend::read(dir.path(), &shelf.name).unwrap().unwrap();
    let decided =
        |lend: &Lend, id| bound::decided(dir.path(), lend, Ok((alone(id), Took::Datagram)));
    let empty = binding::Read {
        sockets: Vec::new(),
        ..alone(1)
    };
    let away = bound::decided(dir.path(), &now(), Ok((empty, Took::Datagram)));
    assert_eq!(away, Err(Unsent::Away));
    let failed = Err(crate::uid::Unread::Failed("unread"));
    let unjudged = bound::decided(dir.path(), &now(), failed);
    assert_eq!(unjudged, Err(Unsent::Held(Hold::Unjudged)));
    assert_eq!(decided(&now(), 1), Ok(()), "neither kept");
    assert_eq!(decided(&now(), 2), Err(Unsent::Held(Hold::Another)));
    let back = decided(&now(), 1);
    assert_eq!(
        back,
        Err(Unsent::Held(Hold::Another)),
        "the approved socket back alone"
    );
    let since = binding::approve(&alone(3), None).unwrap();
    crate::share::reapproved(dir.path(), &shelf.name, (since, None), None).unwrap();
    let stale = decided(&shelf, 3);
    assert!(
        stale.is_err(),
        "a check judged against the approval before it, of what the one since approves"
    );
    assert_eq!(
        decided(&now(), 3),
        Ok(()),
        "the approval made since carries"
    );
    let mut page = Lend::carried("page", "house").unwrap();
    page.source = Source::Port(std::num::NonZeroU16::new(9002).unwrap());
    page.terms.approved = binding::approve(&alone(1), None).ok();
    crate::lend::declare(dir.path(), &page, None).unwrap();
    let page = || crate::lend::read(dir.path(), &page.name).unwrap().unwrap();
    assert_eq!(decided(&page(), 2), Err(Unsent::Held(Hold::Another)));
    assert_eq!(
        decided(&page(), 1),
        Ok(()),
        "a TCP share's connection alone"
    );
    let mut mac = alone(1);
    mac.lasting = false;
    mac.sockets[0].holders = [(5, 5)].into();
    let approved = binding::approve(&mac, None).unwrap();
    crate::share::reapproved(dir.path(), &shelf.name, (approved, None), None).unwrap();
    let mut exited = mac.clone();
    exited.sockets.push(binding::Socket {
        holders: Default::default(),
        ..alone(2).sockets[0].clone()
    });
    let unjudged = bound::decided(dir.path(), &now(), Ok((exited, Took::Datagram)));
    assert_eq!(
        unjudged,
        Err(Unsent::Held(Hold::Unjudged)),
        "its last user exited"
    );
    assert_eq!(
        bound::decided(dir.path(), &now(), Ok((mac, Took::Datagram))),
        Ok(())
    );
}

/// A hold waits a moment for another change holding the lend's lock (SHARE_BINDING_REVIEWS §7 #5). Planted: `held_in_file`
/// asking once.
#[test]
fn a_hold_waits_a_moment_for_another_change_holding_the_lend_s_lock() {
    let dir = tempfile::tempdir().unwrap();
    let mut shelf = Lend::carried("books", "house").unwrap();
    shelf.source = Source::Raw(Raw::Udp, std::num::NonZeroU16::new(9001).unwrap());
    shelf.terms.approved = binding::approve(&alone(1), None).ok();
    crate::lend::declare(dir.path(), &shelf, None).unwrap();
    std::fs::create_dir_all(dir.path().join("locks")).unwrap();
    let lock = dir.path().join(format!("locks/{}.lock", shelf.name));
    let lock = std::fs::File::create(lock).unwrap();
    lock.lock().unwrap();
    let other = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(5));
        lock.unlock().unwrap();
    });
    let seen = Ok((alone(2), binding::Took::Datagram));
    let checked = bound::decided(dir.path(), &shelf, seen);
    other.join().unwrap();
    assert_eq!(checked, Err(bound::Unsent::Held(Hold::Another)));
    let kept = crate::lend::read(dir.path(), &shelf.name).unwrap().unwrap();
    assert!(
        kept.terms.approved.unwrap().held,
        "the hold kept once the lock let go"
    );
}

/// Every dial of a share's port goes through its check (SHARE_BINDING §5.7): each allowed disallowed method in product
/// code is named here, with why.
#[test]
fn every_dial_of_a_share_s_port_goes_through_its_check() {
    let named: &[(&str, &str)] = &[
        // Dials, each writing nothing to a share's port unchecked.
        ("crates/svrngs-node/src/door/bound.rs", "dial: checked by bound"),
        ("crates/svrngs-node/src/door/bound.rs", "dial: a checked flow"),
        ("crates/svrngs-node/src/door/bound.rs", "dial: witness the unit before saving access"),
        ("crates/svrngs-node/src/door/udp.rs", "dial: member's programs"),
        ("crates/svrngs-node/src/share.rs", "dial: unwritten probe"),
        // Its person's own service, asked by `svrngs check <port>` as any program of theirs may.
        ("crates/svrngs-node/src/described.rs", "dial: svrngs check, its person's own service"),
        ("crates/svrngs-node/src/uid.rs", "dial: unwritten probe"),
        ("crates/svrngs-node/src/tiers.rs", "dial: a relay"),
        ("crates/svrngs-node/src/network.rs", "dial: the route out"),
        ("crates/svrngs-node/src/update.rs", "dial: the update page"),
        ("crates/svrngs-node/src/publication.rs", "dial: the short invitation resolver"),
        ("crates/svrngs-node/src/http.rs", "dial: the one client"),
        ("crates/svrngs-node/src/http.rs", "dial: the one client"),
        ("apps/svrngs-keeper/src/keep/ready.rs", "dial: local readiness, without share credentials"),
        // svrngs's own API, asked only once it proves it holds the token.
        ("crates/svrngs-node/src/api.rs", "dial: svrngs's own API, proved before it is asked"),
        ("crates/svrngs/src/cli.rs", "dial: a group's page"),
        // The clock and randomness, at their adapters (clippy.toml).
        ("apps/svrngs-keeper/src/keep/ready.rs", "the local readiness probe waits at the edge"),
        ("apps/svrngs-keeper/src/runtime.rs", "a snapshot is named for when it was taken"),
        ("apps/svrngs-keeper/src/runtime.rs", "a snapshot times its pause"),
        ("crates/svrngs-node/src/api.rs", "draws the record's token"),
        ("crates/svrngs-node/src/api.rs", "a challenge or a nonce drawn"),
        ("crates/svrngs-node/src/blob.rs", "a get's lapse is read from the clock at the route, its adapter"),
        ("crates/svrngs-node/src/blob.rs", "a put's lapse is read from the clock at the route, its adapter"),
        ("crates/svrngs-node/src/blob.rs", "what is left of a lapse is read from the clock at the route, its adapter"),
        ("crates/svrngs-node/src/confined.rs", "the filesystem adapter draws an unguessable partial file name, and times its copy and sync for their trace"),
        ("crates/svrngs-node/src/declared.rs", "the secret-file adapter draws a fresh partial name, never reusing a readable inode"),
        ("crates/svrngs-node/src/door.rs", "the door's and the relay's clock: whether a pass has lapsed, and until when a computer's own lasts"),
        ("crates/svrngs-node/src/door/feed.rs", "the door's clock: when an ask began"),
        ("crates/svrngs-node/src/folder.rs", "the fetch is an adapter: it times what a holder takes, and when one did not answer"),
        ("crates/svrngs-node/src/folder.rs", "an adapter: it marks when a holder did not answer"),
        ("crates/svrngs-node/src/folder.rs", "the sweep's adapter reads when it asks, so a lapse is read against it"),
        ("crates/svrngs-node/src/folder.rs", "the pace's adapter: it reads the clock at each tick, write and get, and times each get's read of the record"),
        ("crates/svrngs-node/src/folder.rs", "times the fetch's dial, first byte and last byte for their trace (perf-1); no decision reads it"),
        ("crates/svrngs-node/src/group.rs", "draws a group's salt"),
        ("crates/svrngs-node/src/invite.rs", "draws a link's secret"),
        (
            "apps/svrngs-keeper/src/keep/control.rs",
            "the controller's loop is its edge, its tick kept by the clock",
        ),
        ("crates/svrngs-node/src/ring_sync.rs", "times a round for its trace; no decision reads it"),
        ("crates/svrngs-node/src/session.rs", "the session adapter draws a boot challenge to prevent cross-restart replay"),
        ("crates/svrngs-node/src/synced.rs", "the loop is an adapter: it reads the clock for when the next sweep is due"),
        ("crates/svrngs-node/src/synced.rs", "times each fetch and each export for their traces (perf-1); no decision reads it"),
        ("crates/svrngs-node/src/synced.rs", "times each phase of a step for its trace (perf-1); no decision reads it"),
        ("crates/svrngs-node/src/uid.rs", "the reader's wait for an accept, at the edge"),
        ("crates/svrngs-node/src/webrtc.rs", "str0m's own clock: the peer's loop times itself, as the spike's"),
        ("crates/svrngs-node/src/webrtc.rs", "str0m's own clock: the peer's loop times itself, as the spike's"),
        ("crates/svrngs-runtime/src/journal.rs", "the write side's clock adapter"),
        ("crates/svrngs/src/cli.rs", "draws a name nobody made, to ask the page's host for the page there"),
        ("crates/svrngs/src/identity.rs", "draws a device key"),
    ];
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (mut found, mut allowed) = (Vec::new(), Vec::new());
    let crates = ["svrngs-core", "svrngs-runtime", "svrngs-node", "svrngs"];
    let mut dirs: Vec<_> = crates
        .iter()
        .map(|c| root.join("crates").join(c).join("src"))
        .collect();
    dirs.push(root.join("apps/svrngs-keeper/src"));
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let (path, name) = (
                entry.path(),
                entry.file_name().to_string_lossy().into_owned(),
            );
            if name.contains("test") {
                continue;
            } else if path.is_dir() {
                dirs.push(path);
                continue;
            } else if !name.ends_with(".rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            // Named by `/` as the list names them, Windows's walk too.
            let at = path.strip_prefix(&root).unwrap().display().to_string();
            let at = at.replace('\\', "/");
            // Each attribute, inner or outer, naming the lint or a group
            // holding it: an outer `expect` of the lint alone is named,
            // and any other is refused.
            let lints = ["clippy::disallowed_methods", "clippy::style", "clippy::all"];
            for (start, _) in text.match_indices("#[").chain(text.match_indices("#![")) {
                // One with no arguments, `#[track_caller]`, names no lint.
                let bare = text[start..].find(['(', ']']);
                if bare.is_some_and(|i| text[start + i..].starts_with(']')) {
                    continue;
                }
                let end = text[start..].find(")]").map_or(text.len(), |e| start + e);
                let attr = text[start..end]
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                if !lints.iter().any(|lint| attr.contains(lint)) {
                    continue;
                }
                let reason = attr
                    .split("reason = \"")
                    .nth(1)
                    .and_then(|r| r.split('"').next());
                let bare = attr.replace(' ', "");
                if bare.starts_with("#[expect(clippy::disallowed_methods,reason=") {
                    found.push((at.clone(), reason.unwrap_or_default().to_string()));
                } else {
                    allowed.push(format!("{at}: {attr}"));
                }
            }
        }
    }
    found.sort();
    let mut want: Vec<(String, String)> = named
        .iter()
        .map(|(f, r)| (f.to_string(), r.to_string()))
        .collect();
    want.sort();
    assert_eq!(
        allowed,
        Vec::<String>::new(),
        "an `allow`, an inner `expect`, or one of the lint's group, where only a named `expect` of the lint may be"
    );
    assert_eq!(found, want, "an allowance of a disallowed method named or gone: name each dial with why it writes nothing to a share's port unchecked");
}

/// A real UDP service on 127.0.0.1, its share approved as the wire reads it, and a flow to it that has sent one
/// datagram.
#[allow(clippy::type_complexity)]
async fn a_flow() -> (
    tokio::net::UdpSocket,
    std::net::SocketAddr,
    (crate::node::Wire, crate::iroh::PublicKey),
    Lend,
    tempfile::TempDir,
    bound::Flow,
) {
    let service = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let at = service.local_addr().unwrap();
    let wire = crate::node::Wire::default();
    let key = crate::iroh::SecretKey::from_bytes(&[7; 32]).public();
    let net = wire.net(key);
    let mut shelf = Lend::carried("books", "house").unwrap();
    shelf.source = Source::Raw(Raw::Udp, std::num::NonZeroU16::new(at.port()).unwrap());
    let read = crate::iroh::Net::read_port(&net, Raw::Udp, at.port(), None).await;
    shelf.terms.approved = binding::approve(&read.unwrap().0, None).ok();
    let dir = tempfile::tempdir().unwrap();
    let socket = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let using = Using::spawn(None).0;
    let flow = bound::Flow::open(socket, (at, &using, &shelf.name))
        .await
        .unwrap();
    let (_queue, mut more) = tokio::sync::mpsc::channel(1);
    let judged = (&net as &dyn crate::iroh::Net, dir.path(), &shelf);
    flow.send(judged, b"hi".to_vec(), &mut more).await.unwrap();
    let mut buf = [0u8; 16];
    let (_, from) = service.recv_from(&mut buf).await.unwrap();
    (service, from, (wire, key), shelf, dir, flow)
}

/// A server's datagram socket for a flow, made in the approved cgroup, is carried: rootless Podman's pasta answers each
/// flow from its own socket.
#[tokio::test]
async fn a_server_s_socket_for_a_flow_in_the_approved_cgroup_is_carried() {
    let service = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let at = service.local_addr().unwrap();
    let wire = crate::node::Wire::default();
    let key = crate::iroh::SecretKey::from_bytes(&[8; 32]).public();
    let net = wire.net(key);
    let mut shelf = Lend::carried("game", "house").unwrap();
    shelf.source = Source::Raw(Raw::Udp, std::num::NonZeroU16::new(at.port()).unwrap());
    shelf.terms.approved = binding::approve(&alone(1), None).ok();
    let dir = tempfile::tempdir().unwrap();
    let (using, judged) = (
        Using::spawn(None).0,
        (&net as &dyn crate::iroh::Net, dir.path(), &shelf),
    );
    let pasta = |answering: Vec<(std::net::SocketAddr, u64)>| {
        let mut read = alone(1);
        for (n, (peer, cgroup)) in (2..).zip(answering) {
            let socket = binding::Socket {
                cgroup: Some(cgroup),
                peer: binding::Peer::To(peer),
                ..alone(n).sockets[0].clone()
            };
            read.sockets.push(socket);
        }
        wire.reads(key, at.port(), Ok((read, binding::Took::Datagram)));
    };
    pasta(Vec::new());
    let (mut flows, mut from) = (Vec::new(), Vec::new());
    for _ in 0..2 {
        let socket = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let flow = bound::Flow::open(socket, (at, &using, &shelf.name))
            .await
            .unwrap();
        let (_queue, mut more) = tokio::sync::mpsc::channel(1);
        flow.send(judged, b"hi".to_vec(), &mut more).await.unwrap();
        from.push(service.recv_from(&mut [0u8; 16]).await.unwrap().1);
        flows.push(flow);
    }
    pasta(vec![(from[0], 4)]);
    assert_eq!(flows[0].check(judged).await, Ok(()), "its server's socket");
    pasta(vec![(from[0], 4), (from[1], 4)]);
    assert_eq!(
        flows[0].check(judged).await,
        Ok(()),
        "beside the other flow's"
    );
    pasta(vec![(from[0], 5)]);
    assert_eq!(
        flows[0].check(judged).await,
        Err(bound::Unsent::Held(Hold::Another)),
        "one in another cgroup"
    );
}

/// A server's socket for a flow svrngs closed is carried until it closes too, then no longer named: pasta keeps it
/// about a minute past the flow.
#[tokio::test]
async fn a_server_s_socket_for_a_closed_flow_is_carried_until_it_closes() {
    let service = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let at = service.local_addr().unwrap();
    let wire = crate::node::Wire::default();
    let key = crate::iroh::SecretKey::from_bytes(&[9; 32]).public();
    let net = wire.net(key);
    let mut shelf = Lend::carried("game", "house").unwrap();
    shelf.source = Source::Raw(Raw::Udp, std::num::NonZeroU16::new(at.port()).unwrap());
    shelf.terms.approved = binding::approve(&alone(1), None).ok();
    let dir = tempfile::tempdir().unwrap();
    let (using, judged) = (
        Using::spawn(None).0,
        (&net as &dyn crate::iroh::Net, dir.path(), &shelf),
    );
    let pasta = |answering: Option<std::net::SocketAddr>| {
        let mut read = alone(1);
        let socket = |peer| binding::Socket {
            peer: binding::Peer::To(peer),
            ..alone(2).sockets[0].clone()
        };
        read.sockets.extend(answering.map(socket));
        wire.reads(key, at.port(), Ok((read, binding::Took::Datagram)));
    };
    let listed = || async {
        let read = bound::udp_port(judged.0, at.port(), (&using, &shelf.name)).await;
        bound::decided(dir.path(), &shelf, read)
    };
    pasta(None);
    let socket = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let flow = bound::Flow::open(socket, (at, &using, &shelf.name))
        .await
        .unwrap();
    let (_queue, mut more) = tokio::sync::mpsc::channel(1);
    flow.send(judged, b"hi".to_vec(), &mut more).await.unwrap();
    let from = service.recv_from(&mut [0u8; 16]).await.unwrap().1;
    pasta(Some(from));
    assert_eq!(flow.check(judged).await, Ok(()), "its flow open");
    drop(flow);
    assert_eq!(
        listed().await,
        Ok(()),
        "its flow closed, its socket still there"
    );
    pasta(None);
    assert_eq!(listed().await, Ok(()), "its socket gone");
    assert_eq!(
        using.flows(&shelf.name, None).await,
        (Open::new(), Open::new()),
        "no longer named"
    );
    pasta(Some(from));
    assert_eq!(
        listed().await,
        Err(bound::Unsent::Held(Hold::Another)),
        "a socket connected to it after"
    );
}

/// A flow checked while a server opens another flow's socket is unjudged, carries nothing that batch, keeps its socket:
/// pasta binds before connecting.
#[tokio::test]
async fn a_flow_checked_while_another_s_socket_is_made_keeps_its_socket() {
    let service = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let at = service.local_addr().unwrap();
    let wire = crate::node::Wire::default();
    let key = crate::iroh::SecretKey::from_bytes(&[10; 32]).public();
    let net = wire.net(key);
    let mut shelf = Lend::carried("game", "house").unwrap();
    shelf.source = Source::Raw(Raw::Udp, std::num::NonZeroU16::new(at.port()).unwrap());
    shelf.terms.approved = binding::approve(&alone(1), None).ok();
    let dir = tempfile::tempdir().unwrap();
    crate::lend::declare(dir.path(), &shelf, None).unwrap();
    let held = || {
        crate::lend::read(dir.path(), &shelf.name)
            .unwrap()
            .unwrap()
            .terms
            .approved
            .unwrap()
            .held
    };
    let (using, judged) = (
        Using::spawn(None).0,
        (&net as &dyn crate::iroh::Net, dir.path(), &shelf),
    );
    let pasta = |peer: binding::Peer, cgroup| {
        let mut read = alone(1);
        let socket = binding::Socket {
            peer,
            cgroup: Some(cgroup),
            ..alone(2).sockets[0].clone()
        };
        read.sockets.push(socket);
        wire.reads(key, at.port(), Ok((read, binding::Took::Datagram)));
    };
    wire.reads(key, at.port(), Ok((alone(1), binding::Took::Datagram)));
    let (mut flows, mut from) = (Vec::new(), Vec::new());
    for _ in 0..2 {
        let socket = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let flow = bound::Flow::open(socket, (at, &using, &shelf.name))
            .await
            .unwrap();
        let (_queue, mut more) = tokio::sync::mpsc::channel(1);
        flow.send(judged, b"hi".to_vec(), &mut more).await.unwrap();
        from.push(service.recv_from(&mut [0u8; 16]).await.unwrap().1);
        flows.push(flow);
    }
    let (_queue, mut more) = tokio::sync::mpsc::channel(1);
    pasta(binding::Peer::Unconnected, 4);
    let unjudged = flows[0].send(judged, b"window".to_vec(), &mut more).await;
    assert_eq!(
        unjudged,
        Err(bound::Unsent::Held(Hold::Unjudged)),
        "in the window"
    );
    assert!(
        super::udp::stays(unjudged.unwrap_err()),
        "the flow stays open"
    );
    assert!(!held(), "nothing held in its file");
    pasta(binding::Peer::To(from[1]), 4);
    flows[0]
        .send(judged, b"after".to_vec(), &mut more)
        .await
        .unwrap();
    let mut got = [0u8; 16];
    let (n, again) = service.recv_from(&mut got).await.unwrap();
    assert_eq!(
        (&got[..n], again),
        (&b"after"[..], from[0]),
        "the next batch, from the same address"
    );
    pasta(binding::Peer::Unconnected, 5);
    let another = flows[0].send(judged, b"other".to_vec(), &mut more).await;
    assert_eq!(
        another,
        Err(bound::Unsent::Held(Hold::Another)),
        "another cgroup"
    );
    assert!(held(), "held in its file");
}

/// The approved program made again in its cgroup is another's beside no flow awaiting its server's socket
/// ([`super::udp::AWAITED`]).
#[tokio::test]
async fn the_program_made_again_in_its_cgroup_is_another_s_beside_no_new_flow() {
    let service = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let at = service.local_addr().unwrap();
    let wire = crate::node::Wire::default();
    let key = crate::iroh::SecretKey::from_bytes(&[11; 32]).public();
    let net = wire.net(key);
    let mut shelf = Lend::carried("game", "house").unwrap();
    shelf.source = Source::Raw(Raw::Udp, std::num::NonZeroU16::new(at.port()).unwrap());
    shelf.terms.approved = binding::approve(&alone(1), None).ok();
    let dir = tempfile::tempdir().unwrap();
    crate::lend::declare(dir.path(), &shelf, None).unwrap();
    let held = || {
        let kept = crate::lend::read(dir.path(), &shelf.name).unwrap().unwrap();
        kept.terms.approved.unwrap().held
    };
    let (using, judged) = (
        Using::spawn(None).0,
        (&net as &dyn crate::iroh::Net, dir.path(), &shelf),
    );
    // The approved socket, where `kept`, and each of `again` connected to
    // nothing in the approved cgroup.
    let reads = |kept: bool, again: &[u64]| {
        let mut read = alone(1);
        read.sockets.retain(|_| kept);
        for &id in again {
            let socket = binding::Socket {
                peer: binding::Peer::Unconnected,
                ..alone(id).sockets[0].clone()
            };
            read.sockets.push(socket);
        }
        wire.reads(key, at.port(), Ok((read, binding::Took::Datagram)));
    };
    let listed = || async {
        let read = bound::udp_port(judged.0, at.port(), (&using, &shelf.name)).await;
        bound::decided(dir.path(), &shelf, read)
    };
    reads(true, &[]);
    tokio::time::pause();
    let socket = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let flow = bound::Flow::open(socket, (at, &using, &shelf.name))
        .await
        .unwrap();
    reads(true, &[2]);
    let unjudged = Err(bound::Unsent::Held(Hold::Unjudged));
    assert_eq!(listed().await, unjudged, "beside a new flow");
    assert!(!held(), "nothing held in its file");
    tokio::time::advance(super::udp::AWAITED * 2).await;
    reads(false, &[2]);
    let another = Err(bound::Unsent::Held(Hold::Another));
    assert_eq!(listed().await, another, "made again, beside an old flow");
    assert!(held(), "held in its file");
    drop(flow);
    assert_eq!(listed().await, another, "made again, no flow open");
    let socket = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let _new = bound::Flow::open(socket, (at, &using, &shelf.name))
        .await
        .unwrap();
    reads(true, &[2, 3]);
    assert_eq!(listed().await, another, "two beside one new flow");
}

/// A UDP share's answers are carried back only through its check (SHARE_BINDING §5.2). Planted: the check skipped in
/// `Flow::recv`.
#[tokio::test]
async fn a_udp_share_s_answers_come_back_only_through_its_check() {
    let (service, from, (wire, key), shelf, dir, mut flow) = a_flow().await;
    let net = wire.net(key);
    let judged = (&net as &dyn crate::iroh::Net, dir.path(), &shelf);
    service.send_to(b"one", from).await.unwrap();
    assert_eq!(flow.recv(judged).await, Ok(&b"one"[..]));
    let port = from.port();
    let other = alone(u64::MAX);
    wire.reads(
        key,
        shelf.port().unwrap().get(),
        Ok((other, binding::Took::Datagram)),
    );
    service.send_to(b"two", from).await.unwrap();
    let got = flow.recv(judged).await.map(<[u8]>::to_vec);
    assert_eq!(
        got,
        Err(bound::Unsent::Held(Hold::Another)),
        "dropped, and held ({port})"
    );
}

/// A UDP answer read while its check is cut short is carried at the next read (SHARE_BINDING_REVIEWS §6 #4): kept in
/// the flow, not the dropped future.
#[tokio::test]
async fn a_udp_answer_read_while_its_check_is_cut_short_is_carried_at_the_next() {
    let (service, from, (wire, key), shelf, dir, mut flow) = a_flow().await;
    let net = wire.net(key);
    let judged = (&net as &dyn crate::iroh::Net, dir.path(), &shelf);
    let port = shelf.port().unwrap().get();
    wire.slow(key, port, std::time::Duration::from_millis(300));
    service.send_to(b"one", from).await.unwrap();
    let within = std::time::Duration::from_millis(100);
    let cut = tokio::time::timeout(within, flow.recv(judged)).await;
    assert!(cut.is_err(), "the check is cut short");
    wire.slow(key, port, std::time::Duration::ZERO);
    let again = tokio::time::timeout(std::time::Duration::from_secs(2), flow.recv(judged));
    assert_eq!(
        again.await.map(|got| got.map(<[u8]>::to_vec)),
        Ok(Ok(b"one".to_vec()))
    );
}

/// What a UDP flow's checks cost each way (SHARE_BINDING §10). Printed, not asserted: run in release with `--ignored
/// --nocapture`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "an instrument: measures for ten seconds; run in release with --nocapture"]
async fn what_a_udp_flow_s_checks_cost_each_way() {
    let cpu = || {
        let pid = std::process::id().to_string();
        let ps = std::process::Command::new("ps")
            .args(["-o", "time=", "-p", &pid])
            .output();
        let said = String::from_utf8_lossy(&ps.unwrap().stdout)
            .trim()
            .to_string();
        said.split(':').fold(0.0, |at, part| {
            at * 60.0 + part.parse::<f64>().unwrap_or(0.0)
        })
    };
    for rate in [60u32, 120] {
        let (service, from, (wire, key), shelf, dir, mut flow) = a_flow().await;
        let net = wire.net(key);
        let judged = (&net as &dyn crate::iroh::Net, dir.path(), &shelf);
        let service = std::sync::Arc::new(service);
        let heard = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let (echo, counted) = (service.clone(), heard.clone());
        let echoing = tokio::spawn(async move {
            let mut buf = [0u8; 64];
            while let Ok((n, at)) = echo.recv_from(&mut buf).await {
                counted.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let _ = echo.send_to(&buf[..n], at).await;
            }
        });
        let _ = from;
        let (queue, mut packets) = tokio::sync::mpsc::channel::<Vec<u8>>(256);
        let asking = tokio::spawn(async move {
            let mut every = tokio::time::interval(std::time::Duration::from_secs(1) / rate);
            let (mut asked, mut dropped) = (0u32, 0u32);
            for _ in 0..rate * 5 {
                every.tick().await;
                asked += 1;
                dropped += u32::from(queue.try_send(b"ping".to_vec()).is_err());
            }
            (asked, dropped)
        });
        let (began, used) = (std::time::Instant::now(), cpu());
        let mut back = 0u32;
        let end = tokio::time::sleep(std::time::Duration::from_millis(5_500));
        tokio::pin!(end);
        loop {
            tokio::select! {
                got = packets.recv() => {
                    let Some(packet) = got else { break };
                    flow.send(judged, packet, &mut packets).await.unwrap();
                }
                got = flow.recv(judged) => back += u32::from(got.is_ok()),
                () = &mut end => break,
            }
        }
        let (asked, dropped) = asking.await.unwrap();
        let (spent, wall) = (cpu() - used, began.elapsed().as_secs_f64());
        let mut late = 0u32;
        let within = std::time::Duration::from_secs(1);
        while let Ok(got) = tokio::time::timeout(within, flow.recv(judged)).await {
            late += u32::from(got.is_ok());
        }
        let heard = heard.load(std::sync::atomic::Ordering::Relaxed);
        echoing.abort();
        println!(
            "{rate}/s each way: {asked} asked, {dropped} dropped, {heard} reached the service ({:.0}/s), {back} came back ({:.0}/s), {late} more after; {:.0}% of a processor",
            f64::from(heard) / wall,
            f64::from(back) / wall,
            spent / wall * 100.0
        );
    }
}

/// A large answer over the build's relay is refused while its share is spent; small ones and direct or group relays are
/// not (RELAY_COMMONS design 3).
#[test]
fn a_large_answer_over_the_build_s_relay_is_refused_while_its_share_is_spent() {
    assert!(over_share(true, true, None), "a range over the spent relay");
    assert!(
        !over_share(true, false, None),
        "a request with no range is asked"
    );
    assert!(
        !over_share(false, true, None),
        "a range over a direct path or a group's own relay is never refused"
    );
    assert!(
        over_share(true, false, Some(u64::from(OVER_SHARE) + 1)),
        "a body over the line"
    );
    assert!(
        !over_share(true, false, Some(u64::from(OVER_SHARE))),
        "a body at the line passes"
    );
    assert!(
        !over_share(true, false, None),
        "a body of no known length passes"
    );
    assert!(
        !over_share(false, false, Some(u64::from(OVER_SHARE) + 1)),
        "over a direct path it is never refused"
    );

    let refused = refuse(
        Kind::Share,
        spent_words(Some(Person::parse("Sam").unwrap())),
    );
    assert_eq!(
        (said(&refused).0, said(&refused).1),
        (429, Some("share")),
        "429, marked as svrngs's own"
    );
    assert_eq!(
        said(&refused).2,
        Some("Sam’s computer hit its sharing limit for now. It plays at full speed on Sam’s WiFi, or in the svrngs app, soon.")
    );
    assert!(spent_words(None).starts_with("This computer hit its sharing limit"));
}

/// What a person is shown is named by a token that changes with it (SHARE_BINDING_REVIEWS §6 #6, share.rs `token`).
/// Planted: the token over `at` alone.
#[test]
fn what_a_person_is_shown_is_named_by_a_token_that_changes_with_it() {
    use eudoxia_community::binding::{approve, Read};
    let token = |read: &Read| crate::share::token(&approve(read, None).unwrap());
    let read = Read {
        boot: Some(7),
        ..alone(10)
    };
    assert_eq!(token(&read), token(&read.clone()));
    let mut held = approve(&read, None).unwrap();
    held.held = true;
    assert_eq!(
        crate::share::token(&held),
        token(&read),
        "a hold isn't what was shown"
    );
    let with = |change: fn(&mut Read)| {
        let mut other = read.clone();
        change(&mut other);
        other
    };
    let differ = [
        with(|r| r.sockets[0].id = 11),
        with(|r| r.sockets[0].cgroup = Some(5)),
        with(|r| r.sockets[0].at = "::1".parse().unwrap()),
        with(|r| r.boot = Some(8)),
    ];
    for other in &differ {
        assert_ne!(token(other), token(&read), "{other:?}");
    }
    let on_mac = |start| Read {
        boot: None,
        lasting: false,
        sockets: vec![binding::Socket {
            holders: [(100, start)].into(),
            ..alone(9).sockets[0].clone()
        }],
        unlisted: false,
    };
    assert_eq!(token(&on_mac(1)), token(&on_mac(1)));
    assert_ne!(
        token(&on_mac(1)),
        token(&on_mac(2)),
        "the same pid started again"
    );
}

/// The socket `id` alone on a kept lend's port, made in `cgroup`, read in
/// `boot`, its connection taken in that cgroup.
fn in_unit(id: u64, cgroup: u64, boot: u64) -> (binding::Read, binding::Took) {
    let mut read = alone(id);
    (read.boot, read.sockets[0].cgroup) = (Some(boot), Some(cgroup));
    (read, binding::Took::Cgroup(cgroup))
}

#[test]
fn a_job_approval_requires_both_its_listeners_and_its_taker() {
    let job = crate::job::Now {
        keep: crate::job::Keep {
            unit: "svrngs-keeper-coder.service".into(),
            files: "f1".into(),
        },
        whole: "f1".into(),
        scope: crate::job::Scope::Cgroups([4, 5].into()),
    };
    let (read, _) = in_unit(1, 4, 1);
    assert!(bound::job_approval(&job, &read, &binding::Took::Cgroup(4), Raw::Tcp).is_some());
    assert_eq!(
        bound::job_approval(&job, &read, &binding::Took::Cgroup(9), Raw::Tcp),
        None,
        "a foreign taker"
    );
    assert_eq!(
        bound::job_approval(&job, &read, &binding::Took::Waiting, Raw::Tcp),
        None,
        "an unknown taker"
    );
    let mut mixed = read;
    mixed.sockets.extend(in_unit(2, 9, 1).0.sockets);
    assert_eq!(
        bound::job_approval(&job, &mixed, &binding::Took::Cgroup(4), Raw::Tcp),
        None,
        "a foreign listener beside the unit's"
    );
}

/// A lend kept to a unit is renewed after it restarts, and only then (KEEP_SHARING_ON_RESTART §2); the door's half is
/// in tests/door/refusals.rs.
#[test]
fn a_lend_kept_to_a_unit_is_renewed_after_it_restarts_and_only_then() {
    use crate::job::{Keep, Now};
    use bound::Unsent;
    let dir = tempfile::tempdir().unwrap();
    let mut coder = Lend::carried("coder", "house").unwrap();
    coder.source = Source::Port(std::num::NonZeroU16::new(9001).unwrap());
    coder.terms.approved = binding::approve(&in_unit(1, 4, 1).0, None).ok();
    let unit = "svrngs-keeper-coder.service";
    let keep = Keep {
        unit: unit.into(),
        files: "f1".into(),
    };
    coder.terms.keep = Some(keep.clone());
    crate::lend::declare(dir.path(), &coder, None).unwrap();
    let now = || crate::lend::read(dir.path(), &coder.name).unwrap().unwrap();
    let job = |files: &str, cgroups: &[u64]| {
        let keep = Keep {
            unit: unit.into(),
            files: files.into(),
        };
        Ok(Now {
            keep,
            whole: files.into(),
            scope: crate::job::Scope::Cgroups(cgroups.iter().copied().collect()),
        })
    };
    let renewed = |lend: &Lend, read: &(binding::Read, binding::Took), job| {
        bound::renewed(dir.path(), lend, &keep, (read, job))
    };
    let another = Err(Unsent::Held(Hold::Another));
    let crashed = in_unit(2, 5, 1);
    assert_eq!(
        renewed(&now(), &crashed, job("f1", &[3, 5])),
        Ok(()),
        "a crash"
    );
    let had = now().terms;
    assert_eq!(
        had.approved.as_ref().map(|a| (&a.sockets, &a.cgroups)),
        Some((&[2].into(), &[5].into()))
    );
    assert_eq!(had.keep.as_ref(), Some(&keep), "the grant the same");
    let restarted = in_unit(3, 6, 2);
    assert_eq!(
        renewed(&now(), &restarted, job("f1", &[6])),
        Ok(()),
        "a restart in a new boot"
    );
    assert_eq!(now().terms.approved.unwrap().boot, Some(2));
    let kept = now();
    let other = in_unit(4, 9, 2);
    assert_eq!(
        renewed(&kept, &other, job("f1", &[6])),
        another,
        "another unit"
    );
    let mut stray = restarted.clone();
    stray.0.sockets.extend(in_unit(5, 9, 2).0.sockets);
    assert_eq!(
        renewed(&kept, &stray, job("f1", &[6])),
        another,
        "a stray beside"
    );
    let mut moved = in_unit(6, 6, 2);
    moved.0.sockets[0].at = std::net::Ipv6Addr::LOCALHOST.into();
    assert_eq!(
        renewed(&kept, &moved, job("f1", &[6])),
        another,
        "elsewhere"
    );
    assert_eq!(
        renewed(&kept, &in_unit(7, 7, 2), Err("it isn't running")),
        another
    );
    assert_eq!(now(), kept, "nothing written for any refusal");
    let changed = renewed(&kept, &in_unit(8, 10, 2), job("f2", &[10]));
    assert_eq!(
        changed,
        Err(Unsent::Held(Hold::Changed)),
        "its files changed"
    );
    let listed = (in_unit(8, 10, 2).0, binding::Took::Datagram);
    assert_eq!(
        renewed(&kept, &listed, job("f1", &[10])),
        another,
        "no taker read"
    );
    assert_eq!(now(), kept);
    let since = binding::approve(&in_unit(9, 11, 2).0, None).unwrap();
    crate::share::reapproved(dir.path(), &coder.name, (since, Some(keep.clone())), None).unwrap();
    let raced = renewed(&kept, &in_unit(10, 12, 2), job("f1", &[12]));
    assert_eq!(
        raced, another,
        "lost to an approval that doesn't cover the read"
    );
    assert_eq!(
        renewed(&kept, &in_unit(9, 11, 2), job("f1", &[11])),
        Ok(()),
        "carried by it"
    );
    crate::lend::mutate(dir.path(), &coder.name, |l| {
        l.terms.approved.as_mut().unwrap().held = true
    })
    .unwrap();
    let held = now();
    assert_eq!(
        renewed(&held, &in_unit(11, 13, 2), job("f1", &[13])),
        another,
        "held"
    );
    assert_eq!(now(), held, "still held");
    assert!(
        crate::lend::withdraw(dir.path(), &coder.name).unwrap(),
        "svrngs unshare"
    );
    let stopped = renewed(&kept, &in_unit(12, 14, 2), job("f1", &[14]));
    assert_eq!(stopped, another, "stopped");
    assert!(
        crate::lend::read(dir.path(), &coder.name)
            .unwrap()
            .is_none(),
        "stays stopped"
    );
    crate::lend::declare(dir.path(), &kept, None).unwrap();
    let recreated = now();
    assert_eq!(
        renewed(&kept, &in_unit(12, 14, 2), job("f1", &[14])),
        another,
        "a renewal cannot write over a byte-for-byte redeclaration"
    );
    assert_eq!(now().terms.approved, recreated.terms.approved);
}

/// What an approval of `read` reads, each socket shown as one program, and
/// followed as `follows`.
fn answering_as(
    read: &(binding::Read, binding::Took),
    follows: Option<crate::lend::Follows>,
) -> crate::iroh::PortAnswer {
    let shown = |s: &binding::Socket| {
        let program = "serve".into();
        let (pid, start, folder) = (7, 7, None);
        (
            s.id,
            crate::lend::Answer::Program {
                pid,
                start,
                program,
                folder,
            },
        )
    };
    let shown = read.0.sockets.iter().map(shown).collect();
    let (read, follows) = (read.0.clone(), follows);
    Ok(crate::uid::Answering {
        read,
        shown,
        follows,
        ..Default::default()
    })
}

/// `/usr/bin/<name>` run by the account `account`, as an approval follows it.
fn program(account: u32, name: &str) -> Option<crate::lend::Follows> {
    let path = format!("/usr/bin/{name}").into();
    let command = "server.js".into();
    Some(crate::lend::Follows::Program {
        account,
        path,
        command,
    })
}

/// `node <script>` started in /app, as an approval follows it
/// ([`crate::uid::command`]).
fn node(script: &str) -> Option<crate::lend::Follows> {
    let argv = ["node".into(), script.into()];
    let at = std::path::Path::new("/app");
    let command = crate::uid::command(&argv, at, |p| p.starts_with(at));
    let (account, path) = (1000, "/usr/bin/node".into());
    Some(crate::lend::Follows::Program {
        account,
        path,
        command,
    })
}

/// **A lend from before approvals is approved by svrngs itself for what answers on its port, and nothing there is
/// away** (the operator, 2026-12-05).
#[test]
fn a_lend_from_before_approvals_is_approved_by_svrngs_for_what_answers() {
    use bound::Unsent;
    let dir = tempfile::tempdir().unwrap();
    let mut old = Lend::carried("old", "house").unwrap();
    old.source = Source::Port(std::num::NonZeroU16::new(9001).unwrap());
    crate::lend::declare(dir.path(), &old, None).unwrap();
    let now = || crate::lend::read(dir.path(), &old.name).unwrap().unwrap();
    let served = program(1000, "serve");
    let adopted = |lend: &Lend, read: &(binding::Read, binding::Took)| {
        bound::adopted(
            dir.path(),
            lend,
            read,
            answering_as(read, served.clone()),
            bound::Vouch::Follows,
        )
    };
    let unapproved = Err(Unsent::Held(Hold::Unapproved));
    let nothing = binding::Read {
        sockets: Vec::new(),
        ..alone(1)
    };
    let nothing = (nothing, binding::Took::Datagram);
    assert_eq!(
        adopted(&now(), &nothing),
        Err(Unsent::Away),
        "nothing answers"
    );
    let elsewhere = (alone(1), binding::Took::Cgroup(9));
    assert_eq!(adopted(&now(), &elsewhere), unapproved, "taken elsewhere");
    assert_eq!(now().terms.approved, None, "nothing written");
    let judged = now();
    assert_eq!(adopted(&judged, &in_unit(1, 4, 1)), Ok(()), "approved");
    let terms = now().terms;
    let approved = terms.approved.as_ref().map(|a| (&a.sockets, &a.cgroups));
    assert_eq!(approved, Some((&[1].into(), &[4].into())));
    assert_eq!(terms.follows, served, "what it follows written with it");
    let kept = std::fs::read_to_string(dir.path().join(crate::events::FILE)).unwrap();
    let written = kept.lines().last().unwrap();
    assert!(
        written.contains("door/bound.rs") && written.contains(r#""approved":"added""#),
        "{written}"
    );
    let since = binding::approve(&in_unit(2, 5, 1).0, None).unwrap();
    crate::share::reapproved(dir.path(), &old.name, (since, None), None).unwrap();
    assert_eq!(
        adopted(&judged, &in_unit(3, 6, 1)),
        unapproved,
        "not over theirs"
    );
    assert_eq!(
        adopted(&judged, &in_unit(2, 5, 1)),
        Ok(()),
        "carried by theirs"
    );
    assert_eq!(now().terms.follows, None, "theirs kept");
}

/// **An approval follows its program's command line, not only its runtime** (the operator, 2026-12-05): `node other.js`
/// held where `server.js` was.
#[test]
fn an_approval_follows_its_command_line_so_another_script_on_one_runtime_is_held() {
    use bound::Unsent;
    let dir = tempfile::tempdir().unwrap();
    let mut serve = Lend::carried("serve", "house").unwrap();
    serve.source = Source::Port(std::num::NonZeroU16::new(9001).unwrap());
    serve.terms.approved = binding::approve(&in_unit(1, 4, 1).0, None).ok();
    serve.terms.follows = node("server.js");
    crate::lend::declare(dir.path(), &serve, None).unwrap();
    let now = || crate::lend::read(dir.path(), &serve.name).unwrap().unwrap();
    let runs = |read: &(binding::Read, binding::Took), script| {
        bound::adopted(
            dir.path(),
            &now(),
            read,
            answering_as(read, node(script)),
            bound::Vouch::Follows,
        )
    };
    let judged = now();
    let other = runs(&in_unit(3, 6, 1), "other.js");
    assert_eq!(other, Err(Unsent::Held(Hold::Another)), "another script");
    assert_eq!(now(), judged, "nothing written");
    assert_eq!(runs(&in_unit(2, 5, 1), "server.js"), Ok(()), "restarted");
}

/// **An approval follows its program through restarts, and only its program** (the operator, 2026-12-05): same
/// executable, account, service.
#[test]
fn an_approval_follows_its_program_through_restarts_and_only_its_program() {
    use crate::lend::Follows;
    use bound::Unsent;
    let dir = tempfile::tempdir().unwrap();
    let mut serve = Lend::carried("serve", "house").unwrap();
    serve.source = Source::Port(std::num::NonZeroU16::new(9001).unwrap());
    serve.terms.approved = binding::approve(&in_unit(1, 4, 1).0, None).ok();
    serve.terms.follows = program(1000, "serve");
    crate::lend::declare(dir.path(), &serve, None).unwrap();
    let now = || crate::lend::read(dir.path(), &serve.name).unwrap().unwrap();
    let adopted = |lend: &Lend, read: &(binding::Read, binding::Took), follows| {
        bound::adopted(
            dir.path(),
            lend,
            read,
            answering_as(read, follows),
            bound::Vouch::Follows,
        )
    };
    let another = Err(Unsent::Held(Hold::Another));
    let restarted = in_unit(2, 5, 1);
    assert_eq!(
        adopted(&now(), &restarted, program(1000, "serve")),
        Ok(()),
        "started again"
    );
    let approved = now().terms.approved.unwrap();
    assert_eq!(
        (approved.sockets, approved.cgroups),
        ([2].into(), [5].into())
    );
    let judged = now();
    let other = in_unit(3, 6, 1);
    assert_eq!(
        adopted(&judged, &other, program(1000, "other")),
        another,
        "another executable"
    );
    assert_eq!(
        adopted(&judged, &other, program(1001, "serve")),
        another,
        "another account"
    );
    assert_eq!(adopted(&judged, &other, None), another, "can't be told");
    let mut moved = other.clone();
    moved.0.sockets[0].at = std::net::Ipv6Addr::LOCALHOST.into();
    assert_eq!(
        adopted(&judged, &moved, program(1000, "serve")),
        another,
        "elsewhere"
    );
    assert_eq!(now(), judged, "nothing written for any refusal");
    crate::lend::mutate(dir.path(), &serve.name, |l| {
        l.terms.approved.as_mut().unwrap().held = true;
    })
    .unwrap();
    assert_eq!(
        adopted(&now(), &other, program(1000, "serve")),
        another,
        "held"
    );
    let theirs = |account: &str, unit: Option<&str>| {
        let unit = unit.map(str::to_owned);
        let account = account.into();
        Some(Follows::Account { account, unit })
    };
    let web = Some("/system.slice/web.service");
    crate::lend::mutate(dir.path(), &serve.name, |l| {
        l.terms.approved.as_mut().unwrap().held = false;
        l.terms.follows = theirs("65534", web);
    })
    .unwrap();
    let others = [
        (theirs("65533", web), "another account's"),
        (
            theirs("65534", Some("/system.slice/mail.service")),
            "another service",
        ),
        (theirs("65534", None), "in no service"),
    ];
    for (follows, why) in others {
        assert_eq!(adopted(&now(), &other, follows), another, "{why}");
    }
    assert_eq!(
        adopted(&now(), &other, theirs("65534", web)),
        Ok(()),
        "the same account's, in the same service"
    );
}

/// **An approval made before svrngs recorded what it follows has it recorded only from a read that carries it** (the
/// operator, 2026-12-05).
#[test]
fn an_approval_from_before_follows_is_given_what_it_follows_only_from_a_read_it_carries() {
    use crate::lend::Follows;
    use bound::Unsent;
    let dir = tempfile::tempdir().unwrap();
    let mut serve = Lend::carried("serve", "house").unwrap();
    serve.source = Source::Port(std::num::NonZeroU16::new(9001).unwrap());
    let approved = in_unit(1, 4, 1);
    serve.terms.approved = binding::approve(&approved.0, None).ok();
    crate::lend::declare(dir.path(), &serve, None).unwrap();
    let now = || crate::lend::read(dir.path(), &serve.name).unwrap().unwrap();
    let followed = |read: &(binding::Read, binding::Took), follows| {
        bound::followed(dir.path(), &now(), &approved.1, answering_as(read, follows))
    };
    followed(&in_unit(3, 6, 1), program(1000, "other"));
    assert_eq!(now().terms.follows, None, "another program's read");
    followed(&approved, program(1000, "serve"));
    assert_eq!(now().terms.follows, program(1000, "serve"));
    let restarted = bound::adopted(
        dir.path(),
        &now(),
        &in_unit(2, 5, 1),
        answering_as(&in_unit(2, 5, 1), program(1000, "serve")),
        bound::Vouch::Follows,
    );
    assert_eq!(restarted, Ok(()), "its restart followed");
    crate::lend::mutate(dir.path(), &serve.name, |l| l.terms.follows = None).unwrap();
    let approved = in_unit(2, 5, 1);
    bound::followed(
        dir.path(),
        &now(),
        &approved.1,
        answering_as(&approved, None),
    );
    assert_eq!(
        now().terms.follows,
        Some(Follows::Nothing),
        "nothing to follow"
    );
    let again = in_unit(7, 8, 1);
    let held = bound::adopted(
        dir.path(),
        &now(),
        &again,
        answering_as(&again, None),
        bound::Vouch::Follows,
    );
    assert_eq!(held, Err(Unsent::Held(Hold::Another)));
}

/// A UDP lend `name` declared in `dir`, approved for [`in_unit`]`(1, 4, 1)`, one flow open to it, read through `wire`.
async fn a_udp_lend(
    name: &str,
    (wire, key): (&crate::node::Wire, crate::iroh::PublicKey),
    dir: &std::path::Path,
    terms: impl FnOnce(&mut crate::lend::Terms),
) -> (Lend, bound::Flow, std::net::SocketAddr, Using) {
    let service = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let at = service.local_addr().unwrap();
    let mut lend = Lend::carried(name, "house").unwrap();
    lend.source = Source::Raw(Raw::Udp, std::num::NonZeroU16::new(at.port()).unwrap());
    lend.terms.approved = binding::approve(&in_unit(1, 4, 1).0, None).ok();
    terms(&mut lend.terms);
    crate::lend::declare(dir, &lend, None).unwrap();
    wire.reads(key, at.port(), Ok(in_unit(1, 4, 1)));
    let using = Using::spawn(None).0;
    let socket = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let from = socket.local_addr().unwrap();
    let flow = bound::Flow::open(socket, (at, &using, &lend.name)).await;
    (lend, flow.unwrap(), from, using)
}

/// **A UDP lend follows its program through restarts as a TCP one does** (ruling can-d1d1e715a03f B).
#[tokio::test]
async fn a_udp_lend_follows_its_program_through_restarts() {
    let (wire, dir) = (crate::node::Wire::default(), tempfile::tempdir().unwrap());
    let key = crate::iroh::SecretKey::from_bytes(&[10; 32]).public();
    let net = wire.net(key);
    let follows = |t: &mut crate::lend::Terms| t.follows = program(1000, "serve");
    let (game, flow, ..) = a_udp_lend("game", (&wire, key), dir.path(), follows).await;
    let port = game.port().unwrap().get();
    let now = || crate::lend::read(dir.path(), &game.name).unwrap().unwrap();
    let net: &dyn crate::iroh::Net = &net;
    let before = now();
    let restarted = in_unit(2, 5, 1);
    wire.answers(key, port, answering_as(&restarted, program(1000, "serve")));
    wire.reads(key, port, Ok(restarted));
    let check = flow.check((net, dir.path(), &before)).await;
    assert_eq!(check, Ok(()), "the same program started again");
    let approved = now().terms.approved.unwrap();
    assert_eq!((approved.sockets, approved.held), ([2].into(), false));
    let stale = flow.check((net, dir.path(), &before)).await;
    assert_eq!(
        stale,
        Ok(()),
        "a flow judged against the approval before it"
    );
}

/// **A bundled UDP lend records its program and follows it through restarts and a reboot**: a game's second port.
#[tokio::test]
async fn a_bundled_udp_lend_records_its_program_and_follows_it_through_restarts() {
    let (wire, dir) = (crate::node::Wire::default(), tempfile::tempdir().unwrap());
    let key = crate::iroh::SecretKey::from_bytes(&[32; 32]).public();
    let net = wire.net(key);
    let mut main = Lend::carried("valheim", "house").unwrap();
    main.source = Source::Raw(Raw::Udp, std::num::NonZeroU16::new(2456).unwrap());
    crate::lend::declare(dir.path(), &main, None).unwrap();
    let bundled = |t: &mut crate::lend::Terms| t.part_of = Some(main.name.clone());
    let (game, flow, ..) = a_udp_lend("valheim-2457", (&wire, key), dir.path(), bundled).await;
    let port = game.port().unwrap().get();
    let now = || crate::lend::read(dir.path(), &game.name).unwrap().unwrap();
    let net: &dyn crate::iroh::Net = &net;
    let first = in_unit(1, 4, 1);
    wire.answers(key, port, answering_as(&first, program(1000, "serve")));
    let check = flow.check((net, dir.path(), &now())).await;
    assert_eq!(check, Ok(()), "carried as approved");
    assert_eq!(
        now().terms.follows,
        program(1000, "serve"),
        "the program it follows recorded"
    );
    let restarted = in_unit(2, 5, 1);
    wire.answers(key, port, answering_as(&restarted, program(1000, "serve")));
    wire.reads(key, port, Ok(restarted));
    let check = flow.check((net, dir.path(), &now())).await;
    assert_eq!(check, Ok(()), "the same program started again");
    let approved = now().terms.approved.unwrap();
    assert_eq!((approved.sockets, approved.held), ([2].into(), false));
    let (mut empty, _) = in_unit(9, 9, 2);
    empty.sockets.clear();
    wire.reads(key, port, Ok((empty, binding::Took::Datagram)));
    wire.answers(key, port, Ok(crate::uid::Answering::default()));
    let check = flow.check((net, dir.path(), &now())).await;
    assert_eq!(check, Err(bound::Unsent::Away), "stopped across a reboot");
    let back = in_unit(3, 6, 2);
    wire.answers(key, port, answering_as(&back, program(1000, "serve")));
    wire.reads(key, port, Ok(back));
    let check = flow.check((net, dir.path(), &now())).await;
    assert_eq!(check, Ok(()), "back in the new boot");
    let approved = now().terms.approved.unwrap();
    assert_eq!(
        (approved.sockets, approved.boot, approved.held),
        ([3].into(), Some(2), false)
    );
}

/// **A flow judged against an approval svrngs has since renewed writes its lend's file no more**, however steady its
/// traffic: no revision, no event.
#[tokio::test]
async fn a_stale_flow_under_steady_traffic_writes_its_lend_s_file_at_most_once() {
    let (wire, dir) = (crate::node::Wire::default(), tempfile::tempdir().unwrap());
    let key = crate::iroh::SecretKey::from_bytes(&[14; 32]).public();
    let net = wire.net(key);
    let follows = |t: &mut crate::lend::Terms| t.follows = program(1000, "serve");
    let (game, flow, ..) = a_udp_lend("game", (&wire, key), dir.path(), follows).await;
    let port = game.port().unwrap().get();
    let before = crate::lend::read(dir.path(), &game.name).unwrap().unwrap();
    let revision = || crate::lend::revision(dir.path(), &game.name).unwrap();
    let first = revision();
    let restarted = in_unit(2, 5, 1);
    wire.answers(key, port, answering_as(&restarted, program(1000, "serve")));
    wire.reads(key, port, Ok(restarted));
    let net: &dyn crate::iroh::Net = &net;
    let (queue, mut more) = tokio::sync::mpsc::channel(4);
    for _ in 0..20 {
        queue.try_send(vec![1]).unwrap();
        let sent = flow
            .send((net, dir.path(), &before), vec![0], &mut more)
            .await;
        assert_eq!(sent, Ok(()), "carried by the approval renewed");
    }
    assert_eq!(revision(), first + 1, "renewed once, then left as it is");
    let events = std::fs::read_to_string(dir.path().join("events.jsonl")).unwrap_or_default();
    let written = events
        .lines()
        .filter(|l| l.contains("lend-written"))
        .count();
    assert_eq!(written, 2, "declared, then renewed");
}

/// **A flow's send under steady traffic yields at its sweep**, so its loop re-reads its lend (`udp::SWEEP`).
#[tokio::test(start_paused = true)]
async fn a_flow_s_send_under_steady_traffic_yields_at_its_sweep() {
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    let (wire, dir) = (crate::node::Wire::default(), tempfile::tempdir().unwrap());
    let key = crate::iroh::SecretKey::from_bytes(&[15; 32]).public();
    let net = wire.net(key);
    let read = |t: &mut crate::lend::Terms| t.follows = Some(crate::lend::Follows::Nothing);
    let (game, flow, ..) = a_udp_lend("game", (&wire, key), dir.path(), read).await;
    let (queue, mut more) = tokio::sync::mpsc::channel(4);
    let fed = std::sync::Arc::new(AtomicUsize::new(0));
    let feeding = fed.clone();
    let feeder = tokio::spawn(async move {
        while feeding.load(SeqCst) < 1000 && queue.send(vec![1]).await.is_ok() {
            feeding.fetch_add(1, SeqCst);
            tokio::time::advance(std::time::Duration::from_millis(10)).await;
        }
    });
    let net: &dyn crate::iroh::Net = &net;
    let sent = flow
        .send((net, dir.path(), &game), vec![0], &mut more)
        .await;
    assert_eq!(sent, Ok(()));
    let fed = fed.load(SeqCst);
    assert!(
        fed < 1000,
        "sent until its traffic stopped: {fed} packets fed"
    );
    feeder.abort();
}

/// **A flow judging an approval svrngs has since renewed holds the lend where another program is on its port**, judged
/// by the file's own approval.
#[tokio::test]
async fn a_stale_flow_that_sees_another_program_holds_its_lend_in_its_file() {
    use bound::Unsent;
    let (wire, dir) = (crate::node::Wire::default(), tempfile::tempdir().unwrap());
    let key = crate::iroh::SecretKey::from_bytes(&[16; 32]).public();
    let net = wire.net(key);
    let follows = |t: &mut crate::lend::Terms| t.follows = program(1000, "serve");
    let (game, flow, ..) = a_udp_lend("game", (&wire, key), dir.path(), follows).await;
    let port = game.port().unwrap().get();
    let now = || crate::lend::read(dir.path(), &game.name).unwrap().unwrap();
    let runs = |id, cgroup, follows| {
        let read = in_unit(id, cgroup, 1);
        wire.answers(key, port, answering_as(&read, follows));
        wire.reads(key, port, Ok(read));
    };
    let net: &dyn crate::iroh::Net = &net;
    let before = now();
    runs(2, 5, program(1000, "serve"));
    assert_eq!(
        flow.check((net, dir.path(), &now())).await,
        Ok(()),
        "renewed"
    );
    runs(3, 6, program(1000, "other"));
    let check = flow.check((net, dir.path(), &before)).await;
    assert_eq!(check, Err(Unsent::Held(Hold::Another)), "another program");
    assert!(now().terms.approved.unwrap().held, "held in its file");
}

/// **Another program a UDP lend's check sees holds it in its file**, though nothing answers by the read that would
/// follow it.
#[tokio::test]
async fn another_program_seen_holds_a_udp_lend_though_gone_by_the_read_that_would_follow_it() {
    use bound::Unsent;
    let (wire, dir) = (crate::node::Wire::default(), tempfile::tempdir().unwrap());
    let key = crate::iroh::SecretKey::from_bytes(&[17; 32]).public();
    let net = wire.net(key);
    let follows = |t: &mut crate::lend::Terms| t.follows = program(1000, "serve");
    let (game, flow, ..) = a_udp_lend("game", (&wire, key), dir.path(), follows).await;
    let port = game.port().unwrap().get();
    let now = || crate::lend::read(dir.path(), &game.name).unwrap().unwrap();
    wire.reads(key, port, Ok(in_unit(3, 6, 1)));
    wire.answers(key, port, Ok(crate::uid::Answering::default()));
    let net: &dyn crate::iroh::Net = &net;
    let check = flow.check((net, dir.path(), &now())).await;
    assert_eq!(
        check,
        Err(Unsent::Held(Hold::Another)),
        "the check's hold stands"
    );
    assert!(now().terms.approved.unwrap().held, "held in its file");
}

/// **A followed UDP lend stopped across a reboot is away, not held**, and its program back in the new boot carries it.
#[tokio::test]
async fn a_followed_udp_lend_stopped_across_a_reboot_is_away_and_its_program_back_carries_it() {
    use bound::Unsent;
    let (wire, dir) = (crate::node::Wire::default(), tempfile::tempdir().unwrap());
    let key = crate::iroh::SecretKey::from_bytes(&[29; 32]).public();
    let net = wire.net(key);
    let follows = |t: &mut crate::lend::Terms| t.follows = program(1000, "serve");
    let (game, flow, ..) = a_udp_lend("game", (&wire, key), dir.path(), follows).await;
    let port = game.port().unwrap().get();
    let now = || crate::lend::read(dir.path(), &game.name).unwrap().unwrap();
    let net: &dyn crate::iroh::Net = &net;
    let (mut empty, _) = in_unit(9, 9, 2);
    empty.sockets.clear();
    wire.reads(key, port, Ok((empty, binding::Took::Datagram)));
    wire.answers(key, port, Ok(crate::uid::Answering::default()));
    let check = flow.check((net, dir.path(), &now())).await;
    assert_eq!(check, Err(Unsent::Away), "stopped after a reboot");
    assert!(!now().terms.approved.unwrap().held, "not held in its file");
    let back = in_unit(5, 8, 2);
    wire.answers(key, port, answering_as(&back, program(1000, "serve")));
    wire.reads(key, port, Ok(back));
    let check = flow.check((net, dir.path(), &now())).await;
    assert_eq!(check, Ok(()), "its program back in the new boot");
    let approved = now().terms.approved.unwrap();
    assert_eq!(
        (approved.sockets, approved.boot, approved.held),
        ([5].into(), Some(2), false)
    );
}

/// **Another program on a UDP lend's port holds it in its file until its lender approves again**, its own program back
/// too (SHARE_BINDING_REVIEWS §6 #3).
#[tokio::test]
async fn another_program_on_a_udp_lend_s_port_holds_it_in_its_file() {
    use bound::Unsent;
    let (wire, dir) = (crate::node::Wire::default(), tempfile::tempdir().unwrap());
    let key = crate::iroh::SecretKey::from_bytes(&[12; 32]).public();
    let net = wire.net(key);
    let follows = |t: &mut crate::lend::Terms| t.follows = program(1000, "serve");
    let (game, flow, ..) = a_udp_lend("game", (&wire, key), dir.path(), follows).await;
    let port = game.port().unwrap().get();
    let now = || crate::lend::read(dir.path(), &game.name).unwrap().unwrap();
    let runs = |id, cgroup, follows| {
        let read = in_unit(id, cgroup, 1);
        wire.answers(key, port, answering_as(&read, follows));
        wire.reads(key, port, Ok(read));
    };
    let net: &dyn crate::iroh::Net = &net;
    runs(3, 6, program(1000, "other"));
    let check = flow.check((net, dir.path(), &now())).await;
    assert_eq!(check, Err(Unsent::Held(Hold::Another)), "another program");
    assert!(now().terms.approved.unwrap().held, "held in its file");
    runs(4, 7, program(1000, "serve"));
    let check = flow.check((net, dir.path(), &now())).await;
    assert_eq!(
        check,
        Err(Unsent::Held(Hold::Another)),
        "its own program back"
    );
    assert!(now().terms.approved.unwrap().held, "still held");
}

/// A Mac's UDP read: a socket at 127.0.0.1 for each of `holders`, judged by its holder, as ntstat gives it.
fn by_holders(holders: &[(u32, u64)]) -> (binding::Read, binding::Took) {
    let socket = |(id, holder): (usize, &(u32, u64))| binding::Socket {
        id: id as u64,
        cgroup: None,
        holders: [*holder].into(),
        ..alone(0).sockets[0].clone()
    };
    let sockets = holders.iter().enumerate().map(socket).collect();
    let read = binding::Read {
        lasting: false,
        sockets,
        ..alone(0)
    };
    (read, binding::Took::Datagram)
}

/// **A held lend is approved again by svrngs's record only for the forwarder Podman names, started again alone**
/// (can-fbff7f52417d).
#[test]
fn a_held_lend_is_approved_again_by_svrngs_s_record_only_for_its_forwarder_started_again_alone() {
    use bound::{Unsent, Vouch};
    let dir = tempfile::tempdir().unwrap();
    let mut game = Lend::carried("game", "house").unwrap();
    game.source = Source::Raw(Raw::Udp, std::num::NonZeroU16::new(9001).unwrap());
    game.terms.approved = binding::approve(&by_holders(&[(70, 1)]).0, None).ok();
    game.terms.approved.as_mut().unwrap().held = true;
    game.terms.follows = program(501, "gvproxy");
    crate::lend::declare(dir.path(), &game, None).unwrap();
    let now = || crate::lend::read(dir.path(), &game.name).unwrap().unwrap();
    let vouched = |read: &(binding::Read, binding::Took), follows, vouch| {
        bound::adopted(dir.path(), &now(), read, answering_as(read, follows), vouch)
    };
    let (held, gvproxy) = (Err(Unsent::Held(Hold::Another)), || program(501, "gvproxy"));
    let restarted = by_holders(&[(77, 1)]);
    assert_eq!(
        vouched(&restarted, gvproxy(), Vouch::Follows),
        held,
        "followed"
    );
    let other = Vouch::Started(78);
    assert_eq!(
        vouched(&restarted, gvproxy(), other),
        held,
        "not the forwarder Podman names"
    );
    let beside = by_holders(&[(77, 1), (90, 1)]);
    assert_eq!(
        vouched(&beside, gvproxy(), Vouch::Started(77)),
        held,
        "another beside it"
    );
    let approved = by_holders(&[(70, 1)]);
    let made = vouched(&approved, gvproxy(), Vouch::Started(70));
    assert_eq!(
        made, held,
        "the forwarder it approved runs on: another program made the hold"
    );
    let theirs = vouched(&restarted, program(501, "other"), Vouch::Started(77));
    assert_eq!(theirs, held, "an approval that wasn't the forwarder's");
    let again = vouched(&restarted, gvproxy(), Vouch::Started(77));
    assert_eq!(again, Ok(()), "its forwarder started again, alone");
    let approved = now().terms.approved.unwrap();
    assert_eq!(
        (approved.processes, approved.held),
        ([(77, 1)].into(), false)
    );
}

/// **A UDP lend kept to a unit is renewed after it restarts**, as Give's Quadlet container on Linux: pasta's sockets
/// are the unit's.
#[tokio::test]
async fn a_udp_lend_kept_to_a_unit_is_renewed_after_it_restarts() {
    use crate::job::{Keep, Now, Scope};
    use bound::Unsent;
    let (wire, dir) = (crate::node::Wire::default(), tempfile::tempdir().unwrap());
    let key = crate::iroh::SecretKey::from_bytes(&[11; 32]).public();
    let net = wire.net(key);
    let unit = "game.service";
    let keep = Keep {
        unit: unit.into(),
        files: "f1".into(),
    };
    let kept = |t: &mut crate::lend::Terms| t.keep = Some(keep.clone());
    let (game, flow, from, _using) = a_udp_lend("game", (&wire, key), dir.path(), kept).await;
    let port = game.port().unwrap().get();
    let now = || crate::lend::read(dir.path(), &game.name).unwrap().unwrap();
    let job = Now {
        keep: keep.clone(),
        whole: "f1".into(),
        scope: Scope::Cgroups([5].into()),
    };
    wire.jobs(key, unit, Ok(job));
    let pasta = |id, cgroup| {
        let (mut read, took) = in_unit(id, cgroup, 1);
        let socket = binding::Socket {
            peer: binding::Peer::To(from),
            ..in_unit(id + 1, cgroup, 1).0.sockets[0].clone()
        };
        read.sockets.push(socket);
        wire.reads(key, port, Ok((read, took)));
    };
    let net: &dyn crate::iroh::Net = &net;
    pasta(2, 5);
    let check = flow.check((net, dir.path(), &now())).await;
    assert_eq!(check, Ok(()), "renewed by its unit");
    let approved = now().terms.approved.unwrap();
    assert_eq!(
        (approved.sockets, approved.cgroups),
        ([2, 3].into(), [5].into())
    );
    assert_eq!(wire.asked_jobs(key), [(unit.to_string(), Some(5))]);
    pasta(4, 9);
    let check = flow.check((net, dir.path(), &now())).await;
    assert_eq!(check, Err(Unsent::Held(Hold::Another)), "another unit's");
    assert!(now().terms.approved.unwrap().held, "held in its file");
}

/// **A UDP lend kept to a unit, stopped across a reboot, is away, not held**, and renewed once its unit runs it again.
#[tokio::test]
async fn a_kept_udp_lend_stopped_across_a_reboot_is_away_and_renewed_once_its_unit_runs_it() {
    use crate::job::{Keep, Now, Scope};
    use bound::Unsent;
    let (wire, dir) = (crate::node::Wire::default(), tempfile::tempdir().unwrap());
    let key = crate::iroh::SecretKey::from_bytes(&[30; 32]).public();
    let net = wire.net(key);
    let unit = "valheim.service";
    let keep = Keep {
        unit: unit.into(),
        files: "f1".into(),
    };
    let kept = |t: &mut crate::lend::Terms| t.keep = Some(keep.clone());
    let (game, flow, ..) = a_udp_lend("valheim", (&wire, key), dir.path(), kept).await;
    let port = game.port().unwrap().get();
    let now = || crate::lend::read(dir.path(), &game.name).unwrap().unwrap();
    let net: &dyn crate::iroh::Net = &net;
    let (mut empty, _) = in_unit(9, 9, 2);
    empty.sockets.clear();
    wire.reads(key, port, Ok((empty, binding::Took::Datagram)));
    let check = flow.check((net, dir.path(), &now())).await;
    assert_eq!(check, Err(Unsent::Away), "stopped after a reboot");
    assert!(!now().terms.approved.unwrap().held, "not held in its file");
    let job = Now {
        keep: keep.clone(),
        whole: "f1".into(),
        scope: Scope::Cgroups([5].into()),
    };
    wire.jobs(key, unit, Ok(job));
    let (read, _) = in_unit(2, 5, 2);
    wire.reads(key, port, Ok((read, binding::Took::Datagram)));
    let check = flow.check((net, dir.path(), &now())).await;
    assert_eq!(check, Ok(()), "its unit runs it in the new boot");
    let approved = now().terms.approved.unwrap();
    assert_eq!(
        (approved.cgroups, approved.boot, approved.held),
        ([5].into(), Some(2), false)
    );
}

/// **Another program on a followed UDP lend's port after a reboot holds it in its file**, as in the boot it was approved.
#[tokio::test]
async fn another_program_on_a_followed_udp_lend_s_port_after_a_reboot_holds_it() {
    use bound::Unsent;
    let (wire, dir) = (crate::node::Wire::default(), tempfile::tempdir().unwrap());
    let key = crate::iroh::SecretKey::from_bytes(&[31; 32]).public();
    let net = wire.net(key);
    let follows = |t: &mut crate::lend::Terms| t.follows = program(1000, "serve");
    let (game, flow, ..) = a_udp_lend("game", (&wire, key), dir.path(), follows).await;
    let port = game.port().unwrap().get();
    let now = || crate::lend::read(dir.path(), &game.name).unwrap().unwrap();
    let net: &dyn crate::iroh::Net = &net;
    let other = in_unit(5, 8, 2);
    wire.answers(key, port, answering_as(&other, program(1000, "other")));
    wire.reads(key, port, Ok(other));
    let check = flow.check((net, dir.path(), &now())).await;
    assert_eq!(check, Err(Unsent::Held(Hold::Another)), "another program");
    assert!(now().terms.approved.unwrap().held, "held in its file");
}

/// **A TCP lend kept to a unit is renewed when listed after the unit restarts**, as at start and on a home page.
#[tokio::test]
async fn a_tcp_lend_kept_to_a_unit_is_renewed_when_listed_after_it_restarts() {
    use crate::job::{Keep, Now, Scope};
    use bound::Unsent;
    let (wire, dir) = (crate::node::Wire::default(), tempfile::tempdir().unwrap());
    let key = crate::iroh::SecretKey::from_bytes(&[12; 32]).public();
    let net = wire.net(key);
    let mut embed = Lend::carried("embed", "house").unwrap();
    embed.source = Source::Port(std::num::NonZeroU16::new(8101).unwrap());
    embed.terms.approved = binding::approve(&in_unit(1, 4, 1).0, None).ok();
    let unit = "svrngs-keeper-embed.service";
    let keep = Keep {
        unit: unit.into(),
        files: "f1".into(),
    };
    embed.terms.keep = Some(keep.clone());
    crate::lend::declare(dir.path(), &embed, None).unwrap();
    let now = || crate::lend::read(dir.path(), &embed.name).unwrap().unwrap();
    let _service = wire.listen(key, 8101);
    let job = Now {
        keep,
        whole: "f1".into(),
        scope: Scope::Cgroups([5].into()),
    };
    wire.jobs(key, unit, Ok(job));
    let net: &dyn crate::iroh::Net = &net;
    let (using, _ended) = Using::spawn(None);
    wire.reads(key, 8101, Ok(in_unit(2, 9, 2)));
    let listed = bound::Target((net, dir.path(), &now()))
        .probe(&using)
        .await
        .unwrap();
    assert_eq!(
        listed,
        (Some(true), Err(Unsent::Held(Hold::Another))),
        "another unit's"
    );
    wire.reads(key, 8101, Ok(in_unit(3, 5, 2)));
    let listed = bound::Target((net, dir.path(), &now()))
        .probe(&using)
        .await
        .unwrap();
    assert_eq!(
        listed,
        (Some(true), Ok(())),
        "renewed by its unit, restarted"
    );
    let approved = now().terms.approved.unwrap();
    assert_eq!(
        (approved.sockets, approved.cgroups, approved.held),
        ([3].into(), [5].into(), false)
    );
}

/// **A kept UDP lend whose program starts again letting another account listen beside it isn't renewed**, as Share
/// refuses it.
#[tokio::test]
async fn a_kept_udp_lend_another_account_could_listen_beside_is_not_renewed() {
    use crate::job::{Keep, Now, Scope};
    use bound::Unsent;
    let (wire, dir) = (crate::node::Wire::default(), tempfile::tempdir().unwrap());
    let key = crate::iroh::SecretKey::from_bytes(&[13; 32]).public();
    let net = wire.net(key);
    let keep = Keep {
        unit: "game.service".into(),
        files: "f1".into(),
    };
    let kept = |t: &mut crate::lend::Terms| t.keep = Some(keep.clone());
    let (game, flow, ..) = a_udp_lend("game", (&wire, key), dir.path(), kept).await;
    let port = game.port().unwrap().get();
    let now = || crate::lend::read(dir.path(), &game.name).unwrap().unwrap();
    let scope = Scope::Cgroups([5].into());
    let whole = "f1".into();
    wire.jobs(key, "game.service", Ok(Now { keep, whole, scope }));
    let restarted = in_unit(2, 5, 1);
    let mut beside = answering_as(&restarted, None).unwrap();
    beside.beside = true;
    wire.answers(key, port, Ok(beside));
    wire.reads(key, port, Ok(restarted));
    let net: &dyn crate::iroh::Net = &net;
    let check = flow.check((net, dir.path(), &now())).await;
    assert_eq!(check, Err(Unsent::Held(Hold::Another)), "not renewed");
    assert!(now().terms.approved.unwrap().held, "held in its file");
}

/// A grant is renewed by what runs or as the last release made it, else `Changed`; the last release's grant is taken
/// once and rewritten as one made now.
#[test]
fn a_grant_made_of_a_unit_s_files_whole_still_stands_and_one_matching_neither_is_changed() {
    use crate::job::{Keep, Now, Scope};
    let dir = tempfile::tempdir().unwrap();
    let mut coder = Lend::carried("coder", "house").unwrap();
    coder.source = Source::Port(std::num::NonZeroU16::new(9001).unwrap());
    coder.terms.approved = binding::approve(&in_unit(1, 4, 1).0, None).ok();
    let grant = |unit: &str, files: &str| Keep {
        unit: unit.into(),
        files: files.into(),
    };
    let keep = grant("recipes.service", "then");
    coder.terms.keep = Some(keep.clone());
    crate::lend::declare(dir.path(), &coder, None).unwrap();
    let kept = crate::lend::read(dir.path(), &coder.name).unwrap().unwrap();
    let job = |unit: &str, whole: &str| Now {
        keep: grant(unit, "runs"),
        whole: whole.into(),
        scope: Scope::Cgroups([5].into()),
    };
    let renewed = |unit: &str, whole: &str| {
        let job = Ok(job(unit, whole));
        bound::renewed(dir.path(), &kept, &keep, (&in_unit(2, 5, 1), job))
    };
    let changed = Err(bound::Unsent::Held(Hold::Changed));
    assert_eq!(renewed("recipes.service", "since"), changed, "by neither");
    assert_eq!(renewed("other.service", "then"), changed, "another unit");
    assert_eq!(renewed("recipes.service", "then"), Ok(()), "whole");
    let now = crate::lend::read(dir.path(), &coder.name).unwrap().unwrap();
    let made = grant("recipes.service", "runs");
    assert_eq!(
        now.terms.keep.as_ref(),
        Some(&made),
        "written as one made now"
    );
    let again = (&in_unit(3, 5, 1), Ok(job("recipes.service", "since")));
    assert_eq!(bound::renewed(dir.path(), &now, &made, again), Ok(()));
}

/// A transient job is never named a unit, so never granted: only a service below `user@<uid>.service` names one
/// (KEEP_SHARING_ON_RESTART §2).
#[test]
fn a_transient_job_is_never_named_a_unit_so_never_granted() {
    use crate::job::unit_of;
    let at = "/user.slice/user-1000.slice/user@1000.service";
    assert_eq!(
        unit_of(&format!("{at}/app.slice/svrngs-keeper-coder.service"), 1000),
        Some("svrngs-keeper-coder.service")
    );
    let quadlet = format!("{at}/app.slice/recipes.service/libpod-payload-ab12");
    assert_eq!(unit_of(&quadlet, 1000), Some("recipes.service"));
    let terminal = format!("{at}/app.slice/app-org.gnome.Terminal.slice/vte-spawn-1f.scope");
    assert_eq!(unit_of(&terminal, 1000), None, "a terminal's scope");
    assert_eq!(
        unit_of(&format!("{at}/app.slice/app-run.scope"), 1000),
        None
    );
    assert_eq!(
        unit_of(&format!("{at}/init.scope"), 1000),
        None,
        "the user manager"
    );
    assert_eq!(
        unit_of(&format!("{at}/app.slice/coder.service"), 1001),
        None,
        "another account's"
    );
    assert_eq!(
        unit_of("/system.slice/llama.service", 1000),
        None,
        "a system service"
    );
    // Linux's grant is read from what answers; a Mac's from the agent it
    // runs under (job/mac/tests.rs).
    #[cfg(not(target_os = "macos"))]
    {
        use crate::lend::Answer;
        let doc = port_lend("doc", &[]);
        let approved = binding::approve(&alone(1), None).unwrap();
        let kept = |answers: &[Answer]| crate::share::kept(&doc, (&approved, answers));
        let program = Answer::Program {
            pid: 1,
            start: 1,
            program: "llama-server".into(),
            folder: None,
        };
        let job = |unit: &str| Answer::Job {
            unit: unit.into(),
            description: None,
        };
        assert_eq!(kept(&[program.clone()]), None);
        assert_eq!(kept(&[job("a.service"), program]), None);
        assert_eq!(kept(&[job("a.service"), job("b.service")]), None);
        assert_eq!(kept(&[]), None);
    }
}

/// An answer cut mid-stream ends in the cut's own words, so a hold's cut carries the hold's words, never a removal's
/// (LENDER_HOLD §3.4, §3.6).
#[tokio::test]
async fn an_answer_cut_mid_stream_ends_in_the_cuts_words() {
    type Frames = Result<hyper::body::Frame<axum::body::Bytes>, std::convert::Infallible>;
    let never = http_body_util::StreamBody::new(n0_future::stream::pending::<Frames>());
    let said = async { "ada is using films until they’re done.".to_string() };
    let ended = cut_by(never, said, "films".into()).collect().await;
    let ended = ended.map(|_| ()).unwrap_err();
    assert_eq!(ended.to_string(), "ada is using films until they’re done.");
}

/// **One count across a set (GIVE §6.1 #3)**: a person on the main holds the place a companion's newcomer is refused.
/// Planted: counted by `lend.name`.
#[tokio::test]
async fn a_set_counts_a_person_once_under_its_main() {
    let mut main = port_lend("valheim", &["house"]);
    main.terms.limit = NonZeroU16::new(1);
    let mut companion = main.clone();
    companion.name = LendName::parse("valheim-2457").unwrap();
    companion.terms.part_of = Some(main.name.clone());
    let using = Using::spawn(None).0;
    let ask = async |lend: &Lend, who: u8| {
        let who = actor(who);
        using
            .ask((lend, None), &who, Whereabouts::Away, None)
            .await
            .unwrap()
    };
    let (first, _held) = ask(&main, 7).await;
    assert!(matches!(first, Verdict::In { .. }), "{first:?}");
    let (other, _) = ask(&companion, 8).await;
    assert!(
        matches!(other, Verdict::Full { using: 1, .. }),
        "the set's one place is taken: {other:?}"
    );
    let (again, _also) = ask(&companion, 7).await;
    assert!(
        matches!(again, Verdict::In { people, .. } if people.get() == 1),
        "the same person, counted once: {again:?}"
    );
    assert_eq!(
        using.used((main.name.clone(), None)).await.map(|u| u.0),
        Some(1)
    );
}

/// The headers the door tells a lent service are the app contract's `lentRequest`, each way. Planted: `x-svrngs-group`
/// told a person's ask.
#[test]
fn the_headers_the_door_tells_a_service_are_the_document_s_and_its_the_door_s() {
    let (_dir, rail) = held(1, &[(HOUSE, &[("ada", &[1]), ("bo", &[2])])]);
    // A lend that declares what its service counts, so the terms it is told are among them.
    let mut app = port_lend("app", &[HOUSE]);
    app.terms
        .declares
        .measures
        .push(crate::lend::Program::parse("tokens").unwrap());
    let bo = (HOUSE.to_string(), Person::parse("bo").unwrap());
    let page = Some(Label::of(&[2; 32], "board"));
    let asker = Asker::new(PersonKey(actor(2)), actor(2), bo, page);
    // As `forward` heads an ask: the person's, or the vouched one's, then the label, the version, a governed command's
    // approvals, the origin, the share.
    let mut told = map(&[("host", "app.example")]);
    rewrite_headers(&mut told, person_headers(&rail, &app, &asker).unwrap(), &[]);
    let retry: [&[u8]; 3] = [b"holder", b"label", b"again"];
    told.extend(vouched_told(&actor(3), Some(retry)));
    told.insert(LABEL_HEADER, HeaderValue::from_static("label"));
    told.insert(CONTRACT_HEADER, HeaderValue::from_static(CONTRACT));
    told.insert(APPROVAL_HEADER, HeaderValue::from_static("house=1"));
    tell_origin(&mut told, true);
    tell_share(&mut told, Some(1_000));
    told.remove(header::HOST);
    let told: BTreeSet<_> = told.keys().map(|n| n.as_str().to_string()).collect();
    let doc: serde_yaml::Value =
        serde_yaml::from_str(include_str!("../../../../contract/svrngs.yaml")).unwrap();
    let params = doc["webhooks"]["lentRequest"]["post"]["parameters"].as_sequence();
    let named = params.into_iter().flatten().map(|p| {
        let name = p["$ref"].as_str().unwrap().rsplit('/').next().unwrap();
        doc["components"]["parameters"][name]["name"]
            .as_str()
            .unwrap()
            .to_string()
    });
    assert_eq!(
        named.collect::<BTreeSet<_>>(),
        told,
        "contract/svrngs.yaml's lentRequest headers, then the door's"
    );
}

/// A hold never closed counts at its maximum; a close frees only its unused part, once. Planted: an open hold counted as 0.
#[tokio::test]
async fn a_hold_never_closed_counts_at_its_maximum_and_a_close_frees_the_rest_once() {
    let (usage, _ended) = usage::Usage::spawn(None);
    let account = |want| ("shelf/kim/http-body-out/0".to_string(), 100, 1..=want);
    let (lost, held) = usage.reserve(account(70)).await.unwrap();
    assert_eq!(held, 70);
    assert_eq!(
        usage.reserve(account(31)).await.unwrap().1,
        30,
        "70 held, so 30 are left"
    );
    assert_eq!(
        usage.reserve(account(1)).await.unwrap().1,
        0,
        "spent and held fill the limit"
    );
    usage.close(lost, 50);
    usage.close(lost, 10);
    assert_eq!(
        usage.reserve(account(100)).await.unwrap().1,
        20,
        "50 spent, 30 held: the second close frees nothing"
    );
}

/// APP_CONTRACT "Measured use"'s test for each unit and overfitting check 3. Planted: the limit fixed at 100 in `reserve`.
#[tokio::test]
async fn the_shared_allowance_test_holds_on_one_durable_meter() {
    let dir = tempfile::tempdir().unwrap();
    let (usage, ended) = usage::Usage::spawn(Some(dir.path().to_path_buf()));
    let ask = |who: &str, limit, want| (format!("model/{who}/tokens/0"), limit, want..=want);
    let held = |at: Option<(i64, u64)>| at.unwrap().1;
    let (first, _) = usage.reserve(ask("kim", 100, 70)).await.unwrap();
    assert_eq!(
        held(usage.reserve(ask("kim", 100, 31)).await),
        0,
        "another device of Kim's fails at 31"
    );
    let (second, got) = usage.reserve(ask("kim", 100, 30)).await.unwrap();
    assert_eq!(got, 30, "and fits at 30");
    usage.close(first, 50);
    usage.close(first, 0);
    assert_eq!(
        held(usage.reserve(ask("kim", 100, 21)).await),
        0,
        "exactly 20 free; a second close freed nothing"
    );
    let (cancelled, _) = usage.reserve(ask("kim", 100, 20)).await.unwrap();
    usage.close(cancelled, 0);
    assert_eq!(
        held(usage.reserve(ask("bo", 100, 100)).await),
        100,
        "Bo's balance is his own"
    );
    // The second receipt is lost: restarted, its 30 stay held until resolved.
    let _ = second;
    drop((usage, ended));
    let (usage, _ended) = usage::Usage::spawn(Some(dir.path().to_path_buf()));
    assert_eq!(
        held(usage.reserve(ask("kim", 100, 21)).await),
        0,
        "50 spent and 30 held after the restart"
    );
    assert_eq!(
        held(usage.reserve(ask("kim", 100, 20)).await),
        20,
        "the cancelled hold freed its 20"
    );
    // Overfitting check 3: 70 held, none spent; the limit lowered from 100 to 99.
    let (_held, _) = usage.reserve(ask("jo", 100, 70)).await.unwrap();
    assert_eq!(
        held(usage.reserve(ask("jo", 99, 30)).await),
        0,
        "30 fails under 99"
    );
    assert_eq!(held(usage.reserve(ask("jo", 99, 29)).await), 29, "29 fits");
}

/// A governed command's service is told every approval each group's yes cited, and nothing where none was.
/// Planted: the first approval alone.
#[test]
fn a_service_is_told_every_approval_a_command_was_let_in_on() {
    let warrant = |by: &[&str]| governed::house::Warrant {
        by: by.iter().map(|s| s.to_string()).collect(),
        seats: Vec::new(),
    };
    let sender = governed::house::Sender {
        person: actor(2),
        comes: octavia::group::door::Comes::Member,
        through: None,
        using: Default::default(),
    };
    let frozen = |pins: governed::house::Pinned| -> Frozen {
        let resource = serde_json::from_value("printer".into()).unwrap();
        let command = serde_json::from_value(serde_json::json!({ "verb": "bake" })).unwrap();
        (resource, command, None, Some((sender.clone(), pins)))
    };
    let mut told = HeaderMap::new();
    let pins = [
        ("crew", warrant(&[])),
        ("house", warrant(&["can-b", "can-a"])),
    ];
    let pins = pins.map(|(g, w)| (g.to_string(), w)).into();
    tell_approval(&mut told, Some(&frozen(pins)));
    assert_eq!(told[APPROVAL_HEADER], "house=can-b house=can-a");
    let mut none = HeaderMap::new();
    tell_approval(&mut none, Some(&frozen(Default::default())));
    assert!(none.is_empty(), "{none:?}");
}

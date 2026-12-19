// SPDX-License-Identifier: AGPL-3.0-or-later
//! What stays open through the door, and is cut once its asker would no longer be let in (LENDING_SCOPE); only a
//! crossing shows the cut's 2 s bars.

use super::*;
use svrngs_core::alpn::Alpn;

/// A request through the bridge at `at` whose answer's head has come: the
/// socket, its body still to come.
pub(super) async fn opened(at: SocketAddr, head: &str) -> tokio::net::TcpStream {
    let mut sock = tokio::net::TcpStream::connect(at).await.unwrap();
    sock.write_all(format!("{head}Host: local\r\n\r\n").as_bytes())
        .await
        .unwrap();
    let (mut seen, mut byte) = (Vec::new(), [0u8; 1]);
    while !seen.ends_with(b"\r\n\r\n") {
        let n = tokio::time::timeout(super::timing::HANG_GUARD, sock.read(&mut byte))
            .await
            .expect("the door answers")
            .unwrap();
        assert_eq!(n, 1, "{:?}", String::from_utf8_lossy(&seen));
        seen.push(byte[0]);
    }
    let seen = String::from_utf8_lossy(&seen).into_owned();
    assert!(
        seen.starts_with("HTTP/1.1 20") || seen.starts_with("HTTP/1.1 101"),
        "{seen}"
    );
    sock
}

/// What A's own list tells the member dialing at `at` of `lend`: its entry, each absent name null.
pub(super) async fn entry(at: SocketAddr, lend: &str) -> serde_json::Value {
    let reply = ask(at, "GET", "/lends", "x-svrngs-version: 5\r\n").await;
    let body = reply.text.split_once("\r\n\r\n").map_or("", |(_, b)| b);
    let lends: serde_json::Value = serde_json::from_str(body).expect(&reply.text);
    let listed = lends["lends"].as_array().expect(&reply.text);
    let found = listed.iter().find(|l| l["name"] == lend);
    found.expect(&reply.text).clone()
}

/// How long `sock` carries on before it ends, read as it comes, up to `within`.
pub(super) async fn ends_within(
    sock: &mut tokio::net::TcpStream,
    within: Duration,
) -> Option<Duration> {
    let began = std::time::Instant::now();
    let mut buf = [0u8; 4096];
    let ended = async { while sock.read(&mut buf).await.is_ok_and(|n| n > 0) {} };
    tokio::time::timeout(within, ended)
        .await
        .ok()
        .map(|()| began.elapsed())
}

/// `sock`'s answer ended, inside the hang guard: the claim. Time since `began` is a `TIMING` reading against `line` (2
/// s): over it warns, never fails.
pub(super) async fn cut(
    sock: &mut tokio::net::TcpStream,
    began: std::time::Instant,
    what: &str,
    line: Duration,
) -> Duration {
    let ended = ends_within(sock, super::timing::HANG_GUARD).await;
    let took = began.elapsed();
    assert!(
        ended.is_some(),
        "{what}: the answer still carries on {took:?} after, past the hang guard"
    );
    super::timing::timing(what, took, Some(line));
    took
}

#[tokio::test]
async fn stopping_the_share_cuts_a_members_live_answer_without_stopping_the_app() {
    let world = World::new(|_| {}).await;
    let (origin, _) = origins::streaming_origin().await;
    for name in ["shelf", "radio"] {
        world.lend(
            name,
            serde_json::json!({ "port": origin.port(), "kind": "k", "groups": [NS] }),
        );
    }
    let bo = world.as_key(2, Alpn::Member).await;
    let mut shelf = opened(bo, "GET /lend/shelf/stream HTTP/1.1\r\n").await;
    let two = Duration::from_secs(2);
    let mut first = [0; 1];
    tokio::time::timeout(super::timing::HANG_GUARD, shelf.read_exact(&mut first))
        .await
        .expect("the answer starts streaming")
        .unwrap();

    let began = std::time::Instant::now();
    let name = LendName::parse("shelf").unwrap();
    assert!(lend::withdraw(world.dir.path(), &name).unwrap());
    cut(&mut shelf, began, "cut-on-stop-sharing", two).await;
    assert_eq!(ask(bo, "GET", "/lend/radio/now", "").await.status, 200);
    world.a.endpoint().close().await;
}

/// Planted, each watched failing as its own test: `Upgrade` stripped (426); answers unwatched; the lapse unchecked once
/// let in; no guest watch.
#[tokio::test]
async fn a_live_answer_is_carried_and_cut_once_its_asker_is_not_let_in() {
    use std::time::{SystemTime, UNIX_EPOCH};
    let two = Duration::from_secs(2);
    let world = World::new(|_| {}).await;
    let (stream, _) = origins::streaming_origin().await;
    let (live, live_heads) = origins::upgrade_origin().await;
    for (name, port) in [
        ("shelf", stream.port()),
        ("radio", stream.port()),
        ("live", live.port()),
    ] {
        world.lend(
            name,
            serde_json::json!({ "port": port, "kind": "k", "groups": [NS] }),
        );
    }
    let bo = world.as_key(2, Alpn::Member).await;

    // a_websocket_upgrade_is_carried_both_ways (main.rs:1060-1092).
    let mut socket = tokio::net::TcpStream::connect(bo).await.unwrap();
    socket
        .write_all(
            b"GET /lend/live/socket HTTP/1.1\r\nHost: local\r\nConnection: Upgrade\r\n\
              Upgrade: websocket\r\nSec-WebSocket-Version: 13\r\n\r\n",
        )
        .await
        .unwrap();
    let (mut head, mut byte) = (Vec::new(), [0u8; 1]);
    while !head.ends_with(b"\r\n\r\n") {
        let n = tokio::time::timeout(super::timing::HANG_GUARD, socket.read(&mut byte))
            .await
            .expect("the door answers the upgrade")
            .unwrap();
        assert!(
            n == 1,
            "the door closed before its answer ended: {:?}",
            String::from_utf8_lossy(&head)
        );
        head.push(byte[0]);
    }
    let head = String::from_utf8_lossy(&head).into_owned();
    assert!(
        head.starts_with("HTTP/1.1 101"),
        "the upgrade must be answered 101: {head}"
    );
    assert_eq!(header_values(&head, "upgrade"), vec!["websocket"], "{head}");
    for word in ["ping", "and again"] {
        socket.write_all(word.as_bytes()).await.unwrap();
        let mut echo = vec![0u8; word.len()];
        tokio::time::timeout(super::timing::HANG_GUARD, socket.read_exact(&mut echo))
            .await
            .expect("the service's echo comes back")
            .unwrap();
        assert_eq!(echo, word.as_bytes());
    }
    let asked = last(&live_heads);
    assert_eq!(
        header_values(&asked, "x-svrngs-person"),
        vec!["bo"],
        "{asked}"
    );

    // a_stream_ends_within_two_seconds_of_its_group_taken_away_and_no_other
    // (scope.rs:224-252): the shelf's answer and the socket cut; the radio's not.
    let mut shelf = opened(bo, "GET /lend/shelf/stream HTTP/1.1\r\n").await;
    let mut radio = opened(bo, "GET /lend/radio/stream HTTP/1.1\r\n").await;
    for name in ["shelf", "live"] {
        let name = LendName::parse(name).unwrap();
        assert!(lend::set_audience(world.dir.path(), &name, vec!["yard".into()]).unwrap());
    }
    let began = std::time::Instant::now();
    cut(&mut shelf, began, "cut-group-taken-away", two).await;
    cut(&mut socket, began, "socket-closed-group-taken-away", two).await;
    let mut more = [0u8; 64];
    let carried = tokio::time::timeout(super::timing::HANG_GUARD, radio.read(&mut more)).await;
    assert!(
        matches!(carried, Ok(Ok(n)) if n > 0),
        "the radio stopped: {carried:?}"
    );
    assert_eq!(ask(bo, "GET", "/lend/radio/now", "").await.status, 200);

    // a_stream_on_a_pass_ends_within_a_sweep_of_its_pass_or_link_lapsing
    // (scope.rs:283-330).
    let radio_label = world.label("radio");
    let (holder, endpoint) = (
        world.as_key(19, Alpn::Lend).await,
        world.as_key(10, Alpn::Lend).await,
    );
    let lapse = unix_now() + 2;
    let bos = |until| {
        svrngs_core::pass::Pass::sign(
            &signing(2),
            &actor_of(&signing(19)),
            (radio_label.clone(), vec![]),
            until,
        )
    };
    let (short, long) = (bos(lapse), bos(lapse + 3600));
    let mut link = long.link(&actor_of(&signing(10)));
    link.until = lapse;
    link.sig = svrngs_core::sign_message(&signing(19), &link.message());
    let head = |pass: &svrngs_core::pass::Pass, link: Option<&svrngs_core::pass::Pass>| {
        let link = link.map_or(String::new(), |l| {
            format!("x-svrngs-link: {}\r\n", l.encode())
        });
        format!(
            "GET /lend/{radio_label}/stream HTTP/1.1\r\nx-svrngs-pass: {}\r\n{link}",
            pass.encode()
        )
    };
    let mut lapsing = opened(holder, &head(&short, None)).await;
    let mut linked = opened(endpoint, &head(&long, Some(&link))).await;
    let mut lasting = opened(holder, &head(&long, None)).await;
    let lapses_at = UNIX_EPOCH + Duration::from_secs(lapse as u64);
    // Ended is the claim, inside the hang guard, and not before the lapse;
    // how long past it a reading, its line the sweep and a half (1.5 s).
    let ended = async |sock: &mut tokio::net::TcpStream| {
        let ended = ends_within(sock, super::timing::HANG_GUARD).await;
        ended.map(|_| SystemTime::now().duration_since(lapses_at))
    };
    let (lapsed, lapsed_linked) = tokio::join!(ended(&mut lapsing), ended(&mut linked));
    eprintln!("after the lapse, the pass's answer ended {lapsed:?}, the link's {lapsed_linked:?}");
    for (what, ended) in [("pass", lapsed), ("link", lapsed_linked)] {
        let ended = ended
            .unwrap_or_else(|| panic!("the {what}'s answer still carries on past the hang guard"));
        let past =
            ended.unwrap_or_else(|e| panic!("the {what}'s answer ended before its lapse: {e:?}"));
        super::timing::timing(
            &format!("{what}-cut-past-its-lapse"),
            past,
            Some(Duration::from_millis(1500)),
        );
    }
    let carried = tokio::time::timeout(super::timing::HANG_GUARD, lasting.read(&mut more)).await;
    assert!(
        matches!(carried, Ok(Ok(n)) if n > 0),
        "the stream on the lasting pass stopped: {carried:?}"
    );

    // a_guests_stream_ends_when_its_group_or_visit_no_longer_lets_them_in (guests.rs:395-433): cut when lent to no
    // group, and when the visit stops.
    let visit = world.visit(&["radio"]);
    let sams_holder = world.as_key(11, Alpn::Lend).await;
    let sams = format!(
        "GET /lend/{radio_label}/stream HTTP/1.1\r\n{}",
        pass(SAM, 11, &radio_label, &[], unix_now() + 3600)
    );
    let radio_name = LendName::parse("radio").unwrap();
    let mut sam = opened(sams_holder, &sams).await;
    let began = std::time::Instant::now();
    assert!(lend::set_audience(world.dir.path(), &radio_name, Vec::new()).unwrap());
    cut(&mut sam, began, "guest-cut-group-taken-away", two).await;
    assert!(lend::set_audience(world.dir.path(), &radio_name, vec![NS.into()]).unwrap());
    let mut sam = opened(sams_holder, &sams).await;
    let stop = svrngs_core::tests_support::Fixture {
        act: RailAct::Correct {
            corrects: visit,
            replacement: None,
        },
    };
    let began = std::time::Instant::now();
    world.a.rail().commit(NS, &stop).unwrap().unwrap();
    cut(&mut sam, began, "guest-cut-visit-stopped", two).await;
    world.a.endpoint().close().await;
}

/// Past its end a lend is opened by no one, its service unasked, and open uses are cut; each list says the end, then
/// ended. Planted: members only.
#[tokio::test]
async fn an_ended_lend_is_opened_by_nobody_and_its_open_uses_are_cut() {
    use std::time::{SystemTime, UNIX_EPOCH};
    let world = World::new(|_| {}).await;
    let (stream, heads) = origins::streaming_origin().await;
    let ends = unix_now() + 5;
    let lent =
        serde_json::json!({ "port": stream.port(), "kind": "k", "groups": [NS], "ends": ends });
    world.lend("radio", lent);
    let slept = serde_json::json!({ "port": stream.port(), "kind": "k", "groups": [NS], "ends": ends - 63 });
    world.lend("late", slept);
    let label = world.label("radio");
    world.visit(&["radio"]);
    let (bo, holder, sams) = (
        world.as_key(2, Alpn::Member).await,
        world.as_key(19, Alpn::Lend).await,
        world.as_key(11, Alpn::Lend).await,
    );
    let bos = svrngs_core::pass::Pass::sign(
        &signing(2),
        &actor_of(&signing(19)),
        (label.clone(), vec![]),
        ends + 3600,
    );
    let ways = [
        ("a member", bo, "radio".to_string(), String::new()),
        (
            "a pass's holder",
            holder,
            label.to_string(),
            format!("x-svrngs-pass: {}\r\n", bos.encode()),
        ),
        (
            "a guest",
            sams,
            label.to_string(),
            pass(SAM, 11, &label, &[], ends + 3600),
        ),
    ];
    // No request met `late` before its end: nothing but the clock, read at this first ask, ends it.
    let reply = ask(bo, "GET", "/lend/late/after", "").await;
    assert_eq!(
        (reply.status, kind(&reply).as_deref()),
        (403, Some("closed")),
        "{}",
        reply.text
    );
    assert!(
        reply
            .text
            .contains("ada lent late until about a minute ago. ada can lend it again"),
        "{}",
        reply.text
    );
    let told = |l: &serde_json::Value| (l["ends"].clone(), l["ended"].clone());
    let (radio, late) = (entry(bo, "radio").await, entry(bo, "late").await);
    assert_eq!(
        told(&radio),
        (ends.into(), serde_json::Value::Null),
        "{radio}"
    );
    assert_eq!(told(&late), ((ends - 63).into(), true.into()), "{late}");
    let mut open = Vec::new();
    for (who, at, name, with) in &ways {
        let head = format!("GET /lend/{name}/stream HTTP/1.1\r\n{with}");
        open.push((who, opened(*at, &head).await));
    }
    let ends_at = UNIX_EPOCH + Duration::from_secs(ends as u64);
    for (who, sock) in &mut open {
        let ended = ends_within(sock, super::timing::HANG_GUARD).await;
        assert!(
            ended.is_some(),
            "{who}'s open answer carries on past the lend's end"
        );
        let past = SystemTime::now().duration_since(ends_at);
        assert!(
            past.is_ok(),
            "{who}'s answer ended before the lend's end: {past:?}"
        );
    }
    for (who, at, name, with) in &ways {
        let reply = ask(*at, "GET", &format!("/lend/{name}/after"), with).await;
        assert_eq!(
            (reply.status, kind(&reply).as_deref()),
            (403, Some("closed")),
            "{who}, after its end: {}",
            reply.text
        );
        assert!(
            reply.text.contains("ada lent radio until"),
            "{who}: {}",
            reply.text
        );
    }
    let radio = entry(bo, "radio").await;
    assert_eq!(
        told(&radio),
        (ends.into(), true.into()),
        "listed still: {radio}"
    );
    let asked = heads.lock().unwrap().join("");
    assert!(
        !asked.contains("/after"),
        "its service was asked after its end: {asked}"
    );
    world.a.endpoint().close().await;
}

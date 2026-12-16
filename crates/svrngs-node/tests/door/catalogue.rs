// SPDX-License-Identifier: AGPL-3.0-or-later
//! A house governs a lent app (svrn-docs APP_CONTRACT.md v1): apps/catalogue behind the real door, what reached it read
//! back.
use super::{actor_of, header_values, kind, on_wire, raw_to, signing, timing, Reply, World, NS};
use std::net::SocketAddr;
use svrngs_core::alpn::Alpn;
use svrngs_node::door::governed::pause;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

/// Ada's TV, which stands in the house as her: the lender's own use.
pub(super) const TV: u8 = 33;
/// Bo, a member of the house and of `trip`: Kim in the curator run.
pub(super) const BO: u8 = 2;
/// A change asked through the house (`NS`), chosen by name.
pub(super) const IN_HOUSE: &str = "x-svrngs-house: house\r\n";

/// The house as A holds it, ada with her TV's key too, before A starts.
pub(super) fn with_tv(dir: &std::path::Path) {
    let rail = svrngs_runtime::RingRail::new(dir, std::sync::Arc::new(signing(1)));
    let keys = |k: &[u8]| k.iter().map(|k| actor_of(&signing(*k))).collect();
    let people = [("ada", keys(&[1, TV])), ("bo", keys(&[BO, 6]))];
    let people = people
        .into_iter()
        .map(|(p, k)| (svrngs_node::Person::parse(p).unwrap(), k));
    rail.set_seed(NS, &svrngs_node::Roster::new(people.collect()))
        .unwrap();
}

/// The catalogue's one change, its days offered up to `max`.
pub(super) fn governed(max: i64) -> serde_json::Value {
    serde_json::json!({ "v": 1, "ops": [{ "verb": "feature",
        "key": { "name": "days", "unit": "days", "min": 1, "max": max, "step": 1, "may_lower": false } }] })
}

/// A lending `films` from `port` to `groups`, its change offered up to `max` days.
pub(super) fn films(world: &World, port: u16, groups: &[&str], max: i64) {
    let body = serde_json::json!({ "port": port, "kind": "catalogue", "groups": groups, "governed": governed(max) });
    world.lend("films", body);
}

/// apps/catalogue running on loopback, keeping its period and what it heard in a folder of its own.
pub(super) struct Catalogue {
    pub(super) port: u16,
    keep: tempfile::TempDir,
    _child: tokio::process::Child,
}

impl Catalogue {
    pub(super) async fn start() -> Self {
        let keep = tempfile::tempdir().unwrap();
        let script = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../apps/catalogue/server.mjs"
        );
        let mut child = tokio::process::Command::new("node")
            .arg(script)
            .arg("--keep")
            .arg(keep.path())
            .stdout(std::process::Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .expect("node runs apps/catalogue");
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let line = tokio::time::timeout(timing::HANG_GUARD, lines.next_line())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let port = line
            .rsplit(':')
            .next()
            .unwrap()
            .trim_end_matches('/')
            .parse()
            .unwrap();
        Catalogue {
            port,
            keep,
            _child: child,
        }
    }

    /// Every change that reached the app, as it heard it.
    pub(super) fn heard(&self) -> Vec<serde_json::Value> {
        let text =
            std::fs::read_to_string(self.keep.path().join("heard.jsonl")).unwrap_or_default();
        text.lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }
}

/// `body` POSTed as JSON to the lend's `path` through the bridge at `at`, `headers` added.
pub(super) async fn post(at: SocketAddr, path: &str, body: &str, headers: &str) -> Reply {
    let head = format!(
        "POST /lend/films{path} HTTP/1.1\r\nHost: local\r\nContent-Type: application/json\r\n"
    );
    let request = format!(
        "{head}{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    raw_to(at, request).await
}

/// What the door attested of a governed request.
pub(super) fn attest(reply: &Reply) -> serde_json::Value {
    let said = header_values(&reply.text, "x-svrngs-attest");
    serde_json::from_str(
        said.first()
            .unwrap_or_else(|| panic!("attested: {}", reply.text)),
    )
    .unwrap()
}

/// What any reader sees featured now.
pub(super) async fn featured(at: SocketAddr) -> serde_json::Value {
    let reply = raw_to(
        at,
        "GET /lend/films/featured HTTP/1.1\r\nHost: local\r\nConnection: close\r\n\r\n".into(),
    )
    .await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    // The one JSON object of the body, however it was framed.
    let body = &reply.text[reply.text.find('{').unwrap()..=reply.text.rfind('}').unwrap()];
    serde_json::from_str::<serde_json::Value>(body).unwrap()["featured"].clone()
}

/// **A permitted change is sent once as checked, attested, and seen by any reader**: the lender's own. Planted: the body
/// sent as it came.
#[tokio::test]
async fn the_lenders_own_change_is_sent_once_as_checked_and_any_reader_sees_it() {
    let world = World::on_wire(with_tv).await;
    let app = Catalogue::start().await;
    on_wire::forward(&world.a, app.port);
    films(&world, app.port, &[NS], 3);
    let (tv, bo) = (
        world.as_key(TV, Alpn::Member).await,
        world.as_key(BO, Alpn::Member).await,
    );
    let reply = post(tv, "/ops/v1/feature", "{ \"days\" : 2 }", "").await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let heard = app.heard();
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert_eq!(
        heard[0]["body"], r#"{"days":2}"#,
        "the checked request, rebuilt"
    );
    assert_eq!(heard[0]["did"], "saved");
    let said = attest(&reply);
    assert_eq!(said["outcome"], "handed_off", "{said}");
    assert_eq!(said["sent"], r#"POST /ops/v1/feature {"days":2}"#, "{said}");
    assert_eq!(
        said["rule"],
        serde_json::Value::Null,
        "the lender's own use, no house's rule: {said}"
    );
    assert_eq!(
        featured(bo).await["days"],
        2,
        "another reader sees the change saved"
    );
    world.a.net().close().await;
}

/// **The lender's own change past her offer is sent exact; a member's sends nothing, no value offered.**
/// Planted: the lender capped by her own offer.
#[tokio::test]
async fn the_lenders_own_change_past_her_offer_is_sent_and_a_members_is_not() {
    let world = World::on_wire(with_tv).await;
    let app = Catalogue::start().await;
    on_wire::forward(&world.a, app.port);
    films(&world, app.port, &[NS], 3);
    let (tv, bo) = (
        world.as_key(TV, Alpn::Member).await,
        world.as_key(BO, Alpn::Member).await,
    );
    let own = post(tv, "/ops/v1/feature", r#"{"days":5}"#, "").await;
    assert_eq!(own.status, 200, "{}", own.text);
    assert_eq!(app.heard().len(), 1);
    assert_eq!(
        app.heard()[0]["body"],
        r#"{"days":5}"#,
        "sent exact, never lowered"
    );
    let over = post(bo, "/ops/v1/feature", r#"{"days":5}"#, IN_HOUSE).await;
    assert_eq!(
        (over.status, kind(&over).as_deref()),
        (403, Some("closed")),
        "{}",
        over.text
    );
    assert!(
        over.text
            .contains("can't yet decide who may make this change to films"),
        "no office keeps it, so nobody is offered a value: {}",
        over.text
    );
    let said = attest(&over);
    assert_eq!(said["outcome"], "refused_before_sent", "{said}");
    assert_eq!(
        said.get("allowed"),
        None,
        "no value the house is known to permit: {said}"
    );
    assert_eq!(app.heard().len(), 1, "nothing more reached the app");
    world.a.net().close().await;
}

/// **A request the door can't read exactly sends nothing**, even the lender's. Planted: `exact` reading every request.
#[tokio::test]
async fn a_malformed_or_undeclared_change_sends_nothing() {
    let world = World::on_wire(with_tv).await;
    let app = Catalogue::start().await;
    on_wire::forward(&world.a, app.port);
    films(&world, app.port, &[NS], 3);
    let tv = world.as_key(TV, Alpn::Member).await;
    for (path, body) in [
        ("/ops/v1/feature?days=3", r#"{"days":2}"#),
        ("/ops/v1/unfeature", "{}"),
        ("/OPS/v1/feature", r#"{"days":2}"#),
        ("/ops/v1/feature", r#"{"days":2.5}"#),
        ("/ops/v1/feature", r#"{"days":1,"days":2}"#),
        ("/ops/v1/feature", r#"{"days":2,"role":"curator"}"#),
    ] {
        let reply = post(tv, path, body, "").await;
        assert_eq!(
            (reply.status, kind(&reply).as_deref()),
            (400, Some("path")),
            "{path} {body}: {}",
            reply.text
        );
        assert!(reply.text.contains("Nothing was sent."), "{}", reply.text);
    }
    let get = raw_to(
        tv,
        "GET /lend/films/ops/v1/feature HTTP/1.1\r\nHost: local\r\nConnection: close\r\n\r\n"
            .into(),
    );
    assert_eq!(get.await.status, 400);
    assert!(app.heard().is_empty(), "{:?}", app.heard());
    world.a.net().close().await;
}

/// **A member's change sends nothing while the house can't judge it; one house is chosen, none tried after.** Planted:
/// every house tried.
#[tokio::test]
async fn a_members_change_is_judged_through_one_house_and_sends_nothing_unless_permitted() {
    let world = World::on_wire(with_tv).await;
    let app = Catalogue::start().await;
    on_wire::forward(&world.a, app.port);
    films(&world, app.port, &[NS, "trip"], 3);
    let bo = world.as_key(BO, Alpn::Member).await;
    let unchosen = post(bo, "/ops/v1/feature", r#"{"days":1}"#, "").await;
    assert_eq!(unchosen.status, 403, "{}", unchosen.text);
    assert!(
        unchosen.text.contains(
            "films is shared with more than one of your groups: choose the group this change is for"
        ),
        "{}",
        unchosen.text
    );
    let reply = post(bo, "/ops/v1/feature", r#"{"days":1}"#, IN_HOUSE).await;
    assert_eq!(
        (reply.status, kind(&reply).as_deref()),
        (403, Some("closed")),
        "{}",
        reply.text
    );
    let said = attest(&reply);
    assert_eq!(said["group"], NS, "{said}");
    assert_eq!(said["rule"]["verdict"], "unknown", "{said}");
    assert_eq!(said["rule"]["reason"], "unsupported", "{said}");
    assert!(app.heard().is_empty(), "{:?}", app.heard());
    assert_eq!(
        featured(bo).await,
        serde_json::Value::Null,
        "reading still works"
    );
    world.a.net().close().await;
}

/// **A change paused before handoff is not sent once its lend changed or was withdrawn.** Planted: no last check at
/// handoff.
#[tokio::test]
async fn a_change_paused_before_handoff_is_not_sent_once_its_lend_changed() {
    let world = World::on_wire(with_tv).await;
    let app = Catalogue::start().await;
    on_wire::forward(&world.a, app.port);
    films(&world, app.port, &[NS], 3);
    let tv = world.as_key(TV, Alpn::Member).await;
    let lend = svrngs_node::lend::lends_dir(world.dir.path()).join("films.json");
    for change in ["the range narrowed", "the lend withdrawn"] {
        let mut paused = pause::before_handoff(world.dir.path(), "films");
        let asked = tokio::spawn(post(tv, "/ops/v1/feature", r#"{"days":2}"#, ""));
        paused.reached().await;
        match change {
            "the range narrowed" => films(&world, app.port, &[NS], 2),
            _ => std::fs::remove_file(&lend).unwrap(),
        }
        paused.resume();
        let reply = asked.await.unwrap();
        assert_eq!(reply.status, 403, "{change}: {}", reply.text);
        assert!(
            reply
                .text
                .contains("while your change waited, so nothing was sent"),
            "{change}: {}",
            reply.text
        );
        assert_eq!(attest(&reply)["outcome"], "refused_before_sent", "{change}");
        assert!(app.heard().is_empty(), "{change}: {:?}", app.heard());
    }
    world.a.net().close().await;
}

/// A backend that reads one request whole, counts it, and closes without answering.
async fn swallows() -> (u16, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let heard = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = heard.clone();
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            let mut buf = vec![0; 4096];
            let n = sock.read(&mut buf).await.unwrap_or(0);
            if String::from_utf8_lossy(&buf[..n]).contains("/ops/v1/feature") {
                count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }
            let _ = sock.shutdown().await;
        }
    });
    (port, heard)
}

/// **A lost answer after handoff is unknown: never retried, never said as not sent.** Planted: the lost answer said
/// `away`, "try again later".
#[tokio::test]
async fn a_lost_answer_after_handoff_is_unknown_and_never_retried() {
    let world = World::on_wire(with_tv).await;
    let (port, heard) = swallows().await;
    on_wire::forward(&world.a, port);
    films(&world, port, &[NS], 3);
    let tv = world.as_key(TV, Alpn::Member).await;
    let reply = post(tv, "/ops/v1/feature", r#"{"days":2}"#, "").await;
    assert!(
        reply.text.contains("whether it took effect is unknown"),
        "{}",
        reply.text
    );
    assert!(!reply.text.contains("try again later"), "{}", reply.text);
    let said = attest(&reply);
    assert_eq!(said["outcome"], "outcome_unknown", "{said}");
    assert_eq!(said["sent"], r#"POST /ops/v1/feature {"days":2}"#, "{said}");
    assert_eq!(
        heard.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "handed off once, never again"
    );
    world.a.net().close().await;
}

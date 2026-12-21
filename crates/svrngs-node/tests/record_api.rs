//! The record API over loopback (DESIGN §3; PLAN §4, u3-2, u3-3): apps append, read, push and drain on 127.0.0.1 alone;
//! nodes on one wire, no socket.

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]
mod common;
#[path = "common/on_wire.rs"]
mod on_wire;
#[path = "common/timing.rs"]
mod timing;

use std::net::SocketAddr;
use std::time::Duration;

use serde_json::json;
use svrngs_node::node::Node;
use svrngs_node::{actor_of, Person, RailAct, Roster, SigningKey};

const NS: &str = "house";

/// Past the hang guard (common/timing.rs) B is watched under, so only a round the append itself woke can carry the act
/// inside it.
const A_DAY: Duration = Duration::from_secs(86_400);

fn signing(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

/// No link is asked about here.
fn no_seed(_: &std::path::Path) -> Result<Option<String>, String> {
    Ok(None)
}

/// `seed`'s computer over `dir` on this test's wire, holding no seed file.
async fn start(seed: u8, dir: &tempfile::TempDir) -> Node {
    on_wire::start(seed, dir.path()).await
}

/// A group's seed: its founder's key alone (DESIGN §6).
fn founded_by(founder: u8) -> Roster {
    Roster::new(
        [(
            Person::parse("ada").unwrap(),
            vec![actor_of(&signing(founder))],
        )]
        .into_iter()
        .collect(),
    )
}

/// `node` holds `ns`, seeded with `founder`'s key.
fn hold(node: &Node, ns: &str, founder: u8) {
    node.rail().set_seed(ns, &founded_by(founder)).unwrap();
}

/// The founder admits `joining` as `person` through its door, as a test
/// admits a member by hand (PLAN §4, U1).
fn admit(node: &Node, person: &str, joining: u8) {
    admit_to(node, NS, person, joining)
}

/// [`admit`], to the group `ns`.
fn admit_to(node: &Node, ns: &str, person: &str, joining: u8) {
    svrngs_core::tests_support::let_in_by(ns, &signing(joining), person, |act| {
        let act = svrngs_core::tests_support::Fixture { act };
        node.rail().commit(ns, &act).unwrap().unwrap().lines()[0]
            .id
            .clone()
    });
}

/// An app's HTTP client, asking its computer's API (on_wire.rs `http`).
fn app() -> on_wire::Client {
    on_wire::http()
}

/// Whether `node` holds the act `id` in `ns`.
fn holds(node: &Node, ns: &str, id: &str) -> bool {
    svrngs_core::tests_support::wire_ops(&node.rail().admission(ns).unwrap())
        .iter()
        .any(|o| o.id.to_string() == id)
}

/// **The API binds loopback alone, decided before any bind** (`check_loopback`): non-loopback is refused by name,
/// `::ffff:127.0.0.1` taken, no api file.
#[tokio::test]
async fn a_listener_not_on_loopback_is_refused_by_name() {
    use svrngs_node::api::check_loopback;
    for open in [
        "127.0.0.1:0",
        "127.0.0.9:4000",
        "[::1]:0",
        "[::ffff:127.0.0.1]:0",
    ] {
        let open: SocketAddr = open.parse().unwrap();
        assert!(check_loopback(open).is_ok(), "{open} is loopback");
    }
    for wide in [
        "0.0.0.0:0",
        "[::]:0",
        "192.168.1.2:80",
        "[::ffff:10.0.0.1]:0",
    ] {
        let wide: SocketAddr = wide.parse().unwrap();
        let said = check_loopback(wide).expect_err("not loopback").to_string();
        assert_eq!(
            said,
            format!("{wide} is not a loopback address; the record is this computer's alone")
        );
    }

    let dir = tempfile::tempdir().unwrap();
    let wide: SocketAddr = "0.0.0.0:0".parse().unwrap();
    let wire = svrngs_node::node::Wire::default();
    let path = dir.path().to_path_buf();
    let refused = match Node::on_wire_listening(&wire, path, signing(1), no_seed, wide, A_DAY).await
    {
        Ok(_) => panic!("a node must not serve the record on {wide}"),
        Err(e) => e.to_string(),
    };
    assert!(
        refused.contains("0.0.0.0:0") && refused.contains("not a loopback address"),
        "{refused}"
    );
    assert!(!dir.path().join("api").exists(), "no listener named");
}

/// **An app's append goes at once** (u3-2): the round woken by the append alone carries it to B; each node's own round
/// is a day off, past the hang guard.
#[tokio::test]
async fn an_app_appends_on_loopback_and_the_woken_round_carries_it_to_b() {
    assert!(timing::HANG_GUARD < A_DAY);
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    // A build relay the wire was never told is up: the two meet direct.
    let build = "http://127.0.0.1:1/";
    let a = on_wire::relayed(signing(1), da.path(), build, &[], A_DAY).await;
    let b = on_wire::relayed(signing(2), db.path(), build, &[], A_DAY).await;
    // On a one-thread runtime a yield runs each ready task once: each start round finds no group and returns, then
    // waits on the day or the nudge.
    tokio::task::yield_now().await;
    hold(&a, NS, 1);
    admit(&a, "bo", 2);
    hold(&b, NS, 1);

    let answer = app()
        .post(format!(
            "http://{}/v1/rail/append?namespace={NS}",
            a.api_addr()
        ))
        .asked_as_you()
        .json(&serde_json::json!({ "op": "record", "payload": { "n": 1 } }))
        .send()
        .await
        .expect("A's record answers on loopback");
    crate::common::contract_case!(
        "append",
        assert_eq!(answer.status(), axum::http::StatusCode::OK)
    );
    let out: serde_json::Value = answer.json().await.unwrap();
    let id = out["id"].as_str().unwrap().to_string();
    assert_eq!(out["actor"], actor_of(&signing(1)), "A's computer signs");
    assert!(holds(&a, NS, &id), "control: A holds the act");
    assert!(!holds(&b, NS, &id), "control: B does not yet");

    let since = std::time::Instant::now();
    while !holds(&b, NS, &id) {
        assert!(
            since.elapsed() < timing::HANG_GUARD,
            "B did not see the app's act inside the hang guard: nothing woke the round"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    timing::timing("woken-round-carried", since.elapsed(), None);
    let log = app()
        .get(format!(
            "http://{}/v1/rail/log?namespace={NS}",
            b.api_addr()
        ))
        .asked_as_you()
        .send()
        .await
        .unwrap();
    assert_eq!(log.status(), 200);
    let log: serde_json::Value = log.json().await.unwrap();
    let recorded = b.rail().admission(NS).unwrap();
    crate::common::contract_case!(
        "log",
        assert_eq!(log["ops"], serde_json::to_value(recorded.wire()).unwrap())
    );
    assert_eq!(log["namespace"], NS);
    assert!(log["ops"].to_string().contains(&id), "{log}");
    for n in [&a, &b] {
        n.net().close().await;
    }
}

/// An append past this computer's data lines for the hour is 429 with Retry-After (DESIGN §6). Plant: no
/// pace.
#[tokio::test]
async fn an_append_past_the_hour_s_data_lines_is_told_when_to_try_again() {
    let da = tempfile::tempdir().unwrap();
    common::traced();
    std::fs::write(da.path().join("bounds.json"), r#"{"data_an_hour": 2}"#).unwrap();
    let a = start(1, &da).await;
    hold(&a, NS, 1);
    let append = |n: u32| {
        app()
            .post(format!(
                "http://{}/v1/rail/append?namespace={NS}",
                a.api_addr()
            ))
            .asked_as_you()
            .json(&serde_json::json!({ "op": "record", "payload": { "n": n } }))
            .send()
    };
    let mut statuses = Vec::new();
    for n in 0..3 {
        statuses.push(append(n).await.unwrap());
    }
    let last = statuses.pop().unwrap();
    assert!(
        statuses.iter().all(|s| s.status().is_success()),
        "control: two go"
    );
    assert_eq!(last.status(), axum::http::StatusCode::TOO_MANY_REQUESTS);
    let wait: u64 = last.headers()["retry-after"]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!(wait > 0 && wait <= 3_600, "{wait}");
    let held = svrngs_core::tests_support::wire_ops(&a.rail().admission(NS).unwrap());
    assert_eq!(
        held.iter().filter(|o| o.payload.is_some()).count(),
        2,
        "nothing more written"
    );
    a.net().close().await;
}

/// **A group this computer does not hold is refused** (u3-2): 404 `not_held`, nothing opened on disk, the held group
/// untouched; gate in `journal_of`.
#[tokio::test]
async fn an_append_naming_a_group_not_held_is_refused() {
    let da = tempfile::tempdir().unwrap();
    let a = start(1, &da).await;
    hold(&a, NS, 1);
    let answer = app()
        .post(format!(
            "http://{}/v1/rail/append?namespace=elsewhere",
            a.api_addr()
        ))
        .asked_as_you()
        .json(&serde_json::json!({ "op": "record", "payload": { "n": 1 } }))
        .send()
        .await
        .unwrap();
    assert_eq!(answer.status(), axum::http::StatusCode::NOT_FOUND);
    let out: serde_json::Value = answer.json().await.unwrap();
    assert_eq!(out["refused"], "not_held", "{out}");
    assert!(!da.path().join("rings/elsewhere").exists());
    // No entry written: the keeper's cutover, which a's round writes, is
    // the record's own, and carries none (capability-signed).
    let entries = svrngs_core::tests_support::wire_ops(&a.rail().admission(NS).unwrap());
    assert!(entries.iter().all(|o| o.payload.is_none()), "{entries:?}");
    a.net().close().await;
}

/// **The people come from the register, with their keys** (u3-2; DESIGN §3): both ada and bo listed with key hex, so an
/// app needs no second source.
#[tokio::test]
async fn the_people_read_lists_a_and_b_with_their_keys() {
    let da = tempfile::tempdir().unwrap();
    let a = start(1, &da).await;
    hold(&a, NS, 1);
    admit(&a, "bo", 2);
    let out: serde_json::Value = app()
        .get(format!(
            "http://{}/v1/rail/people?namespace={NS}",
            a.api_addr()
        ))
        .asked_as_you()
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    // When bo joined: the time on the `Admit` (bash-same-name); ada
    // started the group.
    let bo_joined = (out["people"].as_array().unwrap().iter())
        .find(|p| p["person"] == "bo")
        .map(|p| p["joined"].clone())
        .unwrap();
    assert!(bo_joined["at"].is_i64(), "{out}");
    let mut want = vec![
        serde_json::json!({ "person": "ada", "key": actor_of(&signing(1)), "person_key": actor_of(&signing(1)), "joined": "started", "device": "computer" }),
        serde_json::json!({ "person": "bo", "key": actor_of(&signing(2)), "person_key": actor_of(&signing(2)), "joined": bo_joined, "device": "computer" }),
    ];
    want.sort_by_key(|p| p["key"].as_str().unwrap().to_string());
    crate::common::contract_case!(
        "people",
        assert_eq!(out["people"], serde_json::Value::from(want), "{out}")
    );
    a.net().close().await;
}

/// Members no path reaches: the live lane's transport for a router whose
/// test asks no member (docs/CHECKS.md, harness 4), so no endpoint is bound.
struct Nobody;

impl svrngs_node::iroh::Fetch for Nobody {
    fn fetch<'a>(
        &'a self,
        _: &'a svrngs_node::iroh::Contact,
        _: svrngs_node::iroh::WholeRequest,
    ) -> svrngs_node::iroh::Fetched<'a> {
        Box::pin(async { Err(svrngs_node::iroh::Unsent::NoPath) })
    }
}

/// The record API's router over its own rail, no listener: each request gets whatever caller address the test names; no
/// member is reached.
fn api_alone(dir: &tempfile::TempDir) -> axum::Router {
    let token = svrngs_node::api::kept_token(dir.path()).unwrap();
    svrngs_node::api::router(
        svrngs_node::rail::RailApi {
            rail: std::sync::Arc::new(svrngs_node::RingRail::new(
                dir.path(),
                std::sync::Arc::new(signing(1)),
            )),
            live: Default::default(),
            transport: std::sync::Arc::new(Nobody),
            build: Vec::new(),
            emergency: Vec::new(),
            held: tokio::sync::watch::channel(
                svrngs_node::tiers::Held::built(
                    svrngs_core::relay::Meeting::of([], &[], &[]),
                    Default::default(),
                )
                .0,
            )
            .1,
        },
        axum::Router::new(),
        axum::Router::new(),
        (axum::Router::new(), axum::Router::new()),
        token,
    )
}

/// A request to the people door from `caller`, if any; its status and body.
async fn ask_as(
    router: axum::Router,
    caller: Option<SocketAddr>,
    token: &str,
) -> (u16, serde_json::Value) {
    use tower::ServiceExt;
    let request = axum::http::Request::get(format!("/v1/rail/people?namespace={NS}"))
        .body(axum::body::Body::empty())
        .unwrap();
    // As you on loopback; elsewhere, or from no known address, refused
    // before anything is asked of the connection, its proof included.
    let server = SocketAddr::from(([127, 0, 0, 1], 1));
    let answer = match caller.filter(|c| c.ip().to_canonical().is_loopback()) {
        Some(addr) => svrngs_node::node::as_you(&router, token, request, (addr, server)).await,
        None => {
            let mut request = request;
            if let Some(addr) = caller {
                request
                    .extensions_mut()
                    .insert(axum::extract::ConnectInfo(addr));
            }
            router.oneshot(request).await.unwrap()
        }
    };
    let status = answer.status().as_u16();
    let body = axum::body::to_bytes(answer.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, serde_json::from_slice(&body).unwrap())
}

/// **A caller not on loopback is refused by name** (u3-2): 403 `not_loopback` naming its address; an unknown address is
/// refused too.
#[tokio::test]
async fn a_caller_not_on_loopback_is_refused_by_name() {
    let dir = tempfile::tempdir().unwrap();
    let router = api_alone(&dir);
    let token = token_in(dir.path());
    for caller in ["192.168.1.5:50000", "[2001:db8::5]:50000"] {
        let (status, out) = ask_as(router.clone(), Some(caller.parse().unwrap()), &token).await;
        assert_eq!(status, 403, "{caller}: {out}");
        assert_eq!(out["refused"], "not_loopback", "{caller}");
        let named = out["error"].as_str().unwrap();
        assert!(
            named.contains(caller),
            "the refusal names {caller}: {named}"
        );
    }
    let (status, out) = ask_as(router.clone(), None, &token).await;
    assert_eq!(
        (status, &out["refused"]),
        (403, &serde_json::json!("not_loopback")),
        "{out}"
    );
    for caller in ["127.0.0.1:50000", "[::ffff:127.0.0.1]:50000", "[::1]:50000"] {
        let (status, out) = ask_as(router.clone(), Some(caller.parse().unwrap()), &token).await;
        assert_eq!(
            (status, &out["refused"]),
            (404, &serde_json::json!("not_held")),
            "{caller} reaches the door, which holds no group: {out}"
        );
    }
}

/// A live push from an app on `node`'s computer to `ns`: its status and body.
async fn push(node: &Node, ns: &str, payload: Vec<u8>) -> (u16, serde_json::Value) {
    let answer = app()
        .post(format!(
            "http://{}/v1/rail/live?namespace={ns}",
            node.api_addr()
        ))
        .asked_as_you()
        .body(payload)
        .send()
        .await
        .unwrap();
    (answer.status().as_u16(), answer.json().await.unwrap())
}

/// What an app on `node`'s computer drains from `ns`'s live lane.
async fn drain(node: &Node, ns: &str) -> serde_json::Value {
    app()
        .get(format!(
            "http://{}/v1/rail/live?namespace={ns}",
            node.api_addr()
        ))
        .asked_as_you()
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap()
}

/// What `node`'s app drains from `ns`, each payload's text alone.
async fn drained(node: &Node, ns: &str) -> Vec<String> {
    let got = drain(node, ns).await;
    assert_eq!(got["dropped"], 0, "{got}");
    let each = got["payloads"].as_array().unwrap().iter();
    each.map(|p| p["payload"].as_str().unwrap().to_string())
        .collect()
}

/// A founds `ns` and admits B as bo by an act, so B stands by the register
/// and not by the seed; B holds `ns` too, and A can reach B.
async fn a_and_b_in(ns: &str, a: &Node, b: &Node) {
    hold(a, ns, 1);
    admit_to(a, ns, "bo", 2);
    hold(b, ns, 1);
}

/// **A pushes on loopback and B drains the payload** (u3-3): A offers it to every register key but its own; B drains it
/// once; A buffers nothing.
#[tokio::test]
async fn a_pushes_on_loopback_and_b_drains_the_payload() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = (start(1, &da).await, start(2, &db).await);
    a_and_b_in(NS, &a, &b).await;

    let (status, out) = push(&a, NS, b"AQID".to_vec()).await;
    assert_eq!(status, 200, "{out}");
    crate::common::contract_case!("livePush", assert_eq!(out["delivered"], 1, "{out}"));
    assert_eq!(out["peers"][0]["node"], actor_of(&signing(2)), "{out}");
    assert_eq!(out["peers"][0]["name"], "bo", "{out}");

    crate::common::contract_case!("liveDrain", assert_eq!(drained(&b, NS).await, ["AQID"]));
    assert!(drained(&b, NS).await.is_empty(), "a drain empties");
    assert!(drained(&a, NS).await.is_empty(), "A does not hear itself");
    for n in [&a, &b] {
        n.net().close().await;
    }
}

/// **A payload drained names who sent it** (onair-live; ON_AIR §4.3): the sender's key and their person's first key, as
/// `/v1/rail/people` names them.
#[tokio::test]
async fn a_payload_drained_names_its_sender_and_their_person() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = (start(1, &da).await, start(6, &db).await);
    let seed = Roster::new(
        [
            (Person::parse("ada").unwrap(), vec![actor_of(&signing(1))]),
            (
                Person::parse("bo").unwrap(),
                vec![actor_of(&signing(2)), actor_of(&signing(6))],
            ),
        ]
        .into_iter()
        .collect(),
    );
    for n in [&a, &b] {
        n.rail().set_seed(NS, &seed).unwrap();
    }

    let (ada, bo) = (actor_of(&signing(1)), actor_of(&signing(2)));
    let bos_device = actor_of(&signing(6));
    for (from, to, payload, sender, person) in [
        (&a, &b, "AQID", &ada, &ada),
        (&b, &a, "BAUG", &bos_device, &bo),
    ] {
        let (status, out) = push(from, NS, payload.into()).await;
        assert_eq!(status, 200, "{out}");
        assert_eq!(
            drain(to, NS).await["payloads"],
            serde_json::json!([{ "payload": payload, "key": sender, "person_key": person }]),
            "{payload} names who sent it"
        );
    }
    for n in [&a, &b] {
        n.net().close().await;
    }
}

/// **A payload over 4096 bytes is refused** (u3-3): `path`, 400, naming the cap, nothing sent, B drains nothing; exactly 4096
/// bytes goes.
#[tokio::test]
async fn a_live_payload_over_4096_bytes_is_refused() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = (start(1, &da).await, start(2, &db).await);
    a_and_b_in(NS, &a, &b).await;

    let (status, out) = push(&a, NS, vec![b'x'; 4097]).await;
    assert_eq!((status, &out["kind"]), (400, &"path".into()), "{out}");
    assert!(out["error"].as_str().unwrap().contains("4096"), "{out}");
    assert!(drained(&b, NS).await.is_empty());

    let (status, out) = push(&a, NS, vec![b'x'; 4096]).await;
    assert_eq!(
        (status, &out["delivered"]),
        (200, &serde_json::json!(1)),
        "{out}"
    );
    assert_eq!(drained(&b, NS).await[0].len(), 4096);
    for n in [&a, &b] {
        n.net().close().await;
    }
}

/// **A drain takes only its own group's payloads** (u3-3): B's drain of one group answers its payload alone; the other
/// group's waits for its own.
#[tokio::test]
async fn a_drain_takes_only_its_own_groups_payloads() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = (start(1, &da).await, start(2, &db).await);
    a_and_b_in(NS, &a, &b).await;
    a_and_b_in("yard", &a, &b).await;

    for (ns, payload) in [(NS, "SA"), ("yard", "WQ")] {
        let (status, out) = push(&a, ns, payload.into()).await;
        assert_eq!(
            (status, &out["delivered"]),
            (200, &serde_json::json!(1)),
            "{ns}: {out}"
        );
    }
    assert_eq!(drained(&b, "yard").await, ["WQ"]);
    assert_eq!(drained(&b, NS).await, ["SA"]);
    for n in [&a, &b] {
        n.net().close().await;
    }
}

/// `node` holds `ns`, seeded with `founder`'s key, under the founder's name.
fn hold_as(node: &Node, ns: &str, founder: u8, name: &str) {
    let roster = Roster::new(
        [(
            Person::parse(name).unwrap(),
            vec![actor_of(&signing(founder))],
        )]
        .into_iter()
        .collect(),
    );
    node.rail().set_seed(ns, &roster).unwrap();
}

/// **A dialer standing in another group A holds is refused** (u3-3): A's live route refuses C's push to a group C is
/// not in, 403, as sync would.
#[tokio::test]
async fn a_dialer_standing_in_another_group_a_holds_is_refused() {
    let (da, dc) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, c) = (start(1, &da).await, start(3, &dc).await);
    hold(&a, NS, 1);
    hold(&a, "yard", 1);
    admit_to(&a, "yard", "cy", 3);
    hold_as(&c, NS, 3, "cy");
    admit_to(&c, NS, "ada", 1);
    hold(&c, "yard", 1);

    let (status, out) = push(&c, NS, b"AQID".to_vec()).await;
    assert_eq!(status, 200, "{out}");
    assert_eq!(out["delivered"], 0, "{out}");
    assert_eq!(out["peers"][0]["node"], actor_of(&signing(1)), "{out}");
    let why = out["peers"][0]["error"].as_str().unwrap();
    assert!(why.contains("403"), "A refused it: {why}");
    assert!(drained(&a, NS).await.is_empty());

    let (status, out) = push(&c, "yard", b"BAUG".to_vec()).await;
    assert_eq!(
        (status, &out["delivered"]),
        (200, &serde_json::json!(1)),
        "control: {out}"
    );
    assert_eq!(drained(&a, "yard").await, ["BAUG"]);
    for n in [&a, &c] {
        n.net().close().await;
    }
}

/// **An app has this computer's key sign bytes** (onair-sign; ON_AIR.md §4.2): a bad or missing app name is 400; a
/// browser page is 403 before the route.
#[tokio::test]
async fn an_app_has_this_computers_key_sign_its_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let node = start(1, &dir).await;
    let sign = |name: &str| {
        app()
            .post(format!("http://{}/v1/sign?app={name}", node.api_addr()))
            .asked_as_you()
            .body("line 812")
    };
    let answer = sign("notes").send().await.unwrap();
    assert_eq!(answer.status(), 200);
    let out: serde_json::Value = answer.json().await.unwrap();
    let (key, sig) = (out["key"].as_str().unwrap(), out["sig"].as_str().unwrap());
    assert_eq!(key, actor_of(&signing(1)), "the key that signs its acts");
    let notes = svrngs_core::app::App::parse("notes").unwrap();
    crate::common::contract_case!("sign", assert!(notes.check(key, b"line 812", sig), "{out}"));
    assert!(!notes.check(key, b"line 813", sig));
    for not in ["Notes", "no:tes", ""] {
        let answer = sign(not).send().await.unwrap();
        assert_eq!(answer.status(), 400, "{not:?}");
        assert_eq!(answer.headers()["x-svrngs-refused"], "path", "{not:?}");
        let out: serde_json::Value = answer.json().await.unwrap();
        assert!(
            out["error"].as_str().unwrap().contains("not an app's name"),
            "{out}"
        );
    }
    let page = sign("notes").header("origin", "http://elsewhere.example");
    assert_eq!(
        page.send().await.unwrap().status(),
        403,
        "a page is refused"
    );
}

#[tokio::test]
async fn a_program_reads_the_source_the_lender_showed() {
    use svrngs_node::lend::{self, LendName};
    use svrngs_node::source::{disk, Yes};

    let state = tempfile::tempdir().unwrap();
    let source = tempfile::tempdir().unwrap();
    let node = start(1, &state).await;
    hold(&node, NS, 1);
    let file = source.path().join("plotter.mjs");
    std::fs::write(&file, "// plots\n").unwrap();
    let (root, id) = disk::root(source.path(), None).unwrap();
    let walked = disk::walk(source.path(), &root, None).unwrap();
    let name = LendName::parse("plotter").unwrap();
    let yes = Yes::of(source.path().to_path_buf(), id, &walked, [NS.into()].into());
    let lends = lend::lends_dir(state.path());
    std::fs::create_dir_all(&lends).unwrap();
    let terms = json!({ "port": 9, "kind": "plotter", "groups": [NS] });
    std::fs::write(lends.join("plotter.json"), terms.to_string()).unwrap();

    let api = node.api_addr();
    let key = actor_of(&signing(1));
    let route = format!("/v1/source?namespace={NS}&key={key}&name={name}");
    let ask = |path: &str| {
        app()
            .get(format!("http://{api}{path}"))
            .asked_as_you()
            .send()
    };
    let unshown = ask(&route).await.unwrap();
    assert_eq!(unshown.status(), 403);
    assert_eq!(unshown.headers()["x-svrngs-refused"], "kept");
    assert!(unshown
        .text()
        .await
        .unwrap()
        .contains("doesn't show plotter's code"));

    assert!(disk::keep(state.path(), &name, &yes, 1).unwrap());
    let listed = ask(&route).await.unwrap();
    assert_eq!(listed.status(), 200);
    let listed: serde_json::Value = listed.json().await.unwrap();
    assert_eq!(listed["files"][0]["path"], "plotter.mjs", "{listed}");
    assert_eq!(listed["person"], "ada", "{listed}");
    let read = ask(listed["files"][0]["read"].as_str().unwrap())
        .await
        .unwrap();
    assert_eq!(read.status(), 200);
    let read: serde_json::Value = read.json().await.unwrap();
    crate::common::contract_case!(
        "source",
        assert_eq!(read["text"], std::fs::read_to_string(&file).unwrap())
    );
    node.net().close().await;
}

/// An answer's `x-svrngs-contract`, by its `headers`, none where it has none.
fn told(headers: &axum::http::HeaderMap) -> Option<String> {
    let said = headers.get(svrngs_contract::header::CONTRACT);
    said.map(|v| v.to_str().unwrap().to_string())
}

/// The promised verb answers with the contract version. Plants: layer gone, all stamped, activity on POST, live missing GET.
#[tokio::test]
async fn each_route_the_contract_names_says_its_version_and_svrngs_own_say_none() {
    let dir = tempfile::tempdir().unwrap();
    let node = start(1, &dir).await;
    let api = node.api_addr();
    let version = Some(svrngs_contract::CONTRACT.to_string());
    let doc: serde_json::Value =
        serde_json::from_str(include_str!("../../../contract/svrngs.json")).unwrap();
    for (path, methods) in doc["paths"].as_object().unwrap() {
        for (verb, op) in methods.as_object().unwrap() {
            if op["tags"][0] != "loopback" || op["deprecated"] == true {
                continue;
            }
            // Read only the head. Activity never ends. Missing input may be refused, but the promised verb must exist.
            let method = verb.to_uppercase().parse().unwrap();
            let ask = app()
                .request(method, format!("http://{api}{path}"))
                .asked_as_you();
            let answer = ask.sent().await.unwrap();
            let status = answer.status().as_u16();
            assert_ne!(status, 405, "{verb} {path}");
            assert_eq!(told(answer.headers()), version, "{verb} {path}, {status}");
        }
    }
    let wrong = app()
        .get(format!("http://{api}/v1/proof"))
        .asked_as_you()
        .sent()
        .await
        .unwrap();
    assert_eq!(
        (wrong.status().as_u16(), told(wrong.headers())),
        (405, version.clone())
    );
    let stale = app().get(format!("http://{api}/v1/groups"));
    let stale = stale
        .header("authorization", "Svrngs stale")
        .send()
        .await
        .unwrap();
    assert_eq!(
        (stale.status().as_u16(), told(stale.headers())),
        (401, version.clone())
    );
    let document = app()
        .get(format!("http://{api}/v1/contract"))
        .asked_as_you();
    let document = document.send().await.unwrap();
    assert_eq!(document.headers()["content-type"], "application/yaml");
    crate::common::contract_case!(
        "contract",
        assert_eq!(document.text().await.unwrap(), svrngs_contract::DOCUMENT)
    );
    let home = format!("svrngs.localhost:{}", api.port());
    for (host, path) in [
        (None, "/v1/removals"),
        (None, "/v1/open"),
        (Some(home), "/v1/rail/people"),
    ] {
        let asked = app().get(format!("http://{api}{path}")).asked_as_you();
        let asked = match &host {
            Some(host) => asked.header("host", host),
            None => asked,
        };
        let answer = asked.send().await.unwrap();
        assert_eq!(
            told(answer.headers()),
            None,
            "{host:?} {path}, {}",
            answer.status()
        );
    }
}

/// **A route the contract marks going says so on each use, and each use is counted** (INTERFACE §15.3). Planted: the
/// layer telling nothing.
#[tokio::test]
async fn a_deprecated_route_says_so_on_each_use_and_is_counted() {
    let dir = tempfile::tempdir().unwrap();
    let node = start(1, &dir).await;
    let api = node.api_addr();
    for _ in 0..2 {
        let asked = app().get(format!("http://{api}/v1/folders")).asked_as_you();
        let answer = asked.send().await.unwrap();
        let head = |name: &str| {
            answer
                .headers()
                .get(name)
                .map(|v| v.to_str().unwrap().to_string())
        };
        assert_eq!(answer.status(), 410, "{:?}", answer.headers());
        assert_eq!(head("x-svrngs-refused").as_deref(), Some("gone"));
        assert_eq!(
            head("deprecation").as_deref(),
            Some("@1791590400"),
            "2026-10-10"
        );
        let link = head("link").unwrap_or_default();
        assert!(
            link.ends_with("build.md#whats-going>; rel=\"deprecation\""),
            "{link}"
        );
        assert_eq!(head("sunset"), None, "no major is named");
        assert_eq!(
            told(answer.headers()),
            Some(svrngs_contract::CONTRACT.to_string())
        );
        let words: serde_json::Value = answer.json().await.unwrap();
        assert_eq!(words["kind"], "gone", "{words}");
        assert!(
            words["error"].as_str().unwrap().contains("GET /v1/groups"),
            "{words}"
        );
    }
    let own = app()
        .post(format!("http://{api}/v1/folders"))
        .asked_as_you();
    let own = own.json(&json!({})).send().await.unwrap();
    assert_eq!(own.headers().get("deprecation"), None, "{}", own.status());
    assert_eq!(
        told(own.headers()),
        None,
        "POST /v1/folders is svrngs's own"
    );
    let uses = svrngs_node::going::read(dir.path()).unwrap();
    crate::common::contract_case!(
        "folders",
        assert_eq!(uses["GET /v1/folders"]["a program"].0, 2, "{uses:?}")
    );
}

/// **A program writes as its person outside every folder app's part** (INTERFACE §15.7 row 7). Planted: a record in
/// Money's part; a `runs`.
#[tokio::test]
async fn a_program_writes_nothing_in_a_folder_app_s_part_and_says_no_yes_to_its_files() {
    use svrngs_core::tests_support::Fixture;
    use svrngs_core::{Change, ContentHash, SyncPath};
    let dir = tempfile::tempdir().unwrap();
    let node = start(1, &dir).await;
    hold(&node, NS, 1);
    let page = SyncPath::parse("apps/Money/index.html").unwrap();
    let hash = ContentHash::from_bytes(*blake3::hash(b"Money").as_bytes());
    let now = Some((hash, 5));
    let changes = vec![Change {
        path: page.clone(),
        now,
        base: None,
    }];
    let placed = RailAct::Synced {
        folder: "Shared".into(),
        changes,
    };
    node.rail()
        .commit(NS, &Fixture { act: placed })
        .unwrap()
        .unwrap();
    let wrote = |act: serde_json::Value| {
        let act = RailAct::from_json(act).unwrap();
        let line = node.rail().commit(NS, &Fixture { act }).unwrap().unwrap();
        line.lines()[0].id.to_string()
    };
    let (paid, mine) = (
        wrote(json!({ "op": "record", "payload": { "kind": "Money/paid" } })),
        wrote(json!({ "op": "record", "payload": { "kind": "notes/n" } })),
    );
    let runs = svrngs_core::Runs::yes("Money", [(page, hash)].into_iter().collect()).unwrap();
    let api = node.api_addr();
    let append = |act: serde_json::Value| async move {
        let asked = app().post(format!("http://{api}/v1/rail/append?namespace={NS}"));
        let answer = asked.asked_as_you().json(&act).send().await.unwrap();
        let refused = answer.headers().get("x-svrngs-refused");
        let refused = refused.map(|k| k.to_str().unwrap().to_string());
        let said: serde_json::Value = answer.json().await.unwrap();
        (refused, said["refused"].as_str().map(str::to_string))
    };
    let theirs = Some("closed".to_string());
    for (row, act) in [
        (
            "a record in Money's part",
            json!({ "op": "record", "payload": { "kind": "Money/paid" } }),
        ),
        (
            "a void of Money's entry",
            json!({ "op": "correct", "corrects": paid, "replacement": null }),
        ),
        (
            "a replacement in Money's part, even when correcting my own",
            json!({ "op": "correct", "corrects": mine, "replacement": { "kind": "Money/paid" } }),
        ),
        (
            "a yes to Money's files",
            serde_json::to_value(&runs).unwrap(),
        ),
    ] {
        let (kind, word) = append(act).await;
        assert_eq!(
            (kind, word.as_deref()),
            (theirs.clone(), Some("not_its_part")),
            "{row}"
        );
    }
    for (row, act) in [
        (
            "its own part",
            json!({ "op": "record", "payload": { "kind": "notes/n" } }),
        ),
        (
            "no part",
            json!({ "op": "record", "payload": { "kind": "note" } }),
        ),
        (
            "a void of its own",
            json!({ "op": "correct", "corrects": mine, "replacement": null }),
        ),
    ] {
        assert_eq!(append(act).await, (None, None), "{row}");
    }
}

/// Every route of the record, as an app asks it: its method and path.
const RECORD_ROUTES: [(&str, &str); 18] = [
    ("POST", "/v1/rail/append?namespace=house"),
    ("GET", "/v1/rail/log?namespace=house"),
    ("POST", "/v1/rail/live?namespace=house"),
    ("GET", "/v1/rail/live?namespace=house"),
    ("GET", "/v1/rail/people?namespace=house"),
    ("GET", "/v1/groups"),
    ("GET", "/v1/lends?namespace=house"),
    ("GET", "/v1/lends/each?namespaces=house"),
    ("POST", "/v1/sign?app=x"),
    ("POST", "/v1/folders"),
    ("PUT", "/v1/blob?group=house&keep=1"),
    (
        "GET",
        "/v1/blob/0000000000000000000000000000000000000000000000000000000000000000?group=house",
    ),
    ("POST", "/v1/removals"),
    ("POST", "/v1/handovers"),
    ("POST", "/v1/leaves"),
    ("GET", "/v1/room"),
    ("POST", "/v1/room"),
    ("POST", "/v1/stop"),
];

/// `node`'s answer to `method` `path`, with `shown` as `Authorization` if any, asking as you: its status and JSON, or
/// `null` for a body that is not JSON.
async fn asked_with(
    node: &Node,
    method: &str,
    path: &str,
    shown: Option<&str>,
) -> (u16, serde_json::Value) {
    let method = axum::http::Method::from_bytes(method.as_bytes()).unwrap();
    let mut ask = app()
        .request(method, format!("http://{}{path}", node.api_addr()))
        .header("content-type", "application/json")
        .body("{}");
    if let Some(shown) = shown {
        ask = ask.header("authorization", shown);
    }
    let answer = ask.send().await.unwrap();
    let status = answer.status().as_u16();
    (
        status,
        answer.json().await.unwrap_or(serde_json::Value::Null),
    )
}

/// The token `dir`'s node keeps beside its `api` file, as a program on
/// this computer reads it.
fn token_in(dir: &std::path::Path) -> String {
    std::fs::read_to_string(dir.join("token")).expect("the node keeps a token beside its api file")
}

/// **A program asks as you, never with the token** (give-token; GIVE.md §5): loopback proves nothing (podman's
/// gvproxy); no code or a Bearer is 401.
#[tokio::test]
async fn a_program_not_asking_as_you_is_refused_on_every_record_route() {
    let dir = tempfile::tempdir().unwrap();
    let node = start(1, &dir).await;
    hold(&node, NS, 1);
    let token = token_in(dir.path());
    let bearer = format!("Bearer {}", token.trim());
    for (method, path) in RECORD_ROUTES {
        for (shown, word) in [
            (None, "no_code"),
            (Some("Bearer not-this-computers-token"), "no_code"),
            (Some(bearer.as_str()), "no_bearer"),
        ] {
            let (status, out) = asked_with(&node, method, path, shown).await;
            assert_eq!(
                (status, &out["kind"], &out["refused"]),
                (
                    401,
                    &serde_json::json!("unproven"),
                    &serde_json::json!(word)
                ),
                "{method} {path} showing {shown:?} is refused: {out}"
            );
            let said = out["error"].as_str().unwrap();
            assert!(
                said.contains("`svrngs ask <route>`"),
                "the refusal says how to ask: {said}"
            );
        }
    }
    for (method, path) in RECORD_ROUTES {
        let (status, out) =
            asked_with(&node, method, path, Some(svrngs_node::node::AS_YOU_VALUE)).await;
        assert!(
            status != 401 && out["kind"] != "unproven",
            "{method} {path} asked as you is answered as before: {status} {out}"
        );
    }
    let (status, _) = asked_with(
        &node,
        "GET",
        "/v1/groups",
        Some(svrngs_node::node::AS_YOU_VALUE),
    )
    .await;
    assert_eq!(status, 200, "the groups are read as you");
    let signin = "/oidc/doc/.well-known/openid-configuration";
    let (status, out) = asked_with(&node, "GET", signin, None).await;
    assert!(
        status != 401 && out["kind"] != "unproven",
        "sign-in's routes keep their own secret: {status} {out}"
    );
    node.net().close().await;
}

/// **The token is the person's alone, beside the `api` file**: owner-only (0600), stable across reads, in the dir
/// `api::write_address` writes to.
#[cfg(unix)]
#[tokio::test]
async fn the_token_is_owner_only_beside_the_api_file_with_no_listener() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let node = start(1, &dir).await;
    let token = token_in(dir.path());
    assert_eq!(node.token(), token, "the node asks with the token it kept");
    let mode = std::fs::metadata(dir.path().join("token")).unwrap();
    assert_eq!(
        mode.permissions().mode() & 0o777,
        0o600,
        "the token is the person's alone"
    );
    let kept = svrngs_node::api::kept_token(dir.path()).expect("kept");
    drop(kept);
    assert_eq!(token_in(dir.path()), token, "read again, never replaced");
    svrngs_node::api::write_address(
        dir.path(),
        svrngs_node::api::API_FILE,
        "127.0.0.1:4000".parse().unwrap(),
    )
    .unwrap();
    assert!(dir.path().join("api").exists(), "beside the api file");
    node.net().close().await;
}

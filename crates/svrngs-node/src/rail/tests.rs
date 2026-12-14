// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai commonwealth/crates/commonwealth-rails/src/rail/tests.rs@e1a43bcd2
//! The rail doors' tests; a ring's roster here is its seed file, which the register reads (PLAN §4, U1).

use std::sync::Arc;

use svrngs_core::relay::Meeting;

use axum::http::StatusCode;
use svrngs_contract::RecordWord::{NotAName, NotYours};

use crate::{actor_of, Person, RingRail, Roster, SigningKey};

use super::{
    live_drain, live_push, local, log, people, standing_of, LiveBuffer, Purpose, RailApi, RailQuery,
};
use axum::extract::{Query, State};

fn key(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

/// A rail over a tempdir signing as key 7, `ledger` seeded with `members`. Keep the returned tempdir alive: the rail
/// writes under it while it lives.
fn rail_with(members: &[(&str, u8)]) -> (tempfile::TempDir, Arc<RingRail>) {
    let dir = tempfile::tempdir().unwrap();
    let rail = Arc::new(RingRail::new(dir.path(), Arc::new(key(7))));
    if !members.is_empty() {
        let roster = Roster::new(
            members
                .iter()
                .map(|(name, seed)| (Person::parse(name).unwrap(), vec![actor_of(&key(*seed))]))
                .collect(),
        );
        rail.set_seed("ledger", &roster).unwrap();
    }
    (dir, rail)
}

async fn body_of(resp: axum::response::Response) -> serde_json::Value {
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

/// One act in, one admitted op out: every field a client could choose for itself is the door's, not the body's.
#[tokio::test]
async fn append_signs_as_the_node_and_assigns_the_fields() {
    let (_dir, rail) = rail_with(&[("alex", 7)]);
    standing_of(&rail, "ledger").unwrap();
    let journal = "ledger";
    let body = serde_json::json!({
        "op": "record",
        "payload": { "amount": 4 },
        // Every one of these is the server's to assign; a body that could
        // choose them could write as somebody else.
        "seq": 999,
        "id": "forged",
        "ts_unix": 1,
    });
    let resp = local(&rail, journal, Purpose::Program(&body));
    assert_eq!(resp.status(), StatusCode::OK);
    let out = body_of(resp).await;
    assert_eq!(out["seq"], 0, "the door assigns the sequence, not the body");
    assert_eq!(out["actor"], actor_of(&key(7)));
    assert!(out["ts_unix"].as_i64().unwrap_or(0) > 0);
    assert!(out["id"].as_str().is_some());
    assert_eq!(out["namespace"], "ledger");
}

const GUESTS: &[(&str, u8)] = &[("alex", 7), ("halo", 3)];

/// The record API writes only as this computer's own person (WHAT_CAN_ACT_AS_YOU.md §4): another is `not_yours`, in
/// the one shape. Planted: no header.
#[tokio::test]
async fn an_append_writes_only_as_this_computer_s_own_person() {
    let (_dir, rail) = rail_with(GUESTS);
    standing_of(&rail, "ledger").unwrap();
    let journal = "ledger";
    let body = |named: serde_json::Value| serde_json::json!({ "op": "record", "payload": { "amount": 4 }, "on_behalf_of": named });
    for (named, word) in [
        (serde_json::json!("halo"), NotYours),
        (serde_json::json!("beefy"), NotYours),
        (serde_json::json!(" "), NotAName),
        (serde_json::json!("a\u{1b}[2J"), NotAName),
        (serde_json::json!(7), NotAName),
    ] {
        let resp = local(&rail, journal, Purpose::Program(&body(named.clone())));
        let kind = word.kind().as_str();
        assert_eq!(resp.status().as_u16(), word.kind().status(), "{named}");
        assert_eq!(resp.headers()["x-svrngs-refused"], kind, "{named}");
        let said = body_of(resp).await;
        assert_eq!(
            (&said["kind"], &said["refused"]),
            (&kind.into(), &word.as_str().into()),
            "{named}"
        );
        assert!(
            said["error"].as_str().is_some_and(|e| !e.is_empty()),
            "{named}: said in words"
        );
    }
    assert!(
        svrngs_core::tests_support::wire_ops(&rail.admission(journal).unwrap()).is_empty(),
        "a refusal writes nothing"
    );

    // Kept: a local program appends as this computer's own person.
    let resp = local(
        &rail,
        journal,
        Purpose::Program(&body(serde_json::json!("alex"))),
    );
    assert_eq!(resp.status(), StatusCode::OK);
    let ops = svrngs_core::tests_support::wire_ops(&rail.admission(journal).unwrap());
    assert_eq!((ops.len(), ops[0].person.as_str()), (1, "alex"));
    assert_eq!(ops[0].on_behalf_of, None, "its own act names nobody");
}

/// An unstamped append is unchanged: signed as the node, no name on it.
#[tokio::test]
async fn an_unstamped_append_carries_no_name() {
    let (_dir, rail) = rail_with(GUESTS);
    standing_of(&rail, "ledger").unwrap();
    let journal = "ledger";
    let body = serde_json::json!({ "op": "record", "payload": { "amount": 4 } });
    let resp = local(&rail, journal, Purpose::Program(&body));
    assert_eq!(resp.status(), StatusCode::OK);
    let ops = svrngs_core::tests_support::wire_ops(&rail.admission(journal).unwrap());
    assert_eq!(ops[0].on_behalf_of, None);
}

/// Nobody in the roster: every op this node wrote would be unreadable to every peer, so the refusal is typed.
#[tokio::test]
async fn append_outside_the_mesh_refuses_naming_the_join_verb() {
    let (_dir, rail) = rail_with(&[("halo", 3)]);
    let journal = "ledger";
    let body = serde_json::json!({ "op": "record", "payload": { "amount": 4 } });
    let resp = local(&rail, journal, Purpose::Program(&body));
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    let out = body_of(resp).await;
    assert_eq!(
        (&out["kind"], &out["refused"]),
        (&"closed".into(), &"not_in_roster".into()),
        "{out}"
    );
}

/// The register is asked before a journal opens (PLAN §4, U3): an unheld group is `not_held`, leaving nothing on disk;
/// one with no seed is `no_seed`.
#[tokio::test]
async fn a_group_not_held_or_without_a_seed_is_refused_before_it_is_opened() {
    let (dir, rail) = rail_with(&[("alex", 7)]);
    let refused = standing_of(&rail, "elsewhere").err().unwrap();
    assert_eq!(refused.status(), StatusCode::NOT_FOUND);
    assert_eq!(body_of(refused).await["refused"], "not_held");
    assert!(
        !dir.path().join("rings/elsewhere").exists(),
        "nothing is opened on disk"
    );

    std::fs::create_dir_all(dir.path().join("rings/unseeded")).unwrap();
    let refused = standing_of(&rail, "unseeded").err().unwrap();
    assert_eq!(refused.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(body_of(refused).await["refused"], "no_seed");

    assert!(
        standing_of(&rail, "ledger").is_ok(),
        "control: a held, seeded group opens"
    );
}

/// The namespace is never guessed: absent is a 400 that names the fix, and
/// a name the journal would refuse as a directory is the rail's own 400.
#[tokio::test]
async fn the_namespace_must_be_a_name_the_journal_can_open() {
    let (_dir, rail) = rail_with(&[("alex", 7)]);
    let q = super::RailQuery { namespace: None };
    let err = super::namespace_of(&q).unwrap_err();
    assert_eq!(err.status(), StatusCode::BAD_REQUEST);
    let refused = standing_of(&rail, "Not A Namespace");
    assert!(
        refused.is_err(),
        "an unopenable namespace is refused, not sanitized"
    );
}

/// Log ships the admitted order, its roster and completeness: acts without their gaps would be a confident answer over
/// a subset.
#[tokio::test]
async fn log_ships_admitted_ops_gaps_and_the_roster() {
    let (_dir, rail) = rail_with(&[("alex", 7)]);
    standing_of(&rail, "ledger").unwrap();
    let journal = "ledger";
    let body = serde_json::json!({ "op": "record", "payload": { "amount": 4 } });
    let resp = local(&rail, journal, Purpose::Program(&body));
    assert_eq!(resp.status(), StatusCode::OK);
    let resp = answer(&rail, journal, log).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let out = body_of(resp).await;
    assert_eq!(out["complete"], true);
    // `held` is the journal-line count, refused lines included: one line on
    // disk, one op admitted, so nothing was refused.
    assert_eq!(out["held"], 1);
    assert_eq!(out["ops"].as_array().unwrap().len(), 1);
    assert_eq!(out["ops"][0]["person"], "alex");
    assert_eq!(out["gaps"].as_array().unwrap().len(), 0);
    assert_eq!(
        out["people"],
        serde_json::json!([{ "person": "alex", "key": actor_of(&key(7)), "person_key": actor_of(&key(7)), "joined": "started", "device": "computer" }]),
        "the answer carries the people standing after the ops (svrngs: \
         upstream's carried the roster they were admitted against)"
    );
}

/// An app's `{"op":"seal"}` is refused as not an app's to write and retires nothing (WHO_KNOWS_WHOM §3, bar 10).
#[tokio::test]
async fn an_apps_seal_is_refused_and_retires_nothing() {
    let (_dir, rail) = rail_with(&[("alex", 7)]);
    standing_of(&rail, "ledger").unwrap();
    let journal = "ledger";
    for _ in 0..2 {
        let body = serde_json::json!({ "op": "record", "payload": { "amount": 1 } });
        assert_eq!(
            local(&rail, journal, Purpose::Program(&body)).status(),
            StatusCode::OK
        );
    }
    let resp = local(
        &rail,
        journal,
        Purpose::Program(&serde_json::json!({ "op": "seal" })),
    );
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    assert_eq!(body_of(resp).await["refused"], "not_an_app_act");
    let ops = svrngs_core::tests_support::wire_ops(&rail.admission(journal).unwrap());
    assert_eq!(ops.len(), 2, "both records still count: {ops:?}");
    let held =
        std::fs::read_to_string(rail.group_dir(journal).unwrap().join("ring_oplog.jsonl")).unwrap();
    assert!(!held.contains("\"seal\""), "no seal on disk:\n{held}");
}

/// The people door answers from the register (founder and every `Admit`), each with key hex and device, and refuses an
/// unheld group (DESIGN §3).
#[tokio::test]
async fn the_people_door_answers_the_register_with_keys() {
    let (_dir, rail) = rail_with(&[("alex", 7)]);
    standing_of(&rail, "ledger").unwrap();
    let journal = "ledger";
    let invite = svrngs_core::tests_support::Fixture {
        act: crate::RailAct::Invite {
            key: actor_of(&key(9)),
            until: i64::MAX,
            device_of: None,
        },
    };
    let invite = rail.commit(journal, &invite).unwrap().unwrap().lines()[0]
        .id
        .clone();
    // Bo by the link from a computer, cy from a browser: no bare `Admit`
    // counts.
    let bo = Person::parse("bo").unwrap();
    let admit_bo = crate::RailAct::Admit {
        invite: Some(crate::Redemption::sign(
            &key(3),
            journal,
            &invite,
            &bo,
            crate::Device::Computer,
        )),
        person: bo,
        key: actor_of(&key(3)),
    };
    let fixture = svrngs_core::tests_support::Fixture { act: admit_bo };
    rail.commit(journal, &fixture).unwrap().unwrap();
    let cy = Person::parse("cy").unwrap();
    let admit_cy = crate::RailAct::Admit {
        invite: Some(crate::Redemption::sign(
            &key(4),
            journal,
            &invite,
            &cy,
            crate::Device::Browser,
        )),
        person: cy,
        key: actor_of(&key(4)),
    };
    let fixture = svrngs_core::tests_support::Fixture { act: admit_cy };
    rail.commit(journal, &fixture).unwrap().unwrap();
    let out = body_of(answer(&rail, "ledger", people).await).await;
    // When bo joined: the time on the `Admit` this computer stamped
    // (bash-same-name); alex started the group.
    let bo_joined = (out["people"].as_array().unwrap().iter())
        .find(|p| p["person"] == "bo")
        .map(|p| p["joined"].clone())
        .unwrap();
    assert!(bo_joined["at"].is_i64(), "{out}");
    let cy_joined = (out["people"].as_array().unwrap().iter())
        .find(|p| p["person"] == "cy")
        .map(|p| p["joined"].clone())
        .unwrap();
    // In the order of their keys, as the register holds them.
    let mut want = vec![
        serde_json::json!({ "person": "alex", "key": actor_of(&key(7)), "person_key": actor_of(&key(7)), "joined": "started", "device": "computer" }),
        serde_json::json!({ "person": "bo", "key": actor_of(&key(3)), "person_key": actor_of(&key(3)), "joined": bo_joined, "device": "computer" }),
        serde_json::json!({ "person": "cy", "key": actor_of(&key(4)), "person_key": actor_of(&key(4)), "joined": cy_joined, "device": "browser" }),
    ];
    want.sort_by_key(|p| p["key"].as_str().unwrap().to_string());
    assert_eq!(out["people"], serde_json::Value::from(want));
    let refused = answer(&rail, "elsewhere", people).await;
    assert_eq!(refused.status(), StatusCode::NOT_FOUND);
}

/// The live lane bounds its memory and reports what it drops: 257 pushes
/// leave 256 payloads and one honest `dropped`.
#[test]
fn the_live_buffer_evicts_the_oldest_and_reports_it() {
    let live = LiveBuffer::default();
    let said = |payload: String| super::Live {
        payload,
        key: "k".into(),
        person_key: "k".into(),
    };
    for i in 0..257 {
        live.push("room", said(format!("p{i}")));
    }
    let (payloads, dropped) = live.drain("room");
    assert_eq!(payloads.len(), 256);
    assert_eq!(dropped, 1);
    assert_eq!(
        payloads[0].payload, "p1",
        "the OLDEST payload is the one evicted"
    );
    let (again, dropped) = live.drain("room");
    assert!(
        again.is_empty() && dropped == 0,
        "a drain empties the buffer"
    );
    // Another namespace's buffer is untouched.
    live.push("other", said("x".into()));
    let (mine, _) = live.drain("room");
    assert!(mine.is_empty());
}

/// The record API over `rail` as the node serves it, no endpoint bound, so a fan-out reaches nobody (docs/CHECKS.md,
/// harness 4).
fn api_of(rail: &Arc<RingRail>) -> RailApi {
    RailApi {
        rail: rail.clone(),
        live: Arc::new(LiveBuffer::default()),
        transport: Arc::new(crate::iroh::tests::InProcess::asked_by(rail.signer())),
        build: Vec::new(),
        emergency: Vec::new(),
        held: tokio::sync::watch::channel(
            crate::tiers::Held::built(Meeting::of([], &[], &[]), Default::default()).0,
        )
        .1,
    }
}

/// What `door`, a handler of the record API's `?namespace=` routes, answers
/// for `namespace` over `rail`, refused or not.
async fn answer<
    T: axum::response::IntoResponse,
    F: std::future::Future<Output = Result<T, axum::response::Response>>,
>(
    rail: &Arc<RingRail>,
    namespace: &str,
    door: impl FnOnce(State<RailApi>, Query<RailQuery>) -> F,
) -> axum::response::Response {
    let answered = door(State(api_of(rail)), named(namespace)).await;
    answered.map_or_else(
        |refused| refused,
        axum::response::IntoResponse::into_response,
    )
}

/// `?namespace=` naming `namespace`.
fn named(namespace: &str) -> Query<RailQuery> {
    Query(RailQuery {
        namespace: Some(namespace.into()),
    })
}

/// What `live_push` answers `body` for `namespace`, refused or not.
async fn pushed(api: &RailApi, namespace: &str, body: Vec<u8>) -> axum::response::Response {
    let pushed = live_push(State(api.clone()), named(namespace), body.into()).await;
    pushed.unwrap_or_else(|refused| refused)
}

/// The live lane's refusals are named, and its success reports each peer offered and whether it took it; an unreachable
/// peer is named, not delivered.
#[tokio::test]
async fn live_push_reports_each_peer_it_offered_the_payload() {
    let (_dir, rail) = rail_with(&[("ada", 7), ("bo", 3)]);
    let api = api_of(&rail);
    let oversize = vec![b'x'; 4097];
    let resp = pushed(&api, "ledger", oversize).await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    let not_text = vec![0xff, 0xfe, 0x00];
    let resp = pushed(&api, "ledger", not_text).await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    let resp = pushed(&api, "elsewhere", b"a".to_vec()).await;
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    assert_eq!(body_of(resp).await["refused"], "not_held");
    let fits = vec![b'a'; 4096];
    let resp = pushed(&api, "ledger", fits).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let out = body_of(resp).await;
    assert_eq!(out["bytes"], 4096);
    let peers = out["peers"].as_array().unwrap();
    assert_eq!(peers.len(), 1, "this node is not its own peer: {out}");
    assert_eq!(peers[0]["node"], actor_of(&key(3)));
    assert_eq!(peers[0]["name"], "bo");
    assert_eq!(peers[0]["delivered"], false);
    assert!(peers[0]["error"].as_str().is_some_and(|e| !e.is_empty()));
    assert_eq!(out["delivered"], 0);
    let out = body_of(
        live_drain(State(api.clone()), named("ledger"))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(out["payloads"].as_array().unwrap().len(), 0);
    assert_eq!(out["dropped"], 0);
}

/// The live fan-out offers a payload to computers' keys, never a browser's (u4-1; DESIGN §3 "Joining", call 2).
#[test]
fn the_live_fan_out_never_offers_a_browser() {
    use crate::register::Member;
    use crate::Device;
    let member = |name: &str, device| Member {
        person: Person::parse(name).unwrap(),
        device,
        person_key: name.to_string(),
        joined: crate::Joined::Started,
        relay: None,
    };
    let standing = [
        (7, member("ada", Device::Computer)),
        (3, member("bo", Device::Computer)),
        (4, member("cy", Device::Browser)),
    ]
    .into_iter()
    .map(|(k, m)| (actor_of(&key(k)), m))
    .collect();
    let peers = super::live_peers(
        &actor_of(&key(7)),
        "ledger",
        &standing,
        (&Meeting::of([], &[], &[]), svrngs_core::relay::Tier::Own),
    );
    let named: Vec<_> = peers.iter().map(|p| p.name.as_deref()).collect();
    assert_eq!(named, [Some("bo")]);
}

/// The log, the people and a write answer the fields of the document's `Log`, `People` and `Written`, no more and none
/// fewer.
#[tokio::test]
async fn the_log_and_the_people_answer_the_document_s_fields() {
    let (_dir, rail) = rail_with(&[("ada", 7), ("bo", 3)]);
    let act = serde_json::json!({ "op": "record", "payload": { "kind": "note" } });
    let written = body_of(local(&rail, "ledger", Purpose::Program(&act))).await;
    let doc = include_str!("../../../../contract/svrngs.yaml");
    let doc: serde_yaml::Value = serde_yaml::from_str(doc).unwrap();
    let fields = |schema: &str| {
        let each = doc["components"]["schemas"][schema]["properties"].as_mapping();
        let each = each
            .into_iter()
            .flatten()
            .map(|(k, _)| k.as_str().unwrap().to_string());
        each.collect::<std::collections::BTreeSet<_>>()
    };
    let log = body_of(answer(&rail, "ledger", log).await).await;
    let people = body_of(answer(&rail, "ledger", people).await).await;
    for (schema, said) in [("Log", log), ("People", people), ("Written", written)] {
        let keys = said.as_object().unwrap().keys().cloned().collect();
        assert_eq!(fields(schema), keys, "{schema}: {said}");
    }
}

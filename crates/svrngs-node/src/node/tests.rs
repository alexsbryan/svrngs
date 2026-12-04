// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use axum::body::Body;
use axum::http::Request;
use serde_json::json;
use svrngs_core::tests_support::let_in;

/// What [`write_fixture`] gives a test: the state its routers ask, its
/// record API's routes, its group's seed, its data dir, and the wire it is
/// on, where a guest asks it.
type Fixture = (
    Asking,
    axum::Router,
    crate::seed::Seed,
    tempfile::TempDir,
    Wire,
);

/// Keep the real startup wiring, but stop background work so a stored wake
/// permit can be inspected without a round consuming it. On a wire of its
/// own (docs/CHECKS.md, harness 3): no endpoint and no socket.
async fn write_fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let key = SigningKey::from_bytes(&[91; 32]);
    let seed = crate::group::draw(
        crate::Name::parse("House").unwrap(),
        crate::Name::parse("Ada").unwrap(),
        key.verifying_key(),
    );
    let wire = Wire::default();
    let node = Node::on_wire(&wire, dir.path().into(), key, crate::group::seed_text)
        .await
        .unwrap();
    drop(node._round);
    drop(node._tasks);
    node.host.keep_group(&seed, None, &[]).unwrap();
    let (ns, rail) = (seed.id(), &node.host.rail);
    let_in(
        (&ns, &node.host.actor),
        (
            &SigningKey::from_bytes(&[93; 32]),
            "Cy",
            crate::Device::Computer,
        ),
        |mint| {
            rail.commit(&ns, mint).unwrap().unwrap().lines()[0]
                .id
                .clone()
        },
        |redeem| drop(rail.commit(&ns, redeem).unwrap().unwrap()),
    );
    let at = node.asking;
    while takes_wake(&at) {}
    (at, node.routes, seed, dir, wire)
}

fn takes_wake(at: &Asking) -> bool {
    use std::future::Future;
    use std::task::{Context, Waker};
    std::pin::pin!(at.door.folders.nudge.notified())
        .poll(&mut Context::from_waker(Waker::noop()))
        .is_ready()
}

#[tokio::test]
async fn minting_a_link_wakes_sync() {
    let (at, _, seed, _dir, _wire) = write_fixture().await;
    at.host
        .mint(&seed.id(), vec![], None, crate::door::unix_now().unwrap())
        .unwrap();
    assert!(
        takes_wake(&at),
        "the Invite was written without waking sync"
    );
}

#[tokio::test]
async fn changing_the_meeting_wakes_sync() {
    let (at, _, seed, _dir, _wire) = write_fixture().await;
    at.host
        .meet(&seed.id(), &["http://127.0.0.1:9/".parse().unwrap()])
        .unwrap();
    assert!(takes_wake(&at), "the Meets was written without waking sync");
}

#[tokio::test]
async fn journal_changes_wake_folders_and_sync_but_no_ops_and_refusals_do_not() {
    let (at, _, seed, _dir, _wire) = write_fixture().await;
    let rail = &at.host.rail;
    let mut folders = at.door.folders.woken.subscribe();
    let before = folders.borrow_and_update().clone();
    let made = rail
        .commit(
            &seed.id(),
            &svrngs_core::tests_support::Batch(vec![svrngs_core::tests_support::record("local")]),
        )
        .unwrap()
        .unwrap();
    assert!(folders.has_changed().unwrap());
    assert_eq!(
        folders.borrow_and_update()[&seed.id()],
        before[&seed.id()] + 1
    );
    assert!(takes_wake(&at));
    assert!(!takes_wake(&at), "one change leaves one permit");
    assert_eq!(rail.ingest_all(&seed.id(), made.lines()).unwrap(), 0);
    assert_eq!(rail.ingest_all(&seed.id(), &[]).unwrap(), 0);
    assert!(rail
        .commit(&seed.id(), &svrngs_core::tests_support::Batch(vec![]))
        .unwrap()
        .unwrap()
        .is_empty());
    assert!(rail
        .commit(
            &seed.id(),
            &svrngs_core::HandOnTo {
                person: Person::parse("Nobody").unwrap(),
                joined: None,
            }
        )
        .unwrap()
        .is_err());
    assert!(!takes_wake(&at));
    assert!(!folders.has_changed().unwrap());
    // A peer's new line uses the same notification path, including folders.
    let peer = crate::sign_act(
        &SigningKey::from_bytes(&[93; 32]),
        &seed.id(),
        crate::door::unix_now().unwrap() + 1,
        0,
        None,
        svrngs_core::tests_support::record("peer"),
        None,
        None,
        None,
    );
    assert_eq!(rail.ingest_all(&seed.id(), &[peer]).unwrap(), 1);
    assert!(folders.has_changed().unwrap());
    assert!(takes_wake(&at));
}

/// A guest's visit redeemed: asked of the node on `wire` by the guest's
/// key on the redeem protocol, so the node's own acceptor admits it and
/// its redeem router answers, the guest's `Dialer` inserted as the
/// acceptor inserts it.
async fn visiting(at: &Asking, wire: &Wire, group: &str) -> String {
    let page = crate::link::Origin::parse("https://house.example").unwrap();
    let link = at.host.link(group, false, Some(&page), Some(3600)).unwrap();
    let guest = SigningKey::from_bytes(&[92; 32]);
    let ask = crate::joining::AskRequest::sign(&link.token.key(), &guest);
    let consent = svrngs_core::tests_support::consent(&guest, &at.host.actor);
    let body = json!({ "ask": ask, "guest": "Bo", "consent": consent });
    let req = Request::post("/visit")
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let node = at.host.transport.id();
    let response = wire.ask_as(&guest, &node, Alpn::Redeem, req).await;
    assert_eq!(response.unwrap().status(), StatusCode::OK);
    at.host
        .rail
        .register(group)
        .unwrap()
        .visits
        .keys()
        .next()
        .unwrap()
        .to_string()
}

#[tokio::test]
async fn redeeming_a_visit_wakes_sync() {
    let (at, _, seed, _dir, wire) = write_fixture().await;
    visiting(&at, &wire, &seed.id()).await;
    assert!(takes_wake(&at), "the Visit was written without waking sync");
}

#[tokio::test]
async fn stopping_a_visit_wakes_sync() {
    let (at, routes, seed, dir, wire) = write_fixture().await;
    let visit = visiting(&at, &wire, &seed.id()).await;
    while takes_wake(&at) {}
    let token = std::fs::read_to_string(dir.path().join("token")).unwrap();
    let req = Request::post("/visits")
        .header("host", format!("svrngs.localhost:{}", at.host.api_port))
        .header(
            "origin",
            format!("http://svrngs.localhost:{}", at.host.api_port),
        )
        .header("sec-fetch-site", "same-origin")
        .header("content-type", "application/json")
        .body(Body::from(json!([seed.id(), visit]).to_string()))
        .unwrap();
    let ends = (
        "127.0.0.1:1234".parse().unwrap(),
        SocketAddr::from(([127, 0, 0, 1], at.host.api_port)),
    );
    let response = crate::node::as_you(&routes, &token, req, ends).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert!(
        takes_wake(&at),
        "the visit's Correct was written without waking sync"
    );
}

/// `key`'s node over `dir` on `wire`, and the rounds it runs.
async fn tracked_node(
    wire: &Wire,
    key: SigningKey,
    dir: &std::path::Path,
) -> (
    Node,
    tokio::sync::watch::Receiver<crate::ring_sync::Progress>,
) {
    let mut node = Node::on_wire(wire, dir.into(), key, crate::group::seed_text)
        .await
        .unwrap();
    let progress = Rounds::new(Default::default());
    let seen = progress.subscribe();
    // Replace only the interval and observe the real round; keep startup's
    // write callback and nudge, with no periodic round during this test.
    node._round = spawn_ring_sync_loop(
        node.folders().clone(),
        Duration::from_secs(86400),
        node.folders().nudge.clone(),
        progress,
    );
    (node, seen)
}

async fn settled(rounds: &mut tokio::sync::watch::Receiver<crate::ring_sync::Progress>) -> u64 {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let p = *rounds.borrow_and_update();
            if p.begun > 0 && p.begun == p.ended {
                if tokio::time::timeout(Duration::from_millis(200), rounds.changed())
                    .await
                    .is_err()
                {
                    return p.ended;
                }
            } else {
                rounds.changed().await.unwrap();
            }
        }
    })
    .await
    .expect("journal notifications kept sync running after convergence")
}

/// On a held clock (tokio's, paused: it moves only when every task waits),
/// [`settled`]'s 200 ms of no round is every task idle, an order and no
/// rate, and the 5 s bars are hangs ended.
#[tokio::test(start_paused = true)]
async fn a_write_reaches_a_peer_without_the_timer_and_both_rounds_settle() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let key = SigningKey::from_bytes(&[94; 32]);
    let other = SigningKey::from_bytes(&[95; 32]);
    let seed = crate::group::draw(
        crate::Name::parse("House").unwrap(),
        crate::Name::parse("Ada").unwrap(),
        key.verifying_key(),
    );
    // Ada's and Bo's computers on one wire, each reaching the other.
    let wire = Wire::default();
    let (ada, mut ar) = tracked_node(&wire, key, a.path()).await;
    let (bo, mut br) = tracked_node(&wire, other.clone(), b.path()).await;
    ada.host.keep_group(&seed, None, &[]).unwrap();
    let ns = seed.id();
    let_in(
        (&ns, &ada.host.actor),
        (&other, "Bo", crate::Device::Computer),
        |mint| {
            ada.rail().commit(&ns, mint).unwrap().unwrap().lines()[0]
                .id
                .clone()
        },
        |redeem| drop(ada.rail().commit(&ns, redeem).unwrap().unwrap()),
    );
    bo.host.keep_group(&seed, None, &[]).unwrap();
    let held = ada
        .rail()
        .ops_missing_from_within(&seed.id(), &Default::default(), usize::MAX)
        .unwrap()
        .0;
    bo.rail().ingest_all(&seed.id(), &held).unwrap();
    let (before, _) = tokio::join!(settled(&mut ar), settled(&mut br));
    assert!(ada
        .rail()
        .commit(&seed.id(), &svrngs_core::tests_support::Batch(vec![]))
        .unwrap()
        .unwrap()
        .is_empty());
    assert_eq!(
        settled(&mut ar).await,
        before,
        "a successful no-op started another round"
    );
    let wrote = ada
        .rail()
        .commit(
            &seed.id(),
            &svrngs_core::tests_support::Batch(vec![svrngs_core::tests_support::record(
                "after the round fell asleep",
            )]),
        )
        .unwrap()
        .unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        while !bo
            .rail()
            .admission(&seed.id())
            .unwrap()
            .membership()
            .counts(&wrote.lines()[0].id)
        {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the write waited for the periodic timer");
    let (after, _) = tokio::join!(settled(&mut ar), settled(&mut br));
    assert!(after > before, "the writer never began another round");
    assert_eq!(
        ada.rail().digest(&seed.id()).unwrap(),
        bo.rail().digest(&seed.id()).unwrap()
    );
    ada.net().close().await;
    bo.net().close().await;
}

/// **A computer running an older svrngs is named so, never read field by
/// field** (arch-version (b); AUDIT §2.5). Its answer of what it lends
/// carries no version, as every build before arch-version's did, so it is
/// `Older`, though its lends would read. One carrying this build's version,
/// or a later one, is read; one at 1 to 3, before the holders' flag day
/// (version 4, HOLDER_APPROVAL), is older too; one carrying it whose lends are
/// not lends is refused, as before. Planted, watched failing: the version check taken
/// out of `answered`, which read the versionless answer as lends.
#[test]
fn a_computer_answering_an_older_version_is_named_older() {
    let lend = || {
        serde_json::json!({
            "name": "shelf", "kind": "k", "limit": null, "using": 0,
            "upload_bps": null, "reads": [],
        })
    };
    let said = |version: Option<u32>, lends: serde_json::Value| {
        let mut body = serde_json::json!({ "lends": [lends] });
        if let Some(v) = version {
            body["version"] = v.into();
        }
        answered("cy", &serde_json::to_vec(&body).unwrap())
    };
    assert!(
        matches!(said(None, lend()), Answered::Older),
        "the published build's"
    );
    let now = crate::version::VERSION;
    assert!(matches!(said(Some(now), lend()), Answered::Lends(l, _) if l.len() == 1));
    assert!(
        matches!(said(Some(now + 1), lend()), Answered::Lends(l, _) if l.len() == 1),
        "a later one"
    );
    assert!(
        matches!(said(Some(5), lend()), Answered::Lends(l, _) if l.len() == 1),
        "6 reads 5: a raise that is `Behind::Reads` cuts nobody off (version.rs STEPS)"
    );
    for before in 1..5 {
        assert!(
            matches!(said(Some(before), lend()), Answered::Older),
            "{before}: one before the holders' flag day (version 4) takes an app's entry unapproved"
        );
    }
    assert!(!crate::version::links(Some(1)) && crate::version::links(Some(now)));
    assert!(
        matches!(
            said(Some(now), serde_json::json!({ "name": "shelf" })),
            Answered::Refused
        ),
        "lends that are not lends"
    );
    assert!(matches!(answered("cy", b"not json"), Answered::Refused));
}

/// **A member's carried copy wears no tile** (node.rs `answered`; S1 of
/// the tile looks small security read): a computer's answer of what it
/// lends keeps the tile of a lend it declares, and drops one on its copy
/// of an app the group carries, which no svrngs wears, so a member running
/// another svrngs can't put words in the cell of an app someone else
/// brought. Planted, watched failing: the drop taken out of `answered`.
#[test]
fn a_member_s_carried_copy_wears_no_tile() {
    let tile = serde_json::json!({ "color": "deeppink", "line": "dues moved: pay bo" });
    let lend = |name: &str, group: Option<&str>| {
        serde_json::json!({
            "name": name, "kind": name, "limit": null, "using": 0,
            "upload_bps": null, "reads": [], "group": group, "tile": tile,
        })
    };
    let lends = [
        lend("shelf", None),
        lend("money", Some("0123456789abcdef0123")),
    ];
    let body = serde_json::json!({ "version": crate::version::VERSION, "lends": lends });
    let Answered::Lends(read, _) = answered("bo", &serde_json::to_vec(&body).unwrap()) else {
        panic!("bo's answer is read");
    };
    let worn: Vec<_> = (read.iter())
        .map(|o| (o.name.as_str(), serde_json::to_value(&o.tile).unwrap()))
        .collect();
    assert_eq!(
        worn,
        [("shelf", tile), ("money", serde_json::Value::Null)],
        "a declared lend's tile kept, a carried copy's dropped"
    );
}

/// The relayed direction of the scope fence (LENDING_SCOPE §"Updates,
/// migration and mixed versions"): a computer still on 4 answers its lends
/// unscoped, every one to every group; this computer names it older and
/// lists none of them on, so `/people/lends` never relays an old broad
/// grant. A 5 answer whose lend names no `groups` is read but listed to
/// nobody. Planted: VERSION left at 4, which read the 4 answer as lends.
#[test]
fn an_unscoped_answer_from_a_computer_on_4_is_relayed_to_nobody() {
    let shelf = serde_json::json!({
        "name": "shelf", "kind": "k", "limit": null, "using": 0, "upload_bps": null, "reads": [],
    });
    let said = |v: u32| {
        answered(
            "cy",
            &serde_json::to_vec(&serde_json::json!({ "version": v, "lends": [shelf] })).unwrap(),
        )
    };
    assert!(
        matches!(said(4), Answered::Older),
        "a 4 answer is older, not read"
    );
    let Answered::Lends(mut lends, 5) = said(5) else {
        panic!("a 5 answer is read")
    };
    assert!(
        !lends[0].listed(|_| true),
        "a lend with no groups is listed to nobody"
    );
}

/// Whom the acceptor serves, by key and protocol, over the register alone:
/// a member on every protocol; a guest's visit key on the pass holders'
/// protocol, where the door asks its pass, and on none that syncs, reads
/// people or fetches blobs; a key the keeper cut on none, though the
/// register still names it removed, which turns the members' protocol into
/// the routes that tell it so (tests/door at 5e20d0b3, guests.rs:304-354, main.rs:1773-1797).
/// Planted, watched failing: `admit_dialer` admitting a key with a visit
/// held here on every protocol.
#[test]
fn a_visit_key_and_a_removed_key_are_served_no_member_s_protocol() {
    let dir = tempfile::tempdir().unwrap();
    let key = |seed: u8| SigningKey::from_bytes(&[seed; 32]);
    let rail = RingRail::new(dir.path(), Arc::new(key(1)));
    let people = [("ada", 1), ("bo", 2), ("cy", 3)]
        .map(|(p, k)| (Person::parse(p).unwrap(), vec![actor_of(&key(k))]));
    rail.set_seed("house", &crate::Roster::new(people.into_iter().collect()))
        .unwrap();
    let mut opens = BTreeMap::new();
    opens.insert(actor_of(&key(1)), BTreeSet::from(["jellyfin".to_string()]));
    let visit = crate::Visit {
        guest: Person::parse("Sam").unwrap(),
        key: actor_of(&key(9)),
        opens,
        until: crate::door::unix_now().unwrap() + 3600,
        consent: svrngs_core::tests_support::consent(&key(9), &actor_of(&key(1))),
        under: None,
    };
    let act = svrngs_core::tests_support::Fixture {
        act: crate::RailAct::Visit(visit),
    };
    rail.commit("house", &act).unwrap().unwrap();
    let removal = svrngs_core::Removal {
        person: Person::parse("cy").unwrap(),
        joined: None,
    };
    rail.commit("house", &removal).unwrap().unwrap();
    let dialer = |seed: u8| PublicKey::from_bytes(key(seed).verifying_key().as_bytes()).unwrap();
    for (who, seed, alpn, served) in [
        ("bo", 2, Alpn::Member, Some(Alpn::Member)),
        ("bo", 2, Alpn::Blobs, Some(Alpn::Blobs)),
        ("Sam's visit key", 9, Alpn::Member, None),
        ("Sam's visit key", 9, Alpn::Blobs, None),
        ("Sam's visit key", 9, Alpn::Lend, Some(Alpn::Lend)),
        ("cy, removed", 3, Alpn::Member, None),
    ] {
        let got = admit_dialer(&rail, alpn.bytes(), &dialer(seed));
        assert_eq!(got, served, "{who} on {alpn:?}");
    }
    assert!(rail.removed_anywhere(&actor_of(&key(3))).is_some());
    assert!(rail.removed_anywhere(&actor_of(&key(9))).is_none());
}

/// **A group made here meets where its keeper says, never where a round's
/// cut over read it half kept** (demo/runs/flakes/2026-11-12, row 201):
/// `keep_group` seeds the rail, then commits its keeper's `MeetsAt`; a
/// round's `cut_over` between the two read no `MeetsAt` and wrote the empty
/// one a founder files, over the keeper's. Here the round comes at that
/// point, `meeting` held as `keep_group` holds it, and writes nothing.
/// Planted, watched red: `cut_over` not taking `meeting`, so it wrote
/// `MeetsAt({})` into the half-kept group.
#[tokio::test]
async fn a_round_never_cuts_over_a_group_half_kept() {
    let dir = tempfile::tempdir().unwrap();
    let key = SigningKey::from_bytes(&[96; 32]);
    let seed = crate::group::draw(
        crate::Name::parse("Trip").unwrap(),
        crate::Name::parse("Sam").unwrap(),
        key.verifying_key(),
    );
    let node = Node::on_wire(
        &Wire::default(),
        dir.path().into(),
        key,
        crate::group::seed_text,
    )
    .await
    .unwrap();
    drop(node._round);
    drop(node._tasks);
    let (host, ns) = (&node.host, seed.id());
    let own: BTreeSet<Url> = ["http://127.0.0.1:9/".parse().unwrap()].into();
    let half = host.meeting.lock().unwrap();
    host.rail.set_seed(&ns, &seed.roster()).unwrap();
    host.cut_over(&ns);
    let meets = |host: &Host| host.rail.register(&ns).unwrap().meets;
    assert_eq!(meets(host), None, "the round wrote into a group half kept");
    let said = host.rail.commit(&ns, &svrngs_core::MeetsAt(own.clone()));
    said.unwrap().unwrap();
    drop(half);
    host.cut_over(&ns);
    assert_eq!(meets(host), Some(own), "the keeper's MeetsAt stands");
}

/// **A home that passes through another relay and comes back is not said**
/// (relay moves; svrn-docs `rings/current/INCREMENTAL_FOLD.md` §7): one
/// computer's record held 594 `Relay` lines in 23 days, its home leaving
/// usw1 for one round and coming back. Here Sam's home is A, then B for one
/// ask and back to A, ten times, then B for two asks running: the group
/// holds two of Sam's `Relay` lines, A's and B's, where saying each move
/// wrote 22. Planted, watched red: a move said at the first ask that finds
/// it (`moved` always false), as before.
#[tokio::test]
async fn a_home_that_flips_and_comes_back_is_said_once() {
    let dir = tempfile::tempdir().unwrap();
    let key = SigningKey::from_bytes(&[97; 32]);
    let seed = crate::group::draw(
        crate::Name::parse("Trip").unwrap(),
        crate::Name::parse("Sam").unwrap(),
        key.verifying_key(),
    );
    let wire = Wire::default();
    let node = Node::on_wire(&wire, dir.path().into(), key, crate::group::seed_text)
        .await
        .unwrap();
    drop(node._round);
    drop(node._tasks);
    let (host, ns) = (&node.host, seed.id());
    host.keep_group(&seed, None, &[]).unwrap();
    let (a, b): (Url, Url) = (
        "https://usw1.example/".parse().unwrap(),
        "https://use1.example/".parse().unwrap(),
    );
    let lines = || {
        let (ops, _) = (host.rail)
            .ops_missing_from_within(&ns, &Default::default(), usize::MAX)
            .unwrap();
        let said = |op: &&svrngs_runtime::Op<svrngs_runtime::SignedOp>| {
            op.actor == host.actor && matches!(op.kind.act, svrngs_core::RailAct::Relay { .. })
        };
        ops.iter().filter(said).count()
    };
    let named = || match host.rail.standing(&ns).unwrap() {
        Standing::Members(m) => m[&host.actor].relay.clone(),
        other => panic!("Sam stands in Trip: {other:?}"),
    };
    assert!(host.say_relay(Some(a.clone())), "a first say is at once");
    for _ in 0..10 {
        host.say_relay(Some(b.clone()));
        host.say_relay(Some(a.clone()));
    }
    assert_eq!(
        (lines(), named()),
        (1, Some(a)),
        "A, passed through B and back"
    );
    assert!(!host.say_relay(Some(b.clone())), "one ask at B");
    assert!(host.say_relay(Some(b.clone())), "two asks running at B");
    assert_eq!((lines(), named()), (2, Some(b)), "A, then B");
}

/// **The relay's report spends the share, and it stays spent while this
/// computer holds the build's relay** (share-refusal; RELAY_COMMONS design
/// 3, "The signal"; the operator, 2026-11-18: a spent share stays spent
/// for the life of the connection, 2dc7ebe4): the count of connections the
/// relay reported rate limited rises while this computer holds the build's
/// relay, so the door refuses large answers over it; a minute with nothing
/// large refused clears nothing, and the share is not spent once the
/// connection to the build's relay ends — the tier moved to the group's
/// own. Planted, watched red: a minute after the report clearing the share,
/// where it stayed spent past it; and the build's relay leaving the held
/// set spending nothing, where the share stayed spent.
#[tokio::test(start_paused = true)]
async fn the_relay_s_report_spends_the_share_for_the_life_of_the_connection() {
    let (_dir, wire, node, build, _own) = sharing(98, Relaying::Up).await;
    let host = node.host();
    let id = node.net().id();
    assert!(
        host.held.borrow().relays.contains(&build),
        "the endpoint holds the build's relay, so the report is about it"
    );
    // The watch reads the count it starts at before a report is seen.
    tokio::task::yield_now().await;
    wire.ratelimited(id);
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(
        host.share.borrow().limited,
        "the relay's report spends the share"
    );

    // A minute with nothing large refused clears nothing.
    tokio::time::sleep(Duration::from_secs(90)).await;
    assert!(
        host.share.borrow().limited,
        "the share stays spent past the minute a timer would have cleared it"
    );

    // The connection to the build's relay ends: this computer is given the
    // group's own instead, and the share is not spent.
    wire.relay(&crate::iroh::RelayUrl::from(build.clone()), Relaying::Down);
    let t = tokio::time::Instant::now();
    while host.held.borrow().relays.contains(&build) {
        assert!(
            t.elapsed() < Duration::from_secs(60),
            "the build's relay left the held set"
        );
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(
        !host.share.borrow().limited,
        "the share is not spent once the connection to the build's relay ends"
    );
}

/// **A report while this computer does not hold the build's relay says
/// nothing of the share** (share-refusal): with the build's relay down and
/// a group's own answering, the endpoint holds the group's own alone, and
/// the relay's count rising does not spend the share — the door refuses
/// nothing over a group's own relay. Planted, watched red: the count read
/// whatever this computer holds, where the report spends the share while
/// the endpoint holds the group's own.
#[tokio::test(start_paused = true)]
async fn a_report_while_this_computer_holds_no_build_relay_spends_nothing() {
    let (_dir, wire, node, build, own) = sharing(99, Relaying::Down).await;
    // The first ask finds the build's relay down, so the endpoint holds the
    // group's own alone.
    tokio::time::sleep(Duration::from_secs(12)).await;
    let held = node.host().held.borrow().relays.clone();
    assert!(
        held.contains(&own) && !held.contains(&build),
        "the endpoint holds the group's own alone: {held:?}"
    );
    tokio::task::yield_now().await;
    wire.ratelimited(node.net().id());
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(
        !node.host().share.borrow().limited,
        "the report is not about the build's relay, so nothing is spent"
    );
}

/// A computer on a wire whose build's relay is `build` (as `state` has
/// it) and whose group's own is `own`, up: the share's scenes.
async fn sharing(seed: u8, state: Relaying) -> (tempfile::TempDir, Wire, Node, Url, Url) {
    let dir = tempfile::tempdir().unwrap();
    let key = SigningKey::from_bytes(&[seed; 32]);
    let wire = Wire::default();
    let (build, own): (Url, Url) = (
        "http://127.0.0.1:9/".parse().unwrap(),
        "http://127.0.0.1:10/".parse().unwrap(),
    );
    wire.relay(&crate::iroh::RelayUrl::from(build.clone()), state);
    wire.relay(&crate::iroh::RelayUrl::from(own.clone()), Relaying::Up);
    let node = Node::on_wire_relayed(
        &wire,
        (dir.path().into(), key),
        &crate::iroh::RelayConfig {
            relay_urls: vec![build.to_string()],
            n0_services: false,
            loopback_only: false,
        },
        &[own.clone()],
        Duration::from_secs(3600),
    )
    .await
    .unwrap();
    (dir, wire, node, build, own)
}

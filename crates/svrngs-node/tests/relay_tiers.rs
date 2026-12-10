//! Where a computer meets its groups, in tiers (GROUP_RELAYS.md §7; `svrngs_node::tiers`): own relay, then the build's,
//! and back; mostly on one wire.

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]
mod common;
#[path = "common/computers.rs"]
mod computers;
#[path = "common/on_wire.rs"]
mod on_wire;
#[path = "common/timing.rs"]
mod timing;

use std::net::SocketAddr;
use std::num::NonZeroU32;
use std::time::{Duration, Instant};

use iroh_relay::server::{ClientRateLimit, RelayConfig as RelayServer, Server, ServerConfig};
use svrngs_core::pass::Label;
use svrngs_core::relay::Url;
use svrngs_node::group::Seed;
use svrngs_node::iroh::{build_relayed_endpoint, EndpointAddr, RelayConfig, RelayUrl, SecretKey};
use svrngs_node::node::{Node, Relaying};
use svrngs_node::tiers::Away;
use svrngs_node::SigningKey;

/// A plain-HTTP relay on 127.0.0.1 as `relay` configures it (its port 0
/// for any), and its URL.
async fn relay(relay: RelayServer) -> (Server, String) {
    let mut config = ServerConfig::default();
    config.relay = Some(relay);
    let server = Server::spawn(config).await.expect("a relay on 127.0.0.1");
    let url = format!("http://{}/", server.http_addr().unwrap());
    (server, url)
}

fn at(url: &str) -> RelayConfig {
    RelayConfig {
        relay_urls: vec![url.into()],
        n0_services: false,
        loopback_only: false,
    }
}

/// **A dial reaches a member at a relay this computer does not hold**: Bo holds R2 alone and reaches Ada at R1.
/// Control: dialling her at R2 fails.
#[tokio::test(flavor = "multi_thread")]
async fn a_dial_reaches_a_member_at_a_relay_this_computer_does_not_hold() {
    let any: SocketAddr = "127.0.0.1:0".parse().unwrap();
    let ((_r1, u1), (_r2, u2)) = (
        relay(RelayServer::new(any)).await,
        relay(RelayServer::new(any)).await,
    );
    let alpn = b"tiers/0".to_vec();
    let bind = |seed: u8, url: String| {
        let alpn = vec![alpn.clone()];
        async move { build_relayed_endpoint(SecretKey::from_bytes(&[seed; 32]), alpn, &at(&url)).await }
    };
    let (ada, bo) = (
        bind(1, u1.clone()).await.unwrap(),
        bind(2, u2.clone()).await.unwrap(),
    );
    for e in [&ada, &bo] {
        tokio::time::timeout(timing::HANG_GUARD, e.online())
            .await
            .expect("online");
    }
    // Ada takes the first completed handshake; the control's can come first, as iroh sends a dial's packets to every
    // known path (iroh-1.4.2 remote_state).
    let taken = tokio::spawn({
        let ada = ada.clone();
        async move {
            loop {
                if let Ok(c) = ada.accept().await.unwrap().await {
                    break c;
                }
            }
        }
    });
    let dial =
        |url: &str| EndpointAddr::new(ada.id()).with_relay_url(url.parse::<RelayUrl>().unwrap());
    let missed = tokio::time::timeout(Duration::from_secs(3), bo.connect(dial(&u2), &alpn)).await;
    assert!(!matches!(missed, Ok(Ok(_))), "control: Ada is not at R2");
    let reached = tokio::time::timeout(timing::HANG_GUARD, bo.connect(dial(&u1), &alpn)).await;
    assert!(
        matches!(reached, Ok(Ok(_))),
        "Bo reaches Ada at R1: {reached:?}"
    );
    taken.await.unwrap();
}

/// The asks that leave the fallback and two more, and iroh's slowest
/// re-check.
fn homing_by() -> Duration {
    svrngs_node::tiers::ASKED_EVERY * (svrngs_node::tiers::LEFT_AFTER + 2) + Duration::from_secs(26)
}

/// The relay `node` is homed at, once it is `want`, waited for up to
/// [`homing_by`]; the wait in ms.
async fn homed(node: &Node, want: &str) -> u128 {
    let (t, by) = (Instant::now(), homing_by());
    while t.elapsed() < by {
        let home = node
            .endpoint()
            .addr()
            .relay_urls()
            .next()
            .map(ToString::to_string);
        if home.as_deref() == Some(want) {
            return t.elapsed().as_millis();
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("not homed at {want} within {by:?}");
}

/// Ada's computer, its build's relay `build`, keeping house met at `own`;
/// its data directory kept alive by the caller.
async fn ada(build: &str, own: &str) -> (tempfile::TempDir, Node) {
    let (dir, key) = (
        tempfile::tempdir().unwrap(),
        SigningKey::from_bytes(&[3; 32]),
    );
    let any: SocketAddr = "127.0.0.1:0".parse().unwrap();
    let node = Node::start(
        dir.path().to_path_buf(),
        key.clone(),
        &at(build),
        |_| Ok(None),
        any,
    )
    .await
    .unwrap();
    let name = |n: &str| svrngs_node::group::Name::parse(n).unwrap();
    let seed = svrngs_node::group::draw(name("house"), name("Ada"), key.verifying_key());
    let at_own = [own.parse::<Url>().unwrap()];
    node.host()
        .keep_group(&seed, None, &at_own)
        .expect("Ada keeps house, met at her own relay");
    (dir, node)
}

/// **A group meets at the build's fallback while it answers, and at its own relay when not**: a 15 s cut keeps her at B
/// (review F2); B stopped, A.
#[tokio::test(start_paused = true)]
async fn a_group_meets_at_the_builds_fallback_while_it_answers() {
    on_wire::relay(A, Relaying::Up);
    on_wire::relay(B, Relaying::Up);
    let every = svrngs_node::ring_sync::DEFAULT_RING_SYNC_INTERVAL;
    let (_dir, node, _seed) = ada_on_wire(B, A, every).await;
    eprintln!(
        "TIERS at the build's fallback while it answers: {} ms",
        homed_on(&node, B).await
    );
    // Reached: the first ask, at the node's start, found her registered
    // at B, as iroh's registration had by the time a real relay homed her.
    tokio::time::sleep(Duration::from_secs(1)).await;
    let away = tokio::time::Instant::now();
    on_wire::relay(B, Relaying::Cut);
    let mut back = false;
    while away.elapsed() < Duration::from_secs(45) {
        if away.elapsed() > Duration::from_secs(15) && !back {
            on_wire::relay(B, Relaying::Up);
            back = true;
        }
        assert_ne!(
            home(&node).as_deref(),
            Some(A),
            "at A {:?} after the cut",
            away.elapsed()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    on_wire::relay(B, Relaying::Down);
    eprintln!(
        "TIERS the fallback stopped, at its own: {} ms",
        homed_on(&node, A).await
    );
    on_wire::relay(B, Relaying::Up);
    eprintln!(
        "TIERS the fallback back, at the fallback: {} ms",
        homed_on(&node, B).await
    );
}

/// **A group's own HTTPS relay comes before the build's** (self-host; DESIGN §3): she is held at her own and her page
/// says so, not the fallback.
#[tokio::test(start_paused = true)]
async fn a_group_meets_at_its_own_https_relay_while_the_build_s_answers() {
    let own = "https://relay.example.org/";
    on_wire::relay(B, Relaying::Up);
    on_wire::relay(own, Relaying::Up);
    let every = svrngs_node::ring_sync::DEFAULT_RING_SYNC_INTERVAL;
    let (_dir, node, seed) = ada_on_wire(B, own, every).await;
    // The ask runs each ASKED_EVERY; wait for the decision it applies.
    let (t, by) = (tokio::time::Instant::now(), homing_by());
    while t.elapsed() < by && node.relays_held() != vec![own.to_string()] {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(
        node.relays_held(),
        vec![own.to_string()],
        "held at its own HTTPS relay"
    );
    assert_eq!(
        node.fallback_of(&seed.id()),
        None,
        "the page says she meets at her own"
    );
    assert!(
        node.tier_held().contains("tier: Own"),
        "{}",
        node.tier_held()
    );
}

/// **The own HTTPS relay's silence is said as its own, and the press says which way it went** (KEEP_GOING_AT_HOME 7):
/// stayed-own, or moved to public.
#[tokio::test(start_paused = true)]
async fn the_own_https_relay_s_silence_is_said_as_its_own_and_the_press_says_which_way() {
    let own = "https://relay.example.org/";
    on_wire::relay(B, Relaying::Up);
    on_wire::relay(own, Relaying::Up);
    let every = svrngs_node::ring_sync::DEFAULT_RING_SYNC_INTERVAL;
    let (_dir, node, seed) = ada_on_wire(B, own, every).await;
    let (t, by) = (tokio::time::Instant::now(), homing_by());
    while t.elapsed() < by && node.relays_held() != vec![own.to_string()] {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(
        node.fallback_of(&seed.id()),
        None,
        "the page says she meets at her own"
    );
    assert_eq!(
        pressed_on(&node).await,
        "/?view=computer&stayed-own",
        "the button says the own answered"
    );

    on_wire::relay(own, Relaying::Cut);
    homed_on(&node, B).await;
    // The ask runs each ASKED_EVERY; wait for the decision it applies.
    let (t, by) = (tokio::time::Instant::now(), homing_by());
    while t.elapsed() < by && node.fallback_of(&seed.id()) != Some(Away::Unanswered) {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(
        node.fallback_of(&seed.id()),
        Some(Away::Unanswered),
        "the page says the own is not answering, not that the own is plain-HTTP"
    );
    assert_eq!(
        pressed_on(&node).await,
        "/?view=computer&moved-public",
        "the button says she moved to the build's relay"
    );
}

/// **A keeper who takes away a group's last relay is met nowhere near it again** (KEEP_GOING_AT_HOME 5). Waits for the
/// way back: iroh keeps its home.
#[tokio::test(start_paused = true)]
async fn a_keeper_taking_away_the_last_relay_is_met_nowhere_near_it_again() {
    on_wire::relay(A, Relaying::Up);
    on_wire::relay(B, Relaying::Cut);
    let (dir, key) = (
        tempfile::tempdir().unwrap(),
        SigningKey::from_bytes(&[4; 32]),
    );
    let node = on_wire::relayed(key.clone(), dir.path(), B, &[], Duration::from_secs(1)).await;
    let name = |n: &str| svrngs_node::group::Name::parse(n).unwrap();
    let seed = svrngs_node::group::draw(name("house"), name("Ada"), key.verifying_key());
    let at_own = [A.parse::<Url>().unwrap()];
    node.host().meet_at(&at_own).await;
    node.host().keep_group(&seed, None, &at_own).unwrap();
    homed_on(&node, A).await;

    node.rail()
        .commit(&seed.id(), &svrngs_core::MeetsAt(Default::default()))
        .expect("the journal takes it")
        .expect("the keeper's act counts");
    let link = node.host().link(&seed.id(), false, None, None).unwrap();
    assert!(
        !link.token.relays.contains(&at_own[0]),
        "a new link still carries A: {:?}",
        link.token.relays
    );
    on_wire::relay(B, Relaying::Up);
    homed_on(&node, B).await;
    on_wire::relay(B, Relaying::Cut);
    let (away, by) = (tokio::time::Instant::now(), homing_by());
    while away.elapsed() < by {
        assert_ne!(
            home(&node).as_deref(),
            Some(A),
            "back at A {:?} after the cut",
            away.elapsed()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// **A person who cannot wait presses and this computer moves now** (KEEP_GOING_AT_HOME 7): inside the `LEFT_AFTER`
/// asks the automatic move waits out.
#[tokio::test(start_paused = true)]
async fn pressed_with_the_fallback_cut_this_computer_moves_now() {
    on_wire::relay(A, Relaying::Up);
    on_wire::relay(B, Relaying::Up);
    let every = svrngs_node::ring_sync::DEFAULT_RING_SYNC_INTERVAL;
    let (_dir, node, _seed) = ada_on_wire(B, A, every).await;
    homed_on(&node, B).await;
    on_wire::relay(B, Relaying::Cut);
    let t = tokio::time::Instant::now();
    assert_eq!(pressed_on(&node).await, "/?view=computer&moved");
    homed_on(&node, A).await;
    let took = t.elapsed();
    eprintln!("TIERS pressed, at its own: {took:?}");
    let automatic = svrngs_node::tiers::ASKED_EVERY * svrngs_node::tiers::LEFT_AFTER;
    assert!(
        took < automatic,
        "{took:?}, no sooner than the automatic move"
    );
    let group = node.rail().namespaces().unwrap().remove(0);
    let journal = node
        .rail()
        .group_dir(&group)
        .unwrap()
        .join("ring_oplog.jsonl");
    let says = |l: &str| l.contains(A) && !l.contains("\"relays\"");
    let round = tokio::time::timeout(Duration::from_secs(5), async {
        while !(std::fs::read_to_string(&journal).unwrap().lines()).any(says) {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    });
    round.await.expect("the round fired says where she is now");
    while t.elapsed() < took + svrngs_node::tiers::ASKED_EVERY + Duration::from_secs(6) {
        assert_eq!(
            home(&node).as_deref(),
            Some(A),
            "not kept at A {:?} after the press",
            t.elapsed()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// **An ask under way when a person pressed does not undo the press** (KEEP_GOING_AT_HOME 7; `tiers.rs` `pressed`).
/// Read from the tier held, not home.
#[tokio::test(start_paused = true)]
async fn an_ask_under_way_does_not_undo_a_press() {
    on_wire::relay(A, Relaying::Up);
    on_wire::relay(B, Relaying::Up);
    let every = svrngs_node::tiers::ASKED_EVERY;
    // The asks fall every ASKED_EVERY from the node's start.
    let started = tokio::time::Instant::now();
    let round = svrngs_node::ring_sync::DEFAULT_RING_SYNC_INTERVAL;
    let (_dir, node, _seed) = ada_on_wire(B, A, round).await;
    homed_on(&node, B).await;
    let lead = Duration::from_millis(1500);
    let asks = started.elapsed().as_millis() / every.as_millis() + 2;
    let due = started + every * asks as u32 - lead;
    tokio::time::sleep_until(due).await;
    on_wire::relay(B, Relaying::Cut);
    assert_eq!(pressed_on(&node).await, "/?view=computer&moved");
    let until = due + lead + svrngs_node::tiers::REGISTERED_WITHIN + Duration::from_secs(4);
    while tokio::time::Instant::now() < until {
        let held = node.tier_held();
        assert!(held.contains("tier: Own"), "{held}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// **A press with the fallback answering moves nobody**, and says so.
#[tokio::test(start_paused = true)]
async fn pressed_with_the_fallback_answering_nothing_moves() {
    on_wire::relay(A, Relaying::Up);
    on_wire::relay(B, Relaying::Up);
    let every = svrngs_node::ring_sync::DEFAULT_RING_SYNC_INTERVAL;
    let (_dir, node, _seed) = ada_on_wire(B, A, every).await;
    homed_on(&node, B).await;
    assert_eq!(pressed_on(&node).await, "/?view=computer&stayed");
    tokio::time::sleep(Duration::from_secs(5)).await;
    homed_on(&node, B).await;
}

/// **The log says which relay carried an action** (KEEP_GOING_AT_HOME 20): the door's line names the relay; why she is
/// there, `tiers` traces at debug.
#[tokio::test]
async fn the_door_says_which_relay_carried_an_action() {
    let (said, _heard) = common::heard("door=info");
    let any: SocketAddr = "127.0.0.1:0".parse().unwrap();
    let (_relay, url) = relay(RelayServer::new(any)).await;
    let (_dir, node, dialer, conn, label) = sam_reaches_ada_at(&url, 0).await;
    let reply = ask(&conn, &label, "").await;
    assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
    let lines = String::from_utf8_lossy(&said.0.lock().unwrap()).into_owned();
    let line = lines.lines().find(|l| l.contains("door: let in"));
    let line = line.unwrap_or_else(|| panic!("no line: {lines}"));
    assert!(line.contains(&url), "{line}");
    // apps/jellyfin/check/trio.py reads the fields before it, in this order.
    assert!(line.contains(" relayed=Some(true) rtt_ms="), "{line}");
    dialer.close().await;
    node.endpoint().close().await;
}

/// **A relay with a tiny rate throttles a lender for real** (RELAY_COMMONS design 3): a 1 KiB burst, then the door
/// answers 429 `x-svrngs-refused: share`.
#[tokio::test]
async fn a_relay_with_a_tiny_rate_throttles_a_lender_and_the_door_refuses_a_range() {
    let (said, _heard) = common::heard("share=debug");
    let any = "127.0.0.1:0".parse::<SocketAddr>().unwrap();
    let (server, url) = relay(RelayServer::new(any)).await;
    let (_dir, node, dialer, conn, label) = sam_reaches_ada_at(&url, 256 * 1024).await;
    let whole = ask(&conn, &label, "Range: bytes=0-\r\n").await;
    assert!(whole.starts_with("HTTP/1.1 206"), "{whole}");
    assert!(whole.len() > 256 * 1024, "whole: {}", whole.len());
    let mut share = ClientRateLimit::new(NonZeroU32::new(16 * 1024).unwrap());
    share.max_burst_bytes = NonZeroU32::new(1024);
    let limits = server.relay_service().expect("a relay serves");
    limits.set_client_rate_limit(Some(share));
    // Any one packet up through the relay spends the bucket. Read off the endpoint, apart from `Net::ratelimited`,
    // which the 429 below judges.
    let counted = || {
        (node.endpoint().metrics().socket)
            .relay_conns_ratelimited
            .get()
    };
    let told = async {
        let told = tokio::time::timeout(timing::HANG_GUARD, async {
            while counted() == 0 {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        });
        told.await
            .expect("the lender's endpoint never counted a rate-limit report from the relay");
        limits.set_client_rate_limit(None);
    };
    let (pulled, ()) = tokio::join!(ask(&conn, &label, "Range: bytes=0-\r\n"), told);
    let served = pulled.starts_with("HTTP/1.1 206") && pulled.len() > 256 * 1024;
    assert!(served || pulled.starts_with("HTTP/1.1 429"), "{pulled}");
    // The next range is refused once the watch, each second, has read the report.
    let refused = tokio::time::timeout(timing::HANG_GUARD, async {
        loop {
            let answered = ask(&conn, &label, "Range: bytes=0-\r\n").await;
            if answered.starts_with("HTTP/1.1 429") {
                return answered;
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    })
    .await
    .expect("the range over the spent relay was refused");
    assert!(refused.contains("x-svrngs-refused: share"), "{refused}");
    assert!(refused.contains("hit its sharing limit for now"));
    let small = ask(&conn, &label, "").await;
    assert!(
        small.starts_with("HTTP/1.1 200") && small.ends_with("ok"),
        "{small}"
    );
    // The signal was the report of the build's relay this computer held.
    let lines = String::from_utf8_lossy(&said.0.lock().unwrap()).into_owned();
    let seen = lines
        .lines()
        .any(|l| l.contains("count=1") && l.contains("at_build=true"));
    assert!(seen, "the relay's report was seen: {lines}");
    dialer.close().await;
    node.endpoint().close().await;
}

/// **A lend's part never rides the relay** (B4): Sam, on the relay alone, is refused its part as relayed. Plant: no
/// `!relayed` guard.
#[tokio::test]
async fn a_lend_s_part_never_rides_the_relay() {
    let (said, _heard) = common::heard("folder=info");
    let any = "127.0.0.1:0".parse::<SocketAddr>().unwrap();
    let (_server, url) = relay(RelayServer::new(any)).await;
    let (_dir, node) = ada(&url, &url).await;
    homed(&node, &url).await;
    let label = lent_to_sam(&node, unchanging(1 << 20).await);
    let dialer = sam_dialer(&url, Default::default()).await;
    let at = EndpointAddr::new(node.endpoint().id()).with_relay_url(url.parse().unwrap());
    let conn = dialer
        .connect(at.clone(), svrngs_node::alpn::ALPN)
        .await
        .unwrap();
    let takes = "x-svrngs-blob: 1\r\nRange: bytes=0-1023\r\n";
    let first = ask(&conn, &label, takes).await;
    assert!(
        first.starts_with("HTTP/1.1 206"),
        "the first open is carried: {first}"
    );
    let named = timing::until("Ada's door names the film to Sam by its hash", || async {
        let said = ask(&conn, &label, takes).await;
        let named = said.lines().find_map(|l| l.strip_prefix("x-svrngs-blob: "));
        named
            .map(str::to_string)
            .ok_or_else(|| said.lines().next().unwrap_or_default().to_string())
    })
    .await;
    let hash: iroh_blobs::Hash = named.split(' ').next().unwrap().parse().unwrap();
    let lent = dialer
        .connect(at, svrngs_node::alpn::Alpn::Blobs.bytes())
        .await
        .unwrap();
    let relayed = lent.paths().iter().any(|p| p.is_selected() && p.is_relay());
    assert!(relayed, "Sam's only path to Ada is the relay");
    let held = tempfile::tempdir().unwrap();
    let store = iroh_blobs::store::fs::FsStore::load(held.path())
        .await
        .unwrap();
    let last =
        <iroh_blobs::protocol::ChunkRanges as iroh_blobs::protocol::ChunkRangesExt>::last_chunk();
    let asked = iroh_blobs::protocol::GetRequest::blob_ranges(hash, last);
    let got = store.remote().execute_get(lent, asked).await;
    let lines = String::from_utf8_lossy(&said.0.lock().unwrap()).into_owned();
    // Refused as a get over the relay, not cut after it began: the switch's close is a second guard.
    let relayed = |l: &&str| l.contains("folder: refused") && l.contains("relayed=true");
    let refused = lines.lines().any(|l| relayed(&l));
    assert!(
        got.is_err(),
        "Ada sent a part of her lend over the relay: {got:?}"
    );
    assert!(
        refused,
        "her provider refused the get as one over the relay: {lines}"
    );
    dialer.close().await;
    node.endpoint().close().await;
}

/// A server on 127.0.0.1, and its port, answering `size` bytes unchanging by a strong `ETag`, ranged as asked.
async fn unchanging(size: usize) -> u16 {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut asked, _)) = listener.accept().await {
            let mut buf = vec![0u8; 4096];
            let n = asked.read(&mut buf).await.unwrap_or(0);
            let head = String::from_utf8_lossy(&buf[..n]).to_ascii_lowercase();
            let range = head.lines().find_map(|l| l.strip_prefix("range: bytes="));
            let at = range.and_then(|r| r.trim().split_once('-'));
            let (from, to) = at.map_or((0, size - 1), |(f, t)| {
                (f.parse().unwrap(), t.parse().unwrap_or(size - 1))
            });
            let status = match range {
                Some(_) => {
                    format!("206 Partial Content\r\ncontent-range: bytes {from}-{to}/{size}")
                }
                None => "200 OK".into(),
            };
            let body: Vec<u8> = (from..=to).map(|i| (i % 251) as u8).collect();
            let head = format!(
                "HTTP/1.1 {status}\r\netag: \"film\"\r\naccept-ranges: bytes\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                body.len()
            );
            let _ = asked.write_all(head.as_bytes()).await;
            let _ = asked.write_all(&body).await;
        }
    });
    port
}

/// Ada homed at `url`, lending `telly` (a [`serving`] of `big`) to her group, and Sam, let in, connected to her through
/// `url` alone.
async fn sam_reaches_ada_at(
    url: &str,
    big: usize,
) -> (
    tempfile::TempDir,
    Node,
    iroh::Endpoint,
    iroh::endpoint::Connection,
    Label,
) {
    let (dir, node) = ada(url, url).await;
    homed(&node, url).await;
    let label = lent_to_sam(&node, serving(big).await);
    let dialer = sam_dialer(url, Default::default()).await;
    let at = EndpointAddr::new(node.endpoint().id()).with_relay_url(url.parse().unwrap());
    let conn = dialer.connect(at, svrngs_node::alpn::ALPN).await.unwrap();
    (dir, node, dialer, conn, label)
}

/// `GET /lend/<label>/` over `conn`, `extra` a header line (or none), the
/// answer read whole: a member's request through the door, on the stream.
async fn ask(conn: &iroh::endpoint::Connection, label: &Label, extra: &str) -> String {
    let (mut send, mut recv) = conn.open_bi().await.unwrap();
    let head =
        format!("GET /lend/{label}/ HTTP/1.1\r\nHost: x\r\n{extra}Connection: close\r\n\r\n");
    send.write_all(head.as_bytes()).await.unwrap();
    String::from_utf8_lossy(&recv.read_to_end(1 << 23).await.unwrap()).into_owned()
}

/// **A computer whose groups name no relay meets at n0's while ours does not answer** (n0-emergency; RELAY_COMMONS 1);
/// B back, n0's out of the endpoint.
#[tokio::test(start_paused = true)]
async fn a_group_with_none_of_its_own_meets_at_n0_s_while_ours_does_not_answer() {
    let (n0, _dir, node, seed) = ada_beside_n0().await;
    node.host().keep_group(&seed, None, &[]).unwrap();
    homed_on(&node, B).await;
    let held = node.relays_held();
    assert!(
        !held.contains(&n0),
        "n0's held while ours answers: {held:?}"
    );
    assert_eq!(
        node.fallback_of(&seed.id()),
        None,
        "met at ours says nothing"
    );
    on_wire::relay(B, Relaying::Down);
    homed_on(&node, &n0).await;
    assert_eq!(
        node.fallback_of(&seed.id()),
        Some(Away::Emergency),
        "the home page says the group is met at n0's"
    );
    // A person who presses while ours is down is told "backup", not
    // "nowhere": this computer moved to n0's (KEEP_GOING_AT_HOME 7).
    assert_eq!(pressed_on(&node).await, "/?view=computer&backup");
    on_wire::relay(B, Relaying::Up);
    homed_on(&node, B).await;
    let held = node.relays_held();
    assert!(
        !held.contains(&n0),
        "n0's held once ours answers again: {held:?}"
    );
    assert_eq!(node.fallback_of(&seed.id()), None);
}

/// **A group whose own relay is down along with ours meets at n0's** (RELAY_COMMONS 2: n0's is below ours and a group's
/// own); her own back, n0's out.
#[tokio::test(start_paused = true)]
async fn a_group_whose_own_relay_is_down_with_ours_meets_at_n0_s() {
    let own = "https://relay.example.org/";
    let (n0, _dir, node, seed) = ada_beside_n0().await;
    on_wire::relay(own, Relaying::Up);
    let at_own = [own.parse::<Url>().unwrap()];
    node.host().keep_group(&seed, None, &at_own).unwrap();
    homed_on(&node, own).await;
    assert!(
        !node.relays_held().contains(&n0),
        "{:?}",
        node.relays_held()
    );
    on_wire::relay(own, Relaying::Down);
    on_wire::relay(B, Relaying::Down);
    homed_on(&node, &n0).await;
    let held = node.relays_held();
    assert!(
        held.iter().all(|r| r.ends_with(".relay.n0.iroh.link/")),
        "n0's alone, none of ours beside them: {held:?}"
    );
    assert_eq!(
        node.fallback_of(&seed.id()),
        Some(Away::Emergency),
        "the home page says the group is met at n0's"
    );
    on_wire::relay(own, Relaying::Up);
    homed_on(&node, own).await;
    assert!(
        !node.relays_held().contains(&n0),
        "{:?}",
        node.relays_held()
    );
    assert_eq!(node.fallback_of(&seed.id()), None);
}

/// **A link minted before the operator's switch is not kept at n0's** (#134, n0-emergency): `Host::keep_group` files
/// the link without n0's relays.
#[tokio::test(start_paused = true)]
async fn a_link_minted_at_n0_s_is_not_kept_as_the_group_s_own() {
    let (n0, _dir, node, seed) = ada_beside_n0().await;
    let link: Vec<Url> = [&n0, B].iter().map(|r| r.parse().unwrap()).collect();
    node.host().keep_group(&seed, None, &link).unwrap();
    let file = node.rail().group_dir(&seed.id()).unwrap().join("relay");
    assert!(!file.exists(), "n0's filed as the group's own: {file:?}");
    homed_on(&node, B).await;
    let held = node.relays_held();
    assert!(!held.iter().any(|r| r.contains("iroh.link")), "{held:?}");
}

/// **Two members both met at n0's reach each other** (GROUP_RELAYS §7, n0-emergency): ours down, neither with a direct
/// address.
#[tokio::test(start_paused = true)]
async fn two_members_both_met_at_n0_s_reach_each_other() {
    let n0 = svrngs_node::relay::n0_relays()
        .urls::<Vec<RelayUrl>>()
        .remove(0)
        .to_string();
    on_wire::relay(&n0, Relaying::Up);
    on_wire::relay(B, Relaying::Up);
    let dirs = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
    let every = svrngs_node::ring_sync::DEFAULT_RING_SYNC_INTERVAL;
    let mut nodes = Vec::new();
    for (seed, dir) in [1, 2].into_iter().zip(&dirs) {
        let node = on_wire::relayed(computers::signing(seed), dir.path(), B, &[], every).await;
        on_wire::relay_only(node.net().id());
        nodes.push(node);
    }
    let (ana, ben) = (&nodes[0], &nodes[1]);
    computers::found("house", 1, ana, &[(ben, 2)]);
    for node in [ana, ben] {
        homed_on(node, B).await;
    }
    let met = ben.round().await;
    assert_eq!(met.peers_reached, 1, "control: met at ours, {met:?}");
    on_wire::relay(B, Relaying::Down);
    for node in [ana, ben] {
        homed_on(node, &n0).await;
    }
    let met = ben.round().await;
    assert_eq!(met.peers_reached, 1, "Ben dials Ana at n0's: {met:?}");
}

/// Ada on this test's wire, build relay B, one of n0's relays up beside it, a group house joined by link: the
/// n0-emergency tests' start, and n0's URL.
async fn ada_beside_n0() -> (String, tempfile::TempDir, Node, svrngs_node::group::Seed) {
    let n0 = svrngs_node::relay::n0_relays()
        .urls::<Vec<RelayUrl>>()
        .remove(0)
        .to_string();
    on_wire::relay(&n0, Relaying::Up);
    on_wire::relay(B, Relaying::Up);
    let (dir, key) = (
        tempfile::tempdir().unwrap(),
        SigningKey::from_bytes(&[6; 32]),
    );
    let every = svrngs_node::ring_sync::DEFAULT_RING_SYNC_INTERVAL;
    let node = on_wire::relayed(key.clone(), dir.path(), B, &[], every).await;
    let name = |n: &str| svrngs_node::group::Name::parse(n).unwrap();
    let founder = SigningKey::from_bytes(&[7; 32]);
    let seed = svrngs_node::group::draw(name("house"), name("Ada"), founder.verifying_key());
    (n0, dir, node, seed)
}

/// A server on 127.0.0.1, and its port, answering a `Range:` request 206 with `big` bytes and any other 200 `ok`: what
/// a lend serves over a real relay.
async fn serving(big: usize) -> u16 {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut asked, _)) = listener.accept().await {
            let mut buf = vec![0u8; 4096];
            let n = asked.read(&mut buf).await.unwrap_or(0);
            let ranged = String::from_utf8_lossy(&buf[..n])
                .to_ascii_lowercase()
                .contains("range:");
            let (status, body) = if ranged {
                ("206 Partial Content", vec![b'r'; big])
            } else {
                ("200 OK", b"ok".to_vec())
            };
            let head = format!(
                "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                body.len()
            );
            let _ = asked.write_all(head.as_bytes()).await;
            let _ = asked.write_all(&body).await;
        }
    });
    port
}

/// **A fallback this computer cannot register at is left for its own** (review F1): B answers the ask but is no relay;
/// she is homed at A and stays.
#[tokio::test(start_paused = true)]
async fn a_fallback_this_computer_cannot_register_at_is_left() {
    on_wire::relay(A, Relaying::Up);
    on_wire::relay(B, Relaying::Pings);
    let every = svrngs_node::ring_sync::DEFAULT_RING_SYNC_INTERVAL;
    let (_dir, node, _seed) = ada_on_wire(B, A, every).await;
    eprintln!(
        "TIERS unregistered at the fallback, at its own: {} ms",
        homed_on(&node, A).await
    );
    let (t, mut at_a) = (tokio::time::Instant::now(), 0);
    while t.elapsed() < Duration::from_secs(90) {
        tokio::time::sleep(Duration::from_millis(500)).await;
        at_a += usize::from(home(&node).as_deref() == Some(A));
    }
    eprintln!("TIERS at its own {at_a} of 180 half-seconds");
    assert!(at_a >= 108, "at A only {at_a} of 180 half-seconds");
}

/// The own relay and the build's, on the wire: names, never dialled.
const A: &str = "http://127.0.0.1:1/";
const B: &str = "http://127.0.0.1:2/";

/// [`ada`] on this test's wire, her round every `every`, her relays the
/// wire's, with house's seed, whose `id()` names it.
async fn ada_on_wire(build: &str, own: &str, every: Duration) -> (tempfile::TempDir, Node, Seed) {
    let (dir, key) = (
        tempfile::tempdir().unwrap(),
        SigningKey::from_bytes(&[3; 32]),
    );
    let node = on_wire::relayed(key.clone(), dir.path(), build, &[], every).await;
    let name = |n: &str| svrngs_node::group::Name::parse(n).unwrap();
    let seed = svrngs_node::group::draw(name("house"), name("Ada"), key.verifying_key());
    let at_own = [own.parse::<Url>().unwrap()];
    node.host()
        .keep_group(&seed, None, &at_own)
        .expect("Ada keeps house, met at her own relay");
    (dir, node, seed)
}

/// The relay `node`'s address names now.
fn home(node: &Node) -> Option<String> {
    node.net()
        .addr()
        .relay_urls()
        .next()
        .map(ToString::to_string)
}

/// The relay `node` is homed at on the wire, once it is `want`, waited for
/// up to [`homing_by`] on the test's clock: the wait in ms.
async fn homed_on(node: &Node, want: &str) -> u128 {
    let (t, by) = (tokio::time::Instant::now(), homing_by());
    while t.elapsed() < by {
        if home(node).as_deref() == Some(want) {
            return t.elapsed().as_millis();
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("not homed at {want} within {by:?}");
}

/// "Check the connection" pressed on `node`'s home page, its routes
/// asked in this process: where the page is sent, `/?` and what happened.
async fn pressed_on(node: &Node) -> String {
    let (browser, home) = (
        on_wire::Browser::of(node),
        format!("svrngs.localhost:{}", node.api_addr().port()),
    );
    let own =
        format!("Sec-Fetch-Site: same-origin\r\nSec-Fetch-Mode: cors\r\nOrigin: http://{home}\r\n");
    let path = browser.path(&home, "/connection", &own);
    let proof = browser.proof("POST", &home, &path, &own, "").await;
    let asked = format!("POST {path} HTTP/1.1\r\nHost: {home}\r\n{own}{proof}Content-Length: 0\r\nConnection: close\r\n\r\n");
    let (reply, _) = on_wire::raw(browser.api(), &asked).await;
    let to = reply.lines().find_map(|l| {
        l.to_ascii_lowercase()
            .strip_prefix("location: ")
            .map(str::to_string)
    });
    to.unwrap_or_else(|| panic!("no page to go to: {reply}"))
}

/// **A seek over the relay's share waits behind no more than a lender may queue, nor behind an unread answer** (phone-home/2026-11-20).
async fn a_seek_over_the_share(way: &str, paths: iroh::endpoint::QuicTransportConfig) {
    let part = svrngs_node::dial::QUEUED as usize;
    let mut held = RelayServer::new("127.0.0.1:0".parse::<SocketAddr>().unwrap());
    let mut share = ClientRateLimit::new(NonZeroU32::new(125_000).unwrap());
    share.max_burst_bytes = NonZeroU32::new(64 * 1024);
    held.limits.client_rx = Some(share);
    let (_relay, url) = relay(held).await;
    let (_dir, node) = ada("http://127.0.0.1:9/", &url).await;
    homed(&node, &url).await;
    let (finish, held) = tokio::sync::watch::channel(false);
    let label = lent_to_sam(&node, serving_each(part, held).await);
    let dialer = sam_dialer(&url, paths).await;
    tokio::time::timeout(timing::HANG_GUARD, stream_credit(&url, &dialer))
        .await
        .expect("the credit probe must make progress over the relay");
    let at = EndpointAddr::new(node.endpoint().id()).with_relay_url(url.parse().unwrap());
    let conn = dialer.connect(at, svrngs_node::alpn::ALPN).await.unwrap();
    let head = |range: &str| {
        format!(
            "GET /lend/{label}/ HTTP/1.1\r\nHost: x\r\nRange: {range}\r\nConnection: close\r\n\r\n"
        )
    };
    let ask = async |range: &str| {
        let (mut send, recv) = conn.open_bi().await.unwrap();
        send.write_all(head(range).as_bytes()).await.unwrap();
        (send, recv)
    };
    tokio::time::timeout(timing::HANG_GUARD, async {
        let (_first, mut first) = ask("bytes=0-").await;
        let (_second, mut second) = ask(&format!("bytes={part}-")).await;
        async fn started(stream: &mut iroh::endpoint::RecvStream) {
            let mut head = Vec::new();
            while !head.ends_with(b"\r\n\r\n") && head.len() < 4096 {
                let mut byte = [0];
                stream.read_exact(&mut byte).await.unwrap();
                head.push(byte[0]);
            }
            assert!(head.starts_with(b"HTTP/1.1 206") && head.ends_with(b"\r\n\r\n"), "{head:?}");
            let mut first_byte = [0];
            stream.read_exact(&mut first_byte).await.unwrap();
            assert_eq!(&first_byte, b"r");
        }
        tokio::join!(started(&mut first), started(&mut second));
        let (_seek, mut seek) = ask("bytes=0-1").await;
        let asked = Instant::now();
        // Read alone: both lookaheads hold all the credit they were given,
        // unread, and the seek is answered beside them.
        let response = String::from_utf8(seek.read_to_end(4096).await.unwrap()).unwrap();
        assert!(response.starts_with("HTTP/1.1 206"), "{response:?}");
        assert_eq!(response.split_once("\r\n\r\n").unwrap().1, "ok");
        eprintln!("the seek over {way}: both lookaheads started and unread; seek arrived in {} ms", asked.elapsed().as_millis());
        let mut prefix_a = vec![0; part - 1];
        let mut prefix_b = vec![0; part - 1];
        let (a, b) = tokio::join!(first.read_exact(&mut prefix_a), second.read_exact(&mut prefix_b));
        a.unwrap();
        b.unwrap();
        assert_eq!(prefix_a, vec![b'r'; part - 1]);
        assert_eq!(prefix_b, prefix_a);
        finish.send(true).unwrap();
        let (a, b) = tokio::join!(first.read_to_end(1), second.read_to_end(1));
        assert_eq!(a.unwrap(), b"!");
        assert_eq!(b.unwrap(), b"!");
    })
    .await
    .expect("the seek must be answered while both lookaheads stay unread, and their prefixes before their tails are released");
    dialer.close().await;
    node.endpoint().close().await;
}

/// Fill exactly `QUEUED` on one stream without returning any credit: it
/// must take no more, and another stream must take its bytes at once.
async fn stream_credit(url: &str, dialer: &iroh::Endpoint) {
    const ALPN: &[u8] = b"seek-credit/0";
    let part = svrngs_node::dial::QUEUED as usize;
    let lender = build_relayed_endpoint(
        SecretKey::from_bytes(&[11; 32]),
        vec![ALPN.to_vec()],
        &at(url),
    )
    .await
    .unwrap();
    lender.online().await;
    let addr = EndpointAddr::new(lender.id()).with_relay_url(url.parse().unwrap());
    let (filled, at_limit) = tokio::sync::oneshot::channel();
    let (_server, _client) = tokio::join!(
        async {
            let conn = lender.accept().await.unwrap().await.unwrap();
            let (mut a, _) = conn.accept_bi().await.unwrap();
            let (mut seek, _) = conn.accept_bi().await.unwrap();
            a.write_all(&vec![b'r'; part]).await.unwrap();
            let more = at_once(a.write(b"r")).await;
            assert!(
                more.is_pending(),
                "a stream took more than QUEUED unread: {more:?}"
            );
            let seeking = at_once(seek.write(b"s")).await;
            assert!(
                matches!(seeking, std::task::Poll::Ready(Ok(1))),
                "a seek's stream waited behind another stream's unread bytes: {seeking:?}"
            );
            seek.finish().unwrap();
            filled.send(()).unwrap();
            conn
        },
        async {
            let conn = dialer.connect(addr, ALPN).await.unwrap();
            let open = async || {
                let (mut send, recv) = conn.open_bi().await.unwrap();
                send.write_all(b"?").await.unwrap();
                send.finish().unwrap();
                recv
            };
            let (mut a, mut seek) = (open().await, open().await);
            at_limit.await.unwrap();
            assert_eq!(seek.read_to_end(1).await.unwrap(), b"s");
            let mut bytes = vec![0; part];
            a.read_exact(&mut bytes).await.unwrap();
            assert_eq!(bytes, vec![b'r'; part]);
            eprintln!(
                "the seek over QUIC: {part} B filled one stream unread; the next stream took its bytes at once"
            );
            conn
        }
    );
    lender.close().await;
}

/// One poll of `write`: what it gives at once, never waited on.
async fn at_once<F: std::future::Future>(write: F) -> std::task::Poll<F::Output> {
    let mut write = std::pin::pin!(write);
    std::future::poll_fn(|cx| std::task::Poll::Ready(write.as_mut().poll(cx))).await
}

/// [`a_seek_over_the_share`] over a page's endpoint's dial to a lender
/// (`dial::held`, web/src/lib.rs `reach`).
#[tokio::test(flavor = "multi_thread")]
async fn a_seek_over_the_share_on_a_pages_dial_waits_behind_what_it_lets_be_queued() {
    let window = Some(svrngs_node::dial::QUEUED);
    a_seek_over_the_share("a page's dial", svrngs_node::dial::held(window)).await;
}

/// [`a_seek_over_the_share`] over a page's data endpoint, whose relay is
/// its direct path's backup (`quick_paths`, web/src/lib.rs `direct_start`).
#[tokio::test(flavor = "multi_thread")]
async fn a_seek_over_the_share_on_a_data_endpoint_waits_behind_what_it_lets_be_queued() {
    let window = Some(svrngs_node::dial::QUEUED);
    a_seek_over_the_share("a data endpoint", svrngs_node::webrtc::quick_paths(window)).await;
}

/// Sam let in to Ada's group, and the lend `telly`, the service at `port`,
/// lent to it: its label.
fn lent_to_sam(node: &Node, port: u16) -> Label {
    let group = node.rail().namespaces().unwrap().remove(0);
    let (sam, rail) = (SigningKey::from_bytes(&[9; 32]), node.rail());
    let ada = svrngs_node::actor_of(rail.signer());
    svrngs_core::tests_support::let_in(
        (&group, &ada),
        (&sam, "sam", svrngs_node::Device::Computer),
        |mint| {
            rail.commit(&group, mint).unwrap().unwrap().lines()[0]
                .id
                .clone()
        },
        |redeem| drop(rail.commit(&group, redeem).unwrap().unwrap()),
    );
    let lends = svrngs_node::lend::lends_dir(node.rail().root());
    std::fs::create_dir_all(&lends).unwrap();
    let lent = serde_json::json!({ "port": port, "kind": "app", "limit": 3, "groups": [group] });
    std::fs::write(
        lends.join("telly.json"),
        svrngs_node::node::approving(&lent),
    )
    .unwrap();
    Label::of(node.endpoint().id().as_bytes(), "telly")
}

/// Sam's endpoint, its only way `url`, its connections built with `paths`.
async fn sam_dialer(url: &str, paths: iroh::endpoint::QuicTransportConfig) -> iroh::Endpoint {
    let map = iroh::RelayMap::from(url.parse::<RelayUrl>().unwrap());
    iroh::endpoint::Builder::new(iroh::endpoint::presets::Minimal)
        .crypto_provider(svrngs_node::guest::crypto_provider())
        .secret_key(SecretKey::from_bytes(&[9; 32]))
        .relay_mode(iroh::RelayMode::Custom(map))
        .clear_ip_transports()
        .transport_config(paths)
        .bind()
        .await
        .unwrap()
}

/// Each lookahead serves its prefix, then waits for the test to release
/// its last byte. The seek has no such dependency.
async fn serving_each(prefix: usize, held: tokio::sync::watch::Receiver<bool>) -> u16 {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut asked, _)) = listener.accept().await {
            let mut held = held.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 4096];
                let mut n = 0;
                while !buf[..n].ends_with(b"\r\n\r\n") && n < buf.len() {
                    let read = asked.read(&mut buf[n..]).await.unwrap_or(0);
                    if read == 0 {
                        return;
                    }
                    n += read;
                }
                let head = String::from_utf8_lossy(&buf[..n]).to_ascii_lowercase();
                let ranged = head.contains("range:");
                let lookahead = ranged && !head.contains("range: bytes=0-1\r\n");
                let body = if lookahead {
                    vec![b'r'; prefix]
                } else {
                    b"ok".to_vec()
                };
                let status = if ranged {
                    "206 Partial Content"
                } else {
                    "200 OK"
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    body.len() + usize::from(lookahead)
                );
                let _ = asked.write_all(head.as_bytes()).await;
                let _ = asked.write_all(&body).await;
                if lookahead && held.wait_for(|released| *released).await.is_ok() {
                    let _ = asked.write_all(b"!").await;
                }
            });
        }
    });
    port
}

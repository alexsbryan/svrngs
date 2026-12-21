// SPDX-License-Identifier: AGPL-3.0-or-later
//! A get's silences no route reaches (#148): a panicked ask, a lapse given for bytes the store lost; and a put's bytes
//! through each sweep of the store.

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use std::collections::HashSet;
use std::path::Path as FsPath;

use iroh_blobs::protocol::{ChunkRanges, ChunkRangesExt as _};
use iroh_blobs::store::fs::{options::Options, FsStore};
use iroh_blobs::store::GcConfig;
use tokio::sync::{mpsc, oneshot, watch};

use super::*;

#[allow(
    clippy::duplicate_mod,
    reason = "the one TIMING home; the other unit tests load it too"
)]
#[path = "../tests/common/timing.rs"]
mod timing;
use crate::folder::{protect, KeepAsk};
use crate::iroh::tests::{loopback_sockets, Said};
use crate::iroh::{EndpointAddr, MemoryLookup, Net as _, RelayConfig};
use crate::node::Node;
use crate::seed::Seed;
use crate::{actor_of, Name, SigningKey};

pub(crate) fn signing(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

pub(crate) fn seed_file(dir: &FsPath) -> Result<Option<String>, String> {
    match std::fs::read_to_string(dir.join("seed.json")) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// Ana's and Ben's computers on one in-memory wire (docs/CHECKS.md, harness 3), in a group `films` Ana founds and Ben
/// joins: its id.
async fn ana_and_ben(dirs: [&FsPath; 2]) -> (Node, Node, String) {
    let wire = crate::node::Wire::default();
    let mut nodes = Vec::new();
    for (n, dir) in [(1, dirs[0]), (2, dirs[1])] {
        let node = Node::on_wire(&wire, dir.to_path_buf(), signing(n), seed_file);
        nodes.push(node.await.expect("a node starts"));
    }
    in_films(nodes).await
}

/// [`ana_and_ben`] over QUIC on loopback, for the claim on the connection a fetch rides, which only a QUIC endpoint
/// keeps.
async fn ana_and_ben_over_quic(dirs: [&FsPath; 2]) -> (Node, Node, String) {
    let relay = RelayConfig {
        relay_urls: Vec::new(),
        n0_services: false,
        loopback_only: true,
    };
    let mut nodes = Vec::new();
    for (n, dir) in [(1, dirs[0]), (2, dirs[1])] {
        let api = "127.0.0.1:0".parse().unwrap();
        let node = Node::start(dir.to_path_buf(), signing(n), &relay, seed_file, api);
        nodes.push(node.await.expect("a node starts"));
    }
    for who in &nodes {
        let book = MemoryLookup::new();
        for other in &nodes {
            let mut addr = EndpointAddr::new(other.endpoint().id());
            for a in loopback_sockets(other.endpoint()) {
                addr = addr.with_ip_addr(a);
            }
            book.add_endpoint_info(addr);
            let at = loopback_sockets(other.endpoint());
            who.transport().add_known_peer(other.endpoint().id(), at);
        }
        who.endpoint().address_lookup().unwrap().add(book);
    }
    in_films(nodes).await
}

/// `nodes`, Ana's and Ben's, in the group `films` Ana founds and Ben is
/// let in to, each having run a round: its id.
pub(crate) async fn in_films(mut nodes: Vec<Node>) -> (Node, Node, String) {
    let ana = Name::parse("ana").unwrap();
    let seed = Seed::from_parts(
        Name::parse("films").unwrap(),
        ana,
        signing(1).verifying_key(),
        [9; 16],
    );
    let id = seed.id();
    for node in &nodes {
        node.rail().set_seed(&id, &seed.roster()).unwrap();
        let dir = node.rail().group_dir(&id).unwrap();
        std::fs::write(dir.join("seed.json"), seed.to_text()).unwrap();
    }
    // Ben let in by a link Ana's computer mints: no bare `Admit` counts.
    let ana_rail = nodes[0].rail();
    svrngs_core::tests_support::let_in(
        (&id, &actor_of(&signing(1))),
        (&signing(2), "ben", svrngs_core::Device::Computer),
        |mint| {
            ana_rail.commit(&id, mint).unwrap().unwrap().lines()[0]
                .id
                .clone()
        },
        |redeem| drop(ana_rail.commit(&id, redeem).unwrap().unwrap()),
    );
    for node in [&nodes[1], &nodes[0]] {
        let round = tokio::time::timeout(timing::HANG_GUARD, node.round());
        round.await.expect("a round finishes inside the hang guard");
    }
    let ben = nodes.pop().unwrap();
    (nodes.pop().unwrap(), ben, id)
}

/// An ask whose task panicked is said, never dropped (#148 a), so Cy unheard is not counted as never held. Plant: the
/// join's `.flatten()`.
#[tokio::test]
async fn an_ask_whose_task_panicked_is_said_never_dropped() {
    let never: Spawned = tokio::spawn(async { Ok(Holds::NeverHeld) });
    let panicked: Spawned = tokio::spawn(async { panic!("a planted panic in Cy's ask") });
    let actors = ["ben".to_string(), "cy".to_string()];
    let joined = actors
        .into_iter()
        .zip(n0_future::join_all([never, panicked]).await);
    let answers = heard(Hash::new(b"asked"), "films", joined);
    assert_eq!(
        answers.len(),
        2,
        "each computer asked is in the replies: {answers:?}"
    );
    assert_eq!(answers[0], ("ben".into(), Ok(Holds::NeverHeld)));
    let (cy, said) = &answers[1];
    assert_eq!(cy, "cy");
    assert!(
        said.as_ref().is_err_and(|why| why.contains("failed")),
        "Cy's ask said failed: {said:?}"
    );
}

type Spawned = tokio::task::JoinHandle<Result<Holds, String>>;

/// A lapse this computer was given outlasts a failed fetch (#148 b): asked again it says held, not "never held". Plant:
/// a failed fetch forgets the entry.
#[tokio::test]
async fn a_lapse_this_computer_was_given_outlasts_a_fetch_that_failed() {
    let dirs = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
    let (ana, ben, films) = ana_and_ben([dirs[0].path(), dirs[1].path()]).await;
    let hash = Hash::new(b"bytes neither store holds");
    let until = Instant::now() + Duration::from_secs(60);
    for node in [&ana, &ben] {
        node.folders().carry(hash, &films, Some(until));
    }
    let asked = BlobQuery {
        group: films.clone(),
        keep: None,
    };
    let answer = get(State(ana.folders().clone()), Path(hash), Query(asked))
        .await
        .into_response();
    assert_eq!(
        answer.status(),
        StatusCode::BAD_GATEWAY,
        "the fetch from Ben fails"
    );
    let held = ana.folders().held(hash, &films, Instant::now());
    assert!(
        matches!(held, Holds::For { .. }),
        "Ana still carries it: {held:?}"
    );
    for node in [ana, ben] {
        node.net().close().await;
    }
}

/// A refused put, and a get that asks the group, are traced with words and lapse (#149). Plant: the refusal and the
/// branch untraced.
#[tokio::test]
async fn a_refused_put_and_a_get_that_asks_the_group_are_traced() {
    let said = Said::default();
    let writer = said.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_env_filter("rails=debug,blob=debug,door=debug")
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let _said = tracing::subscriber::set_default(subscriber);
    // A second dispatcher kept alive: with one, tracing-core 0.1.36 (callsite.rs:545) asks only the registering
    // thread's, caching others' callsites unheard.
    let _two = tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default());
    let dirs = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
    let (ana, ben, films) = ana_and_ben([dirs[0].path(), dirs[1].path()]).await;

    let unkept = BlobQuery {
        group: films.clone(),
        keep: None,
    };
    let bytes = axum::body::Bytes::from_static(b"kept for how long?");
    let answer = put(State(ana.folders().clone()), Query(unkept), bytes)
        .await
        .into_response();
    assert_eq!(answer.status(), StatusCode::BAD_REQUEST);

    let hash = Hash::new(b"carried, not in the store");
    let until = Instant::now() + Duration::from_secs(60);
    ana.folders().carry(hash, &films, Some(until));
    let asked = BlobQuery {
        group: films.clone(),
        keep: None,
    };
    let _ = get(State(ana.folders().clone()), Path(hash), Query(asked)).await;

    let log = String::from_utf8_lossy(&said.0.lock().unwrap()).into_owned();
    let line = |words: &str| {
        log.lines()
            .find(|l| l.contains(words))
            .unwrap_or_default()
            .to_string()
    };
    let refused = line("&keep=<seconds>");
    assert!(
        refused.contains("refused") && refused.contains("400"),
        "the put's refusal traced: {log}"
    );
    let asking = line("blob: not held here whole");
    assert!(
        asking.contains("given=true") && asking.contains(&hash.to_string()),
        "the get asking the group traced, Ana's lapse given: {log}"
    );
    for node in [ana, ben] {
        node.net().close().await;
    }
}

/// A fetch rides the connection the transport keeps, by key and protocol (#177). Plant: the fetch deciding its own
/// connection (folder.rs at c43d2cc7).
#[tokio::test]
async fn a_fetch_rides_the_connection_the_transport_keeps() {
    let dirs = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
    // Over QUIC: a kept connection is the transport's own (Q's claim).
    let dirs = [dirs[0].path(), dirs[1].path()];
    let (ana, ben, films) = ana_and_ben_over_quic(dirs).await;
    let at = (
        *ben.endpoint().id().as_bytes(),
        crate::iroh::Alpn::Blobs.bytes(),
    );
    let mut ids = Vec::new();
    for bytes in [&b"the first file"[..], &b"the second file"[..]] {
        let kept = BlobQuery {
            group: films.clone(),
            keep: Some(60),
        };
        let bytes = axum::body::Bytes::from_static(bytes);
        let put = put(State(ben.folders().clone()), Query(kept), bytes.clone())
            .await
            .into_response();
        assert_eq!(put.status(), StatusCode::OK);
        let asked = BlobQuery {
            group: films.clone(),
            keep: None,
        };
        let hash = Hash::new(&bytes);
        let answer = get(State(ana.folders().clone()), Path(hash), Query(asked))
            .await
            .into_response();
        assert_eq!(answer.status(), StatusCode::OK, "Ana gets it from Ben");
        let conns = ana.transport().conns.borrow();
        ids.push(conns.get(&at).map(|c| c.stable_id()));
    }
    assert!(
        ids[0].is_some() && ids[0] == ids[1],
        "Ana's transport keeps one connection to Ben on the blobs protocol, both fetches on it: {ids:?}"
    );
    for node in [ana, ben] {
        node.endpoint().close().await;
    }
}

/// A put's bytes are kept by every sweep, one that asked before the put included. Plant: the put's tag dropped once
/// carried (as at 15f458cf).
#[tokio::test]
async fn a_put_is_kept_by_a_sweep_that_asked_before_it() {
    let dirs = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
    let (ana, ben, films) = ana_and_ben([dirs[0].path(), dirs[1].path()]).await;
    let blobs = tempfile::tempdir().unwrap();
    let (ask, mut asked) = mpsc::unbounded_channel();
    let mut options = Options::new(blobs.path());
    // The interval only paces the asks: each sweep waits on its answer.
    options.gc = Some(GcConfig {
        interval: Duration::from_millis(1),
        add_protected: Some(protect(ask)),
    });
    let fs = FsStore::load_with_opts(blobs.path().join("blobs.db"), options);
    let fs = fs.await.expect("the store opens");
    // Ana's host, over this store, with what it carries and holds its own.
    let f = Folders {
        store: (*fs).clone(),
        carried: watch::Sender::new(BTreeMap::new()),
        fresh: watch::Sender::new(Vec::new()),
        ..ana.folders().clone()
    };
    let (to_keeper, keep_asked) = mpsc::unbounded_channel();
    tokio::spawn(f.clone().keeper(keep_asked));
    let kept = || {
        let (answer, answered) = oneshot::channel();
        to_keeper.send(answer).unwrap();
        async { answered.await.expect("the keeper answers") }
    };

    let first: KeepAsk = asked.recv().await.expect("the store's first sweep asks");
    let keep = kept().await;
    assert_eq!(
        keep,
        Some(HashSet::new()),
        "nothing kept yet, so the sweep goes on"
    );
    let bytes = axum::body::Bytes::from_static(b"put while a sweep was under way");
    let query = BlobQuery {
        group: films.clone(),
        keep: Some(60),
    };
    let answer = put(State(f.clone()), Query(query), bytes.clone()).await;
    assert_eq!(answer.into_response().status(), StatusCode::OK);
    let hash = Hash::new(&bytes);
    first.send(keep).unwrap();

    // Each sweep asks only once the last is done (iroh-blobs `run_gc`).
    let second: KeepAsk = asked.recv().await.expect("the store sweeps again");
    assert!(
        f.store.has(hash).await.unwrap(),
        "the sweep that asked before the put kept its bytes"
    );
    second.send(kept().await).unwrap();
    let _third = asked.recv().await.expect("the store sweeps again");
    let query = BlobQuery {
        group: films.clone(),
        keep: None,
    };
    let got = get(State(f.clone()), Path(hash), Query(query))
        .await
        .into_response();
    assert_eq!(got.status(), StatusCode::OK, "the next sweep kept them too");
    let body = axum::body::to_bytes(got.into_body(), usize::MAX)
        .await
        .unwrap();
    assert_eq!(body, bytes, "Ana's get answers what she put");
    fs.shutdown().await.ok();
    for node in [ana, ben] {
        node.net().close().await;
    }
}

/// **A holder that refused to tell what it holds is asked again while the fetch runs**, and heard once it tells. Planted:
/// an observe asked once.
#[tokio::test]
async fn a_holder_that_refused_to_tell_is_asked_again_while_the_fetch_runs() {
    let dirs = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
    // Over QUIC: the in-memory wire carries no observe.
    let (ana, ben, films) = ana_and_ben_over_quic([dirs[0].path(), dirs[1].path()]).await;
    let held = ana
        .folders()
        .store
        .add_bytes(vec![7u8; 600_000])
        .temp_tag()
        .await
        .unwrap();
    let hash = held.hash();
    ana.folders().carry(
        hash,
        &films,
        Some(Instant::now() + Duration::from_secs(600)),
    );
    let key = hex::encode(ana.net().id().as_bytes());
    let (told, mut heard) = tokio::sync::mpsc::unbounded_channel();
    let asking = tokio::spawn(ben.folders().clone().told(hash, (0, key), told));
    let first = heard.recv().await;
    assert!(
        matches!(first, Some((0, None))),
        "Ana holds it for no group yet, so refuses: {first:?}"
    );
    ana.folders().ours_in(&films, [hash]).await;
    let again = tokio::time::timeout(Duration::from_secs(10), heard.recv()).await;
    assert!(
        matches!(&again, Ok(Some((0, Some(bits)))) if bits.is_complete()),
        "asked again, Ana tells she holds it whole: {again:?}"
    );
    asking.abort();
    for node in [ana, ben] {
        node.endpoint().close().await;
    }
}

/// The first part of a three-part file and the last chunk's group of 16, as a store keeps it: what a fetch asks first.
fn first_part() -> ChunkRanges {
    ChunkRanges::chunks(0..512) | ChunkRanges::chunks(3 * 512 - 16..3 * 512)
}

/// **A part verified from the group's own holder makes the hash the group's before it is whole.** Planted: the tag set
/// only once whole.
#[tokio::test]
async fn a_part_from_the_group_makes_the_hash_its_own_before_it_is_whole() {
    let dirs = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
    // Over QUIC, so Ana tells what she holds and Ben asks nothing she lacks; the in-memory wire carries no observe.
    let (ana, ben, films) = ana_and_ben_over_quic([dirs[0].path(), dirs[1].path()]).await;
    let bytes: Vec<u8> = (0..3 * 512 * 1024u32)
        .map(|i| i.wrapping_mul(2_654_435_761).to_le_bytes()[3])
        .collect();
    let mem = iroh_blobs::store::mem::MemStore::new();
    let hash = mem.add_bytes(bytes).await.unwrap().hash;
    let bao = mem
        .export_bao(hash, first_part())
        .bao_to_vec()
        .await
        .unwrap();
    let a = ana.folders();
    // Held before it is written: the store's sweep, each second, drops what nothing holds.
    a.carry(
        hash,
        &films,
        Some(Instant::now() + Duration::from_secs(600)),
    );
    a.ours_in(&films, [hash]).await;
    a.store
        .import_bao_bytes(hash, first_part(), bao)
        .await
        .unwrap();
    let key = hex::encode(ana.net().id().as_bytes());
    // Ben's fetch ends once Ana, a seeder holding no more, is quiet SEEDER_QUIET.
    let held = ben.folders().hold(&films, hash, &[key]).await;
    assert!(
        held.is_err(),
        "Ana holds a part of three, so Ben is not whole: {held:?}"
    );
    let got = ben.folders().store.observe(hash).await.unwrap();
    let first = ChunkRanges::chunks(0..512);
    assert!(
        got.ranges.is_superset(&first) && !got.is_complete(),
        "Ben holds the first part alone"
    );
    assert!(
        ben.folders().ours_of(&films, hash).await,
        "and it is films', so he passes it on: {held:?}"
    );
    for node in [ana, ben] {
        node.endpoint().close().await;
    }
}

/// Group fetches wait, playback skips. Plants: `hold`
/// taking no claim, and a playback claim left held on drop.
#[tokio::test]
async fn a_fetch_waits_out_another_of_the_same_hash_for_the_group() {
    let dirs = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
    let (ana, ben, films) = ana_and_ben([dirs[0].path(), dirs[1].path()]).await;
    let b = ben.folders().clone();
    // Whole in Ben's store with no group's tag, as the first fetch's last bytes land before it reads its get's answer.
    let held = b
        .store
        .add_bytes(vec![5u8; 40_000])
        .temp_tag()
        .await
        .unwrap();
    let hash = held.hash();
    let first = b.claim(&(Some(films.clone()), hash)).unwrap();
    let playback = (None, hash);
    let playing = b
        .claim(&playback)
        .expect("playback can fetch the same bytes");
    assert!(b.claim(&playback).is_none(), "duplicate playback skips");
    let task = tokio::spawn(async move {
        let _claim = playing;
        std::future::pending::<()>().await;
    });
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    assert!(b.claim(&playback).is_some(), "aborting releases the hash");
    assert!(
        b.claim(&(Some(films.clone()), hash)).is_none(),
        "group still busy"
    );
    let waiting = b.fetching.receiver_count();
    // Ana holds nothing of it, so the second fetch, asking her, would end unheld.
    let key = hex::encode(ana.net().id().as_bytes());
    let (b2, group) = (b.clone(), films.clone());
    let second = tokio::spawn(async move { b2.hold(&group, hash, &[key]).await });
    while b.fetching.receiver_count() == waiting {
        if second.is_finished() {
            let ended = second.await.unwrap();
            panic!("the second fetch ended while the first held the hash: {ended:?}");
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    b.ours_in(&films, [hash]).await;
    drop(first);
    let ended = second.await.unwrap();
    assert!(
        matches!(ended, Ok(None)),
        "once the first tags it, the second finds it the group's and asks no one: {ended:?}"
    );
    for node in [ana, ben] {
        node.net().close().await;
    }
}

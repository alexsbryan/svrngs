// SPDX-License-Identifier: AGPL-3.0-or-later
//! A lend's answer by hash (APP_FILES §13.4 a, b, f): read, told, placed, served and let go.

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use axum::http::Request;
use iroh_blobs::protocol::ChunkRangesExt as _;

use super::*;
#[allow(
    clippy::duplicate_mod,
    reason = "the one TIMING home; the other unit tests load it too"
)]
#[path = "../tests/common/timing.rs"]
mod timing;
use crate::folder::blob::tests::{in_films, seed_file, signing};
use crate::node::{Node, Wire};
use crate::origin::{Appending, Unconsented};
use crate::{actor_of, Name};

/// The port Ana's film answers at, on the wire.
const PORT: u16 = 9020;
/// The film: two parts, so a range and a proof land in different ones.
const SIZE: usize = 1 << 20;

/// The film as the service answers a request carrying `cookie`: one person's bytes differ from another's at one path,
/// under one strong `ETag`.
fn film(cookie: &str) -> Vec<u8> {
    let salt = cookie.bytes().fold(7u8, |a, b| a.wrapping_mul(31) ^ b);
    (0..SIZE)
        .map(|i| (i as u32).wrapping_mul(2_654_435_761).to_le_bytes()[2] ^ salt)
        .collect()
}

/// Ana's film service at [`PORT`] on `wire`, each range as asked.
fn serve(wire: &Wire, ana: &Node) {
    let mut at = wire.listen(ana.net().id(), PORT);
    tokio::spawn(async move {
        while let Some(conn) = at.recv().await {
            let service =
                hyper::service::service_fn(move |req: hyper::Request<hyper::body::Incoming>| {
                    let header = |n| {
                        req.headers()
                            .get(n)
                            .and_then(|v: &HeaderValue| v.to_str().ok())
                    };
                    let (range, cookie) = (
                        header("range").unwrap_or_default(),
                        header("cookie").unwrap_or_default(),
                    );
                    let bytes = film(cookie);
                    let at = range.strip_prefix("bytes=").and_then(|r| r.split_once('-'));
                    let (from, to) = at.map_or((0, SIZE - 1), |(f, t)| {
                        (f.parse().unwrap(), t.parse().unwrap_or(SIZE - 1))
                    });
                    let answer = hyper::Response::builder()
                        .header("etag", "\"film\"")
                        .header("accept-ranges", "bytes")
                        .header("cache-control", "public");
                    let answer = match range {
                        "" => answer.status(200),
                        _ => answer
                            .status(206)
                            .header("content-range", format!("bytes {from}-{to}/{SIZE}")),
                    };
                    let body = http_body_util::Full::new(Bytes::from(bytes[from..=to].to_vec()));
                    std::future::ready(Ok::<_, std::convert::Infallible>(
                        answer.body(body).unwrap(),
                    ))
                });
            let io = hyper_util::rt::TokioIo::new(conn);
            tokio::spawn(hyper::server::conn::http1::Builder::new().serve_connection(io, service));
        }
    });
}

/// Ana lends `name`, of `kind`, at [`PORT`] to `films`: its label.
fn lends(ana: &Node, films: &str, (name, kind): (&str, &str)) -> Label {
    let at = crate::lend::lends_dir(ana.rail().root());
    std::fs::create_dir_all(&at).unwrap();
    let lent = serde_json::json!({ "port": PORT, "kind": kind, "limit": 3, "groups": [films] });
    std::fs::write(
        at.join(format!("{name}.json")),
        crate::node::approving(&lent),
    )
    .unwrap();
    Label::of(ana.net().id().as_bytes(), name)
}

/// Ana lending her film to Ben, in `films`, on one wire: the wire, the two, the group, the film's label, and the dirs.
struct Lent {
    wire: Wire,
    ana: Node,
    ben: Node,
    films: String,
    label: Label,
    _dirs: [tempfile::TempDir; 2],
}

async fn lent() -> Lent {
    let (wire, dirs) = (
        Wire::default(),
        [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()],
    );
    let mut nodes = Vec::new();
    for (n, dir) in [(1, dirs[0].path()), (2, dirs[1].path())] {
        let node = Node::on_wire(&wire, dir.to_path_buf(), signing(n), seed_file);
        nodes.push(node.await.expect("a node starts"));
    }
    let (ana, ben, films) = in_films(nodes).await;
    serve(&wire, &ana);
    let label = lends(&ana, &films, ("film", "app"));
    Lent {
        wire,
        ana,
        ben,
        films,
        label,
        _dirs: dirs,
    }
}

impl Lent {
    /// Ben's player asks `label` for `range` with `cookie`, at its origin on his computer: the status and the bytes.
    async fn play(&self, label: &Label, range: &str, cookie: &str) -> (u16, Vec<u8>) {
        let asked = Request::get("/film.mkv")
            .header("range", range)
            .header("cookie", cookie);
        let asked = asked.body(Body::empty()).unwrap();
        let app = (label.clone(), Appending::Denied(Unconsented::NoIntent));
        let answer =
            crate::origin::reach(&self.ben.asking, label.clone(), app.0, app.1, asked).await;
        let answer = answer.unwrap_or_else(|r| r);
        let status = answer.status().as_u16();
        (
            status,
            axum::body::to_bytes(answer.into_body(), usize::MAX)
                .await
                .unwrap()
                .to_vec(),
        )
    }

    /// The hashes Ana's door has read, once each person's open asked it.
    async fn read(&self, n: usize) -> Vec<Hash> {
        let read = || {
            self.ana
                .folders()
                .answers
                .borrow()
                .read
                .iter()
                .map(|(_, r)| r.found.0)
                .collect::<Vec<_>>()
        };
        let read = || std::future::ready(Some(read()).filter(|r| r.len() >= n).ok_or("not yet"));
        timing::until("Ana's door reads each person's answer whole", read).await
    }

    /// Ben's film placed: his first open reads from the door, his second from his own store. Its hash.
    async fn placed(&self) -> Hash {
        let (status, first) = self.play(&self.label, "bytes=0-1023", "who=a").await;
        assert_eq!(
            (status, &first[..]),
            (206, &film("who=a")[..1024]),
            "the first open is carried from the door"
        );
        let hash = self.read(1).await[0];
        let (status, second) = self.play(&self.label, "bytes=600000-600999", "who=a").await;
        assert_eq!(
            (status, &second[..]),
            (206, &film("who=a")[600_000..601_000]),
            "the second, from Ben's store"
        );
        assert!(
            self.ben.host().placements.borrow().contains_key(&hash),
            "Ben holds the film under a placement"
        );
        hash
    }

    /// Ana's computer as Ben's contact.
    fn ana_at(&self) -> Contact {
        self.ben
            .host()
            .contact(&hex::encode(self.ana.net().id().as_bytes()))
            .expect("Ana is in films")
    }

    /// Ben's lend tags.
    async fn tags(&self) -> Vec<Hash> {
        self.ben
            .folders()
            .tagged(LEND)
            .await
            .iter()
            .map(|t| t.hash)
            .collect()
    }
}

/// **A get of a lend's hash asks one part at most, the last chunk besides** (B16). Red: `one_part` true.
#[test]
fn a_lend_s_get_asks_one_part_at_most() {
    let part = u64::from(BLOBS_RECEIVE_WINDOW) / 1024;
    assert!(one_part(&ChunkRanges::chunks(0..part)));
    assert!(one_part(
        &(ChunkRanges::chunks(part..2 * part) | ChunkRanges::last_chunk())
    ));
    assert!(
        !one_part(&ChunkRanges::chunks(0..part + 1)),
        "past one part"
    );
    assert!(!one_part(&ChunkRanges::chunks(0..)), "the whole blob");
}

/// **A holder whose path is not direct rests 5 s, doubling to 300 s** (§13.4 f). Red: a wait that never grows.
#[test]
fn a_holder_not_direct_rests_five_seconds_doubling_to_three_hundred() {
    let waits: Vec<u64> = std::iter::successors(Some(rested(None)), |w| Some(rested(Some(*w))))
        .take(8)
        .map(|w| w.as_secs())
        .collect();
    assert_eq!(waits, [5, 10, 20, 40, 80, 160, 300, 300]);
}

/// **A player's range is read as it asked it**, one past the end unsatisfiable, several the whole.
#[test]
fn a_range_is_read_as_the_player_asked_it() {
    let at = |r: &str| ranged(Some(&HeaderValue::from_str(r).unwrap()), 100);
    assert_eq!(ranged(None, 100), Some((0, 100, false)));
    assert_eq!(at("bytes=10-19"), Some((10, 20, true)));
    assert_eq!(at("bytes=90-"), Some((90, 100, true)));
    assert_eq!(at("bytes=-5"), Some((95, 100, true)));
    assert_eq!(at("bytes=10-1000"), Some((10, 100, true)));
    assert_eq!(at("bytes=100-"), None);
    assert_eq!(at("bytes=0-1,5-9"), Some((0, 100, false)));
}

/// **An answer is named by its shape alone, never its app** (B8). Red: a weak `ETag` named.
#[test]
fn an_answer_is_named_by_its_shape_alone() {
    use crate::door::named::shape;
    let head = |pairs: &[(&'static str, &'static str)]| {
        let mut h = HeaderMap::new();
        for (n, v) in [("accept-ranges", "bytes"), ("content-length", "1048576")]
            .iter()
            .chain(pairs)
        {
            h.insert(*n, HeaderValue::from_static(v));
        }
        h
    };
    let size = |pairs: &[(&'static str, &'static str)]| {
        shape(StatusCode::OK, &head(pairs), 0).map(|(s, _)| s)
    };
    let date = "Wed, 09 Dec 2026 10:00:00 GMT";
    assert_eq!(size(&[("etag", "\"a\"")]), Ok(1 << 20), "a strong ETag");
    assert!(size(&[("etag", "W/\"a\"")]).is_err(), "a weak ETag alone");
    assert_eq!(size(&[("cache-control", "public, immutable")]), Ok(1 << 20));
    assert_eq!(
        size(&[
            ("last-modified", "Wed, 09 Dec 2026 09:59:59 GMT"),
            ("date", date)
        ]),
        Ok(1 << 20)
    );
    assert!(
        size(&[("last-modified", date), ("date", date)]).is_err(),
        "within a second of its Date"
    );
    assert!(
        size(&[("etag", "\"a\""), ("set-cookie", "s=1")]).is_err(),
        "setting a cookie"
    );
    assert!(
        size(&[("etag", "\"a\""), ("content-length", "1000")]).is_err(),
        "under one part"
    );
    let ranged = head(&[("etag", "\"a\""), ("content-range", "bytes 0-9/1048576")]);
    let full = shape(StatusCode::PARTIAL_CONTENT, &ranged, 0).map(|(s, _)| s);
    assert_eq!(full, Ok(1 << 20), "a 206's full length");
}

/// **A hash is told a person only from their own answer's bytes** (B20). Red: a read reused across requests.
#[tokio::test]
async fn a_hash_is_told_a_person_only_from_their_own_answer() {
    let at = lent().await;
    let first = at.placed().await;
    let (status, theirs) = at.play(&at.label, "bytes=0-1023", "who=bb").await;
    assert_eq!(
        (status, &theirs[..]),
        (206, &film("who=bb")[..1024]),
        "another's first open, carried, never a's"
    );
    let read = at.read(2).await;
    let (status, again) = at.play(&at.label, "bytes=600000-600999", "who=bb").await;
    assert_eq!(
        (status, &again[..]),
        (206, &film("who=bb")[600_000..601_000]),
        "and from Ben's store, its own"
    );
    assert!(
        read.contains(&first) && read.len() == 2 && read[0] != read[1],
        "two answers, two hashes: {read:?}"
    );
}

/// **A lend's hash rides no group arm, and its source serves a part only as its door would** (B22, B23, B16). Red:
/// `admits` true.
#[tokio::test]
async fn a_lend_s_hash_rides_no_group_arm_and_its_source_serves_only_as_its_door_would() {
    let at = lent().await;
    let hash = at.placed().await;
    let (ana, ben) = (at.ana.folders(), at.ben.folders());
    let ben_key = hex::encode(at.ben.net().id().as_bytes());
    at.ben.host().on_list.send_modify(BTreeMap::clear);
    let last = GetRequest::blob_ranges(hash, ChunkRanges::last_chunk());
    assert!(
        ana.fetch(&ben_key, last).await.is_err(),
        "Ben, with no list read, serves a lend's hash by no group arm (B22)"
    );
    let held = ben.held(hash, &at.films, Instant::now());
    assert_eq!(
        held,
        super::super::blob::Holds::NeverHeld,
        "ASKED never reads a placement (B19)"
    );
    let ana_key = hex::encode(at.ana.net().id().as_bytes());
    let part = |p: u64| GetRequest::blob_ranges(hash, ChunkRanges::chunks(p * 512..(p + 1) * 512));
    assert!(
        ben.fetch(&ana_key, part(0)).await.is_ok(),
        "Ana serves Ben a part her door lets him in to"
    );
    let whole = GetRequest::blob_ranges(hash, ChunkRanges::chunks(0..));
    assert!(
        ben.fetch(&ana_key, whole).await.is_err(),
        "never the whole at once (B16)"
    );
    std::fs::remove_file(crate::lend::lends_dir(at.ana.rail().root()).join("film.json")).unwrap();
    assert!(
        ben.fetch(&ana_key, part(1)).await.is_err(),
        "and none once she stopped lending it (B23)"
    );
}

/// **A second lender's claim on a held hash is never placed** (B19). Red: placements keyed by lend.
#[tokio::test]
async fn a_second_lend_s_claim_on_a_held_hash_is_read_from_its_door() {
    let at = lent().await;
    let hash = at.placed().await;
    let other = Label::of(at.ana.net().id().as_bytes(), "other");
    let asked = (&at.ana_at(), &other, None, Vec::new());
    let claimed = at
        .ben
        .folders()
        .played(asked, (hash, SIZE as u64), (None, HeaderMap::new()))
        .await;
    assert!(
        claimed.is_none(),
        "another lend's claim of a held hash is read from its door"
    );
    let placed: Vec<Label> = at
        .ben
        .host()
        .placements
        .borrow()
        .values()
        .map(|l| l.lend.clone())
        .collect();
    assert_eq!(placed, [at.label.clone()], "one placement, the first");
}

/// **A hash held for a group is never placed for a lend**, though its person plays it (B19). Red: no check of the
/// group's tag.
#[tokio::test]
async fn a_hash_held_for_a_group_is_never_placed_for_a_lend() {
    let at = lent().await;
    at.play(&at.label, "bytes=0-1023", "who=a").await;
    let hash = at.read(1).await[0];
    let ben = at.ben.folders();
    let had = ben.store.add_bytes(film("who=a")).temp_tag().await.unwrap();
    ben.store
        .tags()
        .set(format!("ours/{}/{hash}", at.films), had.hash())
        .await
        .unwrap();
    let (status, played) = at.play(&at.label, "bytes=600000-600999", "who=a").await;
    assert_eq!(
        (status, &played[..]),
        (206, &film("who=a")[600_000..601_000]),
        "Ben plays it from his store"
    );
    assert!(
        at.ben.host().placements.borrow().is_empty(),
        "and never places it for the lend"
    );
    assert!(at.tags().await.is_empty(), "nor tags it so");
}

/// **A placement ends with its lender's list, and its tag and bytes at the next sweep** (B1, B3). Red: `listed`
/// keeping it; the tag kept past it.
#[tokio::test]
async fn a_placement_ends_with_its_lender_s_list_and_its_bytes_at_the_next_sweep() {
    let at = lent().await;
    let hash = at.placed().await;
    assert_eq!(at.tags().await, [hash], "the placement's tag");
    std::fs::remove_file(crate::lend::lends_dir(at.ana.rail().root()).join("film.json")).unwrap();
    let groups = at.ben.host().rail.standings().unwrap();
    at.ben.host().asked_lends(&groups, None).await;
    assert!(
        at.ben.host().placements.borrow().is_empty(),
        "Ana's list without the film ends Ben's placement (B1)"
    );
    let store = &at.ben.folders().store;
    let gone = || async {
        let held = store.observe(hash).await.unwrap().ranges;
        (held.is_empty() && at.tags().await.is_empty())
            .then_some(())
            .ok_or(format!("{held:?}"))
    };
    timing::until(
        "the sweep takes the film's tag and bytes from Ben's store (B3)",
        gone,
    )
    .await;
}

/// **A placement ends 24 h after its reader last read it from the door** (§13.4 b). Red: `until` unread.
#[tokio::test]
async fn a_placement_ends_a_day_after_it_was_last_read() {
    let at = lent().await;
    at.placed().await;
    at.ben
        .folders()
        .ended(Instant::now() + HOLD - Duration::from_secs(60))
        .await;
    assert_eq!(
        at.ben.host().placements.borrow().len(),
        1,
        "read within the day, kept"
    );
    at.ben
        .folders()
        .ended(Instant::now() + HOLD + Duration::from_secs(1))
        .await;
    assert!(
        at.ben.host().placements.borrow().is_empty(),
        "unread a day, ended"
    );
}

/// **A placement comes back from its tag at start** (§13.4 b). Red: none rebuilt.
#[tokio::test]
async fn a_placement_comes_back_from_its_tag() {
    let at = lent().await;
    let hash = at.placed().await;
    at.ben.host().placements.send_modify(BTreeMap::clear);
    at.ben.folders().placed_again().await;
    let placed = at
        .ben
        .host()
        .placements
        .borrow()
        .get(&hash)
        .map(|l| l.lend.clone());
    assert_eq!(placed, Some(at.label.clone()), "placed again from its tag");
}

/// **A reader asks a part only over a direct path, and a holder without one rests** (B4). Red: `part` asked over
/// any path.
#[tokio::test]
async fn a_reader_asks_a_part_only_over_a_direct_path() {
    let at = lent().await;
    at.placed().await;
    at.wire.relay_only(at.ana.net().id());
    let ben = at.ben.folders();
    assert!(
        ben.part(
            &at.ana_at(),
            Hash::new(b"a film Ben holds none of"),
            0..1024
        )
        .await
        .is_none(),
        "no part fetched over the relay"
    );
    assert!(!ben.takes_hash(&at.ana_at()).await, "nor a hash asked");
    let rests = ben
        .resting
        .borrow()
        .values()
        .map(|(_, w)| *w)
        .collect::<Vec<_>>();
    assert_eq!(
        rests,
        [Duration::from_secs(5)],
        "Ana rests 5 s before she is dialled afresh"
    );
}

/// **The same answer is named under lends of any kind** (B8). Red: a kind's terms read in `shape`.
#[tokio::test]
async fn the_same_answer_is_named_under_lends_of_any_kind() {
    let at = lent().await;
    let show = lends(&at.ana, &at.films, ("show", "jellyfin"));
    for (n, label) in [&at.label, &show].into_iter().enumerate() {
        let (status, _) = at.play(label, "bytes=0-1023", "who=a").await;
        assert_eq!(status, 206);
        at.read(n + 1).await;
    }
}

/// Cy's computer, let in to `films` by Ana, on the same wire, each of the three having run a round.
async fn cy(at: &Lent) -> (Node, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let cy = Node::on_wire(&at.wire, dir.path().to_path_buf(), signing(3), seed_file)
        .await
        .unwrap();
    let ana = Name::parse("ana").unwrap();
    let seed = crate::seed::Seed::from_parts(
        Name::parse("films").unwrap(),
        ana,
        signing(1).verifying_key(),
        [9; 16],
    );
    cy.rail().set_seed(&at.films, &seed.roster()).unwrap();
    std::fs::write(
        cy.rail().group_dir(&at.films).unwrap().join("seed.json"),
        seed.to_text(),
    )
    .unwrap();
    let rail = at.ana.rail();
    svrngs_core::tests_support::let_in(
        (&at.films, &actor_of(&signing(1))),
        (&signing(3), "cy", svrngs_core::Device::Computer),
        |mint| {
            rail.commit(&at.films, mint).unwrap().unwrap().lines()[0]
                .id
                .clone()
        },
        |redeem| drop(rail.commit(&at.films, redeem).unwrap().unwrap()),
    );
    for node in [&cy, &at.ana, &at.ben, &cy] {
        timing::until("a round", || async { Ok::<_, String>(node.round().await) }).await;
    }
    (cy, dir)
}

/// **A holder passes a lend's part only by the record check, each get checked** (B2, B7, B17). Red: no group or
/// age check.
#[tokio::test]
async fn a_holder_passes_a_lend_s_part_only_by_the_record_check() {
    let at = lent().await;
    let hash = at.placed().await;
    let (cy, _dir) = cy(&at).await;
    at.ben
        .host()
        .asked_lends(&at.ben.host().rail.standings().unwrap(), None)
        .await;
    let ben = hex::encode(at.ben.net().id().as_bytes());
    let part = || GetRequest::blob_ranges(hash, ChunkRanges::chunks(512..1024));
    assert!(
        cy.folders().fetch(&ben, part()).await.is_ok(),
        "Ben passes Cy, in films, a part he holds"
    );
    let listed = |change: &dyn Fn(&mut OnList)| {
        at.ben
            .host()
            .on_list
            .send_modify(|m| m.values_mut().for_each(change));
    };
    listed(&|l| {
        if let OnList::Listed { groups, .. } = l {
            *groups = vec!["elsewhere".into()]
        }
    });
    assert!(
        cy.folders().fetch(&ben, part()).await.is_err(),
        "not when the lend goes not through films (B2)"
    );
    let films = at.films.clone();
    listed(&|l| {
        if let OnList::Listed {
            groups, asked_at, ..
        } = l
        {
            (*groups, *asked_at) = (
                vec![films.clone()],
                Instant::now() - Duration::from_secs(61),
            );
        }
    });
    assert!(
        cy.folders().fetch(&ben, part()).await.is_err(),
        "nor 61 s after its list was asked, at the next get (B7, B17)"
    );
}

/// **A lend's list read is a closed set: no answer keeps the last on_list and the bytes, left out ends it** (g 4). Red:
/// no answer taken as left out.
#[tokio::test]
async fn a_list_with_no_answer_keeps_a_placement_and_one_without_it_ends_it() {
    let at = lent().await;
    let hash = at.placed().await;
    let ana = hex::encode(at.ana.net().id().as_bytes());
    let host = at.ben.host();
    let listed = OnList::Listed {
        groups: vec![at.films.clone()],
        since: None,
        asked_at: Instant::now(),
    };
    host.on_list
        .send_modify(|m| _ = m.insert(hash, listed.clone()));
    host.listed(&ana, None, Instant::now());
    assert!(
        host.placements.borrow().contains_key(&hash),
        "no answer keeps the placement"
    );
    assert_eq!(
        host.on_list.borrow().get(&hash),
        Some(&listed),
        "and the on_list it had, to lapse in 60 s"
    );
    host.listed(&ana, Some(&[]), Instant::now());
    assert!(
        host.placements.borrow().is_empty(),
        "a list without the lend ends it"
    );
}

/// **A lend's seeders are named only among those told it through the same group, computers all** (B18, B14). Red:
/// seeders named across groups.
#[tokio::test]
async fn seeders_are_named_only_through_the_same_group() {
    let at = lent().await;
    let hash = at.placed().await;
    let (_cy, _dir) = cy(&at).await;
    let ana = at.ana.folders();
    let (ben, cy) = (actor_of(&signing(2)), actor_of(&signing(3)));
    ana.seeders(hash, (&ben, "elsewhere"));
    let named = ana.seeders(hash, (&cy, &at.films));
    assert!(
        named.is_empty(),
        "Ben, told it through another group, carries for no one in films: {named:?}"
    );
    ana.seeders(hash, (&ben, &at.films));
    assert_eq!(
        ana.seeders(hash, (&cy, &at.films)),
        [ben.clone()],
        "told it through films, Ben carries for Cy"
    );
}

/// **A reader's computer fetches the whole answer to the end, whatever the player asks** (B21). Red: no fetch to
/// the end.
#[tokio::test]
async fn a_reader_fetches_the_whole_answer_to_the_end() {
    let at = lent().await;
    let hash = at.placed().await;
    let store = &at.ben.folders().store;
    let whole = || async {
        store
            .observe(hash)
            .await
            .unwrap()
            .is_complete()
            .then_some(())
            .ok_or("not yet")
    };
    timing::until(
        "Ben holds the whole film, though his player asked two ranges",
        whole,
    )
    .await;
}

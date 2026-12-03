// SPDX-License-Identifier: AGPL-3.0-or-later
//! The round's exchange and its peer route with the member asked in this
//! process (docs/CHECKS.md, harness 4): the peer's own `ring_routes`
//! router, asked by `oneshot` through [`InProcess`] with the asker's
//! `Dialer` inserted as the acceptor inserts it, its body limit and
//! standing check as served. No endpoint, no socket, no clock. That a
//! request rides QUIC at all stays iroh/tests.rs's.

use super::*;
use crate::iroh::tests::InProcess;
use crate::iroh::{Contact, Fetch};

/// A member answering as one router, and the contact it is asked by.
struct Member {
    asked: InProcess,
    contact: Contact,
}

impl Member {
    /// `router`, asked by `asker`.
    fn of(router: axum::Router, asker: &SigningKey) -> Self {
        let mut asked = InProcess::asked_by(asker);
        let contact = asked.serving(0xEE, router);
        Self { asked, contact }
    }

    fn to(&self) -> To<'_> {
        (&self.asked, &self.contact)
    }
}

/// `rail`'s ring routes, as the node serves them, asked by a dialer
/// holding `asker`: the route answers only a dialer its roster names.
fn serve(rail: Arc<RingRail>, asker: &SigningKey) -> Member {
    Member::of(ring_router(rail), asker)
}

/// One raw exchange call: the status, and the answer when it is a 200.
async fn sync_raw(member: &Member, body: &RingSyncRequest) -> (u16, Option<RingSyncResponse>) {
    let posted = crate::iroh::posted(SYNC_ROUTE, serde_json::to_vec(body).unwrap());
    let answer = Fetch::fetch(&member.asked, &member.contact, posted)
        .await
        .unwrap();
    let status = answer.status().as_u16();
    let read = (status == 200).then(|| serde_json::from_slice(answer.body()).unwrap());
    (status, read)
}

/// A route answering `answer` to every exchange, asked by any dialer.
fn stand_in(
    answer: impl Fn(RingSyncRequest) -> axum::response::Response + Clone + Send + Sync + 'static,
) -> Member {
    let app = axum::Router::new().route(
        SYNC_ROUTE,
        axum::routing::post(move |body: axum::body::Bytes| {
            let answer = answer.clone();
            async move { answer(serde_json::from_slice(&body).unwrap()) }
        }),
    );
    Member::of(app, &SigningKey::from_bytes(&[1u8; 32]))
}

/// **The gate the ceiling measured.** A 10,000-op journal, past the
/// one-exchange ceiling, converges onto a peer that has never seen this
/// ring, through the real route and the real loop.
#[tokio::test]
async fn a_journal_past_the_one_exchange_ceiling_converges_onto_a_fresh_peer() {
    const N: usize = 10_000;
    let key = SigningKey::from_bytes(&[1u8; 32]);
    let (sender_dir, peer_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (rail, journal) = node(sender_dir.path(), &key, N);
    let (peer_rail, peer_journal) = node(peer_dir.path(), &key, 0);

    let served = serve(peer_rail, &key);
    let out = exchange(served.to(), rail.as_ref(), NS).await;

    assert!(out.stop.is_none(), "the exchange failed: {:?}", out.stop);
    assert_eq!(out.pushed, N, "every op landed on the peer");
    assert_eq!(out.pulled, 0, "a peer holding nothing has nothing to give");
    let admitted = peer_journal
        .admit(&solo_roster(&key), &Ed25519Verifier)
        .unwrap();
    assert_eq!(svrngs_core::tests_support::wire_ops(&admitted).len(), N);
    assert!(admitted.is_complete(), "gaps: {:?}", admitted.gaps());
    assert_eq!(
        peer_journal.digest(&crate::Ed25519Verifier).unwrap(),
        journal.digest(&crate::Ed25519Verifier).unwrap(),
        "two nodes, one claim"
    );
}

/// **A seal another member signs retires nothing here, and every act under
/// it still counts** (arch-seal (c); svrn-docs A_RECORD_FOR_YEARS §6 q2).
/// Bo, a member, writes three records and then a seal; Ana's computer
/// pulls the seal and keeps all four lines, the seal held as an act that
/// does nothing.
#[tokio::test]
async fn a_seal_another_member_signs_retires_nothing_here() {
    let (ana, bo) = (
        SigningKey::from_bytes(&[1u8; 32]),
        SigningKey::from_bytes(&[2u8; 32]),
    );
    let mut seed = solo_roster(&ana);
    seed.members
        .insert(Person::parse("bo").unwrap(), vec![actor_of(&bo)]);
    let (mine, theirs) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let duo = |dir: &std::path::Path, key: &SigningKey| {
        let rail = Arc::new(RingRail::new(dir, Arc::new(key.clone())));
        rail.set_seed(NS, &seed).unwrap();
        assert_eq!(rail.ingest_all(NS, &ops_in(NS, &bo, 3)).unwrap(), 3);
        (rail.clone(), Journal(rail))
    };
    let (rail, journal) = duo(mine.path(), &ana);
    let (peer_rail, peer_journal) = duo(theirs.path(), &bo);
    peer_journal
        .ingest(&next_in(&peer_journal, &bo, RailAct::Seal))
        .unwrap();

    let served = serve(peer_rail, &ana);
    let out = exchange(served.to(), rail.as_ref(), NS).await;

    assert!(out.stop.is_none(), "the exchange failed: {:?}", out.stop);
    assert_eq!(out.pulled, 1, "one op came over, and it was the seal");
    let held = journal.read().unwrap().0;
    assert_eq!(held.len(), 4, "the seal retired nothing: {held:?}");
    let admitted = journal.admit(&seed, &Ed25519Verifier).unwrap();
    assert!(admitted.is_complete(), "gaps: {:?}", admitted.gaps());
    let ops = svrngs_core::tests_support::wire_ops(&admitted);
    assert_eq!(ops.len(), 4, "the seal is held as an act: {ops:?}");
    assert_eq!(
        ops.iter().filter(|o| o.applies()).count(),
        3,
        "every record under it still counts"
    );
    assert_eq!(
        journal.digest(&crate::Ed25519Verifier).unwrap(),
        peer_journal.digest(&crate::Ed25519Verifier).unwrap(),
        "two nodes, one claim"
    );
}

/// The control for the seal test above: the identical exchange with an
/// ordinary act pulls the same one op and deletes nothing.
#[tokio::test]
async fn an_ordinary_op_arriving_prunes_nothing() {
    let key = SigningKey::from_bytes(&[1u8; 32]);
    let (mine, theirs) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (rail, journal) = node(mine.path(), &key, 3);
    let (peer_rail, peer_journal) = node(theirs.path(), &key, 3);
    peer_journal
        .ingest(&next_in(
            &peer_journal,
            &key,
            RailAct::Record {
                payload: body_of_size(FIXTURE_BODY_BYTES),
            },
        ))
        .unwrap();

    let served = serve(peer_rail, &key);
    let out = exchange(served.to(), rail.as_ref(), NS).await;
    assert_eq!(out.pulled, 1);
    assert_eq!(journal.read().unwrap().0.len(), 4, "nothing was retired");
}

/// The route's own limit: an unbudgeted push of 8,000 ops is served, 10,000
/// is refused 413, and the budgeted chunk of those 10,000 is served.
#[tokio::test]
async fn the_budgeted_chunk_is_served_where_the_whole_journal_is_refused() {
    let key = SigningKey::from_bytes(&[1u8; 32]);
    for (n, want) in [(8_000usize, 200u16), (10_000, 413)] {
        let (s, r) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (_rail, journal) = node(s.path(), &key, n);
        let (peer, _) = node(r.path(), &key, 0);
        let push = RingSyncRequest {
            namespace: NS.to_string(),
            digest: journal.digest(&crate::Ed25519Verifier).unwrap(),
            ops: journal
                .ops_missing_from(&crate::Ed25519Verifier, &Digest::default())
                .unwrap(),
        };
        let (status, _) = sync_raw(&serve(peer, &key), &push).await;
        assert_eq!(status, want, "{n} unbudgeted ops");
    }
    let (s, r) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (_rail, journal) = node(s.path(), &key, 10_000);
    let (peer, _) = node(r.path(), &key, 0);
    let (ops, more) = journal
        .ops_missing_from_within(
            &crate::Ed25519Verifier,
            &Digest::default(),
            RING_SYNC_OPS_BUDGET_BYTES,
        )
        .unwrap();
    assert!(more, "the control: 10,000 ops must not fit one chunk");
    let push = RingSyncRequest {
        namespace: NS.to_string(),
        digest: journal.digest(&crate::Ed25519Verifier).unwrap(),
        ops,
    };
    let (status, _) = sync_raw(&serve(peer, &key), &push).await;
    assert_eq!(status, 200, "the budgeted chunk is served");
}

/// The pull direction is budgeted too, and converges by repeating: every
/// answer fits the limit, and each carries ops the puller lacked.
#[tokio::test]
async fn the_pull_direction_is_budgeted_and_converges_by_repeating() {
    const N: usize = 10_000;
    let key = SigningKey::from_bytes(&[1u8; 32]);
    let (h, f) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (holder, journal) = node(h.path(), &key, N);
    let (_fresh, fresh_journal) = node(f.path(), &key, 0);
    let served = serve(holder, &key);
    let mut rounds = 0usize;
    loop {
        let ask = RingSyncRequest {
            namespace: NS.to_string(),
            digest: fresh_journal.digest(&crate::Ed25519Verifier).unwrap(),
            ops: Vec::new(),
        };
        let (status, body) = sync_raw(&served, &ask).await;
        assert_eq!(status, 200);
        let body = body.unwrap();
        let bytes = serde_json::to_vec(&body).unwrap().len();
        assert!(
            bytes <= MAX_REQUEST_BODY_BYTES,
            "round {rounds}: {bytes} B — the pull direction is unbounded again"
        );
        if body.ops.is_empty() {
            break;
        }
        assert!(
            fresh_journal.ingest_all(&body.ops).unwrap() > 0,
            "round {rounds} carried ops the puller already held — the spin"
        );
        rounds += 1;
        assert!(rounds < 64, "the pull did not converge in 64 rounds");
    }
    assert!(
        rounds > 1,
        "the control: {N} ops must take more than one pull"
    );
    let admitted = fresh_journal
        .admit(&solo_roster(&key), &Ed25519Verifier)
        .unwrap();
    assert_eq!(svrngs_core::tests_support::wire_ops(&admitted).len(), N);
    assert!(admitted.is_complete(), "gaps: {:?}", admitted.gaps());
    assert_eq!(
        fresh_journal.digest(&crate::Ed25519Verifier).unwrap(),
        journal.digest(&crate::Ed25519Verifier).unwrap()
    );
}

/// A real pull is not discarded by a later failure: call 1's ops are on
/// disk and counted although call 2 is refused.
#[tokio::test]
async fn a_second_call_that_fails_still_reports_what_the_first_call_pulled() {
    let gift = ops_in(NS, &SigningKey::from_bytes(&[9u8; 32]), 5);
    let stood = stand_in(move |req| {
        if !req.ops.is_empty() {
            return axum::http::StatusCode::PAYLOAD_TOO_LARGE.into_response();
        }
        axum::Json(RingSyncResponse {
            namespace: req.namespace,
            digest: Digest::default(),
            ops: gift.clone(),
            ingested: 0,
        })
        .into_response()
    });
    let dir = tempfile::tempdir().unwrap();
    let (rail, journal) = node(dir.path(), &SigningKey::from_bytes(&[1u8; 32]), 3);

    let out = exchange(stood.to(), rail.as_ref(), NS).await;
    assert!(
        matches!(out.stop, Some(ExchangeStop::Refused { .. })),
        "a 413 is a refusal: {:?}",
        out.stop
    );
    assert_eq!(out.pulled, 5, "call 1's five ops are counted");
    assert_eq!(journal.read().unwrap().0.len(), 8, "3 held + 5 pulled");
}

/// 403 and 413 are answers, not unreachability; a member no path reaches
/// is Failed. (That a dial to a dead address is no answer at all is
/// iroh/tests.rs's, over QUIC; here, what the exchange makes of none.)
#[tokio::test]
async fn a_peer_that_answers_403_or_413_is_refused_rather_than_unreachable() {
    let dir = tempfile::tempdir().unwrap();
    let (rail, _journal) = node(dir.path(), &SigningKey::from_bytes(&[1u8; 32]), 3);
    for code in [403u16, 413] {
        let stood = stand_in(move |_| {
            axum::http::StatusCode::from_u16(code)
                .unwrap()
                .into_response()
        });
        let out = exchange(stood.to(), rail.as_ref(), NS).await;
        match out.stop {
            Some(ExchangeStop::Refused { sent_bytes, status }) => {
                assert_eq!(status, code, "the status picks the sentence");
                assert!(
                    sent_bytes > 0,
                    "the refused size is what makes it actionable"
                );
            }
            other => panic!("{code}: expected Refused, got {other:?}"),
        }
    }
    let nobody = InProcess::asked_by(&SigningKey::from_bytes(&[9u8; 32]));
    let dead = crate::iroh::tests::bare(crate::iroh::SecretKey::from_bytes(&[8; 32]).public());
    let out = exchange((&nobody, &dead), rail.as_ref(), NS).await;
    assert!(
        matches!(out.stop, Some(ExchangeStop::Unreached(_))),
        "an unreachable member is not a refusal: {:?}",
        out.stop
    );
}

/// A peer that answers but never ingests cannot make the loop spin: the
/// stall check sees an unmoved digest and hands the round back.
#[tokio::test]
async fn a_peer_whose_digest_never_moves_stops_the_loop_instead_of_spinning() {
    let hits = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counter = hits.clone();
    let stood = stand_in(move |req| {
        counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        axum::Json(RingSyncResponse {
            namespace: req.namespace,
            digest: Digest::default(),
            ops: Vec::new(),
            ingested: 0,
        })
        .into_response()
    });
    let dir = tempfile::tempdir().unwrap();
    let (rail, _journal) = node(dir.path(), &SigningKey::from_bytes(&[1u8; 32]), 3);

    let out = exchange(stood.to(), rail.as_ref(), NS).await;
    assert!(out.stop.is_none());
    assert_eq!((out.pulled, out.pushed), (0, 0));
    let calls = hits.load(std::sync::atomic::Ordering::SeqCst);
    assert!(
        calls <= 4,
        "the stall check must stop after the second chunk, not run all \
         {MAX_CHUNKS_PER_EXCHANGE} — {calls} calls"
    );
}

/// `router`, each request counted in `posts`, an ask (ring_sync.rs `same`)
/// as a post, and `between` run before each with how many came before it:
/// a write on the peer between two requests.
fn counted(
    router: axum::Router,
    posts: Arc<std::sync::atomic::AtomicUsize>,
    between: impl Fn(usize) + Clone + Send + Sync + 'static,
) -> axum::Router {
    router.layer(axum::middleware::from_fn(
        move |req: axum::extract::Request, next: axum::middleware::Next| {
            between(posts.fetch_add(1, std::sync::atomic::Ordering::SeqCst));
            next.run(req)
        },
    ))
}

/// **A peer in step is asked once, and a write reaches it in two posts**
/// (svrn-docs group-scale/RECHECK_TIER1.md §3): in step, the ask before the
/// first post is answered "same" (ring_sync.rs `same`); after a write, the
/// ask is answered no, then the empty post, then the push, whose answer
/// settles it. Before, a third post asked again what the push's answer had
/// said.
#[tokio::test]
async fn a_write_reaches_a_peer_in_step_in_two_posts() {
    let key = SigningKey::from_bytes(&[1u8; 32]);
    let (mine, theirs) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (rail, journal) = node(mine.path(), &key, 3);
    let (peer_rail, _) = node(theirs.path(), &key, 3);
    let posts = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let served = Member::of(counted(ring_router(peer_rail), posts.clone(), |_| {}), &key);
    let take = || posts.swap(0, std::sync::atomic::Ordering::SeqCst);

    let out = exchange(served.to(), rail.as_ref(), NS).await;
    assert_eq!(
        (out.pulled, out.pushed, take()),
        (0, 0, 1),
        "in step: {out:?}"
    );
    let written = next_in(
        &journal,
        &key,
        RailAct::Record {
            payload: body_of_size(64),
        },
    );
    assert!(journal.ingest(&written).unwrap());
    let out = exchange(served.to(), rail.as_ref(), NS).await;
    assert!(out.stop.is_none(), "{out:?}");
    assert_eq!(
        (out.pulled, out.pushed, take()),
        (0, 1, 3),
        "one write pushed: {out:?}"
    );
}

/// **No answer's acts are dropped** (RECHECK_TIER1.md §3; ADVERSARIAL_TIER1
/// 4.1): a peer answering the push as `ring_routes.rs` `told_cut` does, with
/// the asker's own digest and an act it lacks, leaves the writer holding
/// that act; judged on the answer's digest alone, the exchange would end
/// there without it.
#[tokio::test]
async fn an_act_the_push_s_answer_carries_is_taken() {
    let gift = ops_in(NS, &SigningKey::from_bytes(&[9u8; 32]), 1).remove(0);
    let given = gift.clone();
    let stood = stand_in(move |req| {
        let (digest, ops) = match req.ops.is_empty() {
            true => (Digest::default(), Vec::new()),
            false => (req.digest, vec![given.clone()]),
        };
        let namespace = req.namespace;
        axum::Json(RingSyncResponse {
            namespace,
            digest,
            ops,
            ingested: 0,
        })
        .into_response()
    });
    let dir = tempfile::tempdir().unwrap();
    let (rail, journal) = node(dir.path(), &SigningKey::from_bytes(&[1u8; 32]), 3);

    let out = exchange(stood.to(), rail.as_ref(), NS).await;
    assert!(out.stop.is_none(), "{out:?}");
    assert_eq!(out.pulled, 1, "{out:?}");
    assert!(
        journal.read().unwrap().0.contains(&gift),
        "the act the push's answer carried was dropped"
    );
}

/// **Every answer is ingested before the end is judged** (RECHECK_TIER1.md
/// §3): over pairs of journals, small and past one budget either way, each
/// side holding acts the other lacks, and the peer writing one more before
/// the second post, one exchange leaves both holding every line either held.
#[tokio::test]
async fn one_exchange_leaves_both_holding_every_line_with_a_write_between_posts() {
    let (ana, bo) = (
        SigningKey::from_bytes(&[1u8; 32]),
        SigningKey::from_bytes(&[2u8; 32]),
    );
    let mut seed = solo_roster(&ana);
    seed.members
        .insert(Person::parse("bo").unwrap(), vec![actor_of(&bo)]);
    for (mine, theirs) in [(0, 1), (3, 0), (2, 5), (0, 6_000), (6_000, 2)] {
        let copy = |dir: &std::path::Path, key: &SigningKey, n: usize| {
            let rail = Arc::new(RingRail::new(dir, Arc::new(key.clone())));
            rail.set_seed(NS, &seed).unwrap();
            assert_eq!(rail.ingest_all(NS, &ops_in(NS, key, n)).unwrap(), n);
            rail
        };
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (rail, peer_rail) = (copy(a.path(), &ana, mine), copy(b.path(), &bo, theirs));
        let bos = ops_in(NS, &bo, theirs + 1);
        let late = bos.last().unwrap().clone();
        let writer = peer_rail.clone();
        let write_before_the_second = move |before: usize| {
            if before == 1 {
                assert_eq!(
                    writer.ingest_all(NS, std::slice::from_ref(&late)).unwrap(),
                    1
                );
            }
        };
        let posts = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let router = counted(
            ring_router(peer_rail.clone()),
            posts,
            write_before_the_second,
        );
        let served = Member::of(router, &ana);

        let out = exchange(served.to(), rail.as_ref(), NS).await;
        assert!(out.stop.is_none(), "{mine} and {theirs}: {out:?}");
        let held = Journal(rail.clone()).read().unwrap().0.len();
        assert_eq!(held, mine + theirs + 1, "{mine} and {theirs}: {out:?}");
        assert_eq!(
            rail.digest(NS).unwrap(),
            peer_rail.digest(NS).unwrap(),
            "{mine} and {theirs}: two copies, one claim"
        );
    }
}

/// A member that stops every ask one way: its answer's body never ending,
/// read through [`crate::iroh::whole`] as every answer is, or its dial not
/// answered within the cap.
enum Stops {
    Late,
    Asleep,
}

impl Fetch for Stops {
    fn fetch<'a>(
        &'a self,
        _: &'a Contact,
        _: crate::iroh::WholeRequest,
    ) -> crate::iroh::Fetched<'a> {
        Box::pin(async move {
            match self {
                Stops::Late => {
                    let never =
                        n0_future::stream::pending::<Result<axum::body::Bytes, std::io::Error>>();
                    let endless = crate::iroh::Streamed::new(axum::body::Body::from_stream(never));
                    crate::iroh::whole(async { Ok(endless) }).await
                }
                Stops::Asleep => Err(Unsent::Asleep(crate::dial::DIAL_WITHIN)),
            }
        })
    }
}

/// The journal file under `dir`, wherever the rail keeps it.
fn oplog_under(dir: &std::path::Path) -> Option<std::path::PathBuf> {
    let found = |p: std::path::PathBuf| match p.is_dir() {
        true => oplog_under(&p),
        false => (p.file_name()? == "ring_oplog.jsonl").then_some(p),
    };
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .find_map(|e| found(e.path()))
}

/// **An exchange says how it stopped, each way apart** (svrn-docs
/// group-scale/RECHECK_TIER1.md §5): a member whose whole answer does not
/// come within the bound is late, at the bound on tokio's paused clock; one
/// whose dial is not answered is asleep; a member reached while this
/// computer's own journal cannot be read is stopped here, never asleep or
/// unreached.
#[tokio::test(start_paused = true)]
async fn late_asleep_and_stopped_here_are_said_apart() {
    let dir = tempfile::tempdir().unwrap();
    let (rail, _journal) = node(dir.path(), &SigningKey::from_bytes(&[1u8; 32]), 3);
    let member = crate::iroh::tests::bare(crate::iroh::SecretKey::from_bytes(&[8; 32]).public());
    let t0 = tokio::time::Instant::now();
    let late = exchange((&Stops::Late, &member), rail.as_ref(), NS).await;
    assert!(
        matches!(late.stop, Some(ExchangeStop::Late(_))),
        "{:?}",
        late.stop
    );
    assert_eq!(
        t0.elapsed(),
        crate::iroh::ANSWERED_WITHIN,
        "said at the bound"
    );
    let asleep = exchange((&Stops::Asleep, &member), rail.as_ref(), NS).await;
    assert!(
        matches!(asleep.stop, Some(ExchangeStop::Asleep(_))),
        "{:?}",
        asleep.stop
    );

    let peer_dir = tempfile::tempdir().unwrap();
    let (peer, _) = node(peer_dir.path(), &SigningKey::from_bytes(&[1u8; 32]), 3);
    let reached = serve(peer, &SigningKey::from_bytes(&[1u8; 32]));
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(oplog_under(dir.path()).unwrap())
        .unwrap();
    std::io::Write::write_all(&mut f, b"\xff\xfe not text\n").unwrap();
    let here = exchange(reached.to(), rail.as_ref(), NS).await;
    assert!(
        matches!(here.stop, Some(ExchangeStop::Here(_))),
        "{:?}",
        here.stop
    );
}

// ── The ask before a post that gives nothing (svrn-docs `rings/current/group-scale/SETTLE_HASH_FIRST.md`) ──

/// `rail`'s sync route alone, as a build before the ask serves it: the ask
/// is answered 404.
fn older(rail: Arc<RingRail>) -> axum::Router {
    let inbound = RingInbound {
        rail,
        live: Default::default(),
        wake: Default::default(),
        states: no_states(),
    };
    let sync = axum::routing::post(crate::ring_routes::ring_sync);
    axum::Router::new()
        .route(SYNC_ROUTE, sync)
        .with_state(inbound)
}

/// The derived ids of every line `rail` holds of [`NS`].
fn held(rail: &Arc<RingRail>) -> std::collections::BTreeSet<OpId> {
    let lines = Journal(rail.clone()).read().unwrap().0;
    lines
        .iter()
        .map(|op| svrngs_core::derive_id(op, NS))
        .collect()
}

/// **An ask after a write, on the same handles, sees the write** (svrn-docs
/// `SETTLE_HASH_FIRST.md` §3). Two copies in step exchange, a
/// line lands on the member's, they exchange again, a line lands on ours,
/// and again: every exchange asks first, the handles kept throughout. The
/// lines each holds after are the lines a member of an older build, asked
/// nothing but the sync route, leaves them holding, and every act moved:
/// a 404 to the ask runs the exchange. Watched failing on a hash kept in
/// the journal's index and not refolded when a line entered (step 2 says
/// "same" and moves nothing), and on a 404 taken as "same".
#[tokio::test]
async fn an_ask_after_a_write_on_the_same_handles_sees_the_write() {
    let key = SigningKey::from_bytes(&[1u8; 32]);
    let mut runs = Vec::new();
    for router in [ring_router as fn(Arc<RingRail>) -> axum::Router, older] {
        let (d, p) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (rail, journal) = node(d.path(), &key, 3);
        let (peer, peer_journal) = node(p.path(), &key, 3);
        let served = Member::of(router(peer.clone()), &key);
        let record = || RailAct::Record {
            payload: body_of_size(64),
        };
        let mut moved = Vec::new();
        let out = exchange(served.to(), rail.as_ref(), NS).await;
        moved.push((out.pulled, out.pushed, out.stop.is_none()));
        let theirs = next_in(&peer_journal, &key, record());
        peer_journal.ingest(&theirs).unwrap();
        let out = exchange(served.to(), rail.as_ref(), NS).await;
        moved.push((out.pulled, out.pushed, out.stop.is_none()));
        journal.ingest(&next_in(&journal, &key, record())).unwrap();
        let out = exchange(served.to(), rail.as_ref(), NS).await;
        moved.push((out.pulled, out.pushed, out.stop.is_none()));
        assert_eq!(
            moved,
            [(0, 0, true), (1, 0, true), (0, 1, true)],
            "(pulled, pushed, ended well) at each step"
        );
        assert_eq!(held(&rail), held(&peer), "both copies hold every line");
        runs.push(held(&rail));
    }
    assert_eq!(runs[0], runs[1], "the lines held, with the ask and without");
}

/// **A line above a hole is one differing round, never a cliff** (svrn-docs
/// `SETTLE_HASH_FIRST.md` §2). Three copies in step; a fresh
/// key's line at seq 1, no seq 0, lands on one. After that copy's round
/// every copy holds it, and the next round of every copy is one post an
/// exchange, the ask answered "same". Watched failing on the hash with
/// the side test "nothing above a mark" in place of the leaves, as the
/// first design had it: never "same" again, the ask and two posts an
/// exchange, 18.
#[tokio::test]
async fn a_line_above_a_hole_costs_one_round_and_then_one_post_an_exchange() {
    let key = SigningKey::from_bytes(&[1u8; 32]);
    let dirs: Vec<_> = (0..3).map(|_| tempfile::tempdir().unwrap()).collect();
    let rails: Vec<_> = dirs.iter().map(|d| node(d.path(), &key, 3).0).collect();
    let mut asked = InProcess::asked_by(&key);
    let mut posts = Vec::new();
    let mut contacts = Vec::new();
    for (i, rail) in rails.iter().enumerate() {
        let n = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let router = counted(ring_router(rail.clone()), n.clone(), |_| {});
        posts.push(n);
        contacts.push(asked.serving(0xA0 + i as u8, router));
    }
    let throwaway = SigningKey::from_bytes(&[7u8; 32]);
    let line = signed_after(NS, &throwaway, 1, None, RailAct::Seal);
    assert_eq!(rails[0].ingest_all(NS, &[line.clone()]).unwrap(), 1);

    for c in &contacts[1..] {
        let out = exchange((&asked, c), rails[0].as_ref(), NS).await;
        assert_eq!((out.pushed, out.stop.is_none()), (1, true), "{out:?}");
    }
    for rail in &rails {
        assert!(held(rail).contains(&svrngs_core::derive_id(&line, NS)));
    }
    let taken = || {
        let n = posts
            .iter()
            .map(|n| n.swap(0, std::sync::atomic::Ordering::SeqCst));
        n.sum::<usize>()
    };
    taken();
    for (i, rail) in rails.iter().enumerate() {
        for (k, c) in contacts.iter().enumerate().filter(|(k, _)| *k != i) {
            let out = exchange((&asked, c), rail.as_ref(), NS).await;
            assert!(out.stop.is_none(), "{i} to {k}: {out:?}");
        }
    }
    assert_eq!(taken(), 6, "six exchanges, one post each");
}

/// The ask for `same`, as its asker posts it to `member`: the status and
/// body answered.
async fn ask_raw(member: &Member, same: crate::Same) -> (u16, String) {
    let ask = crate::peer_wire::RingSameRequest {
        namespace: NS.to_string(),
        same,
    };
    let posted = crate::iroh::posted(SAME_ROUTE, serde_json::to_vec(&ask).unwrap());
    let answer = Fetch::fetch(&member.asked, &member.contact, posted)
        .await
        .unwrap();
    let body = String::from_utf8_lossy(answer.body()).into_owned();
    (answer.status().as_u16(), body)
}

/// **The ask is answered only to an asker standing in the group, and a
/// cut computer still learns its cut.** Asked with the member's own hash,
/// a key the group never named and the same key at a computer holding no
/// such group get one 403 in one sentence, never "same"; a member asked
/// gets its yes. Bo, cut by the keeper while his computer was away, asks:
/// refused, so his exchange runs and is told the `Remove` naming him.
/// Watched failing on the hashes compared before standing is asked (the
/// stranger is answered), and on a 403 to the ask taken as the end of the
/// exchange (Bo's computer is told nothing).
#[tokio::test]
async fn the_ask_is_answered_only_to_a_standing_asker_and_a_cut_one_is_told_its_cut() {
    let (sam, bo) = (
        SigningKey::from_bytes(&[1u8; 32]),
        SigningKey::from_bytes(&[3u8; 32]),
    );
    let stranger = SigningKey::from_bytes(&[9u8; 32]);
    let dirs: Vec<_> = (0..3).map(|_| tempfile::tempdir().unwrap()).collect();
    let (sam_rail, _) = node(dirs[0].path(), &sam, 3);
    let none = Arc::new(RingRail::new(dirs[1].path(), Arc::new(sam.clone())));
    let ours = sam_rail.same(NS).unwrap();
    let asked_by = |rail: &Arc<RingRail>, k| Member::of(ring_router(rail.clone()), k);
    let held_by = ask_raw(&asked_by(&sam_rail, &stranger), ours).await;
    let not_held = ask_raw(&asked_by(&none, &stranger), ours).await;
    assert_eq!(held_by.0, 403, "{held_by:?}");
    assert_eq!(
        held_by, not_held,
        "one refusal, whether the group is held or not"
    );
    let member = ask_raw(&asked_by(&sam_rail, &sam), ours).await;
    assert_eq!(member, (200, r#"{"same":true}"#.to_string()));

    svrngs_core::tests_support::let_in_by(NS, &bo, "bo", |act| {
        let act = svrngs_core::tests_support::Fixture { act };
        sam_rail.commit(NS, &act).unwrap().unwrap().lines()[0]
            .id
            .clone()
    });
    let bo_rail = Arc::new(RingRail::new(dirs[2].path(), Arc::new(bo.clone())));
    bo_rail.set_seed(NS, &solo_roster(&sam)).unwrap();
    bo_rail
        .ingest_all(NS, &Journal(sam_rail.clone()).read().unwrap().0)
        .unwrap();
    let bo_stands = |rail: &RingRail| {
        let members = rail.register(NS).unwrap().members;
        members.contains_key(&actor_of(&bo))
    };
    assert!(bo_stands(&bo_rail), "Bo's copy holds him in");
    let cut = crate::Removal {
        person: Person::parse("bo").unwrap(),
        joined: None,
    };
    sam_rail.commit(NS, &cut).unwrap().unwrap();

    let out = exchange(asked_by(&sam_rail, &bo).to(), bo_rail.as_ref(), NS).await;
    assert!(out.pulled > 0, "Bo's computer is told its cut: {out:?}");
    assert!(!bo_stands(&bo_rail), "Bo's copy reads him out");
}

/// A member answering the ask `answer`, and the sync route with `gift`.
fn answering_the_ask(answer: &'static str, gift: Vec<Op<SignedOp>>) -> Member {
    let ask = axum::routing::post(move || async move { answer });
    let sync = axum::routing::post(move |body: axum::body::Bytes| async move {
        let req: RingSyncRequest = serde_json::from_slice(&body).unwrap();
        axum::Json(RingSyncResponse {
            namespace: req.namespace,
            digest: Digest::default(),
            ops: gift,
            ingested: 0,
        })
    });
    let app = axum::Router::new().route(SAME_ROUTE, ask);
    Member::of(
        app.route(SYNC_ROUTE, sync),
        &SigningKey::from_bytes(&[1u8; 32]),
    )
}

/// **Only a parsed yes ends an exchange.** A member answering the ask 200
/// with a body that is not the ask's answer, or with `"same": false`, is
/// exchanged with, and its acts come over. Watched failing on any 200
/// taken as "same".
#[tokio::test]
async fn only_a_parsed_yes_to_the_ask_ends_an_exchange() {
    let gift = ops_in(NS, &SigningKey::from_bytes(&[9u8; 32]), 2);
    for answer in [r#"{"ok":true}"#, r#"{"same":false}"#, "same", "{}"] {
        let dir = tempfile::tempdir().unwrap();
        let (rail, _) = node(dir.path(), &SigningKey::from_bytes(&[1u8; 32]), 3);
        let member = answering_the_ask(answer, gift.clone());
        let out = exchange(member.to(), rail.as_ref(), NS).await;
        assert_eq!(out.pulled, 2, "{answer}: {out:?}");
    }
}

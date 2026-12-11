// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai commonwealth/crates/commonwealth-rails/src/ring_sync.rs@e1a43bcd2
//! The ring journal's replication round: digest exchanges, not snapshots, since bandwidth binds; budgeted chunks repeat
//! until converged, bounded.

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::peer_wire::RING_SYNC_OPS_BUDGET_BYTES;
use crate::peer_wire::{RingSameRequest, RingSameResponse, RingSyncRequest, RingSyncResponse};
use crate::register::{RemovalSaid, Removing};
use crate::{RailError, RingRail, Same};
use n0_future::task::AbortOnDropHandle;
use svrngs_db::Took;
use tokio::sync::{watch, Notify};
use tracing::{debug, info, warn};

use crate::iroh::{key_actor, Contact, Unsent};
use crate::node::Host;
use axum::http::StatusCode;

/// A member of a round: the key and relay it dials ([`Contact`]) and its glassbox name. With no presence, none is
/// skipped as offline; it costs its dial.
pub(crate) struct OnlinePeer {
    pub(crate) contact: Contact,
    pub(crate) name: String,
}

/// Money does not need ten-second convergence, and the bandwidth argument in
/// the module docs says it must not have it.
pub const DEFAULT_RING_SYNC_INTERVAL: Duration = Duration::from_secs(60);

/// Chunks per [`exchange`] before the round moves on: a safety valve, not a throughput knob, in case the termination
/// argument is ever wrong; 64 MiB.
pub const MAX_CHUNKS_PER_EXCHANGE: usize = 16;

/// What one round moved. Returned rather than only logged so a test can
/// assert convergence instead of asserting on log lines.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RoundOutcome {
    pub namespaces: usize,
    pub peers_reached: usize,
    /// Peers whose dial was not answered within its cap.
    pub peers_asleep: usize,
    /// Peers asked, whose whole answer did not come within the bound.
    pub peers_late: usize,
    /// Peers not reached otherwise: no path, a failed connection, an answer
    /// this build could not read.
    pub peers_unreached: usize,
    /// Exchanges this computer stopped itself, its own journal failing: no
    /// peer's fault, so never counted as one asleep.
    pub failed_here: usize,
    /// Peers that answered and refused our body as too large, counted apart from the unreached as a different fact
    /// (ARCH §18.3); nonzero: a lower limit.
    pub peers_refused: usize,
    pub ops_pulled: usize,
    pub ops_pushed: usize,
}

/// Rounds begun and ended, and member answers to their exchanges, written by the loop alone; rounds run one at a time,
/// so the last ended is `ended`th.
#[derive(Debug, Default, Clone, Copy)]
pub struct Progress {
    pub begun: u64,
    pub ended: u64,
    pub answered: u64,
}

/// The loop's [`Progress`], for a door to wait on.
pub type Rounds = watch::Sender<Progress>;

/// A round asked for now and waited on: a door asks the ring once before answering a signer it doesn't know. Concurrent
/// asks share the next round.
#[derive(Clone)]
pub struct AskRound {
    nudge: Arc<Notify>,
    pub(crate) rounds: watch::Receiver<Progress>,
}

impl AskRound {
    pub fn new(nudge: Arc<Notify>, rounds: &Rounds) -> Self {
        let rounds = rounds.subscribe();
        Self { nudge, rounds }
    }

    /// Wakes the round and waits up to `within` until `known` holds or a round begun after this ask ends; whether
    /// either came in time.
    pub async fn until(&self, within: Duration, known: impl Fn() -> bool) -> bool {
        let mut rounds = self.rounds.clone();
        let after = rounds.borrow_and_update().begun + 1;
        self.nudge.notify_one();
        let waited = tokio::time::timeout(within, async {
            while !known() && rounds.borrow_and_update().ended < after {
                if rounds.changed().await.is_err() {
                    return false;
                }
            }
            true
        });
        waited.await.unwrap_or(false)
    }
}

/// Spawns the ring-sync task, once per start; runs a round at once, since a restarted node owes its ring all it holds.
/// Aborted when the handle drops.
pub fn spawn_ring_sync_loop(
    folders: crate::folder::Folders,
    interval: Duration,
    nudge: Arc<Notify>,
    rounds: Rounds,
) -> AbortOnDropHandle<()> {
    let task = tokio::spawn(async move {
        info!(
            interval_secs = interval.as_secs(),
            "ring sync: loop started"
        );
        let mut told = LeavesTold::new();
        loop {
            #[expect(
                clippy::disallowed_methods,
                reason = "times a round for its trace; no decision reads it"
            )]
            let started = Instant::now();
            rounds.send_modify(|p| p.begun += 1);
            let answered = || rounds.send_modify(|p| p.answered += 1);
            let outcome = run_one_round(&folders, &answered, &mut told).await;
            rounds.send_modify(|p| p.ended = p.begun);
            if outcome.namespaces > 0 {
                debug!(
                    namespaces = outcome.namespaces,
                    peers_reached = outcome.peers_reached,
                    peers_asleep = outcome.peers_asleep,
                    peers_late = outcome.peers_late,
                    peers_unreached = outcome.peers_unreached,
                    failed_here = outcome.failed_here,
                    peers_refused = outcome.peers_refused,
                    ops_pulled = outcome.ops_pulled,
                    ops_pushed = outcome.ops_pushed,
                    round_ms = started.elapsed().as_millis() as u64,
                    "ring sync: round"
                );
            }
            let ended = between_rounds(interval, &nudge, crate::door::unix_now).await;
            // The scenes tell a woken round from a timed one by this line (scenes/grapevine.rs `timed_rounds`).
            if ended != Between::Interval {
                debug!(?ended, "ring sync: woken by a journal change, an ask or a wake rather than the interval");
            }
        }
    });
    AbortOnDropHandle::new(task)
}

/// How often the wait between rounds reads the wall clock against the monotonic one: a computer that slept starts a
/// round about this soon after it wakes.
pub(crate) const WAKE_CHECK: Duration = Duration::from_secs(1);

/// Why the wait between two rounds ended (AGENTS 9).
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Between {
    Interval,
    /// A journal change or an explicit ask.
    Nudged,
    /// The wall clock ran past the monotonic one, which stops while the computer sleeps: what peers did meanwhile (a
    /// removal) waits on a round.
    Woke,
}

/// Waits out `interval`, or a nudge, or until `wall` (Unix seconds) says this computer slept since the last
/// [`WAKE_CHECK`].
pub(crate) async fn between_rounds(
    interval: Duration,
    nudge: &Notify,
    wall: impl Fn() -> Option<i64>,
) -> Between {
    // `Notify::notify_one` stores one permit when nobody waits, so a write landing mid-round wakes the next
    // sleep instead of being lost.
    let (end, nudged) = (tokio::time::sleep(interval), nudge.notified());
    tokio::pin!(end, nudged);
    let mut last = (tokio::time::Instant::now(), wall());
    loop {
        tokio::select! {
            biased;
            () = &mut end => return Between::Interval,
            () = &mut nudged => return Between::Nudged,
            () = tokio::time::sleep(WAKE_CHECK) => {}
        }
        let now = (tokio::time::Instant::now(), wall());
        let walled = now.1.zip(last.1).map_or(0, |(n, l)| n - l).max(0) as u64;
        let slept = Duration::from_secs(walled).saturating_sub(now.0 - last.0);
        last = now;
        if slept > WAKE_CHECK {
            debug!(?slept, "ring sync: the wall clock ran past the monotonic one, so this computer slept and rounds at once");
            return Between::Woke;
        }
    }
}

/// One anti-entropy pass over every held namespace against every member standing in its register, all dialled at once
/// so an asleep one holds none up.
pub async fn run_one_round(
    folders: &crate::folder::Folders,
    answered: &(impl Fn() + Sync),
    told: &mut LeavesTold,
) -> RoundOutcome {
    let (host, mut outcome) = (folders.host.as_ref(), RoundOutcome::default());
    let rail = &host.rail;
    let Ok(namespaces) = rail.namespaces().inspect_err(|e| {
        warn!(error = %e, "ring sync: cannot enumerate namespaces");
    }) else {
        return outcome;
    };
    if namespaces.is_empty() {
        return outcome;
    }
    // Says where this computer is reached before dialing, so a move goes out this round, and rereads where its groups
    // meet for a keeper's new list.
    host.say_relay(host.home());
    host.refresh();
    host.decide(None).await;

    // With no members, no group is offered, and a group this computer left
    // is still read below, for its leave (#190).
    let members = host.members().await;
    if members.is_none() {
        debug!("ring sync: this node has no membership to round with");
    }
    let peers = members.unwrap_or_default();
    // GLASSBOX: which members this round carries, logged before any group is offered, as an empty round otherwise looks
    // like one with nothing to send.
    info!(
        exchanged_with = ?peers.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
        "ring sync: round membership"
    );
    let transport: &dyn crate::iroh::Fetch = &*host.transport;

    let (mut dials, mut leaves) = (Vec::new(), Vec::new());
    for namespace in &namespaces {
        outcome.namespaces += 1;
        // A ring is offered to its register and nobody else, per namespace, via the rail's one accessor; no seed or an
        // unreadable register offers nothing.
        let standing = match rail.standing(namespace) {
            Ok(crate::register::Standing::Left(stands)) => {
                // Its app databases closed, their files kept, as the group's
                // other files are: nothing of a group left is live here.
                host.states.close(namespace);
                leaves.extend(leave_told(host, namespace, stands, told));
                continue;
            }
            Ok(s) => s,
            Err(e) => {
                warn!(
                    namespace,
                    error = %e,
                    "ring sync: this namespace's register is unreadable, so it is \
                     offered to nobody this round"
                );
                continue;
            }
        };
        let (offered_to, off): (Vec<&OnlinePeer>, Vec<_>) =
            (peers.iter()).partition(|p| standing.names(&key_actor(&p.contact.key)));
        // GLASSBOX: the third list beside exchanged and offline: a namespace nobody stands in otherwise looks like one
        // with nothing to send.
        debug!(
            namespace,
            offered_to = ?offered_to.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
            skipped_not_standing = ?off.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
            "ring sync: namespace register"
        );

        // The app databases this computer keeps, opened before any member is
        // dialled, so a member's call this round finds each one here too.
        let kept = Arc::new(folders.kept(namespace).await);
        for db in kept.iter() {
            let tidied = self::off(db, |db| db.tidy()).await;
            debug!(namespace, app = db.app, ?tidied, "ring state: an app database's free pages given back and its WAL truncated, each past its bound, before the round's exchanges");
        }
        for OnlinePeer { contact, .. } in offered_to {
            let kept = kept.clone();
            dials.push(async move {
                let ended = exchange_with((transport, contact), rail, namespace).await;
                if ended.stop.is_none() {
                    answered();
                    states((transport, contact), host, namespace, &kept).await;
                }
                ended
            });
        }
    }
    let (answered_leaves, ended) =
        tokio::join!(n0_future::join_all(leaves), n0_future::join_all(dials));
    told.extend(answered_leaves.into_iter().flatten());
    for ex in ended {
        // Counted BEFORE the verdict is read: see `exchange_with`. It
        // answered, it answered and refused, or no address of it answered.
        outcome.ops_pulled += ex.pulled;
        outcome.ops_pushed += ex.pushed;
        match ex.stop {
            None => outcome.peers_reached += 1,
            Some(ExchangeStop::Refused { .. }) => outcome.peers_refused += 1,
            Some(ExchangeStop::Asleep(_)) => outcome.peers_asleep += 1,
            Some(ExchangeStop::Late(_)) => outcome.peers_late += 1,
            Some(ExchangeStop::Unreached(_)) => outcome.peers_unreached += 1,
            Some(ExchangeStop::Here(_)) => outcome.failed_here += 1,
        }
    }
    outcome
}

/// Each left group and each computer told the leave that answered, owned by the round's loop, so a computer is retold
/// only until it answers (#190).
pub type LeavesTold = std::collections::BTreeSet<(String, String)>;

/// A left group stands for nobody here, so its leave is told each round to every standing computer that hasn't answered
/// (#190, #211); `None` if none.
fn leave_told<'a>(
    host: &'a Host,
    ns: &'a str,
    stands: std::collections::BTreeMap<String, crate::register::Member>,
    told: &LeavesTold,
) -> Option<impl std::future::Future<Output = Vec<(String, String)>> + 'a> {
    let computers: Vec<_> = (stands.into_iter())
        .filter(|(k, m)| {
            m.device == crate::Device::Computer && !told.contains(&(ns.to_string(), k.clone()))
        })
        .map(|(k, m)| (k, m.relay))
        .collect();
    let lines = host.rail.own_removes(ns).unwrap_or_else(|e| {
        warn!(namespace = ns, error = %e, "ring sync: a group left, whose leave cannot be read, so it is not told");
        Vec::new()
    });
    debug!(namespace = ns, untold = computers.len(), lines = lines.len(), "ring sync: a group this computer left — its leave told to each computer standing that has not answered; none when it was removed");
    let due = !computers.is_empty() && !lines.is_empty();
    due.then_some(async move {
        let answered = crate::removal::tell(host, ns, computers).await;
        (answered.into_iter())
            .map(|actor| (ns.to_string(), actor))
            .collect()
    })
}

/// One round's exchange of `namespace` with the member at `to`: the ops pulled and pushed, and how it ended, traced. A
/// member is asked by its key.
async fn exchange_with(to: To<'_>, rail: &RingRail, namespace: &str) -> ExchangeOutcome {
    let ex = exchange(to, rail, namespace).await;
    // `ex.pulled` is progress whether or not a later call in the same
    // exchange failed: `ingest_all` has already written those lines to disk.
    match &ex.stop {
        None => {}
        Some(ExchangeStop::Refused { sent_bytes, status }) => {
            warn!(
                peer = %to.1.key,
                sent_bytes,
                status,
                budget_bytes = RING_SYNC_OPS_BUDGET_BYTES,
                "ring sync: peer REFUSED — it answered, so this is \
                 not an unreachable peer. 413: its body limit is \
                 below this build's exchange budget. 403: it does \
                 not serve this ring to us — we hold no standing \
                 in its register there, or it holds no such ring"
            );
        }
        Some(ExchangeStop::Here(detail)) => {
            warn!(peer = %to.1.key, detail, "ring sync: this computer stopped the exchange, its own journal failing; the member is not counted unreachable");
        }
        Some(
            stop @ (ExchangeStop::Asleep(_) | ExchangeStop::Late(_) | ExchangeStop::Unreached(_)),
        ) => {
            debug!(peer = %to.1.key, detail = %stop, kind = stop.kind(), "ring sync: exchange failed, so the member is unreachable this round");
        }
    }
    ex
}

/// Where an exchange goes: a member, by its contact, through the
/// transport that dials it.
pub type To<'a> = (&'a dyn crate::iroh::Fetch, &'a crate::iroh::Contact);

/// Why an exchange with one peer stopped, each way apart, so a late member, an asleep one and this computer's own
/// failure are never one count (§5).
#[derive(Debug, thiserror::Error)]
pub enum ExchangeStop {
    /// The peer answered and refused (413 body too large, 403 not served): an answer, not unreachability. `sent_bytes`
    /// is what this side sent.
    #[error("it refused: HTTP {status} for {sent_bytes} bytes")]
    Refused { sent_bytes: usize, status: u16 },
    /// Its dial not answered within the cap ([`Unsent::Asleep`]).
    #[error("{0}")]
    Asleep(String),
    /// Asked, and its whole answer late ([`Unsent::Late`]).
    #[error("{0}")]
    Late(String),
    /// Not reached otherwise: no path, not admitted, a failed connection,
    /// a status not 2xx, an answer this build could not read.
    #[error("{0}")]
    Unreached(String),
    /// This computer's own journal, or its encoding of the body, failed.
    #[error("{0}")]
    Here(String),
}

impl ExchangeStop {
    /// Its name in a trace.
    fn kind(&self) -> &'static str {
        match self {
            Self::Refused { .. } => "refused",
            Self::Asleep(_) => "asleep",
            Self::Late(_) => "late",
            Self::Unreached(_) => "unreached",
            Self::Here(_) => "here",
        }
    }
}

impl From<Unsent> for ExchangeStop {
    fn from(unsent: Unsent) -> Self {
        let detail = unsent.to_string();
        match unsent {
            Unsent::Asleep(_) => Self::Asleep(detail),
            Unsent::Late(_) => Self::Late(detail),
            Unsent::NoPath | Unsent::NotAdmitted | Unsent::Failed(_) => Self::Unreached(detail),
        }
    }
}

/// What one exchange moved, and why it stopped, reported together: pulled ops are durably ingested even when a later
/// post fails, so none is uncounted.
#[derive(Debug, Default)]
pub struct ExchangeOutcome {
    pub pulled: usize,
    pub pushed: usize,
    pub stop: Option<ExchangeStop>,
}

/// The exchange with one member, repeated until neither side moves or the chunk bound is spent: converged returns
/// quietly, stalled warns.
pub async fn exchange(to: To<'_>, rail: &RingRail, namespace: &str) -> ExchangeOutcome {
    let mut out = ExchangeOutcome::default();
    if let Err(stop) = posts(to, rail, namespace, &mut out).await {
        out.stop = Some(stop);
    }
    out
}

/// [`exchange`]'s posts, each one's move kept in `out` as it lands; why a post stopped them, if one did. Every answer
/// is ingested before the end test.
async fn posts(
    to: To<'_>,
    rail: &RingRail,
    namespace: &str,
    out: &mut ExchangeOutcome,
) -> Result<(), ExchangeStop> {
    let peer = to.1.key;
    let local = |e: RailError| ExchangeStop::Here(format!("local journal: {e}"));
    let call = |digest, ops| async move {
        let body = RingSyncRequest {
            namespace: namespace.to_string(),
            digest,
            ops,
        };
        post(to, &body).await
    };
    let (mut for_peer, mut last_peer_digest) = (Vec::new(), None::<crate::Digest>);

    for post in 1..=2 * MAX_CHUNKS_PER_EXCHANGE {
        // A post with nothing to give first asks whether they hold the verified lines we hold: a yes is converged, as
        // such a post would move nothing.
        if for_peer.is_empty()
            && same(to, rail.same(namespace).map_err(local)?, namespace, post).await?
        {
            return Ok(());
        }
        // Give them one budget of what they lack, none on the first post;
        // learn what they hold, and take one budget of what we lack.
        let mine = rail.digest(namespace).map_err(local)?;
        let sent = for_peer.len();
        // Stopped here, `out` is KEPT: what earlier posts moved is on disk.
        let answer = call(mine, std::mem::take(&mut for_peer)).await?;
        let (pulled, left) = rail.ingest_offered(namespace, &answer.ops).map_err(local)?;
        let pushed = answer.ingested;
        (out.pulled, out.pushed) = (out.pulled + pulled, out.pushed + pushed);

        // The peer's OWN report of what it holds — the one progress signal
        // that cannot be faked by a count an older build did not send.
        let peer_digest_moved = last_peer_digest.as_ref() != Some(&answer.digest);
        // What they lack, out of everything we now hold: the next post's.
        let more_for_peer;
        (for_peer, more_for_peer) = rail
            .ops_missing_from_within(namespace, &answer.digest, RING_SYNC_OPS_BUDGET_BYTES)
            .map_err(local)?;
        last_peer_digest = Some(answer.digest);
        let offered = for_peer.len();

        debug!(
            namespace,
            %peer,
            post,
            sent,
            pulled,
            left,
            pushed,
            peer_sent = answer.ops.len(),
            offered,
            more_for_peer,
            "ring sync: a post of the exchange"
        );

        if pulled == 0 && offered == 0 {
            return Ok(()); // converged
        }
        if pulled == 0 && left > 0 && pushed == 0 && !peer_digest_moved {
            debug!(namespace, %peer, post, left, "ring sync: what the peer offers waits on its writers' bounds here; the next round takes more");
            return Ok(());
        }
        if pulled == 0 && pushed == 0 && !peer_digest_moved {
            warn!(
                namespace,
                %peer,
                post,
                offered,
                "ring sync: exchange stalled — the peer's digest did not move \
                 and nothing was ingested, so repeating would repeat verbatim; \
                 leaving the rest to the next round"
            );
            return Ok(());
        }
    }
    warn!(
        namespace,
        %peer,
        posts = 2 * MAX_CHUNKS_PER_EXCHANGE,
        pulled = out.pulled,
        pushed = out.pushed,
        "ring sync: exchange hit its post bound with work outstanding — every \
         op moved is already on disk, so the next round resumes here"
    );
    Ok(())
}

/// Whether the member at `to` holds the lines `ours` hashes: true only on its parsed yes; any other answer runs the
/// exchange; no answer stops it.
async fn same(to: To<'_>, ours: Same, namespace: &str, post: usize) -> Result<bool, ExchangeStop> {
    let ask = RingSameRequest {
        namespace: namespace.to_string(),
        same: ours,
    };
    let ask = serde_json::to_vec(&ask).expect("an ask is written in memory");
    let answer = to.0.fetch(to.1, crate::iroh::posted(SAME_ROUTE, ask)).await;
    let answer = answer?;
    let (status, body) = (answer.status(), answer.body());
    let read = (status.is_success()).then(|| serde_json::from_slice::<RingSameResponse>(body));
    let said = matches!(read, Some(Ok(RingSameResponse { same: true })));
    debug!(namespace, peer = %to.1.key, post, %status, ?read, same = said,
        "ring sync: asked whether the member holds the verified lines held here; only its parsed yes ends the exchange");
    Ok(said)
}

pub(crate) async fn post(
    to: To<'_>,
    body: &RingSyncRequest,
) -> Result<RingSyncResponse, ExchangeStop> {
    // Serialised here rather than handed to `.json(body)` so the byte count
    // the receiver's limit judges is a number THIS side can name in a log.
    let payload =
        serde_json::to_vec(body).map_err(|e| ExchangeStop::Here(format!("local encode: {e}")))?;
    let sent_bytes = payload.len();
    let request = crate::iroh::posted(SYNC_ROUTE, payload);
    let resp = to.0.fetch(to.1, request).await?;
    let status = resp.status();
    if status == StatusCode::PAYLOAD_TOO_LARGE || status == StatusCode::FORBIDDEN {
        return Err(ExchangeStop::Refused {
            sent_bytes,
            status: status.as_u16(),
        });
    }
    if !status.is_success() {
        return Err(ExchangeStop::Unreached(format!("HTTP {status}")));
    }
    serde_json::from_slice(resp.body()).map_err(|e| ExchangeStop::Unreached(e.to_string()))
}

/// Where a member's exchange is asked, and served (`ring_routes.rs`).
pub const SYNC_ROUTE: &str = "/internal/ring/sync";

/// Where a member is asked whether it holds the same verified lines
/// ([`crate::ring_routes::ring_same`]), before each post that gives nothing.
pub const SAME_ROUTE: &str = "/internal/ring/same";

/// Where a member's app databases are exchanged, and served
/// ([`crate::ring_routes::ring_state`]).
pub const STATE_ROUTE: &str = "/internal/ring/state";

/// The keys `group`'s record binds (APP_STATE §4): standing or cut since, each with its first key, whether the office
/// cut it, and its ask room share.
pub(crate) fn bound(rail: &RingRail, group: &str) -> svrngs_db::Binds {
    let read = rail.register(group).inspect_err(|e| warn!(namespace = group, error = %e, "ring state: the record is unreadable, so every set offered is dropped, to be sent again once it reads"));
    let read = read.unwrap_or_default();
    let whole = |k: &String| read.cut.get(k).is_some_and(|c| c.unheld.is_empty());
    let office = |r: &Removing| r.said == RemovalSaid::Removed && whole(&r.key);
    let cuts = (read.removals.iter()).filter(|r| r.said != RemovalSaid::Asked);
    let cuts = cuts.map(|r| (r.key.clone(), r.of_key.clone(), office(r)));
    let standing = (read.members.iter()).map(|(k, m)| (k.clone(), m.person_key.clone(), false));
    svrngs_db::Binds::new(standing.chain(cuts), crate::peer_wire::ASK_ROOM_BYTES)
}

/// Exchanges each app database kept in `group` with `to`, after the record's in the same round so a newly brought key
/// is bound; chunked until still.
async fn states(to: To<'_>, host: &Host, group: &str, kept: &[Arc<svrngs_db::Db>]) {
    let bound = Arc::new(bound(&host.rail, group));
    // The member called, the computer its sets are signed by, which a full
    // answer's marks for its own sites are taken on the word of.
    let from = svrngs_db::Device::parse(&key_actor(&to.1.key));
    for db in kept {
        let mut theirs: Option<svrngs_db::Ask> = None;
        for chunk in 1..=MAX_CHUNKS_PER_EXCHANGE {
            let asked = theirs.take();
            let ours = off(db, move |db| match asked {
                Some(ask) => db.missing(&ask, RING_SYNC_OPS_BUDGET_BYTES),
                None => db.ask().map(|ask| svrngs_db::Call {
                    ask,
                    ..Default::default()
                }),
            });
            let Some(Ok(ours)) = ours.await else { break };
            let body = postcard::to_allocvec(&((group, &db.app), &ours))
                .expect("a call is written in memory");
            let answer =
                to.0.fetch(to.1, crate::iroh::posted(STATE_ROUTE, body))
                    .await;
            let answer = answer.ok().filter(|a| a.status().is_success());
            let answer =
                answer.and_then(|a| postcard::from_bytes::<svrngs_db::Call>(a.body()).ok());
            let (judge, from) = (bound.clone(), from.clone());
            let ingested = match answer {
                Some(a) => off(db, move |db| (db.ingest(&a, &*judge, from.as_ref()), a)).await,
                None => None,
            };
            let (took, answer) = ingested.unzip();
            debug!(namespace = group, app = db.app, peer = %to.1.key, chunk, sent = ours.sets.len(), ?took, "ring state: a chunk of an app database's exchange with a member, or none, as it didn't answer");
            let moved = (took.as_ref().and_then(|t| t.as_ref().ok())).is_some_and(|t| {
                t.iter().any(|(_, t)| {
                    !matches!(t, Took::Held | Took::NotYet | Took::Fault | Took::Over)
                })
            });
            match answer {
                Some(answer) if chunk == 1 || moved || !ours.sets.is_empty() => {
                    theirs = Some(answer.ask)
                }
                _ => break,
            }
        }
    }
}

/// Runs `f` on `db` off the runtime's threads, so one member's SQLite work holds no thread every round needs; none if
/// its task didn't end.
pub(crate) async fn off<D: Send + Sync + 'static, T: Send + 'static>(
    db: &Arc<D>,
    f: impl FnOnce(&D) -> T + Send + 'static,
) -> Option<T> {
    let db = db.clone();
    tokio::task::spawn_blocking(move || f(&db)).await.ok()
}

/// The responder's half of an exchange: ingest, then answer this digest and one budget of what the caller lacks. Called
/// only after the roster check.
pub fn answer(
    rail: &RingRail,
    req: &RingSyncRequest,
) -> Result<(RingSyncResponse, bool), RailError> {
    let (ingested, _left) = rail.ingest_offered(&req.namespace, &req.ops)?;
    let (ops, more_for_caller) =
        rail.ops_missing_from_within(&req.namespace, &req.digest, RING_SYNC_OPS_BUDGET_BYTES)?;
    let digest = rail.digest(&req.namespace)?;
    Ok((
        RingSyncResponse {
            namespace: req.namespace.clone(),
            digest,
            ops,
            ingested,
        },
        more_for_caller,
    ))
}

#[cfg(test)]
pub(crate) mod tests;

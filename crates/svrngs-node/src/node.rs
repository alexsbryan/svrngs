// SPDX-License-Identifier: AGPL-3.0-or-later
//! The node (PLAN §4, U1): one group member's computer — its journals, the
//! iroh endpoint it dials and is dialled on, the accept loop serving the sync
//! route, the round, and (U3) the loopback listener serving the record to
//! this computer's apps ([`crate::api`]). It replaces upstream's `RailsDaemon` and `RailsNode`
//! wiring (`commonwealth/crates/commonwealth-rails/src/lib.rs:387-485` and
//! `574-632` at `e1a43bcd2`), which is not forked: gossip, join, the mesh
//! store, the work plane, presence, the self-heal and
//! `rails.toml` stay behind (the inventory's `RailsDaemon` row).
//!
//! **One key signs and dials** (PLAN §4, U1's inventory): the endpoint is
//! bound with the key the rail signs with, as upstream's was
//! (`lib.rs:400-402`), so a member's actor is the key iroh verifies when it
//! dials, and a key standing in a group's register is a key the round can
//! dial.
//!
//! **A link is redeemed on a second protocol** (PLAN §4, U2's inventory,
//! the acceptor row): [`Alpn::Redeem`] is served to any dialer, with its
//! two routes, the ask and the redemption ([`crate::redeem`]), so a key standing nowhere reaches that and
//! nothing else; [`Alpn::Member`] stays closed to it.
//!
//! **What the people of its groups lend is asked, not stored** (DESIGN §3,
//! "Lends are asked, not stored"; u3-5): [`Node::lends`] asks every computer's key standing in a
//! group the node holds, now, what its computer lends ([`crate::door`]'s `GET /lends`),
//! and answers each lend with whose it is and its origin on this
//! computer's loopback ([`crate::origin`]), which reaches it on a request
//! on the stream to its lender. A computer that does not say is named, its lends absent
//! rather than stale, and by how ([`Unlisted`]): it did not answer, it
//! closed the connection as not admitted — it has not heard this computer
//! is in its group — or it answered with a refusal. A member asks the same of the computer it dials,
//! `GET /people/lends` ([`PEOPLE_LENDS_ROUTE`], u4-5): that computer's
//! lends and the others' of the groups the asker stands in, each with its
//! lender's key, so a phone dials the lender itself (DESIGN §3, call 4).
//! The same computer brings the shelf's apps for it (`POST /shelf`) and
//! writes its yes to a carried app's new version (`POST /runs`; canon-pin),
//! each as the asker.
//!
//! **The group decides who is in it** (DESIGN §6): the register —
//! [`RingRail::standing`], over each group's seed and its acts — answers
//! all three questions the node asks. The round dials every computer's key
//! standing in a group the node holds and offers each group to its own; the
//! accept loop admits a dialer standing in any group the node holds, a
//! browser's key as a computer's, and closes the rest; and the sync route
//! serves a dialer standing in the group its request names.
//!
//! **A browser's key dials and is never dialled** (DESIGN §3 "Joining",
//! call 2; u4-1): the round and [`Node::lends`] dial only the keys the
//! register says a computer holds ([`crate::Device::dialled`]), since a
//! browser's endpoint lives only while its page runs and every dial of it
//! would wait out a timeout.

use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Notify;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Json};
use serde::{Deserialize, Serialize};
use svrngs_core::relay::{Meeting, Url};

use crate::door::LENDS_ROUTE;
use crate::iroh::{
    actor_key, key_actor, Admit, Alpn, Contact, Dialer, EndpointAddr, Fetch, IrohAcceptor,
    IrohTransport, Net, PublicKey, RelayConfig, SecretKey, Unsent,
};
use crate::lend::Offered;
use crate::rail::{carry, visiting, LiveBuffer, RailApi, CARRY_ROUTE};
use crate::redeem::SeedText;
use crate::register::{Member, Standing};
use crate::ring_routes::{self, err, RingInbound};
use crate::ring_sync::{
    exchange, spawn_ring_sync_loop, AskRound, ExchangeOutcome, OnlinePeer, Rounds, To,
};
use crate::version::{SCOPE_HEADER, VERSION};
use crate::{actor_of, Person, RingRail, SigningKey};

/// A group held here, by its namespace with who stands in it.
pub(crate) type Group = (String, BTreeMap<String, Member>);

/// Groups held here, each a [`Group`].
pub(crate) type Groups = Vec<Group>;

/// A lend another computer of this one's groups lends, as it answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lent {
    /// Whose it is: the person the first group naming their key names.
    pub person: Person,
    /// The key their computer is dialled by, as the record spells an actor.
    pub key: String,
    pub offered: Offered,
    /// The version its computer's answer carries ([`crate::version`]).
    pub version: u32,
    /// Where this computer's browser opens it: its origin on this
    /// computer's loopback, `http://<label>.localhost:<api port>/`
    /// ([`crate::origin`], u5-2), where until u5-2 it was the bridge to its
    /// lender's computer, then `/lend/<name>/`.
    pub address: String,
}

/// How long an ask of what the people of a group lend waits on one
/// computer before naming it unanswered (asleep-1-none-held): an awake
/// lender answered a phone's page in 90-324 ms and an asleep one's dial
/// gave up at about 10 s (`demo/runs/mnp/2026-10-09/README.md`, "What no
/// prediction named" 2), so a computer that answers is not held by one
/// that does not.
pub const ANSWER_WITHIN: Duration = Duration::from_secs(3);

/// How long `new`, `link` and the home page wait for this computer's
/// address before making a link, when it has a relay to reach.
pub const ONLINE_WAIT: Duration = Duration::from_secs(10);

/// How often the node reads the relay's count of connections it reported
/// rate limited (share-refusal; RELAY_COMMONS design 3, "The signal").
const SHARE_ASKED_EVERY: Duration = Duration::from_secs(1);

/// What this computer's connection to the build's relay has done
/// (share-refusal; RELAY_COMMONS design 3): the relay's `RateLimited`
/// report, counted in `relay_conns_ratelimited` (iroh 1.4.2
/// `socket/metrics.rs:55-60`, incremented at most once per connection,
/// `socket/transports/relay/actor.rs:810-816`), and each large request the
/// door refused over it. The door refuses while [`Share::limited`] is set,
/// and a spent share stays spent for the life of that connection: iroh
/// 1.4.2 cannot remake one, so a timed clear would let a second
/// throttling stall with no words (the operator, 2026-11-18; 2dc7ebe4).
/// [`Host::watch_share`] clears it when this computer no longer holds the
/// build's relay, the connection to it ended.
#[derive(Debug, Clone, Default)]
pub(crate) struct Share {
    /// Whether the relay has reported this computer's connection rate
    /// limited, while this computer still holds the build's relay.
    pub(crate) limited: bool,
    /// When the door last refused a large request over the build's relay,
    /// unix seconds, which the home page says; `None` when none was.
    pub(crate) refused: Option<i64>,
}

/// Until this process is asked to stop: Ctrl-C, or SIGTERM, which a
/// service manager and `kill` send (syp-6 b), or on Windows its console
/// closed or the computer shutting down. Its caller then closes the
/// node's endpoint, telling every peer each connection is closed. A
/// process gone on SIGTERM with it open left each peer's iroh sending to
/// its dead address alone, the path in use, until that idled out at 15 s
/// (iroh-1.0.2 `remote_state.rs:799`, `socket.rs:117`), so its next
/// process was not reached: syp-5's S3, Ana dialling Ben's last process
/// (`demo/runs/syp/2026-10-10/rerun/README.md` §6, item 3). Closed, a
/// peer's last connection to it closes and iroh forgets the path
/// (`remote_state.rs:486-488`). A process killed outright still leaves
/// it, until it idles out.
pub async fn asked_to_stop() {
    #[cfg(unix)]
    let term = async {
        use tokio::signal::unix::{signal, SignalKind};
        match signal(SignalKind::terminate()) {
            Ok(mut term) => drop(term.recv().await),
            Err(e) => {
                tracing::warn!(target: "node", error = %e, "node: SIGTERM cannot be waited on, so it stops this process with its endpoint open");
                std::future::pending::<()>().await
            }
        }
    };
    // Windows closing this console, or shutting down; or Ctrl-Break, which
    // another program sends one it started in a process group of its own
    // (GenerateConsoleCtrlEvent), as SIGTERM is sent on Unix (operator,
    // 2026-11-30): Windows has no other ask to stop.
    #[cfg(windows)]
    let term = async {
        use tokio::signal::windows::{ctrl_break, ctrl_close, ctrl_shutdown};
        match (ctrl_close(), ctrl_shutdown(), ctrl_break()) {
            (Ok(mut close), Ok(mut down), Ok(mut brk)) => {
                tokio::select! { _ = close.recv() => {}, _ = down.recv() => {}, _ = brk.recv() => {} }
            }
            _ => {
                tracing::warn!(target: "node", "node: Windows's close, shutdown and Ctrl-Break cannot be waited on, so it stops this process with its endpoint open");
                std::future::pending::<()>().await
            }
        }
    };
    #[cfg(not(any(unix, windows)))]
    let term = std::future::pending::<()>();
    tokio::select! {
        said = tokio::signal::ctrl_c() => match said {
            Ok(()) => tracing::debug!(target: "node", "node: asked to stop by Ctrl-C"),
            Err(e) => tracing::warn!(target: "node", error = %e, "node: Ctrl-C cannot be waited on, so stopping now"),
        },
        () = term => tracing::debug!(target: "node", "node: asked to stop by SIGTERM, or Windows's Ctrl-Break, closing its console or shutting down"),
    }
}

/// What the people of this computer's groups lend, asked now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lends {
    pub lent: Vec<Lent>,
    pub unlisted: Unlisted,
}

/// A person by name and by their first key, which tells two of one name
/// apart (keys-names).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Named {
    pub person: Person,
    pub person_key: String,
}

/// The people whose computer did not say what they lend, so it is not
/// known: absent, which is not lending nothing — each by how it was not
/// said, so a computer that answered is never said not to have answered
/// (bash-first-minute (c); Demo C's dry run, finding 6).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Unlisted {
    /// Whose computer's answer was not had here: it did not answer within
    /// [`ANSWER_WITHIN`], the dial of it failed, or this computer's ask of
    /// it ended (panicked) before saying how it answered.
    pub unanswered: Vec<Named>,
    /// Whose computer answered that it has not heard this one is in its
    /// group: it closed the connection as not admitted.
    pub unheard: Vec<Named>,
    /// Whose computer answered with a refusal, or with what is not a list
    /// of lends.
    pub refused: Vec<Named>,
    /// Whose computer runs an older svrngs ([`crate::version`]): what it
    /// lends is not read.
    pub older: Vec<Named>,
}

impl Unlisted {
    /// Whether a computer of the person whose first key is `first` did not
    /// say what they lend, by any of the four.
    pub(crate) fn names(&self, first: &str) -> bool {
        let lists = [&self.unanswered, &self.unheard, &self.refused, &self.older];
        (lists.iter()).any(|l| l.iter().any(|n| n.person_key == first))
    }
}

/// Why a node did not start.
#[derive(Debug, thiserror::Error)]
pub enum NodeError {
    #[error("the data dir {path} cannot be made: {source}")]
    DataDir {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{0}")]
    Endpoint(String),
    #[error(transparent)]
    Api(#[from] crate::api::ApiError),
    #[error(transparent)]
    Oidc(#[from] crate::oidc::KeyFailure),
}

/// How [`Node::start_on`] serves the record API's routes: on the listener
/// [`Node::start_every`] bound, or as a test's node serves them, unbound.
pub(crate) type Serve =
    Box<dyn FnOnce(axum::Router) -> Result<crate::api::Serving, crate::api::ApiError> + Send>;

/// A running node. Dropping it stops its round, its accept loop and its
/// folders, their store shut ([`Stop`]).
pub struct Node {
    host: Arc<Host>,
    /// Where its routes find this computer's Keep ([`Node::keeps`]).
    #[cfg(unix)]
    keep: Arc<std::sync::OnceLock<crate::keep::mine::Keep>>,
    /// The state its routers ask, kept for what only a test asks
    /// (node/tests_support.rs): each router holds its own.
    #[cfg(any(test, feature = "test-support"))]
    pub(crate) asking: Asking,
    api: crate::api::Serving,
    /// What [`Self::api`] serves, kept so a test can ask it as a caller
    /// no socket can be (one off this computer, `Node::api_routes`).
    #[cfg(any(test, feature = "test-support"))]
    routes: axum::Router,
    _acceptor: IrohAcceptor,
    _round: n0_future::task::AbortOnDropHandle<()>,
    /// Stopped with the node, in this order: the room's one owner
    /// ([`crate::room::owner::spawn`]); the watch on where this computer
    /// meets its groups, which says each move ([`Host::moved`]), the ask
    /// of its groups' own relays ([`Host::check`]), and the share's watch
    /// ([`Host::watch_share`]); play's one owner ([`crate::play::spawn`]);
    /// and the judgment of its lends as it starts ([`crate::door::judge_at_start`]).
    _tasks: [n0_future::task::AbortOnDropHandle<()>; 6],
    /// The rounds that keep its groups' apps here ([`crate::custody::run`]).
    #[cfg(unix)]
    _custody: n0_future::task::AbortOnDropHandle<()>,
    /// Its folders' tasks and store, ended with it.
    _folders: Stop,
    /// The door's kept count's thread, ended and waited for after the store
    /// is shut, so nothing of the node writes in its data dir once its drop
    /// returns.
    _usage: crate::door::usage::Ended,
}

/// A node's folders' end, dropped with it: each task under
/// [`Host::stopping`] cancelled, and the store shut, its database closed
/// before the drop returns, so a node over the same data dir can open it.
/// Dropped alone the store would stay open: its own sweep holds it
/// (iroh-blobs fs.rs `run_gc`), and a second open of it in one process
/// never answered (kept.rs's restart).
pub(crate) struct Stop(iroh_blobs::store::fs::FsStore, Arc<Host>);

impl Drop for Stop {
    fn drop(&mut self) {
        tracing::debug!(target: "node", "node: stopped, so its folders' tasks end and their store is shut");
        self.1.stopping.cancel();
        n0_future::future::block_on(self.0.shutdown()).ok();
    }
}

/// What the round reads: the journals, the endpoint's transport, and the key
/// this node signs and dials with. Upstream's round read these through its
/// `RingSyncHost` trait, which `RailsDaemon` implemented; with one host the
/// trait went, and the round calls this (RUST_ARCH 7).
pub struct Host {
    pub(crate) rail: Arc<RingRail>,
    /// Its endpoint and the dials it makes ([`Net`]): the node's
    /// `IrohTransport`, or a test's network in this process.
    pub(crate) transport: Arc<dyn Net>,
    /// The key this node signs and dials with, as the record spells an actor.
    pub(crate) actor: String,
    /// Whether this computer reaches the network through a relay at all
    /// ([`RelayConfig`]): with none, it says so in the record.
    relayed: bool,
    /// The build's relays, where it meets every group beside the group's
    /// own ([`RelayConfig::build`]; relay fallbacks).
    pub(crate) build: Vec<Url>,
    /// n0's public relays, the emergency tier behind the build's
    /// ([`crate::tiers::behind`]; n0-emergency): where this computer meets
    /// when the build's fallback does not answer and no group it holds
    /// names a relay of its own.
    pub(crate) emergency: Vec<Url>,
    /// What its endpoint holds now, at which tier ([`crate::tiers`]).
    pub(crate) held: tokio::sync::watch::Sender<crate::tiers::Held>,
    /// What its connection to the build's relay has done, and the door's
    /// refusals over it ([`Share`]; share-refusal).
    pub(crate) share: tokio::sync::watch::Sender<Share>,
    /// Whether the lends judged as it starts have been ([`crate::door::judge_at_start`]).
    pub(crate) settled: tokio::sync::watch::Sender<bool>,
    /// The home the last [`Host::say_relay`] was asked to say, which the
    /// next reads to tell a home that stayed from one passing through.
    asked: tokio::sync::watch::Sender<Option<Url>>,
    /// The record API's port, where each lend has its origin (u5-2).
    pub(crate) api_port: u16,
    /// Held while a link is minted, and across `new`'s keeping of a group
    /// and its first link ([`Host::keep_linked`]): an issuer's newer link
    /// closes their last, so the home page's link, made once the group
    /// shows, is never minted between the two and closed by `new`'s
    /// (capability-scenes-found (e)).
    #[expect(clippy::disallowed_types, reason = "the links' sequencer")]
    pub(crate) minting: std::sync::Mutex<()>,
    /// Held by the two steps that say where a group meets unasked: keeping a
    /// group, from its seed to its founder's `MeetsAt`, and
    /// [`Host::cut_over`]'s read and write, so the cut over never reads a
    /// group half kept as one that says nowhere and writes over its
    /// founder's `MeetsAt` (demo/runs/flakes/2026-11-12, row 201).
    #[expect(clippy::disallowed_types, reason = "a group kept in one step")]
    pub(crate) meeting: std::sync::Mutex<()>,
    /// Cancelled when the node stops ([`Stop`]), which ends each task run
    /// under it, the folders' sweep and synced directories: none outlives
    /// the node.
    pub(crate) stopping: tokio_util::sync::CancellationToken,
    /// Cancelled when svrngs's command asks this svrngs, as you, to stop
    /// ([`crate::surface::STOP_ROUTE`]), which [`Node::stopped`] waits on.
    pub(crate) stop_asked: tokio_util::sync::CancellationToken,
    /// Each carried app's database here, by group and app, at its origin's
    /// `/svrngs/sql` (`crate::folder::carried`).
    pub(crate) states: Arc<svrngs_db::States>,
}

impl Node {
    /// This computer's Keep, its controller started by the command, which
    /// the home page and `svrngs run`, `keep` and `rules` change through.
    #[cfg(unix)]
    pub fn keeps(&self, keep: crate::keep::mine::Keep) {
        let _ = self.keep.set(keep);
    }

    /// Start a node over `data_dir` (its journals under `rings/`), signing and
    /// dialling with `key`, reaching the network as `relay` says, answering a
    /// link's ask with the seed `seeds` reads, and serving the record to this
    /// computer's apps on `api`, which must be loopback ([`crate::api`]; port
    /// `0` takes any free one, [`Node::api_addr`]). The round runs once now,
    /// then every `every`, and at once after a journal change. Its endpoint is
    /// built with `asked` among its groups'
    /// own relays, the relays `new --relay` or a link names: a computer in no
    /// group yet would else start at the build's, and offline wait out a
    /// report of relays that cannot answer (the run's modem-off rerun, 6.1 s
    /// for a join, relay fallbacks); and with the round every `every`, which
    /// the command gives as [`crate::ring_sync::DEFAULT_RING_SYNC_INTERVAL`]. The scale
    /// instrument (`tests/scale.rs`) passes a day, so that no node's own
    /// round runs inside one it is timing. A group's folder is placed under
    /// `places` ([`crate::folder::Folders::place`]): the command's `~/svrngs`,
    /// a test's own.
    pub async fn start_every(
        (data_dir, places): (PathBuf, Option<PathBuf>),
        key: SigningKey,
        relay: &RelayConfig,
        asked: &[Url],
        seeds: SeedText,
        api: SocketAddr,
        every: Duration,
    ) -> Result<Self, NodeError> {
        crate::declared::secret_dir(&data_dir).map_err(|source| NodeError::DataDir {
            path: data_dir.clone(),
            source,
        })?;
        let secret = SecretKey::from_bytes(&key.to_bytes());
        let rail = Arc::new(RingRail::new(&data_dir, Arc::new(key)));
        let token = crate::api::kept_token(&data_dir)?;
        // Bound before the endpoint, so a refused address leaves no endpoint
        // dropped open.
        let api = crate::api::bind(api).await?;
        // Built at the tier its groups' own relays answer at; the first ask
        // moves it to the build's at once if none does (crate::tiers).
        let asked: std::collections::BTreeSet<Url> = asked.iter().cloned().collect();
        let groups = rail.namespaces().unwrap_or_default();
        let meeting = crate::tiers::everywhere(
            &rail,
            &groups,
            &relay.build(),
            &crate::tiers::behind(),
            &asked,
        );
        let (held, relays) = crate::tiers::Held::built(meeting, asked);
        let at = RelayConfig {
            relay_urls: relays.iter().map(ToString::to_string).collect(),
            ..relay.clone()
        };
        // The WebRTC wire is bound with the endpoint, so an offer's peer
        // rides a network the lender enabled and nothing above iroh
        // changes (webrtc-node; webrtc-network; RELAY_COMMONS design 4).
        let direct = data_dir.join(crate::webrtc::direct::DIRECT_FILE);
        let (webrtc, wire) = crate::webrtc::WebRtc::new(secret.public().as_bytes(), direct.clone());
        let endpoint = crate::guest::build_relayed_endpoint_with(
            secret,
            Alpn::ALL.iter().map(|a| a.bytes().to_vec()).collect(),
            &at,
            Some(wire),
            Some(crate::webrtc::quick_paths(None)),
        )
        .await
        .map_err(NodeError::Endpoint)?;
        let (port, dir) = (api.addr.port(), data_dir.clone());
        let serve = move |routes| {
            let api = crate::api::serve(routes, api);
            crate::api::write_address(&dir, api.addr).map(|()| api)
        };
        // One transport: the round dials through it, and so does the live
        // lane's fan-out, which the record API runs (u3-3).
        Self::start_on(
            Arc::new(IrohTransport::new(endpoint)),
            (data_dir, places),
            rail,
            (relay, held),
            seeds,
            (token, port, Box::new(serve) as Serve),
            every,
            webrtc,
        )
        .await
    }

    /// [`Self::start_every`] once its endpoint and the record API's
    /// listener are bound: the node over `net`, its API served by `serve`,
    /// and the WebRTC handle its offers are answered through. A test
    /// passes a network and a serving of its own, so a node runs with no
    /// socket (docs/CHECKS.md, harness 3).
    #[expect(
        clippy::too_many_arguments,
        reason = "one call per node start: what it signs with, what it serves, and the wire it answers offers on"
    )]
    pub(crate) async fn start_on(
        transport: Arc<dyn Net>,
        (data_dir, places): (PathBuf, Option<PathBuf>),
        rail: Arc<RingRail>,
        (relay, held): (&RelayConfig, crate::tiers::Held),
        seeds: SeedText,
        (token, api_port, serve): (crate::api::Bearer, u16, Serve),
        every: Duration,
        webrtc: Arc<crate::webrtc::WebRtc>,
    ) -> Result<Self, NodeError> {
        let direct = data_dir.join(crate::webrtc::direct::DIRECT_FILE);
        let actor = actor_of(rail.signer());
        let mut stood_in = rail.namespaces().unwrap_or_default();
        stood_in.retain(|group| crate::door::stands_here(&rail, group));
        let start = crate::events::Event::Start(crate::events::Svrngs::here());
        crate::events::keep(&data_dir, &start);
        crate::lend::stamp(&data_dir, &stood_in);
        // Notify holds a permit for a change during a round, so the next
        // round carries it rather than waiting on the interval.
        let nudge = Arc::new(Notify::new());
        // One live buffer: the live route fills it, the loopback drain empties it.
        let live = Arc::new(LiveBuffer::default());
        let host = Arc::new(Host {
            transport: transport.clone(),
            rail: rail.clone(),
            actor: actor.clone(),
            relayed: relay.n0_services || !relay.relay_urls.is_empty(),
            build: relay.build(),
            emergency: crate::tiers::behind(),
            held: tokio::sync::watch::Sender::new(held),
            share: tokio::sync::watch::Sender::new(Share::default()),
            settled: tokio::sync::watch::Sender::new(false),
            asked: tokio::sync::watch::Sender::new(None),
            api_port,
            minting: Default::default(),
            meeting: Default::default(),
            stopping: Default::default(),
            stop_asked: Default::default(),
            states: Arc::new(svrngs_db::States::new(&data_dir, rail.signer().clone())),
        });
        let (folders, blobs, store) =
            crate::folder::Folders::start((&data_dir, places), host.clone(), nudge.clone())
                .await
                .map_err(NodeError::Endpoint)?;
        let (woken, changed) = (folders.woken.clone(), nudge.clone());
        let round_folders = folders.clone();
        rail.on_write(move |ns| {
            tracing::debug!(target: "node", namespace = ns, "node: journal changed; folder application and sync woken");
            woken.send_modify(|m| *m.entry(ns.into()).or_default() += 1);
            changed.notify_one();
        });
        let held = rail.namespaces().inspect_err(|why| {
            tracing::warn!(target: "node", %why, "node: groups unreadable at startup; their delegated writes remain closed")
        });
        for group in held.unwrap_or_default() {
            // Once per group at boot: its every other read says so at debug.
            if let Ok(crate::register::Standing::Older) = host.rail.standing(&group) {
                tracing::warn!(target: "node", namespace = group, "node: an older svrngs made this group, so it is held and read, nobody stands in it and nothing in it changes; making it again and inviting people by link is the way on");
                continue;
            }
            host.cut_over(&group);
        }
        // Resumed folders can write immediately on another runtime thread.
        // Their writer must not start before the notification path exists.
        folders.resume();
        // Its groups' own relays asked whether they answer, and each move of
        // this computer's home said (relay fallbacks).
        let homes = n0_future::task::AbortOnDropHandle::new(tokio::spawn(host.clone().moved()));
        let tiers = n0_future::task::AbortOnDropHandle::new(tokio::spawn(host.clone().check()));
        let share =
            n0_future::task::AbortOnDropHandle::new(tokio::spawn(host.clone().watch_share()));
        let rounds = Rounds::new(Default::default());
        // One provider, its key and its code store, shared by the door that
        // mints a code and the API that redeems it.
        let oidc = crate::oidc::Provider::new(data_dir.clone(), host.api_port, rail.clone())?;
        let (using, usage) = crate::door::Using::spawn_at(&data_dir);
        let door = crate::door::Door {
            ring: AskRound::new(nudge.clone(), &rounds),
            rail: rail.clone(),
            key: transport.id().as_bytes().to_owned(),
            data_dir: data_dir.clone(),
            using,
            choices: crate::door::choices::Choices::spawn(),
            folders: folders.clone(),
            oidc: oidc.clone(),
        };
        let (room, owner) = crate::room::owner::Room::new();
        let (plays, player) = crate::play::Plays::new();
        let asking = Asking {
            host: host.clone(),
            door,
            seeds,
            room,
            plays,
            played: Default::default(),
            sessions: crate::session::Sessions::new(token.clone(), host.api_port),
            lenders: crate::origin::Lenders::default(),
            #[cfg(unix)]
            keep: Default::default(),
        };
        let judging = tokio::spawn(crate::door::judge_at_start(asking.door.clone()));
        let judging = n0_future::task::AbortOnDropHandle::new(judging);
        let room = crate::room::owner::spawn(asking.clone(), owner);
        let play = crate::play::spawn(asking.clone(), player);
        #[cfg(unix)]
        let custody = crate::custody::run::spawn(asking.clone());
        // The record, and beside it what an app asks of this computer (u5-1).
        let rail_api = RailApi {
            rail: rail.clone(),
            live: live.clone(),
            transport: transport.clone(),
            build: host.build.clone(),
            emergency: host.emergency.clone(),
        };
        let routes = crate::api::router(
            rail_api.clone(),
            crate::surface::router(asking.clone())
                .merge(crate::folder::router(folders.clone()))
                .merge(crate::removal::router(asking.clone()))
                .merge(crate::join::router(asking.clone()))
                .merge(crate::room::route::router(asking.clone()))
                .merge(crate::webrtc::direct::router(direct.clone()))
                .merge(crate::play::router(asking.clone()))
                .merge(crate::session::router(asking.sessions.clone()))
                .merge(crate::door::feed::router(asking.door.using.1.clone()))
                .merge(keeping(false, &asking)),
            asking.door.oidc.clone().router(),
            crate::home::router(asking.clone(), rail_api, direct.clone()),
            token,
        );
        let api = serve(routes.clone());
        if api.is_err() {
            transport.close().await;
        }
        let api = api?;
        tracing::info!(
            target: "node",
            actor,
            data_dir = %data_dir.display(),
            dial = ?transport.addr(),
            api = %api.addr,
            "node: endpoint bound with the signing key"
        );
        // The members' protocol serves sync and the live lane, the door to
        // what this computer lends (u3-4), and what the people of a
        // member's groups lend (u4-5).
        // A holder carries its phone's own lines too (capability-signed).
        let carry = axum::Router::new()
            .route(CARRY_ROUTE, axum::routing::post(carry))
            .with_state(asking.clone());
        let holders = crate::door::holders_router(asking.door.clone()).merge(carry);
        let udp = asking.door.clone();
        let inbound = RingInbound {
            rail: rail.clone(),
            live,
            wake: nudge.clone(),
            states: host.states.clone(),
        };
        let members = ring_routes::router(inbound.clone())
            .merge(crate::door::router(asking.door.clone()))
            .merge(people_router(asking.clone()))
            .merge(crate::folder::members_router(folders));
        let redeem = crate::redeem::router(asking.clone());
        // The offer's route asks the door for a pass (webrtc-page), so its
        // router is built once, with the door, and served to any dialer.
        let webrtc = crate::webrtc::router(webrtc, asking.door.clone());
        // A dialer the keeper cut, on the members' protocol, is told so in
        // words on every route (U7), and served nothing else but the lines
        // that cut it, where it asks to sync (#179; ring_routes.rs `told_cut`).
        let gone = ring_routes::router(inbound).fallback(|| async { crate::door::gone() });
        let acceptor = transport.accept(Arc::new(
            move |alpn: &[u8], dialer: &PublicKey| match admit_dialer(&rail, alpn, dialer) {
                Some(Alpn::Member) => Admit::Serve(members.clone()),
                Some(Alpn::Redeem) => Admit::Serve(redeem.clone()),
                Some(Alpn::Lend) => Admit::Serve(holders.clone()),
                Some(Alpn::Blobs) => Admit::Blobs(blobs.0.clone(), blobs.1.clone()),
                Some(Alpn::Port) => Admit::Port(Box::new(udp.clone())),
                Some(Alpn::WebRtc) => Admit::Serve(webrtc.clone()),
                None if Alpn::of(alpn) == Some(Alpn::Member)
                    && rail.removed_anywhere(&key_actor(dialer)).is_some() =>
                {
                    tracing::debug!(target: "node", "node: the dialer was cut here, so it is told its cut");
                    Admit::Serve(gone.clone())
                }
                None => Admit::Refuse,
            },
        ));
        let round = spawn_ring_sync_loop(round_folders, every, nudge, rounds);
        Ok(Self {
            #[cfg(unix)]
            keep: asking.keep.clone(),
            _folders: Stop(store, host.clone()),
            _usage: usage,
            host,
            #[cfg(any(test, feature = "test-support"))]
            asking,
            api,
            #[cfg(any(test, feature = "test-support"))]
            routes,
            _acceptor: acceptor,
            _round: round,
            _tasks: [room, homes, tiers, share, play, judging],
            #[cfg(unix)]
            _custody: custody,
        })
    }

    /// Where an app on this computer reaches the record: a loopback
    /// address ([`crate::api`]).
    pub fn api_addr(&self) -> SocketAddr {
        self.api.addr
    }

    /// The endpoint this node dials and is dialled on, and its dials.
    pub fn net(&self) -> &dyn Net {
        &*self.host.transport
    }

    /// Until this process is asked to stop ([`asked_to_stop`]), or svrngs's
    /// command asks it to, as you ([`crate::surface::STOP_ROUTE`]), so that
    /// `svrngs restart` stops a svrngs nothing keeps at login and no signal
    /// is sent. Its caller then stops it as on Ctrl-C.
    pub async fn stopped(&self) {
        tokio::select! {
            () = asked_to_stop() => {}
            () = self.host.stop_asked.cancelled() => tracing::debug!(target: "node", "node: asked to stop by svrngs's command, as you"),
        }
    }

    /// What the round reads, and what makes a link ([`crate::invite`]).
    pub fn host(&self) -> &Host {
        &self.host
    }

    /// What every other computer's key standing in a group this node holds
    /// lends, each computer asked now and all at once, and where this computer reaches
    /// each lend. Nothing is kept between asks.
    pub async fn lends(&self) -> Lends {
        let groups = self.host.rail.standings().unwrap_or_default();
        self.host.lends_in(&groups, None).await
    }
}

impl Host {
    /// Whether this computer's home relay is reached, waited for up to
    /// [`ONLINE_WAIT`]; true at once with no relay to reach.
    pub async fn online(&self) -> bool {
        let wait = tokio::time::timeout(ONLINE_WAIT, self.transport.online());
        !self.relayed || wait.await.is_ok()
    }

    /// The relay's count of connections it reported rate limited, read
    /// every [`SHARE_ASKED_EVERY`] for its connection to the build's relay:
    /// a rise while this computer holds it spends the share, and the share
    /// is unspent once this computer no longer holds it — the connection
    /// ended of itself (share-refusal; RELAY_COMMONS design 3, "The
    /// signal"; the operator, 2026-11-18: a spent share stays spent for the
    /// life of the connection, 2dc7ebe4).
    ///
    /// The count is the endpoint's, not one relay's, so it is read only
    /// while this computer holds the build's relay, which alone carries the
    /// share; a report while it holds a group's own or n0's says nothing of
    /// it.
    pub(crate) async fn watch_share(self: Arc<Self>) {
        let mut every = tokio::time::interval(SHARE_ASKED_EVERY);
        let mut seen = self.transport.ratelimited();
        loop {
            every.tick().await;
            let count = self.transport.ratelimited();
            let at_build = self
                .held
                .borrow()
                .relays
                .iter()
                .any(|r| self.build.contains(r));
            let spent = at_build && (count > seen || self.share.borrow().limited);
            self.share.send_if_modified(|s| {
                let was = s.limited;
                s.limited = spent;
                was != spent
            });
            tracing::debug!(target: "share", count, seen, at_build, spent,
                "share: the relay's count of connections it reported rate limited, and whether this computer holds the build's relay");
            seen = count;
        }
    }

    /// One exchange of `namespace` with the node at `peer`, whatever this
    /// node's register says of it: a joiner syncs once from the issuer that
    /// admitted it, whom its own register may not know yet (PLAN §4,
    /// U2). The peer's addresses are seeded on the transport, so the round
    /// reaches it too once the register names it.
    pub async fn sync_with(&self, namespace: &str, peer: &EndpointAddr) -> ExchangeOutcome {
        let addrs: Vec<_> = peer.ip_addrs().copied().collect();
        self.transport.add_known_peer(peer.id, addrs.clone());
        let contact = Contact {
            key: peer.id,
            relays: peer.relay_urls().map(|r| r.clone().into()).collect(),
            iroh_direct_addrs: addrs,
        };
        let to: To = (&*self.transport, &contact);
        let mut out = exchange(to, &self.rail, namespace).await;
        tracing::debug!(target: "node", namespace, pulled = out.pulled, pushed = out.pushed, stop = ?out.stop,
            "node: sync_with — one exchange with the peer");
        // A joiner says its relay once the exchange brought its admission,
        // and takes it to the peer in a second: until one member holds it,
        // no member can dial this computer (relay-in-record).
        if out.stop.is_none() && self.say_relay(self.home()) {
            out.pushed += exchange(to, &self.rail, namespace).await.pushed;
        }
        out
    }

    /// Say in each group held where this computer is reached — `home`, its
    /// home relay ([`Host::home`]), or none when it reaches the network
    /// through none — by svrngs-core's `RelayAt`, which writes only when the
    /// record says otherwise (relay-in-record). With relays and none reached
    /// yet it says nothing, so a computer starting never withdraws its relay.
    /// Whether anything was written.
    ///
    /// A move off the relay the record names is said once two asks running
    /// find the new home. iroh moves a home for one net report and back: a
    /// full report (every 5 min) chooses with no hysteresis, its last report
    /// dropped (iroh-1.0.2 net_report.rs:316-317, 749-751), and an
    /// incremental one, done after one probe (:715-730), skips it when the
    /// home's probe is not among them (:808-815). Each such move said was a
    /// signed line held forever: 594 in 23 days from one computer (svrn-docs
    /// `rings/current/INCREMENTAL_FOLD.md` §7). Until the move is said the
    /// relay named still reaches this computer, as iroh keeps an old home
    /// until it is idle 60 s (socket/transports/relay/actor.rs:65, 473), and
    /// a member dials its group's relays beside it ([`Contact::named`]). A
    /// first say is at once: until a member holds one, none can dial here.
    pub fn say_relay(&self, home: Option<Url>) -> bool {
        if home.is_none() && self.relayed {
            tracing::debug!(target: "node", "node: no relay reached yet, so the record keeps what it says of this computer");
            return false;
        }
        let stayed = self.asked.send_replace(home.clone()) == home;
        let at = svrngs_core::RelayAt {
            key: self.actor.clone(),
            url: home,
        };
        let mut wrote = false;
        let held = self.rail.namespaces().inspect_err(|e| {
            tracing::warn!(target: "node", error = %e, "node: cannot list the groups held, so this computer's relay is said in none");
        });
        for namespace in held.unwrap_or_default() {
            self.cut_over(&namespace);
            // The kept register first: a commit reads the whole journal under
            // its lock, which every idle round paid (scale.rs's ceiling, 0.59 s
            // at 42e36ca against 0.02 s before). The core still decides a move.
            if let Ok(Standing::Members(m)) = self.rail.standing(&namespace) {
                let named = m.get(&self.actor).map(|me| &me.relay);
                let moved = named.is_some_and(Option::is_some) && !stayed;
                if named == Some(&at.url) || moved {
                    tracing::debug!(target: "node", namespace, url = ?at.url, ?named, stayed,
                        "node: the group names this computer's relay, or keeps the one it names while the home moved since the last ask, so nothing is committed");
                    continue;
                }
            }
            match self.rail.commit(&namespace, &at) {
                Ok(Ok(said)) => wrote |= !said.is_empty(),
                Ok(Err(why)) => {
                    tracing::debug!(target: "node", namespace, ?why, "node: this computer's relay not said in the group")
                }
                Err(e) => {
                    tracing::warn!(target: "node", namespace, error = %e, "node: this computer's relay could not be said in the group")
                }
            }
        }
        wrote
    }

    /// Where the group meets, said in `namespace` by this computer when it
    /// keeps the group and none is said yet (relay fallbacks): from the
    /// relay its file keeps. Asked of the kept register, as the relay is.
    /// Not made while a group is being kept ([`Host::meeting`]), as it may
    /// be half kept: each round asks again. A step that panicked holding it
    /// left its group half kept, so none is made after it either.
    pub(crate) fn cut_over(&self, namespace: &str) {
        let (Ok(_meeting), Ok(r)) = (self.meeting.try_lock(), self.rail.register(namespace)) else {
            tracing::debug!(target: "node", namespace, "node: a group is being kept, or one failed half kept, or this one's register is unreadable, so no cut over this time");
            return;
        };
        let keeps = r.keeper.as_deref() == Some(self.actor.as_str());
        if keeps && r.meets.is_none() {
            let own = crate::group::filed(&self.rail, namespace)
                .into_iter()
                .collect();
            let wrote = self.rail.commit(namespace, &svrngs_core::MeetsAt(own));
            tracing::debug!(target: "node", namespace, written = matches!(wrote, Ok(Ok(_))), "node: the keeper names where an old group meets, from the relay its file keeps, once (relay fallbacks)");
        }
    }

    /// The contact the computer `actor` is dialled by: its key, where each
    /// group held that it stands in meets, and the relay the groups held
    /// name for it ([`relay_of`]); `None` when it stands in none, or its
    /// key is no iroh key.
    pub(crate) fn contact(&self, actor: &str) -> Option<Contact> {
        self.rail.standing_anywhere(actor)?;
        let groups = self.rail.standings()?;
        let theirs = groups.iter().filter(|(_, m)| m.contains_key(actor));
        let meeting = theirs
            .map(|(ns, _)| self.meeting(ns))
            .reduce(Meeting::join)?;
        let key = actor_key(actor)?;
        Some(Contact::named(key, &meeting, relay_of(&groups, actor)))
    }

    /// Where this computer's browser opens the lend `offered` of the
    /// computer whose key is `lender`, actor hex: the lend's origin
    /// ([`Offered::label`]), or `None` for a key that is not one.
    pub(crate) fn origin(&self, lender: &str, offered: &Offered, version: u32) -> Option<String> {
        let label = offered.label(lender, version)?;
        Some(crate::origin::origin(&label, self.api_port))
    }

    /// This round's members, or `None` when the node has none to round
    /// with: every computer's key standing in a group this node holds, but
    /// this node's. A group whose register is unreadable adds nobody, as the
    /// round offers it to nobody.
    pub(crate) async fn members(&self) -> Option<Vec<OnlinePeer>> {
        let peers = self.standing_peers(&self.rail.standings()?);
        let peers = peers.into_iter().map(|(actor, n, contact)| OnlinePeer {
            name: format!("{}/{}", n.person, &actor[..8]),
            contact,
        });
        Some(peers.collect())
    }

    /// The groups held here that `actor` stands in, as [`RingRail::standings`]
    /// gives them, and this computer's person in the first of them it
    /// stands in too: whom a group's lends are answered to, and as whom.
    /// Groups that cannot be listed are svrngs's refusal, never no group
    /// (ralph/REVIEW_FINDINGS.md #103).
    pub(crate) fn shared_with(&self, actor: &str) -> Result<(Groups, Option<Person>), Response> {
        let mut groups = self.rail.standings().ok_or_else(|| {
            crate::door::LendRefusal::fault("the groups this computer is in cannot be read on it")
        })?;
        groups.retain(|(_, standing)| standing.contains_key(actor));
        let own = groups
            .iter()
            .find_map(|(_, standing)| standing.get(&self.actor))
            .map(|m| m.person.clone());
        Ok((groups, own))
    }

    /// Every key standing in `groups` that is dialled — a computer's,
    /// never a browser's (u4-1) — but this node's, once each, by its
    /// actor, with the person the first group naming it names and the
    /// relay `groups` name for it ([`relay_of`]).
    fn standing_peers(&self, groups: &[Group]) -> Vec<(String, Named, Contact)> {
        let mut keys: BTreeMap<String, (Named, Contact)> = BTreeMap::new();
        let relay = |a: &str| relay_of(groups, a);
        for (namespace, standing) in groups {
            let meeting = self.meeting(namespace);
            for (actor, person, key) in dialled(&self.actor, namespace, standing, &meeting, relay) {
                if keys.contains_key(actor) {
                    continue;
                }
                let name = format!("{person}/{}", &actor[..8]);
                tracing::debug!(target: "node", namespace, member = %name, "node: a member stands in the group, to dial");
                let named = Named {
                    person: person.clone(),
                    person_key: standing[actor].person_key.clone(),
                };
                keys.insert(actor.clone(), (named, key));
            }
        }
        keys.into_iter()
            .map(|(actor, (person, key))| (actor, person, key))
            .collect()
    }

    /// What the other computers' keys standing in `groups` lend, but
    /// `asker`'s, which knows its own, each computer asked now and all at
    /// once, each for at most [`ANSWER_WITHIN`], and where this computer
    /// reaches each lend. Nothing is kept between asks.
    pub(crate) async fn lends_in(&self, groups: &[Group], asker: Option<&str>) -> Lends {
        let answers = self.asked_lends(groups, asker).await;
        self.lends_from(groups, asker, &answers)
    }

    /// How each other computer standing in `groups` but `asker`'s answered
    /// what it lends, by its actor: each asked once, however many of
    /// `groups` it stands in, now and all at once, each for at most
    /// [`ANSWER_WITHIN`]. A computer answers by the asker's standing alone,
    /// never by a group (door.rs `lends`), so its one answer is each group's.
    pub(crate) async fn asked_lends(
        &self,
        groups: &[Group],
        asker: Option<&str>,
    ) -> BTreeMap<String, Answered> {
        let mut peers = self.standing_peers(groups);
        peers.retain(|(actor, _, _)| Some(actor.as_str()) != asker);
        let mut asks = Vec::with_capacity(peers.len());
        // Whose each ask is stays beside its task, never only in what the
        // task returns, so the join knows whose ask ended however it ends.
        for (actor, _, contact) in peers {
            let transport = self.transport.clone();
            asks.push((actor.clone(), tokio::spawn(async move {
                let asked = tokio::time::timeout(ANSWER_WITHIN, ask_lends(&*transport, &actor, contact));
                asked.await.unwrap_or_else(|_| {
                    tracing::debug!(target: "node", actor, within_ms = ANSWER_WITHIN.as_millis() as u64,
                        "node: lends — the computer did not answer in time, so it is named unanswered");
                    Answered::Unanswered
                })
            })));
        }
        let mut answers = BTreeMap::new();
        for (key, ask) in asks {
            // A task that ended without its answer (panicked, cancelled) is
            // could-not-judge as a dial that failed is, never left out.
            let answer = ask.await.unwrap_or_else(|e| {
                tracing::warn!(target: "node", actor = key, error = %e, "node: lends — the ask ended without the computer's answer, so it is named unanswered");
                Answered::Unanswered
            });
            answers.insert(key, answer);
        }
        answers
    }

    /// What the other computers' keys standing in `groups` lend, but
    /// `asker`'s, from how each answered ([`Host::asked_lends`], of these
    /// groups or more), and where this computer reaches each lend: only the
    /// computers standing in `groups`, each named as `groups` name it.
    pub(crate) fn lends_from(
        &self,
        groups: &[Group],
        asker: Option<&str>,
        answers: &BTreeMap<String, Answered>,
    ) -> Lends {
        let mut lends = Lends::default();
        for (key, named, _) in self.standing_peers(groups) {
            if Some(key.as_str()) == asker {
                continue;
            }
            // Asked of fewer groups than these, a computer is could-not-judge.
            let answer = answers.get(&key).cloned().unwrap_or_else(|| {
                tracing::warn!(target: "node", actor = key, "node: lends — the computer was not asked, so it is named unanswered");
                Answered::Unanswered
            });
            match answer {
                Answered::Lends(answered, version) => {
                    for offered in answered {
                        let Some(address) = self.origin(&key, &offered, version) else {
                            continue;
                        };
                        lends.lent.push(Lent {
                            version,
                            person: named.person.clone(),
                            key: key.clone(),
                            offered,
                            address,
                        });
                    }
                }
                Answered::Unanswered => lends.unlisted.unanswered.push(named),
                Answered::Unheard => lends.unlisted.unheard.push(named),
                Answered::Refused => lends.unlisted.refused.push(named),
                Answered::Older => lends.unlisted.older.push(named),
            }
        }
        (lends.lent).sort_by_key(|l| (l.person.clone(), l.offered.name.clone()));
        tracing::debug!(target: "node", lent = lends.lent.len(), unlisted = ?lends.unlisted,
            "node: lends — asked every computer of the groups");
        lends
    }
}

/// The relay `key` is dialled through: the first of `groups`, in the order
/// they are listed, that names one for it. The one rule the round, the lend
/// asks, a folder's fetch, a lend's origin and the people answer ask
/// (ralph/REVIEW_FINDINGS.md #127), so a group that has not yet heard where
/// `key` is reached never stands for one that has. Two that name different
/// relays are not told apart by age; `say_relay` writes in every group, so
/// they agree once each has synced.
pub(crate) fn relay_of<'a>(groups: &'a [Group], key: &str) -> Option<&'a Url> {
    let named = (groups.iter()).find_map(|(ns, m)| Some((ns, m.get(key)?.relay.as_ref()?)));
    tracing::debug!(target: "node", key, group = named.map(|(ns, _)| ns.as_str()), "node: the relay a key is dialled through, from the first group naming one");
    named.map(|(_, url)| url)
}

/// The keys standing in `namespace` that this node, `this`, dials: each a
/// computer's ([`crate::Device::dialled`], u4-1) and an iroh key, with its
/// person, dialled at every relay of `meeting`, the group's, and the relay
/// `relay` gives it — [`relay_of`] the groups held for the round and
/// [`Node::lends`], the group's own for the live fan-out. The
/// one decider the round, [`Node::lends`] and the live fan-out
/// (`rail.rs`'s `live_peers`) ask, so a browser's key is skipped by all
/// three or by none.
pub(crate) fn dialled<'a, 'r>(
    this: &str,
    namespace: &str,
    standing: &'a BTreeMap<String, Member>,
    meeting: &Meeting,
    relay: impl Fn(&str) -> Option<&'r Url>,
) -> Vec<(&'a String, &'a Person, Contact)> {
    let mut out = Vec::new();
    for (actor, m) in standing {
        let (person, device) = (&m.person, m.device);
        if actor == this {
            continue;
        }
        if !device.dialled() {
            tracing::debug!(target: "node", namespace, actor, ?device,
                "node: a member stands in the group from a browser, which dials and is never dialled");
            continue;
        }
        let Some(key) = actor_key(actor) else {
            tracing::warn!(target: "node", namespace, actor, "node: a standing key is not an iroh key, so it is not dialled");
            continue;
        };
        out.push((actor, person, Contact::named(key, meeting, relay(actor))));
    }
    out
}

/// How a computer asked what it lends answered: a closed set (AGENTS 9),
/// one for each of [`Unlisted`]'s lists and the list itself.
#[derive(Clone)]
pub(crate) enum Answered {
    /// What it lends, and the version its answer carries.
    Lends(Vec<Offered>, u32),
    Unanswered,
    Unheard,
    Refused,
    Older,
}

/// Ask the computer `key` what it lends. One that has not heard of this
/// one closes the connection as not admitted, read from that same dial
/// (`demo/runs/first-minute/2026-10-12/`; arch-peer (c), where a second
/// dial asked it once a request through the bridge had failed).
pub(crate) async fn ask_lends(transport: &dyn Fetch, actor: &str, contact: Contact) -> Answered {
    let asked = axum::http::Request::builder()
        .uri(LENDS_ROUTE)
        .header(SCOPE_HEADER, VERSION.to_string())
        .body(Default::default())
        .expect("a fixed route and a plain header");
    match transport.fetch(&contact, asked).await {
        Ok(r) if r.status().is_success() => answered(actor, r.body()),
        Ok(r) => {
            tracing::debug!(target: "node", actor, status = r.status().as_u16(), "node: lends — the computer refused the ask");
            Answered::Refused
        }
        Err(Unsent::NotAdmitted) => {
            tracing::debug!(target: "node", actor, "node: lends — the computer has not heard this one is in its group");
            Answered::Unheard
        }
        Err(e) => {
            tracing::debug!(target: "node", actor, error = %e, "node: lends — the computer did not answer");
            Answered::Unanswered
        }
    }
}

/// Computer `actor`'s answer `body` of what it lends: read only when it
/// carries this build's version or a later one ([`crate::version`]), so one
/// running an older svrngs is named so, never read field by field.
fn answered(actor: &str, body: &[u8]) -> Answered {
    #[derive(serde::Deserialize)]
    struct Answer {
        version: Option<u32>,
        lends: serde_json::Value,
    }
    let read = serde_json::from_slice::<Answer>(body);
    let version = read.as_ref().ok().map(|a| a.version);
    match read.and_then(|a| serde_json::from_value::<Vec<Offered>>(a.lends)) {
        _ if version.is_some_and(crate::version::older) => {
            tracing::debug!(target: "node", actor, version = ?version.flatten(), "node: lends — the computer runs an older svrngs, so what it lends is not read");
            Answered::Older
        }
        Ok(lends) => {
            tracing::debug!(target: "node", actor, lends = lends.len(), "node: lends — the computer answered");
            Answered::Lends(lends, version.flatten().unwrap_or_default())
        }
        Err(e) => {
            tracing::debug!(target: "node", actor, error = %e, "node: lends — the answer is not a list of lends, so it is refused");
            Answered::Refused
        }
    }
}

/// Where a member asks what the people of its groups lend (u4-5).
pub const PEOPLE_LENDS_ROUTE: &str = "/people/lends";

/// A lend as a member is told it when asking what the people of its
/// groups lend: whose it is, the key their computer is dialled by and the
/// relay its group names for it, `null` when it names none
/// (relay-in-record), and the lend (DESIGN §3, call 4: the asker dials the
/// lender itself).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lending {
    pub person: Person,
    pub key: String,
    pub relay: Option<String>,
    /// The version its computer's answer carries, so a page opening it
    /// knows whether its door takes a holder's link ([`crate::version`]).
    pub version: u32,
    #[serde(flatten)]
    pub offered: Offered,
}

/// The node's handles, one of each, and the one state of every router
/// that asks more than one of them (AUDIT §2.8, where `Surface` and the
/// redeem routes' `Issuer` each held a copy): its host, whose rail's
/// signer is the key a computer's origin signs its own passes with
/// ([`crate::origin`], sup-1); its door; its folders, where a group's is
/// placed ([`crate::folder::Folders::place`]); and how a group's seed is
/// read, for a link's ask and `/v1/groups`. [`RailApi`] and
/// [`RingInbound`] stay states of their own: tests build each without a
/// node (`tests/record_api.rs`, `ring_routes/tests.rs`).
#[derive(Clone)]
pub(crate) struct Asking {
    pub(crate) host: Arc<Host>,
    pub(crate) door: crate::door::Door,
    pub(crate) seeds: SeedText,
    /// The room's handle: its turns, and what it serves now ([`crate::room`]).
    pub(crate) room: crate::room::owner::Room,
    /// Play's handle: its turns, and what it opens now ([`crate::play`]).
    pub(crate) plays: crate::play::Plays,
    /// What has Play on, as Play's owner last looked, which a lend's origin
    /// reads ([`crate::play::Played`]).
    pub(crate) played: crate::play::Played,
    /// Who opened the home page and each lend's origin ([`crate::session`]).
    pub(crate) sessions: crate::session::Sessions,
    /// Which computers carry each carried app ([`crate::origin::Lenders`]).
    pub(crate) lenders: crate::origin::Lenders,
    /// What this computer keeps running, once the command started it
    /// ([`Node::keeps`]); none in a test's node, which keeps nothing.
    #[cfg(unix)]
    pub(crate) keep: Arc<std::sync::OnceLock<crate::keep::mine::Keep>>,
}

/// Keep's routes, the page's or the command's, where Keep builds.
pub(crate) fn keeping(page: bool, at: &Asking) -> axum::Router {
    #[cfg(unix)]
    let routes = crate::home::keeping::router(page).with_state(at.clone());
    #[cfg(not(unix))]
    let routes = {
        let _ = (page, at);
        axum::Router::new()
    };
    routes
}

fn people_router(asking: Asking) -> axum::Router {
    axum::Router::new()
        .route(PEOPLE_LENDS_ROUTE, get(people_lends))
        .route("/shelf", axum::routing::post(crate::folder::bring))
        .route("/runs", axum::routing::post(crate::folder::yes))
        .route(CARRY_ROUTE, axum::routing::post(carry))
        .with_state(asking)
}

/// `GET /people/lends`: what the people of the groups the dialer stands
/// in lend — this computer's lends under its own person and key, and each
/// other computer's but the asker's, asked now as [`Node::lends`] asks,
/// with its key — and whose computer did not say, and how. A browser asks it of the computer it
/// dials, which answers what it can see and proxies no lend (DESIGN §3,
/// call 4). A group the dialer does not stand in adds nothing. Beside them,
/// every removal and ask to remove in those groups, from each register
/// (v1-keeper-office (b)), and who is visiting them now (guests-pages;
/// [`crate::rail::visiting`]): `null` when one cannot be read here; and the
/// people standing in them, as `/v1/rail/people` answers them, for the
/// door (v1ui-door (d)); each carried app whose files changed since the
/// version that runs as the asker ([`crate::folder::Folders::changed`];
/// canon-pin (c)); and this build's version, which the page checks
/// once ([`crate::version`]).
async fn people_lends(
    State(at): State<Asking>,
    dialer: Option<Extension<Dialer>>,
    headers: axum::http::HeaderMap,
) -> Result<Response, Response> {
    if !crate::door::scope_aware(&headers) {
        tracing::debug!(target: "node", "node: people's lends refused — the ask carries no scope marker");
        return Err(err(
            StatusCode::FORBIDDEN,
            "this computer reads a scope marker on this ask: update svrngs and try again",
        ));
    }
    let Some(Extension(dialer)) = dialer else {
        tracing::warn!(target: "node", "node: people's lends refused — no verified dialer, so the request did not come on an iroh stream");
        return Err(err(
            StatusCode::FORBIDDEN,
            "what a group's people lend is asked only from within it",
        ));
    };
    let asker = dialer.actor();
    let (groups, own) = at.host.shared_with(&asker)?;
    let Some(own) = own else {
        tracing::debug!(target: "node", asker, "node: people's lends refused — the dialer stands in no group this computer stands in");
        return Err(err(StatusCode::FORBIDDEN, crate::door::LENDS_NOTHING));
    };
    let (lent, unlisted) = at.lent(&groups, &own, Some(&asker), false).await?;
    let registers = groups
        .iter()
        .map(|(namespace, _)| {
            at.host.rail.register(namespace).inspect_err(|e| {
                tracing::warn!(target: "node", asker, namespace, error = %e, "node: people's lends — a group's register is unreadable, so its removals and who is visiting are not known");
            })
        })
        .collect::<Result<Vec<_>, _>>()
        .ok();
    let (me, rs) = (at.host.actor.as_str(), registers.as_deref());
    let removals: Option<Vec<_>> =
        rs.map(|rs| rs.iter().flat_map(|r| r.removals.clone()).collect());
    let on: Option<Vec<_>> = rs.and_then(|rs| rs.iter().map(|r| visiting(r, me)).collect());
    let meets: Option<BTreeSet<_>> =
        rs.map(|rs| rs.iter().flat_map(|r| r.meets.clone()).flatten().collect());
    tracing::debug!(target: "node", asker, groups = groups.len(), lent = lent.len(), ?unlisted,
        removals = ?removals.as_ref().map(Vec::len), meets = ?meets.as_ref().map(|m| m.len()),
        "node: people's lends — answered what the people of the asker's groups lend, each with its lender's key");
    let mut body = serde_json::json!(unlisted);
    let mut lent = Vec::from_iter(lent.iter().filter_map(|l| serde_json::to_value(l).ok()));
    at.door.folders.said(&mut lent, &groups, &asker).await;
    body["lent"] = lent.into();
    body["removals"] = serde_json::json!(removals);
    body["meets"] = serde_json::json!(meets);
    body["visiting"] = serde_json::json!(on.map(|each| each.concat()));
    let people: BTreeMap<_, _> = groups.iter().flat_map(|(_, s)| s.clone()).collect();
    body["people"] = crate::rail::standing_json(&people);
    body["shelf"] = crate::folder::shelf();
    body["changed"] = at.door.folders.changed(&groups, &asker);
    body["version"] = VERSION.into();
    Ok(Json(body).into_response())
}

impl Asking {
    /// What the people of `groups` lend: this computer's own lends under
    /// `own`, its person, and each other computer's but `asker`'s, asked now
    /// as [`Node::lends`] asks, each with its lender's key, sorted by
    /// person then name; and whose computer did not say. Its `lender`'s
    /// own list says why one of its own is held and what answers there
    /// ([`crate::door::offered`]). The refusal is
    /// [`crate::door::offered`]'s, when this computer's declarations cannot
    /// be read.
    ///
    /// This computer's own are listed while the others are asked, so the
    /// answer waits [`ANSWER_WITHIN`] at most, however long its own ports
    /// take to answer [`crate::door::offered`]'s dial (surface.rs
    /// `a_lent_page_is_not_held_by_a_computer_that_never_answers`). `biased`
    /// polls `offered` first: its refusal comes before its first await, so
    /// a refused listing asks no other computer, as when it ran alone.
    pub(crate) async fn lent(
        &self,
        groups: &[Group],
        own: &Person,
        asker: Option<&str>,
        lender: bool,
    ) -> Result<(Vec<Lending>, Unlisted), Response> {
        let others = async { Ok(self.host.lends_in(groups, asker).await) };
        let (offered, others) =
            tokio::try_join!(biased; crate::door::offered(&self.door, lender), others)?;
        Ok(self.lent_from(groups, own, offered, others))
    }

    /// What the people of `groups` lend, as [`Asking::lent`] lists it, from
    /// this computer's own lends, `offered`, and the others', `others`.
    pub(crate) fn lent_from(
        &self,
        groups: &[Group],
        own: &Person,
        offered: Vec<Offered>,
        others: Lends,
    ) -> (Vec<Lending>, Unlisted) {
        let me = &self.host.actor;
        let mine = (offered.into_iter()).map(|o| (own.clone(), me.clone(), o, VERSION));
        let theirs = (others.lent.into_iter()).map(|l| (l.person, l.key, l.offered, l.version));
        let mut lent: Vec<Lending> = (mine.chain(theirs))
            .map(|(person, key, offered, version)| Lending {
                relay: relay_of(groups, &key).map(ToString::to_string),
                version,
                person,
                key,
                offered,
            })
            .collect();
        // A carried app only in its own group (COMMUNITY_APPS §7, found
        // 3), each computer's copy listed, so a phone knows every computer
        // to reach the group through; the pages show one (question.js `once`).
        let carries = |g: &str| groups.iter().any(|(ns, _)| ns == g);
        lent.retain_mut(|l| l.offered.listed(carries));
        lent.sort_by_key(|l| (l.person.clone(), l.offered.name.clone()));
        // This computer's own copy of a carried app first, so the one copy
        // a page opens is the one whose acts this computer signs as its own
        // person (capability-signed).
        lent.sort_by_key(|l| l.offered.group.is_some() && l.key != self.host.actor);
        self.lenders.heard(&lent);
        (lent, others.unlisted)
    }
}

/// The accept loop's decision: the protocol whose routes a dialer is
/// served, or `None` to close it. Any dialer may redeem a link; the member
/// protocol serves a dialer standing in any group this node holds and closes
/// the rest (PLAN §4, U1's inventory, "the mesh" row — upstream asked the
/// mesh, `acceptor.rs:47-61`). Asked once per connection, so a member
/// admitted or removed since the last dial is answered as it stands now.
/// The WebRTC protocol is a lend's too (webrtc-page): the offer names the
/// data endpoint, and the phone that makes it holds a live pass for the
/// lend it plays, which the route asks the door for (RELAY_COMMONS design 4).
fn admit_dialer(rail: &RingRail, alpn: &[u8], dialer: &PublicKey) -> Option<Alpn> {
    let actor = key_actor(dialer);
    match Alpn::of(alpn) {
        Some(Alpn::Member) | Some(Alpn::Blobs) | Some(Alpn::Port) => {}
        Some(Alpn::Redeem) => {
            tracing::debug!(target: "node", actor, "node: admitted to redeem a link — any dialer may");
            return Some(Alpn::Redeem);
        }
        Some(Alpn::Lend) | Some(Alpn::WebRtc) => {
            tracing::debug!(target: "node", actor, alpn = %String::from_utf8_lossy(alpn), "node: admitted to present a pass — any dialer may, and the route asks it");
            return Alpn::of(alpn);
        }
        None => {
            tracing::debug!(target: "node", actor, alpn = %String::from_utf8_lossy(alpn), "node: refused — a protocol this node does not speak");
            return None;
        }
    }
    if let Some((namespace, _)) = rail.standing_anywhere(&actor) {
        tracing::debug!(target: "node", actor, namespace, "node: admitted — the dialer stands in a group held here");
        return Alpn::of(alpn);
    }
    tracing::debug!(target: "node", actor, "node: refused — the dialer stands in no group held here");
    None
}

#[cfg(any(test, feature = "test-support"))]
mod tests_support;
#[cfg(any(test, feature = "test-support"))]
pub use tests_support::*;

#[cfg(test)]
mod tests;

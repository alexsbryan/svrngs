// SPDX-License-Identifier: AGPL-3.0-or-later
//! The node (PLAN §4, U1): one member's computer, its journals, iroh endpoint, sync route, round and loopback API. One
//! key signs and dials.

use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Notify;
use tracing::Instrument;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Json};
use serde::{Deserialize, Serialize};
use svrngs_core::relay::{Meeting, Tier, Url};

use crate::door::{refuse, Kind, LENDS_ROUTE};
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
    /// Where this computer's browser opens it: its origin on loopback, `http://<label>.localhost:<api port>/`
    /// ([`crate::origin`], u5-2).
    pub address: String,
}

/// A lends ask's wait on one computer before naming it unanswered: awake lenders answer in 324 ms, asleep dials ~10 s
/// (svrn-docs rings/demo/runs/mnp).
pub const ANSWER_WITHIN: Duration = Duration::from_secs(3);

/// How long `new`, `link` and the home page wait for this computer's
/// address before making a link, when it has a relay to reach.
pub const ONLINE_WAIT: Duration = Duration::from_secs(10);

/// How often the node reads the relay's count of connections it reported
/// rate limited (share-refusal; RELAY_COMMONS design 3, "The signal").
const SHARE_ASKED_EVERY: Duration = Duration::from_secs(1);

/// The link to the build's relay (RELAY_COMMONS 3): once rate-limited, the share stays spent for that connection, since
/// iroh 1.6.0 cannot remake one.
#[derive(Debug, Clone, Default)]
pub(crate) struct Share {
    /// Whether the relay has reported this computer's connection rate
    /// limited, while this computer still holds the build's relay.
    pub(crate) limited: bool,
    /// When the door last refused a large request over the build's relay,
    /// unix seconds, which the home page says; `None` when none was.
    pub(crate) refused: Option<i64>,
}

/// Resolves when asked to stop (Ctrl-C, SIGTERM, Windows console close or shutdown); the caller then closes the
/// endpoint so peers forget its path.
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
    // Windows closing this console, shutting down, or Ctrl-Break (as another program sends via
    // GenerateConsoleCtrlEvent): Windows has no other ask to stop.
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

/// People whose computer did not say what it lends: absent, not lending nothing, each by how it was not said, so one
/// that answered is never called mute.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Unlisted {
    /// Whose computer's answer was not had: no answer within [`ANSWER_WITHIN`], the dial failed, or this computer's ask
    /// panicked before saying how it went.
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

/// This computer's Keep, or why none, started before the node answers anything: no route asks one still starting
/// (K-CRASH-01).
#[cfg(unix)]
pub type KeepStart = Result<crate::keep::mine::Keep, String>;
#[cfg(not(unix))]
pub type KeepStart = Result<std::convert::Infallible, String>;
/// How a node starts its Keep, once its lends are judged ([`Node::start_every`]).
pub type KeepStarter = Box<dyn FnOnce() -> KeepStart + Send>;

/// A running node. Dropping it stops its round, its accept loop and its
/// folders, their store shut ([`Stop`]).
pub struct Node {
    host: Arc<Host>,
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
    /// Stopped with the node, in order: the room's owner, the meeting watch, the relays ask, the share's watch, and
    /// play's owner.
    _tasks: [n0_future::task::AbortOnDropHandle<()>; 5],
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

/// Drops with the node: cancels tasks and shuts the store before returning, so a new node can reopen it; dropped alone,
/// its own GC sweep keeps it open.
pub(crate) struct Stop(iroh_blobs::store::fs::FsStore, Arc<Host>);

impl Drop for Stop {
    fn drop(&mut self) {
        tracing::debug!(target: "node", "node: stopped, so its folders' tasks end and their store is shut");
        self.1.stopping.cancel();
        let shut = n0_future::future::block_on(self.0.shutdown());
        tracing::debug!(target: "node", shut = ?shut, "node: its store shut, or why not, so a new node may reopen it");
    }
}

/// What the round reads: the journals, the transport and the node's signing and dialling key; replaces upstream's
/// `RingSyncHost` trait (RUST_ARCH 7).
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
    /// n0's public relays, the emergency tier behind the build's: used when the build's fallback does not answer and no
    /// held group names a relay of its own.
    pub(crate) emergency: Vec<Url>,
    /// What its endpoint holds now, at which tier ([`crate::tiers`]).
    pub(crate) held: tokio::sync::watch::Sender<crate::tiers::Held>,
    /// What its connection to the build's relay has done, and the door's
    /// refusals over it ([`Share`]; share-refusal).
    pub(crate) share: tokio::sync::watch::Sender<Share>,
    /// The home the last [`Host::say_relay`] was asked to say, which the
    /// next reads to tell a home that stayed from one passing through.
    asked: tokio::sync::watch::Sender<Option<Url>>,
    /// The record API's port, where each lend has its origin (u5-2).
    pub(crate) api_port: u16,
    /// Held while a link is minted and across `new`'s first link: a newer link closes the issuer's last, so the home
    /// page's link is never closed by `new`'s.
    #[expect(clippy::disallowed_types, reason = "the links' sequencer")]
    pub(crate) minting: std::sync::Mutex<()>,
    /// Who asks to join at an ended link, for this computer's person to let in (redeem.rs `Asks`); held across no await.
    #[expect(
        clippy::disallowed_types,
        reason = "the redemptions' and Let in's one view of the asks"
    )]
    pub(crate) asks: std::sync::Mutex<crate::redeem::Asks>,
    /// Held while keeping a group and by [`Host::cut_over`], lest it read a half-kept group as meeting nowhere
    /// (svrn-docs rings/demo/runs/flakes/2026-11-12).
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
    /// The lends' answers this computer holds, by hash (folder/lent.rs): ended by a list read here, swept there.
    pub(crate) placements: tokio::sync::watch::Sender<crate::folder::lent::Placements>,
    /// Each placement's lend in its lender's list as last read (folder/lent.rs `OnList`).
    pub(crate) on_list:
        tokio::sync::watch::Sender<BTreeMap<iroh_blobs::Hash, crate::folder::lent::OnList>>,
}

impl Node {
    /// A node over `data_dir`, signing with `key`, serving on loopback `api`, a free port where it is held, rounds every `every`.
    pub async fn start_every(
        (data_dir, places): (PathBuf, Option<PathBuf>),
        key: SigningKey,
        relay: &RelayConfig,
        asked: &[Url],
        seeds: SeedText,
        api: SocketAddr,
        (every, keep): (Duration, KeepStarter),
    ) -> Result<Self, NodeError> {
        crate::declared::secret_dir(&data_dir).map_err(|source| NodeError::DataDir {
            path: data_dir.clone(),
            source,
        })?;
        let secret = SecretKey::from_bytes(&key.to_bytes());
        let rail = rail_at(&data_dir, key);
        let token = crate::api::kept_token(&data_dir)?;
        // Bound before the endpoint, so a refused address leaves no endpoint
        // dropped open.
        let api = crate::api::bind_or_free(api).await?;
        // Built at the tier its groups' own relays answer at; the first ask
        // moves it to the build's at once if none does (crate::tiers).
        let asked: std::collections::BTreeSet<Url> = asked.iter().cloned().collect();
        let groups = rail.namespaces().unwrap_or_default();
        let behind = crate::tiers::behind();
        let meeting = crate::tiers::everywhere(&rail, &groups, &relay.build(), &behind, &asked);
        let (held, relays) = crate::tiers::Held::built(meeting, asked);
        let at = RelayConfig {
            relay_urls: relays.iter().map(ToString::to_string).collect(),
            ..relay.clone()
        };
        // The WebRTC wire binds with the endpoint, so an offer's peer rides a network the lender enabled; nothing above
        // iroh changes (RELAY_COMMONS design 4).
        let direct = data_dir.join(crate::webrtc::direct::DIRECT_FILE);
        let (webrtc, wire) = crate::webrtc::WebRtc::new(secret.public().as_bytes(), direct.clone());
        let endpoint = crate::guest::build_relayed_endpoint_with(
            secret,
            Alpn::ALL.iter().map(|a| a.bytes().to_vec()).collect(),
            &at,
            Some(wire),
            Some(crate::webrtc::quick_paths(None)),
        )
        // The posture line carries the emergency tier this endpoint was given, so the log names every relay it may take.
        .instrument(tracing::info_span!("node", emergency = ?behind.iter().map(Url::as_str).collect::<Vec<_>>()))
        .await
        .map_err(NodeError::Endpoint)?;
        let (port, dir) = (api.addr.port(), data_dir.clone());
        let serve = move |routes| {
            let api = crate::api::serve(routes, api);
            crate::api::write_address(&dir, crate::api::API_FILE, api.addr).map(|()| api)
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
            (every, keep),
            webrtc,
        )
        .await
    }

    /// [`Self::start_every`] once its listeners are bound; a test passes its own network and serving, so a node runs
    /// with no socket (CHECKS.md, harness 3).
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
        (every, keep): (Duration, KeepStarter),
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
            asked: tokio::sync::watch::Sender::new(None),
            api_port,
            minting: Default::default(),
            asks: Default::default(),
            meeting: Default::default(),
            stopping: Default::default(),
            stop_asked: Default::default(),
            states: Arc::new(svrngs_db::States::new(&data_dir, rail.signer().clone())),
            placements: Default::default(),
            on_list: Default::default(),
        });
        let (folders, blobs, store, door_in) =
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
        let (using, usage) = crate::door::Using::spawn(Some(data_dir.clone()));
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
        door_in.send_replace(Some(door.clone()));
        // Each lend judged while the program it approves still runs, then Keep, which may move Keeper's (K-UP-03).
        crate::door::judge_at_start(door.clone()).await;
        let keep = keep();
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
            pipes: crate::device::Pipes::start(transport.clone(), data_dir.clone(), relay.clone())
                .await,
            #[cfg(unix)]
            keep: Arc::new(keep),
        };
        #[cfg(not(unix))]
        drop(keep);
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
            held: host.held.subscribe(),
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
                .merge(crate::api::activity(asking.door.using.1.clone()))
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
        // The members' protocol serves sync, the live lane, the door to this computer's lends (u3-4), the people's
        // lends (u4-5) and a holder's phone's lines.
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
        // A dialer the keeper cut is told so in words on every route (U7), served only the lines that cut it when it
        // asks to sync (#179; ring_routes.rs).
        let gone = ring_routes::router(inbound).fallback(|| async { crate::door::gone() });
        let acceptor = transport.accept(Arc::new(
            move |alpn: &[u8], dialer: &PublicKey| match admit_dialer(&rail, alpn, dialer) {
                Some(Alpn::Member) => Admit::Serve(members.clone()),
                Some(Alpn::Redeem) => Admit::Serve(redeem.clone()),
                Some(Alpn::Lend) => Admit::Serve(holders.clone()),
                Some(Alpn::Blobs) => Admit::Blobs(blobs.0.clone(), blobs.1.clone(), blobs.2.clone()),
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
            _tasks: [room, homes, tiers, share, play],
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

    /// Resolves when asked to stop ([`asked_to_stop`]) or when svrngs's command asks via
    /// [`crate::surface::STOP_ROUTE`], so `svrngs restart` needs no signal.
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

    /// What every other computer standing in this node's groups lends, all asked now at once, and where this computer
    /// reaches each lend. Nothing is kept.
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

    /// Watches the relay's rate-limit count, only while holding the build's relay (the count is the endpoint's): a rise
    /// spends the share (RELAY_COMMONS 3).
    pub(crate) async fn watch_share(self: Arc<Self>) {
        let mut every = tokio::time::interval(SHARE_ASKED_EVERY);
        let mut seen = self.transport.ratelimited();
        loop {
            every.tick().await;
            let count = self.transport.ratelimited();
            let at_build = (self.held.borrow().relays.iter()).any(|r| self.build.contains(r));
            let spent = at_build && (count > seen || self.share.borrow().limited);
            self.share
                .send_if_modified(|s| std::mem::replace(&mut s.limited, spent) != spent);
            tracing::debug!(target: "share", count, seen, at_build, spent,
                "share: the relay's count of connections it reported rate limited, and whether this computer holds the build's relay");
            seen = count;
        }
    }

    /// One exchange of `namespace` with `peer`, whatever the register says: a joiner syncs once from its issuer, whom
    /// its register may not know yet (U2).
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
        // A joiner says its relay once its admission arrived and takes it to the peer: until a member holds it, no
        // member can dial this computer.
        if out.stop.is_none() && self.say_relay(self.home()) {
            out.pushed += exchange(to, &self.rail, namespace).await.pushed;
        }
        out
    }

    /// Says in each held group where this computer is reached; a move is said only once two asks agree, since iroh
    /// flaps homes (INCREMENTAL_FOLD.md §7).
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
            // The kept register first: a commit reads the whole journal under its lock, which every idle round paid
            // (scale.rs's ceiling). The core decides a move.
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

    /// Says where a group meets when kept here and none is said yet; skipped while a group is being kept
    /// ([`Host::meeting`]); each round asks again.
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

    /// The contact `actor` is dialled by: its key, where its groups meet and the relay they name; `None` if it stands
    /// in none or isn't an iroh key.
    pub(crate) fn contact(&self, actor: &str) -> Option<Contact> {
        self.rail.standing_anywhere(actor)?;
        let groups = self.rail.standings()?;
        let theirs = groups.iter().filter(|(_, m)| m.contains_key(actor));
        let meeting = theirs
            .map(|(ns, _)| self.meeting(ns))
            .reduce(Meeting::join)?;
        let key = actor_key(actor)?;
        let at = (&meeting, self.held.borrow().tier);
        Some(Contact::named(key, at, relay_of(&groups, actor)))
    }

    /// Where this computer's browser opens `lender`'s lend `offered`: the lend's origin ([`Offered::label`]), or `None`
    /// for a key that is not one.
    pub(crate) fn origin(&self, lender: &str, offered: &Offered, version: u32) -> Option<String> {
        let label = offered.label(lender, version)?;
        Some(crate::origin::origin(&label, self.api_port))
    }

    /// This round's members, all keys standing in this node's groups but its own; `None` when there are none. An
    /// unreadable register's group adds nobody.
    pub(crate) async fn members(&self) -> Option<Vec<OnlinePeer>> {
        let peers = self.standing_peers(&self.rail.standings()?);
        let peers = peers.into_iter().map(|(actor, n, contact)| OnlinePeer {
            name: format!("{}/{}", n.person, &actor[..8]),
            contact,
        });
        Some(peers.collect())
    }

    /// The held groups `actor` stands in, and this computer's person in the first: whom lends are answered to, as whom.
    /// Unlistable groups are refused (#103).
    pub(crate) fn shared_with(&self, actor: &str) -> Result<(Groups, Option<Person>), Response> {
        let mut groups = self.rail.standings().ok_or_else(|| {
            refuse(
                Kind::Fault,
                "the groups this computer is in cannot be read on it",
            )
        })?;
        groups.retain(|(_, standing)| standing.contains_key(actor));
        let own = groups
            .iter()
            .find_map(|(_, standing)| standing.get(&self.actor))
            .map(|m| m.person.clone());
        Ok((groups, own))
    }

    /// Every dialled key (a computer's, never a browser's, u4-1) standing in `groups` but this node's, once each, with
    /// its person and relay ([`relay_of`]).
    fn standing_peers(&self, groups: &[Group]) -> Vec<(String, Named, Contact)> {
        let mut keys: BTreeMap<String, (Named, Contact)> = BTreeMap::new();
        let relay = |a: &str| relay_of(groups, a);
        for (namespace, standing) in groups {
            let meeting = self.meeting(namespace);
            let at = (&meeting, self.held.borrow().tier);
            for (actor, person, key) in dialled(&self.actor, namespace, standing, at, relay) {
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

    /// What other computers in `groups` but `asker`'s lend, each asked now for at most [`ANSWER_WITHIN`], and where
    /// each lend is reached. Nothing is kept.
    pub(crate) async fn lends_in(&self, groups: &[Group], asker: Option<&str>) -> Lends {
        self.lends_from(groups, asker, &self.asked_lends(groups, asker).await)
    }

    /// How each computer in `groups` but `asker`'s answered, each asked once, all now, for at most [`ANSWER_WITHIN`];
    /// one answer serves every group.
    pub(crate) async fn asked_lends(
        &self,
        groups: &[Group],
        asker: Option<&str>,
    ) -> BTreeMap<String, Answered> {
        let (mut peers, asked_at) = (
            self.standing_peers(groups),
            tokio::time::Instant::now().into_std(),
        );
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
            let lends = match &answer {
                Answered::Lends(lends, version) => {
                    let lend =
                        |o: &Offered| Some((o.label(&key, *version)?, o.since, o.groups.clone()?));
                    Some(lends.iter().filter_map(lend).collect::<Vec<_>>())
                }
                _ => None,
            };
            self.listed(&key, lends.as_deref(), asked_at);
            answers.insert(key, answer);
        }
        answers
    }

    /// What other computers in `groups` but `asker`'s lend, from their answers ([`Host::asked_lends`]), and where each
    /// lend is reached.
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
                    let lent = answered.into_iter().filter_map(|offered| {
                        Some(Lent {
                            address: self.origin(&key, &offered, version)?,
                            version,
                            person: named.person.clone(),
                            key: key.clone(),
                            offered,
                        })
                    });
                    lends.lent.extend(lent);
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

/// The relay `key` is dialled through: the first of `groups` naming one. The one rule all dialling asks
/// (REVIEW_FINDINGS.md #127); not told apart by age.
pub(crate) fn relay_of<'a>(groups: &'a [Group], key: &str) -> Option<&'a Url> {
    let named = (groups.iter()).find_map(|(ns, m)| Some((ns, m.get(key)?.relay.as_ref()?)));
    tracing::debug!(target: "node", key, group = named.map(|(ns, _)| ns.as_str()), "node: the relay a key is dialled through, from the first group naming one");
    named.map(|(_, url)| url)
}

/// The keys in `namespace` this node dials: computers' only (u4-1), iroh keys, at the group's relays and `relay`'s. One
/// decider, so all skip browsers.
pub(crate) fn dialled<'a, 'r>(
    this: &str,
    namespace: &str,
    standing: &'a BTreeMap<String, Member>,
    meeting: (&Meeting, Tier),
    relay: impl Fn(&str) -> Option<&'r Url>,
) -> Vec<(&'a String, &'a Person, Contact)> {
    let mut out = Vec::new();
    for (actor, Member { person, device, .. }) in standing {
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

/// Asks computer `key` what it lends; one that hasn't heard of this one closes the connection as not admitted, read
/// from that same dial.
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

/// `actor`'s answer `body`: read only when it carries this build's version or later ([`crate::version`]); an older
/// svrngs is named so, never read.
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

/// A lend as /people/lends lists it: as its lender's computer did, and what a carried app says of itself here.
#[derive(Serialize)]
struct Listed<'a> {
    #[serde(flatten)]
    lend: &'a Lending,
    #[serde(flatten)]
    said: Option<crate::folder::carried::Card>,
}

/// A lend as a member is told it: whose it is, their computer's key, the relay its group names (`null` when none), and
/// the lend (DESIGN §3, call 4).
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

/// The node's handles, one of each, and the one state shared by routers asking several (AUDIT §2.8). [`RailApi`] and
/// [`RingInbound`] stay separate.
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
    /// Each device lend's pipe on 127.0.0.1 ([`crate::device::Pipes`]).
    pub(crate) pipes: crate::device::Pipes,
    /// What this computer keeps running, or why nothing ([`KeepStart`]).
    #[cfg(unix)]
    pub(crate) keep: Arc<KeepStart>,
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

/// `GET /people/lends`: what the people of the dialer's groups lend, whose computer did not say and how, with removals,
/// visitors and people (DESIGN §3).
async fn people_lends(
    State(at): State<Asking>,
    dialer: Option<Extension<Dialer>>,
    headers: axum::http::HeaderMap,
) -> Result<Response, Response> {
    let forbidden = |why: &str| Err(err(StatusCode::FORBIDDEN, why));
    if !crate::door::scope_aware(&headers) {
        tracing::debug!(target: "node", "node: people's lends refused — the ask carries no scope marker");
        return forbidden(
            "this computer reads a scope marker on this ask: update svrngs and try again",
        );
    }
    let Some(Extension(dialer)) = dialer else {
        tracing::warn!(target: "node", "node: people's lends refused — no verified dialer, so the request did not come on an iroh stream");
        return forbidden("what a group's people lend is asked only from within it");
    };
    let asker = dialer.actor();
    let (groups, own) = at.host.shared_with(&asker)?;
    let Some(own) = own else {
        tracing::debug!(target: "node", asker, "node: people's lends refused — the dialer stands in no group this computer stands in");
        return forbidden(crate::door::LENDS_NOTHING);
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
    let said = at.door.folders.said(&lent, &groups, &asker).await;
    let lent = lent
        .iter()
        .zip(said)
        .map(|(lend, said)| Listed { lend, said });
    body["lent"] = serde_json::json!(lent.collect::<Vec<_>>());
    body["removals"] = serde_json::json!(removals);
    body["meets"] = serde_json::json!(meets);
    body["visiting"] = serde_json::json!(on.map(|each| each.concat()));
    let people: BTreeMap<_, _> = groups.iter().flat_map(|(_, s)| s.clone()).collect();
    body["people"] = crate::rail::standing_json(&people);
    body["shelf"] = at.door.folders.shelf();
    body["unpacked"] = at.door.folders.unpacked().into();
    body["changed"] = at.door.folders.changed(&groups, &asker);
    body["version"] = VERSION.into();
    Ok(Json(body).into_response())
}

impl Asking {
    /// What `groups`' people lend: this computer's own under `own`, others' but `asker`'s asked now; waits at most
    /// [`ANSWER_WITHIN`], however slow its own.
    pub(crate) async fn lent(
        &self,
        groups: &[Group],
        own: &Person,
        asker: Option<&str>,
        lender: bool,
    ) -> Result<(Vec<Lending>, Unlisted), Response> {
        let others = async { Ok(self.host.lends_in(groups, asker).await) };
        let person = |key: &str| crate::door::PersonKey::resolved(&self.door, key).map(|k| k.2);
        let whose = asker.and_then(person);
        let own_lends = crate::door::offered(&self.door, lender, whose.as_ref());
        let (offered, mut others) = tokio::try_join!(biased; own_lends, others)?;
        // The others answered this computer's person: an asker who is someone else is told no balance of theirs.
        let theirs = asker.is_some() && whose != person(&self.host.actor);
        tracing::debug!(target: "node", asker, theirs, "node: lends — other computers' balances are left out when the asker is not this computer's person");
        (others.lent.iter_mut().filter(|_| theirs)).for_each(|l| l.offered.given.clear());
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
        // A carried app only in its own group (COMMUNITY_APPS §7), each computer's copy listed so a phone knows every
        // way into the group; pages show one.
        let carries = |g: &str| groups.iter().any(|(ns, _)| ns == g);
        lent.retain_mut(|l| l.offered.listed(carries));
        lent.sort_by_key(|l| (l.person.clone(), l.offered.name.clone()));
        // This computer's copy of a carried app first, so the copy a page opens is the one whose acts this computer
        // signs as its own person.
        lent.sort_by_key(|l| l.offered.group.is_some() && l.key != self.host.actor);
        self.lenders.heard(&lent);
        (lent, others.unlisted)
    }
}

/// The accept loop's decision: the protocol to serve a dialer, or `None` to close it. Asked once per connection, so
/// admissions and removals apply now.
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
    // A browser's key never holds nor serves bytes by hash, so it never reaches Blobs (B9, B14).
    let browser =
        |m: &Member| m.device == svrngs_core::Device::Browser && alpn == Alpn::Blobs.bytes();
    if let Some((namespace, _)) = rail.standing_anywhere(&actor).filter(|(_, m)| !browser(m)) {
        tracing::debug!(target: "node", actor, namespace, "node: admitted — the dialer stands in a group held here, and is no browser's key on Blobs");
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

/// The file in the data dir where a computer keeps its own bounds (svrngs-core `Bounds`); absent, the design's.
pub const BOUNDS_FILE: &str = "bounds.json";

/// The rail over `data_dir`, signing with `key`, held to this computer's bounds.
fn rail_at(data_dir: &std::path::Path, key: SigningKey) -> Arc<RingRail> {
    Arc::new(RingRail::new(data_dir, Arc::new(key)).bounded(bounds_in(data_dir)))
}

/// This computer's bounds, read once at start: [`BOUNDS_FILE`]'s, else the design's, each field not read said at warn.
fn bounds_in(data_dir: &std::path::Path) -> svrngs_core::Bounds {
    let file = data_dir.join(BOUNDS_FILE);
    let read = crate::declared::read_json::<serde_json::Value>(&file);
    let read = read.inspect_err(|why| tracing::warn!(target: "node", file = %file.display(), why, "node: bounds.json cannot be read, so the design's bounds hold"));
    let (bounds, unread) = read
        .ok()
        .flatten()
        .map(|v| svrngs_core::Bounds::read(&v))
        .unwrap_or_default();
    for svrngs_core::pace::Unread { field, why, used } in unread {
        tracing::warn!(target: "node", file = %file.display(), field, why, used, "node: a bound in bounds.json not read; the design's value is used");
    }
    tracing::info!(target: "node", ?bounds, "node: this computer's bounds on its own writing and on what it takes");
    bounds
}

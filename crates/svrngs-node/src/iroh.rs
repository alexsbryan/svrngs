// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai commonwealth/crates/commonwealth-transport/src/iroh.rs@e1a43bcd2
//! EXPERIMENTAL dial-by-key transport over iroh (QUIC by Ed25519
//! key, hole-punching, optional relays). Upstream feature-gated it behind
//! `iroh`; in svrngs it is the only transport, so nothing gates it.
//!
//! ## Shape: hyper on the stream, both ways
//!
//! - Client side ([`Net::send`]): a request on a bi-stream of the
//!   connection kept to a member, dialled by its Ed25519 key — the
//!   [`Contact`]'s `key` — and read with hyper's HTTP/1 client, as the
//!   phone's page reads one (`web/src/http.rs`).
//! - Server side ([`IrohAcceptor`]): admits or closes each iroh
//!   connection on its ALPN and the dialer's verified key, and serves
//!   every bi-stream of an admitted one with hyper's HTTP/1 server and
//!   the axum router its admit decision names — no loopback listener, and the dialer
//!   reaches handlers as a [`Dialer`] request extension, never a header.
//!
//! (svrngs, arch-peer: upstream's dialling half was a loopback port per
//! peer, every call site's reqwest client pointed at it, and its "known
//! upgrade path" was this. The port accepted any program on the computer
//! and carried it to the peer as this computer's key, `tests/peer.rs`.)
//!
//! Upstream's `PeerTransport` port, `PeerContact`, `PeerEndpoint` and
//! `TrafficClass` did not come over: there is one transport, so it is a
//! concrete type (RUST_ARCH: a trait only at a real boundary), a contact is a
//! key with optional dial hints, and there is one ALPN ([`ALPN`]). The one
//! trait is [`Fetch`], a member asked and its answer read whole, the network
//! client boundary the round, a removal's tell and the live lane share: the
//! transport is its one impl in the product, and a test answers it in
//! process (docs/CHECKS.md, harness 4).
//!
//! ## Spike limitations (documented, intentional)
//!
//! - Peer iroh socket addresses come from the [`Contact`] or an explicitly
//!   seeded map ([`IrohTransport::add_known_peer`]); a bare key with neither
//!   is not dialled. (svrngs: unless the endpoint has an address lookup,
//!   which resolves it — PLAN §4, U1's "A bare key is dialled".)

use std::collections::{BTreeSet, HashMap};
use std::future::Future;
use std::net::{IpAddr, SocketAddr};

use eudoxia_community::binding;
use iroh::endpoint::Connection;
use iroh_blobs::api::{remote::GetProgress, Store};
use iroh_blobs::protocol::GetRequest;
use n0_future::boxed::BoxStream;
use tokio::time::timeout;

use crate::door::bound::Unchecked;
use crate::lend::Raw;
use crate::uid::{Conn, Owner};

use n0_future::task::AbortOnDropHandle;
use std::sync::Arc;
use std::time::Duration;

pub use crate::alpn::{Alpn, ALPN};
// The guest dialer lives in `crate::guest`, as it lived in
// `mesh_reach::guest` upstream (pb-reach-guest, phase-b-35); re-exported so
// callers spell it `svrngs_node::iroh::`.
pub use crate::guest::{build_relayed_endpoint, RelayConfig};

// Re-exported so callers build endpoints without declaring their own iroh
// dependency — keeps the version pin in exactly one place.
use iroh::TransportAddr;
pub use iroh::{Endpoint, EndpointAddr, PublicKey, RelayUrl, SecretKey};
use svrngs_core::relay::{Meeting, Url};
// svrngs: iroh's address book in memory, so a test tells a joiner the
// loopback addresses a link's bare key resolves to (u2-8).
pub use iroh::address_lookup::MemoryLookup;

/// A peer to dial: its key, and whatever dial hints are known. Upstream's
/// `PeerContact` was the mesh's gossiped record — a `NodeId`, IP addresses
/// and an optional key; here the key is the peer and the hints are optional.
#[derive(Debug, Clone)]
pub struct Contact {
    /// The peer's Ed25519 key — what the QUIC handshake verifies.
    pub key: PublicKey,
    /// Every relay the peer may be at: where its group meets, and the
    /// relay its group's record names for it (relay fallbacks).
    pub relays: BTreeSet<svrngs_core::relay::Url>,
    /// The peer's iroh UDP socket addresses, if known.
    pub iroh_direct_addrs: Vec<SocketAddr>,
}

impl Contact {
    /// A member by its key, dialled at every relay its group meets at
    /// (relay fallbacks; GROUP_RELAYS §7), so a member whose home moved to
    /// the group's fallback is reached there, and at the relay its group's
    /// record names for it (relay-in-record; DESIGN §6). With none of
    /// either its key alone, said: only an address lookup finds it then,
    /// and with none it is not dialled.
    pub fn named(key: PublicKey, meeting: &Meeting, recorded: Option<&Url>) -> Self {
        let relays: BTreeSet<Url> = meeting.relays().chain(recorded).cloned().collect();
        tracing::debug!(target: "transport", peer = %key.fmt_short(), relays = relays.len(), ?recorded,
            "transport: a member dialled at every relay its group meets at and the one its record names, its key alone with none");
        Self {
            key,
            relays,
            iroh_direct_addrs: Vec::new(),
        }
    }
}

/// Client half: a request to a member, dialled by its key.
#[derive(Debug)]
pub struct IrohTransport {
    pub(crate) endpoint: iroh::Endpoint,
    /// Out-of-band dial hints: pubkey → iroh UDP socket addresses.
    /// **Fallback only.** Dial info comes first from the [`Contact`] —
    /// relay URL + direct addrs.
    /// Retained so hermetic tests can seed addresses directly; when a
    /// contact carries its own addrs, both are merged.
    #[expect(clippy::disallowed_types, reason = "the transport's address cache")]
    known_addrs: std::sync::Mutex<HashMap<[u8; 32], Vec<SocketAddr>>>,
    /// Each unit read to renew a lend, by the cgroup that took the door's
    /// connection ([`Net::job`]).
    #[expect(clippy::disallowed_types, reason = "the transport's unit cache")]
    jobs: std::sync::Mutex<std::collections::BTreeMap<(String, u64), crate::job::Read>>,
    /// One connection per computer and protocol, kept while it stays open
    /// ([`Self::kept`]), the one rule for a member's requests and a folder's
    /// fetches (#177): each request is a bi-stream of it, as the phone's
    /// page sends one (`web/src/http.rs`), so a round dials a member once,
    /// not once a request (the ceiling's first round, every member dialled,
    /// cost 0.19 s of processor at 965b52b, the next 0.024 s). One that
    /// closes, or fails a request, is let go, so a member that restarted at
    /// another address is dialled anew where its contact says.
    pub(crate) conns: tokio::sync::watch::Sender<Connections>,
    /// The connections this computer's acceptor took, which [`Self::fetch`]
    /// closes with those it dialled.
    pub(crate) accepted: Accepted,
}

/// The connections an acceptor took, each by the key its handshake verified
/// ([`Connection::remote_id`]), shared with the transport that closes them.
pub type Accepted = tokio::sync::watch::Sender<Vec<Connection>>;

/// Each connection kept, by the computer's key and the protocol's bytes.
pub(crate) type Connections = std::collections::BTreeMap<([u8; 32], &'static [u8]), Connection>;

impl IrohTransport {
    #[expect(clippy::disallowed_types, reason = "the transport's address cache")]
    pub fn new(endpoint: iroh::Endpoint) -> Self {
        Self {
            endpoint,
            known_addrs: std::sync::Mutex::new(HashMap::new()),
            conns: tokio::sync::watch::Sender::new(Connections::new()),
            accepted: Accepted::default(),
            jobs: Default::default(),
        }
    }

    /// The connection kept to `peer` on `alpn` while it stays open, else
    /// one [`dialled`] within `within`, each dial's own cap, and kept.
    pub(crate) async fn kept(
        &self,
        peer: &Contact,
        alpn: Alpn,
        within: Duration,
    ) -> Result<Connection, Unsent> {
        let at = (*peer.key.as_bytes(), alpn.bytes());
        let kept = self.open(peer, alpn);
        tracing::debug!(target: "transport", peer = %peer.key.fmt_short(), ?alpn, kept = kept.is_some(), "iroh: a request on the connection kept to it, else on one dialled (#178)");
        if let Some(conn) = kept {
            return Ok(conn);
        }
        // Which of the key's addresses iroh dials: one in use is the only
        // one it sends to (syp-6 b).
        let known = self.endpoint.remote_info(peer.key).await;
        let known: Vec<String> = (known.iter().flat_map(|i| i.addrs()))
            .map(|a| format!("{:?} {:?}", a.addr(), a.usage()))
            .collect();
        tracing::debug!(target: "transport", peer = %peer.key.fmt_short(), ?alpn, ?known, "iroh: dialled by key, iroh holding these addresses for it");
        let to = self.endpoint_addr_for(peer).ok_or(Unsent::NoPath)?;
        let conn = dialled(&self.endpoint, to, alpn.bytes(), Some(within)).await?;
        self.conns.send_modify(|m| drop(m.insert(at, conn.clone())));
        Ok(conn)
    }

    /// The connection kept to `peer` on `alpn`, while it stays open.
    fn open(&self, peer: &Contact, alpn: Alpn) -> Option<Connection> {
        let at = (*peer.key.as_bytes(), alpn.bytes());
        let kept = self.conns.borrow().get(&at).cloned();
        kept.filter(|c| c.close_reason().is_none())
    }

    /// Every connection to `key` closed, dialled or accepted. iroh 1.0.2
    /// lets go of the address it sends a key's packets to only when no
    /// connection to the key is left
    /// (`src/socket/remote_map/remote_state.rs:486-488`), and a new
    /// connection's handshake goes to that address alone (`:799-809`). So
    /// while a restarted computer's dial into this one is open, a dial
    /// afresh goes to its old self's address, and is not answered
    /// (demo/runs/redial/2026-10-27). A lend it opened here is cut once.
    fn close_every(&self, key: &PublicKey) {
        let (conns, accepted) = (self.conns.borrow(), self.accepted.borrow());
        let dialled = conns.iter().filter(|((k, _), _)| k == key.as_bytes());
        let open = (dialled.map(|(_, c)| c))
            .chain(accepted.iter().filter(|c| c.remote_id() == *key))
            .filter(|c| c.close_reason().is_none());
        let closed = open
            .map(|c| c.close(0u32.into(), b"dialled afresh"))
            .count();
        tracing::debug!(target: "transport", peer = %key.fmt_short(), closed, "iroh: every connection to it closed before the dial afresh, so iroh picks its address anew; a lend on one is cut once");
    }
}

/// A member asked: a request to the computer `peer` names, its answer read
/// whole ([`Fetch::fetch`]). The boundary where the round's exchange
/// ([`crate::ring_sync::To`]), a removal's tell and the live lane's fan-out
/// meet the network, so a test answers it with the peer's own router in
/// this process (docs/CHECKS.md, harness 4). Whatever answers decides
/// nothing: the answer is the asked route's.
pub trait Fetch: Send + Sync {
    fn fetch<'a>(&'a self, peer: &'a Contact, req: WholeRequest) -> Fetched<'a>;
}

/// What a [`Fetch`] or a [`Net`] answers, once it comes.
pub type Later<'a, T> = std::pin::Pin<Box<dyn Future<Output = T> + Send + 'a>>;
/// An answer once it comes, or why none was sent: a [`Fetch`]'s, a dial's.
pub type Sent<'a, T> = Later<'a, Result<T, Unsent>>;
/// A [`Fetch`]'s answer, once it comes.
pub type Fetched<'a> = Sent<'a, Whole>;

impl Fetch for IrohTransport {
    /// [`Net::send`] of a request held whole, its answer read whole
    /// within [`ANSWERED_WITHIN`]; sent again once, on a connection dialled
    /// afresh, when it failed or was late on one kept ([`sent_again`]). A
    /// computer that restarted leaves the connection kept to its old self
    /// open until it has been silent for [`crate::dial::DIAL_WITHIN`], and a
    /// request on it fails then, though the computer answers a fresh dial
    /// (capability-scenes' Grapevine scene: the next round was a minute away).
    fn fetch<'a>(&'a self, peer: &'a Contact, req: WholeRequest) -> Fetched<'a> {
        Box::pin(async move {
            let kept = self.open(peer, Alpn::Member).is_some();
            let again = kept.then(|| req.clone());
            let answered = whole(self.send(peer, Alpn::Member, req.map(Into::into))).await;
            let (Err(failed), Some(again)) = (&answered, again.filter(|_| sent_again(&answered)))
            else {
                return answered;
            };
            tracing::debug!(target: "transport", peer = %peer.key.fmt_short(), %failed, "iroh: a request failed or was late on the connection kept to it, as one to a computer that restarted is: sent again, once, on one dialled afresh");
            self.close_every(&peer.key);
            whole(self.send(peer, Alpn::Member, again.map(Into::into))).await
        })
    }
}

/// Whether a request that came to `answered` on a kept connection is sent
/// again on one dialled afresh: every way it can stop is named here, so a
/// new one does not compile until it is placed.
pub(crate) fn sent_again(answered: &Result<Whole, Unsent>) -> bool {
    match answered {
        Err(Unsent::Failed(_) | Unsent::Late(_)) => true,
        Ok(_) | Err(Unsent::NoPath | Unsent::NotAdmitted | Unsent::Asleep(_)) => false,
    }
}

/// A node's network half ([`crate::node::Host`]): its endpoint, the dials
/// it makes and the connections it accepts, so a node runs with none bound
/// where a test answers each in this process (docs/CHECKS.md, harness 3).
/// [`IrohTransport`], which holds the endpoint, is its one impl in the
/// product; each method is the endpoint's or the transport's own.
pub trait Net: Fetch + std::any::Any {
    fn id(&self) -> PublicKey;
    fn addr(&self) -> EndpointAddr;
    fn addrs(&self) -> BoxStream<EndpointAddr>;
    /// The relays this endpoint is registered at now, its handshake done
    /// (iroh's `RelayStatus::is_connected`), each change.
    fn homes(&self) -> BoxStream<Vec<RelayUrl>>;
    /// Whether `relay` answers this computer's ask ([`crate::tiers`]).
    fn answers<'a>(&'a self, relay: &'a svrngs_core::relay::Url) -> Later<'a, bool>;
    fn online(&self) -> Later<'_, ()>;
    /// The endpoint's count of relay connections its relay reported rate
    /// limited: `relay_conns_ratelimited`, incremented at most once per
    /// connection (iroh 1.4.2 `socket/metrics.rs:55-60`,
    /// `socket/transports/relay/actor.rs:810-816`). The node's share
    /// watches it (share-refusal; RELAY_COMMONS design 3).
    fn ratelimited(&self) -> u64;
    /// `add` given to the endpoint as relays, and `drop` taken from it.
    fn relays(&self, add: Vec<RelayUrl>, drop: Vec<RelayUrl>) -> Later<'_, ()>;
    /// `req` sent to `peer` on `alpn`, on the connection kept to it.
    fn send<'a>(&'a self, peer: &'a Contact, alpn: Alpn, req: Request) -> Sent<'a, Streamed>;
    /// A connection to `to` on `alpn`, as [`dialled`].
    fn dial(&self, to: EndpointAddr, alpn: Alpn, within: Option<Duration>) -> Sent<'_, Connection>;
    /// `req` asked of `to` on `alpn`, on a connection dialled for it alone,
    /// uncapped: a link's issuer asked ([`crate::redeem`]).
    fn ask_once(&self, to: EndpointAddr, alpn: Alpn, req: Request) -> Sent<'_, Streamed>;
    /// `request` got from `peer` into `store` on the Blobs connection kept
    /// to it, which [`Net::let_go`] lets go when the get fails.
    fn get<'a>(
        &'a self,
        peer: &'a Contact,
        store: &'a Store,
        request: GetRequest,
    ) -> Sent<'a, GetProgress>;
    fn let_go(&self, peer: &PublicKey, alpn: Alpn);
    fn add_known_peer(&self, pubkey: PublicKey, addrs: Vec<SocketAddr>);
    fn endpoint_addr_for(&self, peer: &Contact) -> Option<EndpointAddr>;
    /// Each connection served as `admit` says ([`IrohAcceptor`]).
    fn accept(&self, admit: Admitting) -> IrohAcceptor;
    fn close(&self) -> Later<'_, ()>;
    /// A connection to the share at this computer's `at`, unchecked, which
    /// only [`crate::door::bound`] opens: TCP on loopback in the product.
    fn service(&self, at: SocketAddr) -> Later<'_, std::io::Result<Unchecked>>;
    /// Whose the socket at the far end of `conn` on this computer is
    /// ([`crate::uid::owner`]): read off the async runtime in the product.
    fn owner(&self, conn: Conn) -> Later<'_, Owner>;
    /// The `raw` sockets on a share's `port`, and what took `conn`, the
    /// door's connection to it ([`crate::uid::port`]): read off the async
    /// runtime in the product.
    fn read_port(&self, raw: Raw, port: u16, conn: Option<Conn>) -> Later<'_, PortRead>;
    /// What answers on a share's `port`, to approve, and the start now of
    /// `pid` ([`crate::uid::answering`]): read off the async runtime.
    fn answering(&self, raw: Raw, port: u16, pid: Option<u32>) -> Later<'_, PortAnswer>;
    /// The user unit `unit` now ([`crate::job::now`]), to renew a lend kept
    /// to it: read off the async runtime in the product, and kept for the
    /// cgroup `took` names, the door's connection's taker, so friends'
    /// requests to one held lend ask its user manager once.
    fn job(&self, unit: String, took: Option<u64>) -> Later<'_, crate::job::Read>;
}

/// A share's port as [`Net::answering`] reads it.
pub type PortAnswer = Result<crate::uid::Answering, crate::uid::Unread>;

/// A share's port as [`Net::read_port`] reads it.
pub type PortRead = Result<(binding::Read, binding::Took), crate::uid::Unread>;

/// A connection's two halves as one, as a lend's service is spoken to.
pub trait Duplex: tokio::io::AsyncRead + tokio::io::AsyncWrite + Send + Unpin {}
impl<T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Send + Unpin> Duplex for T {}

/// The acceptor's decision for each connection ([`spawn_acceptor`]).
pub type Admitting = Arc<dyn Fn(&[u8], &PublicKey) -> Admit + Send + Sync>;

impl Net for IrohTransport {
    fn id(&self) -> PublicKey {
        self.endpoint.id()
    }
    fn addr(&self) -> EndpointAddr {
        self.endpoint.addr()
    }
    fn addrs(&self) -> BoxStream<EndpointAddr> {
        Box::pin(iroh::Watcher::stream(self.endpoint.watch_addr()))
    }
    fn homes(&self) -> BoxStream<Vec<RelayUrl>> {
        use n0_future::StreamExt as _;
        let at = |h: Vec<iroh::endpoint::RelayStatus>| h.into_iter().filter(|h| h.is_connected());
        let homes = iroh::Watcher::stream(self.endpoint.home_relay_status());
        Box::pin(homes.map(move |h| at(h).map(|h| h.url().clone()).collect()))
    }
    fn answers<'a>(&'a self, relay: &'a svrngs_core::relay::Url) -> Later<'a, bool> {
        Box::pin(crate::tiers::answers(relay))
    }
    fn online(&self) -> Later<'_, ()> {
        Box::pin(self.endpoint.online())
    }
    fn ratelimited(&self) -> u64 {
        self.endpoint.metrics().socket.relay_conns_ratelimited.get()
    }
    fn relays(&self, add: Vec<RelayUrl>, drop: Vec<RelayUrl>) -> Later<'_, ()> {
        Box::pin(async move {
            for relay in add {
                self.endpoint
                    .insert_relay(relay.clone(), Arc::new(relay.into()))
                    .await;
            }
            for relay in drop {
                self.endpoint.remove_relay(&relay).await;
            }
        })
    }
    /// `req` sent to `peer` on `alpn`, on a bi-stream of the connection
    /// kept to it on that protocol, or of one dialled within
    /// [`crate::dial::DIAL_WITHIN`]: its answer's head, its body still to
    /// read, so a stream or a WebSocket is carried whole. A connection that
    /// fails a request is let go, and the next request dials afresh.
    fn send<'a>(&'a self, peer: &'a Contact, alpn: Alpn, req: Request) -> Sent<'a, Streamed> {
        Box::pin(async move {
            let conn = self.kept(peer, alpn, crate::dial::DIAL_WITHIN).await?;
            let answered = on_stream(&conn, req).await;
            if answered.is_err() {
                self.let_go(&peer.key, alpn);
            }
            answered
        })
    }
    fn dial(&self, to: EndpointAddr, alpn: Alpn, within: Option<Duration>) -> Sent<'_, Connection> {
        Box::pin(dialled(&self.endpoint, to, alpn.bytes(), within))
    }
    fn ask_once(&self, to: EndpointAddr, alpn: Alpn, req: Request) -> Sent<'_, Streamed> {
        Box::pin(async move { on_stream(&self.dial(to, alpn, None).await?, req).await })
    }
    fn get<'a>(
        &'a self,
        peer: &'a Contact,
        store: &'a Store,
        request: GetRequest,
    ) -> Sent<'a, GetProgress> {
        Box::pin(async move {
            let conn = self
                .kept(peer, Alpn::Blobs, crate::node::ANSWER_WITHIN)
                .await?;
            let paths = conn.paths();
            let path = paths.iter().find(|p| p.is_selected());
            let relayed = path.as_ref().map(|p| p.is_relay());
            let addr = path.as_ref().map(|p| format!("{:?}", p.remote_addr()));
            let rtt_ms = path.as_ref().map(|p| p.rtt().as_micros() as f64 / 1000.0);
            tracing::debug!(target: "folder", holder = %peer.key.fmt_short(), ?relayed, addr, rtt_ms, "folder: the path iroh selected for the fetch");
            drop(paths);
            Ok(store.remote().execute_get(conn, request))
        })
    }
    /// The connection kept to `peer` on `alpn` let go, a request on it
    /// failed: the next dials afresh.
    fn let_go(&self, peer: &PublicKey, alpn: Alpn) {
        self.conns
            .send_if_modified(|m| m.remove(&(*peer.as_bytes(), alpn.bytes())).is_some());
    }
    /// Seed dial hints for a peer. Test/fallback surface — a caller with a
    /// [`Contact`] passes its hints there instead.
    fn add_known_peer(&self, pubkey: PublicKey, addrs: Vec<SocketAddr>) {
        if let Ok(mut map) = self.known_addrs.lock() {
            map.insert(*pubkey.as_bytes(), addrs);
        }
    }
    /// Build the dial target from the contact's iroh info (its relays
    /// and direct addrs), merging any test-seeded `known_addrs`.
    /// `None` when there's no usable path (no relay AND no address) and the
    /// endpoint has no address lookup to resolve the key. (svrngs: upstream
    /// refused every bare key, since its mesh gossiped addresses; with no
    /// gossip a member is dialled by key and the relay its group names,
    /// relay-in-record, else the endpoint's own lookup — n0's DNS under
    /// `RelayConfig::n0_services` — finds it, PLAN §4, U1's "A bare key is dialled".)
    fn endpoint_addr_for(&self, peer: &Contact) -> Option<EndpointAddr> {
        // iroh sends a dial's first packets to every address it is given
        // (iroh-1.0.2 src/socket/remote_map/remote_state.rs:795-842).
        let relays = peer
            .relays
            .iter()
            .map(|r| TransportAddr::Relay(r.clone().into()));
        let ea = iroh::EndpointAddr::from_parts(peer.key, relays);
        let seeded = self
            .known_addrs
            .lock()
            .ok()
            .and_then(|m| m.get(peer.key.as_bytes()).cloned())
            .unwrap_or_default();
        // The address set is iroh's `BTreeSet`, so a hint given twice is
        // one address (iroh-base-1.0.2 `endpoint_addr.rs:118-121`).
        let addrs = peer.iroh_direct_addrs.iter().copied().chain(seeded);
        let ea = addrs.fold(ea, |ea, a| ea.with_ip_addr(a));
        if !ea.is_empty() {
            return Some(ea);
        }
        // A bare key resolves only by an address lookup, built only with
        // `n0_services` (`guest::relayed_endpoint_builder`) or one a test
        // adds; a closed endpoint has none.
        let lookup = (self.endpoint.address_lookup()).is_ok_and(|l| !l.is_empty());
        tracing::debug!(
            target: "transport",
            transport = "iroh",
            peer = %&peer.key.to_string()[..8],
            lookup,
            "iroh: a bare key — dialled through the endpoint's address lookup when it has one"
        );
        lookup.then_some(ea)
    }
    fn accept(&self, admit: Admitting) -> IrohAcceptor {
        spawn_acceptor(self.endpoint.clone(), self.accepted.clone(), move |a, k| {
            admit(a, k)
        })
    }
    fn close(&self) -> Later<'_, ()> {
        Box::pin(self.endpoint.close())
    }
    fn service(&self, at: SocketAddr) -> Later<'_, std::io::Result<Unchecked>> {
        Box::pin(crate::door::bound::dial(at))
    }
    fn owner(&self, conn: Conn) -> Later<'_, Owner> {
        let read = tokio::task::spawn_blocking(move || crate::uid::owner(conn));
        Box::pin(async move { read.await.unwrap_or(Owner::Unjudged("the read stopped")) })
    }
    fn read_port(&self, raw: Raw, port: u16, conn: Option<Conn>) -> Later<'_, PortRead> {
        let read = tokio::task::spawn_blocking(move || crate::uid::port(raw, port, conn));
        let stopped = crate::uid::Unread::Failed("the read stopped");
        Box::pin(async move { read.await.unwrap_or(Err(stopped)) })
    }
    fn answering(&self, raw: Raw, port: u16, pid: Option<u32>) -> Later<'_, PortAnswer> {
        let read = tokio::task::spawn_blocking(move || crate::uid::answering(raw, port, pid));
        let stopped = crate::uid::Unread::Failed("the read stopped");
        Box::pin(async move { read.await.unwrap_or(Err(stopped)) })
    }
    fn job(&self, unit: String, took: Option<u64>) -> Later<'_, crate::job::Read> {
        let (at, jobs) = (took.map(|c| (unit.clone(), c)), &self.jobs);
        let cached = |at: &(String, u64)| jobs.lock().ok()?.get(at).cloned();
        let kept = at.as_ref().and_then(cached);
        let read =
            tokio::task::spawn_blocking(|| kept.unwrap_or_else(move || crate::job::now(&unit)));
        Box::pin(async move {
            let read = read.await.unwrap_or(Err("the read stopped"));
            // One a restart, each a few dozen bytes: kept for the node's life.
            at.zip(jobs.lock().ok())
                .map(|(at, mut jobs)| jobs.insert(at, read.clone()));
            read
        })
    }
}

/// What a fetcher grants a holder per stream on a Blobs dial, which bounds
/// what waits in the holder's uplink: over 40 Mbit/s one fetcher's ping p95
/// was 110 ms at this and 261 ms at iroh's default, and the fetch no slower
/// (`demo/runs/swarm/2026-11-08/README.md`).
/// A TCP connection's two ends, as [`Net::owner`] reads whose they are.
pub(crate) fn ends(stream: &tokio::net::TcpStream) -> std::io::Result<Conn> {
    Ok(Conn {
        local: stream.local_addr()?,
        peer: stream.peer_addr()?,
    })
}

pub(crate) const BLOBS_RECEIVE_WINDOW: u32 = 512 * 1024;

/// A request held whole, so it can be sent again.
pub type WholeRequest = axum::http::Request<axum::body::Bytes>;

/// A POST of the JSON `body` to `route`, as a member's routes are asked
/// ([`Fetch::fetch`]).
pub(crate) fn posted(route: &str, body: impl Into<axum::body::Bytes>) -> WholeRequest {
    axum::http::Request::post(route)
        .header(axum::http::header::CONTENT_TYPE, "application/json")
        .body(body.into())
        .expect("a fixed route and header")
}

/// How long a request read whole waits for its answer, the dial included:
/// the ten seconds the round's reqwest client was built with
/// (`ring_sync.rs` `peer_client` at 965b52b, cut with the bridge), kept.
pub const ANSWERED_WITHIN: Duration = Duration::from_secs(10);

/// A request on the stream: axum's, as the door and the origin carry one.
pub type Request = axum::http::Request<axum::body::Body>;
/// An answer's head, its body read as it comes.
pub type Streamed = axum::http::Response<axum::body::Body>;
/// An answer read whole.
pub type Whole = axum::http::Response<axum::body::Bytes>;

/// Why a request to a computer has no answer, each traced at debug where
/// it is decided.
#[derive(Debug, thiserror::Error)]
pub enum Unsent {
    #[error("no dialable path: no relay, no address and no lookup")]
    NoPath,
    #[error("it answered, and does not know this computer stands in any group it holds")]
    NotAdmitted,
    /// A dial not answered within its cap: a computer taken as asleep.
    #[error("not answered within {0:?}")]
    Asleep(Duration),
    /// Asked, and its whole answer not read within the bound
    /// ([`ANSWERED_WITHIN`]): a computer up, and late.
    #[error("no whole answer within {0:?}")]
    Late(Duration),
    #[error("{0}")]
    Failed(String),
}

impl Unsent {
    /// Which of them, as the feed says it: its words may name an address.
    pub(crate) const fn kind(&self) -> &'static str {
        match self {
            Self::NoPath => "no-path",
            Self::NotAdmitted => "not-admitted",
            Self::Asleep(_) => "asleep",
            Self::Late(_) => "late",
            Self::Failed(_) => "failed",
        }
    }
}

/// `answer` read whole, within [`ANSWERED_WITHIN`], and no more of it than
/// a request may be ([`crate::peer_wire::MAX_REQUEST_BODY_BYTES`]): a
/// member's answer is a budget of what the asker lacks beside its own
/// digest or ask, as a request is, so a longer one is no answer.
pub(crate) async fn whole(
    answer: impl Future<Output = Result<Streamed, Unsent>>,
) -> Result<Whole, Unsent> {
    use http_body_util::{BodyExt, Limited};
    let read = async {
        let (head, body) = answer.await?.into_parts();
        let body = Limited::new(body, crate::peer_wire::MAX_REQUEST_BODY_BYTES);
        let body = body.collect().await.map_err(|e| e.to_string());
        Ok(Whole::from_parts(
            head,
            body.map_err(Unsent::Failed)?.to_bytes(),
        ))
    };
    let late = Unsent::Late(ANSWERED_WITHIN);
    timeout(ANSWERED_WITHIN, read).await.unwrap_or(Err(late))
}

/// A connection to `to` on `alpn`, dialled within `within` when given, and
/// then held as a phone's page holds its dial ([`crate::dial::held`]), so a
/// computer that stops answering a connection kept to it is taken as asleep
/// within the cap too, as a fresh dial would be.
pub(crate) async fn dialled(
    e: &Endpoint,
    to: EndpointAddr,
    alpn: &'static [u8],
    within: Option<Duration>,
) -> Result<Connection, Unsent> {
    let (peer, cap) = (to.id.fmt_short(), within.unwrap_or(Duration::MAX));
    // Held only when capped: held, iroh gives up a handshake silent for the
    // cap too, and a joiner's dial is not capped (`crate::dial`).
    // Of a computer's dials, only a fetcher's Blobs dial shrinks what the
    // sender may queue, so the household's uplink keeps room for everything
    // else; its lends keep theirs (a page's are held to `dial::QUEUED`).
    let window = (alpn == Alpn::Blobs.bytes()).then_some(BLOBS_RECEIVE_WINDOW);
    let held = within.map_or_else(Default::default, |_| crate::dial::held(window, None));
    let held = iroh::endpoint::ConnectOptions::new().with_transport_config(held);
    let connect = async move {
        let connecting = e.connect_with_opts(to, alpn, held).await;
        let connecting = connecting.map_err(|e| Unsent::Failed(e.to_string()))?;
        connecting.await.map_err(|e| not_dialled(&e, within))
    };
    let dialled = timeout(cap, connect)
        .await
        .unwrap_or(Err(Unsent::Asleep(cap)));
    tracing::debug!(target: "transport", %peer, ?within, kx = ?dialled.as_ref().ok().and_then(crate::dial::kx_group), error = ?dialled.as_ref().err(), "iroh: a dial, answered or not; one not answered in time is a computer taken as asleep");
    dialled
}

/// Why a handshake that did not finish is no connection. A capped dial is
/// held ([`crate::dial::held`]), its idle timer set to the cap, so the
/// handshake of a computer that never answers times out at the cap as the
/// dial's own timeout does, whichever of the two fires first: one cause,
/// said as one, [`Unsent::Asleep`]. Every other failure is said as it is.
pub(crate) fn not_dialled(e: &iroh::endpoint::ConnectingError, cap: Option<Duration>) -> Unsent {
    use iroh::endpoint::{ConnectingError, ConnectionError};
    match (e, cap) {
        (
            ConnectingError::ConnectionError {
                source: ConnectionError::TimedOut,
                ..
            },
            Some(cap),
        ) => Unsent::Asleep(cap),
        _ => Unsent::Failed(e.to_string()),
    }
}

/// `req` on a new bi-stream of `conn`, one HTTP/1 connection driven with
/// upgrades, a `Host` named when it names none, as the page names one
/// (`web/src/http.rs`); a failure read as [`Unsent::NotAdmitted`] when the
/// far end closed the connection as [`NOT_ADMITTED`].
pub(crate) async fn on_stream(conn: &Connection, mut req: Request) -> Result<Streamed, Unsent> {
    let host = req.headers_mut().entry(axum::http::header::HOST);
    host.or_insert(axum::http::HeaderValue::from_static("svrngs"));
    let sent = async {
        let (send, recv) = conn.open_bi().await.map_err(|e| e.to_string())?;
        let io = hyper_util::rt::TokioIo::new(tokio::io::join(recv, send));
        let shake = hyper::client::conn::http1::handshake(io).await;
        let (mut sender, driver) = shake.map_err(|e| e.to_string())?;
        tokio::spawn(driver.with_upgrades());
        let answer = sender.send_request(req).await.map_err(|e| e.to_string())?;
        Ok(answer.map(axum::body::Body::new))
    };
    let failed = match sent.await {
        Ok(answer) => return Ok(answer),
        Err(failed) => failed,
    };
    let unadmitted = closed_unadmitted(conn).await;
    tracing::debug!(target: "transport", peer = %conn.remote_id().fmt_short(), unadmitted, failed, "iroh: a request had no answer");
    if unadmitted {
        return Err(Unsent::NotAdmitted);
    }
    Err(Unsent::Failed(failed))
}

/// Whether the far end of `conn` closes it as [`NOT_ADMITTED`] within
/// [`CLOSED_WITHIN`]: it answered, and does not know this computer stands
/// in any group it holds.
pub(crate) async fn closed_unadmitted(conn: &Connection) -> bool {
    let closed = timeout(CLOSED_WITHIN, conn.closed()).await.ok();
    let unadmitted = matches!(&closed, Some(iroh::endpoint::ConnectionError::ApplicationClosed(c)) if c.reason.as_ref() == NOT_ADMITTED);
    tracing::debug!(target: "transport", peer = %conn.remote_id().fmt_short(), unadmitted, ?closed, "iroh: whether the peer closes this computer's connection as not admitted");
    unadmitted
}

/// The reason the acceptor closes a connection it does not admit with,
/// which a request on the stream reads ([`Unsent::NotAdmitted`]): the one answer a
/// stranger is given, at the connection and never in HTTP.
pub const NOT_ADMITTED: &[u8] = b"not admitted";

/// How long a request with no answer waits for its connection's close: the
/// acceptor closes as soon as the handshake is done.
const CLOSED_WITHIN: Duration = Duration::from_secs(1);

/// The acceptor's answer to a connection, decided once per connection on its
/// negotiated ALPN and the key its handshake verified.
#[derive(Clone)]
pub enum Admit {
    /// Serve every bi-stream on the connection with this router: the
    /// routes its protocol reaches, and no others.
    Serve(axum::Router),
    /// Hand the connection to iroh-blobs' provider (gf-1): a shared
    /// folder's bytes by hash from this store, on its own protocol, each
    /// connection and get told to the folder's events, which decide them.
    Blobs(Store, iroh_blobs::provider::events::EventSender),
    /// Hand the connection to the door's raw half (give-udp, give-tcp): a
    /// lent port's datagrams, or its connections, a stream each.
    Port(Box<crate::door::Door>),
    /// Close the connection before any stream is read: no HTTP answer.
    Refuse,
}

/// The key iroh's handshake verified for the connection a request came on.
/// [`IrohAcceptor`] inserts it as an extension into every request it serves,
/// and nothing outside this crate can build one, so a handler that extracts
/// `Extension<Dialer>` reads the connection — never a header a client typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dialer(pub(crate) PublicKey);

impl Dialer {
    /// The record's actor: the key's lowercase hex, as
    /// [`actor_of`](svrngs_core::actor_of) spells a signer.
    pub fn actor(&self) -> String {
        key_actor(&self.0)
    }
}

/// The connection a request came on, beside its [`Dialer`]: what the door
/// reads of the path it travels (svrngs, u3-6). Inserted by
/// [`IrohAcceptor`] as an extension, as the dialer is.
#[derive(Debug, Clone)]
pub struct Via(pub(crate) iroh::endpoint::Connection);

/// What a connection's selected path looks like now, as iroh's
/// `Connection::paths()` and `PathStats` report it: use, never capacity
/// (PLAN §4, U3's inventory, its iroh_path row).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observed {
    /// The address the path ends at, `None` when it rides a relay.
    pub addr: Option<IpAddr>,
    /// The relay it rides, `None` when it goes direct.
    pub relay: Option<RelayUrl>,
    pub rtt: Duration,
    /// Bytes this computer has sent on the path, and received.
    pub sent: u64,
    pub received: u64,
}

impl Via {
    /// The selected path — the one iroh sends on — or `None` when none is.
    /// Upstream classified a peer's addresses instead, and found a direct
    /// leg and a relay both active read as relayed while bytes went direct
    /// (`commonwealth-transport/src/iroh_path.rs:56-68`, `Mixed`); the
    /// selected path is the one carrying them.
    pub fn observe(&self) -> Option<Observed> {
        let paths = self.0.paths();
        let path = paths.iter().find(|p| p.is_selected())?;
        let stats = path.stats();
        let (addr, relay) = match path.remote_addr() {
            iroh::TransportAddr::Ip(a) => (Some(a.ip()), None),
            iroh::TransportAddr::Relay(r) => (None, Some(r.clone())),
            _ => (None, None),
        };
        Some(Observed {
            addr,
            relay,
            rtt: stats.rtt,
            sent: stats.udp_tx.bytes,
            received: stats.udp_rx.bytes,
        })
    }
}

/// The record's actor for an iroh key: its lowercase hex, as
/// [`actor_of`](svrngs_core::actor_of) spells a signer.
pub fn key_actor(key: &PublicKey) -> String {
    hex::encode(key.as_bytes())
}

/// The iroh key an actor's lowercase hex spells, or `None` — the inverse of
/// [`key_actor`], for a key the register names that the node dials.
pub fn actor_key(actor: &str) -> Option<PublicKey> {
    let bytes: [u8; 32] = hex::decode(actor).ok()?.try_into().ok()?;
    PublicKey::from_bytes(&bytes).ok()
}

/// Server half: accept iroh connections, and serve each bi-stream of an
/// admitted one with hyper's HTTP/1 server and the caller's router.
/// It runs until dropped.
pub type IrohAcceptor = AbortOnDropHandle<()>;

/// Spawn the accept loop. `admit` sees each connection's negotiated ALPN
/// and the dialer's key, verified by the QUIC handshake, once per
/// connection; [`Admit::Refuse`] closes the connection. Every bi-stream
/// of an admitted connection is one HTTP/1 connection served by the
/// router [`Admit::Serve`] names, each request carrying the dialer as a
/// [`Dialer`] extension.
///
/// The dial string that reaches an endpoint is public, so holding it is
/// not a credential; the verified key is the evidence `admit` decides
/// on. It is called again for every connection, so a decision that
/// consults live state sees membership change between dials.
/// Each connection is added to `accepted` ([`Fetch::fetch`]).
pub fn spawn_acceptor<F>(endpoint: iroh::Endpoint, accepted: Accepted, admit: F) -> IrohAcceptor
where
    F: Fn(&[u8], &PublicKey) -> Admit + Send + Sync + 'static,
{
    let admit = Arc::new(admit);
    let task = tokio::spawn(async move {
        while let Some(incoming) = endpoint.accept().await {
            let (admit, accepted) = (admit.clone(), accepted.clone());
            tokio::spawn(async move {
                let Ok(conn) = incoming.await.inspect_err(|e| {
                    tracing::debug!(
                        target: "transport",
                        error = %e,
                        "iroh acceptor: handshake failed"
                    );
                }) else {
                    return;
                };
                accepted.send_modify(|a| {
                    a.retain(|c| c.close_reason().is_none());
                    a.push(conn.clone());
                });
                // A fully-accepted connection has a negotiated ALPN and
                // a verified dialer key (from the peer's TLS
                // certificate). Admit this connection's streams by both.
                let alpn = conn.alpn().to_vec();
                let dialer = Dialer(conn.remote_id());
                tracing::debug!(target: "transport", dialer = %dialer.actor(), kx = ?crate::dial::kx_group(&conn), "iroh acceptor: a handshake done, on this key exchange group");
                let router = match admit(&alpn, &dialer.0) {
                    Admit::Refuse => {
                        tracing::warn!(
                            target: "transport",
                            alpn = %String::from_utf8_lossy(&alpn),
                            dialer = %dialer.actor(),
                            "iroh acceptor: dialer not admitted — closing connection"
                        );
                        conn.close(0u32.into(), NOT_ADMITTED);
                        return;
                    }
                    Admit::Blobs(store, events) => {
                        tracing::debug!(target: "transport", dialer = %dialer.actor(), "iroh acceptor: dialer admitted — its connection handed to the blobs provider");
                        return iroh_blobs::provider::handle_connection(conn, store, events).await;
                    }
                    Admit::Port(door) => {
                        tracing::debug!(target: "transport", dialer = %dialer.actor(), "iroh acceptor: dialer admitted — its connection handed to the door's raw half, UDP or TCP");
                        return crate::door::udp::serve(*door, conn).await;
                    }
                    Admit::Serve(router) => {
                        tracing::debug!(
                            target: "transport",
                            alpn = %String::from_utf8_lossy(&alpn),
                            dialer = %dialer.actor(),
                            "iroh acceptor: dialer admitted — serving its streams"
                        );
                        router
                    }
                };
                // Ends when the connection closes.
                while let Ok((send, recv)) = conn.accept_bi().await {
                    let via = Via(conn.clone());
                    tokio::spawn(serve_stream(send, recv, dialer, via, router.clone()));
                }
            });
        }
    });
    AbortOnDropHandle::new(task)
}

/// One bi-stream is one HTTP/1 connection: hyper parses every request on it,
/// the dialer is inserted as the request's [`Dialer`], its connection as
/// its [`Via`], and `router` answers.
async fn serve_stream(
    send: iroh::endpoint::SendStream,
    recv: iroh::endpoint::RecvStream,
    dialer: Dialer,
    via: Via,
    router: axum::Router,
) {
    use tower::ServiceExt;
    let io = hyper_util::rt::TokioIo::new(tokio::io::join(recv, send));
    let service =
        hyper::service::service_fn(move |mut req: hyper::Request<hyper::body::Incoming>| {
            req.extensions_mut().insert(dialer);
            req.extensions_mut().insert(via.clone());
            router.clone().oneshot(req)
        });
    // svrngs (u5-2): with upgrades, so the door carries a WebSocket.
    if let Err(e) = hyper::server::conn::http1::Builder::new()
        .serve_connection(io, service)
        .with_upgrades()
        .await
    {
        tracing::debug!(
            target: "transport",
            dialer = %dialer.actor(),
            error = %e,
            "iroh acceptor: a stream's HTTP connection ended in error"
        );
    }
}

#[cfg(test)]
pub(crate) mod tests;

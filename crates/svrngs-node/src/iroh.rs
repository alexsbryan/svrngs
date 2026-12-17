// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai commonwealth/crates/commonwealth-transport/src/iroh.rs@e1a43bcd2
//! Dial-by-key transport over iroh, svrngs's only one: hyper HTTP/1 on bi-streams both ways, the dialer a verified
//! [`Dialer`] extension, never a header.

use std::collections::{BTreeSet, HashMap};
use std::future::Future;
use std::net::{IpAddr, SocketAddr};

use eudoxia_community::binding;
use iroh::endpoint::Connection;
use iroh_blobs::api::{remote::GetProgress, Store};
use iroh_blobs::protocol::{GetRequest, ObserveRequest};
use iroh_blobs::Hash;
use n0_future::boxed::BoxStream;
use tokio::time::timeout;

use crate::device::{Admits, Device, DeviceAlpn};
use crate::door::bound::Unchecked;
use crate::lend::Raw;
use crate::uid::{Conn, Owner};

use n0_future::task::AbortOnDropHandle;
use std::sync::Arc;
use std::time::Duration;

pub use crate::alpn::{Alpn, ALPN};
// The guest dialer lives in `crate::guest`, as upstream's `mesh_reach::guest`; re-exported so callers spell it
// `svrngs_node::iroh::`.
pub use crate::guest::{build_relayed_endpoint, RelayConfig};

// Re-exported so callers build endpoints without declaring their own iroh
// dependency — keeps the version pin in exactly one place.
use iroh::TransportAddr;
pub use iroh::{Endpoint, EndpointAddr, PublicKey, RelayUrl, SecretKey};
use svrngs_core::relay::{Meeting, Tier, Url};
// svrngs: iroh's address book in memory, so a test tells a joiner the
// loopback addresses a link's bare key resolves to (u2-8).
pub use iroh::address_lookup::MemoryLookup;

/// A peer to dial: its key, and whatever dial hints are known; the key is the peer and the hints are optional.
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
    /// A member by key, dialled where its group meets `at` this computer's tier (GROUP_RELAYS §7) and at its recorded
    /// relay; else by lookup.
    pub fn named(key: PublicKey, at: (&Meeting, Tier), recorded: Option<&Url>) -> Self {
        let relays: BTreeSet<Url> = at.0.dialled(at.1).chain(recorded).cloned().collect();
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
    /// Out-of-band dial hints, pubkey to iroh UDP addresses. Fallback only, kept so hermetic tests can seed addresses;
    /// merged with a contact's own.
    #[expect(clippy::disallowed_types, reason = "the transport's address cache")]
    known_addrs: std::sync::Mutex<HashMap<[u8; 32], Vec<SocketAddr>>>,
    /// Each unit read to renew a lend, by the cgroup that took the door's
    /// connection ([`Net::job`]).
    #[expect(clippy::disallowed_types, reason = "the transport's unit cache")]
    jobs: std::sync::Mutex<std::collections::BTreeMap<(String, u64), crate::job::Read>>,
    /// One connection per computer and protocol, kept while open (#177): each request a bi-stream, so a round dials a
    /// member once; a failed one is let go.
    pub(crate) conns: tokio::sync::watch::Sender<Connections>,
    /// The connections this computer's acceptor took, which [`Self::close_every`]
    /// closes with those it dialled.
    pub(crate) accepted: Accepted,
    /// One connection per device and ALPN, dialled outward alone: the node accepts no stream a device opens on it.
    devices:
        tokio::sync::watch::Sender<std::collections::BTreeMap<(PublicKey, DeviceAlpn), Connection>>,
}

/// The connections an acceptor took, each by the key its handshake verified
/// ([`Connection::remote_id`]), shared with the transport that closes them.
pub type Accepted = tokio::sync::watch::Sender<Vec<Connection>>;

/// Where the acceptor hands each Blobs connection to the provider, which paces its sends by the connection's RTT.
pub type Conns = tokio::sync::mpsc::UnboundedSender<Connection>;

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
            devices: Default::default(),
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
        let dial = || dialled(&self.endpoint, to.clone(), alpn.bytes(), Some(within));
        let conn = match dial().await {
            Err(unsent) if stale(&unsent, self.astray(&peer.key)) => {
                tracing::debug!(target: "transport", peer = %peer.key.fmt_short(), ?alpn, "iroh: a dial asleep while its own dial in rides no path iroh selected, as a computer restarted on a new address: every connection to it closed, dialled once more");
                self.close_every(&peer.key);
                dial().await?
            }
            dialled => dialled?,
        };
        self.conns.send_modify(|m| drop(m.insert(at, conn.clone())));
        Ok(conn)
    }

    /// The connection kept to `peer` on `alpn`, while it stays open.
    fn open(&self, peer: &Contact, alpn: Alpn) -> Option<Connection> {
        let at = (*peer.key.as_bytes(), alpn.bytes());
        let kept = self.conns.borrow().get(&at).cloned();
        kept.filter(|c| c.close_reason().is_none())
    }

    /// Whether a connection `key` dialled in is open on no path iroh selected for it: an address no live connection
    /// uses (path_watcher.rs:229-237).
    fn astray(&self, key: &PublicKey) -> bool {
        let accepted = self.accepted.borrow();
        let mine = |c: &&Connection| c.remote_id() == *key && c.close_reason().is_none();
        let open: Vec<&Connection> = accepted.iter().filter(mine).collect();
        let on_none = |c: &&&Connection| !c.paths().iter().any(|p| p.is_selected());
        let astray = open.iter().filter(on_none).count();
        tracing::debug!(target: "transport", peer = %key.fmt_short(), open = open.len(), astray, "iroh: its own dials into this computer after a dial to it failed, and how many ride no path iroh selected for it");
        astray > 0
    }

    /// Every connection to `key` closed: iroh 1.0.2 keeps a key's old address while any connection is left, so a
    /// restarted peer can't be redialled otherwise.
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

/// A member asked, its answer read whole: the network boundary a test answers in process (docs/CHECKS.md, harness 4).
/// The answer is the asked route's.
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
    /// [`Net::send`] read whole within [`ANSWERED_WITHIN`]; resent once on a fresh dial if it failed or was late on a
    /// kept one, which a restart leaves stale.
    fn fetch<'a>(&'a self, peer: &'a Contact, req: WholeRequest) -> Fetched<'a> {
        Box::pin(async move {
            let again = self.open(peer, Alpn::Member).map(|_| req.clone());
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

/// Whether a request that came to `answered` on a kept connection is resent on a fresh dial: every way it can stop is
/// named, so a new one must be placed.
pub(crate) fn sent_again(answered: &Result<Whole, Unsent>) -> bool {
    match answered {
        Err(Unsent::Failed(_) | Unsent::Late(_)) => true,
        Ok(_) | Err(Unsent::NoPath | Unsent::NotAdmitted | Unsent::Asleep(_)) => false,
    }
}

/// Whether a failed dial is redialled after every connection to the key closes: asleep, its dial in astray
/// (remote_state.rs:486-491).
pub(crate) fn stale(unsent: &Unsent, astray: bool) -> bool {
    matches!(unsent, Unsent::Asleep(_)) && astray
}

/// A node's network half: endpoint, dials and accepted connections, so a test answers each in process (docs/CHECKS.md,
/// harness 3). One impl in product.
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
    /// Relay connections reported rate limited, `relay_conns_ratelimited`, at most once per connection (iroh 1.6.0);
    /// watched by the share (RELAY_COMMONS 3).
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
    /// Whether the Blobs connection kept to `peer` has a selected direct path within `within`; one without is closed and
    /// let go (B4).
    fn direct<'a>(&'a self, peer: &'a Contact, within: Duration) -> Later<'a, bool>;
    /// What `peer` holds of `hash`, verified: its bitfield, then each time it grows, on the Blobs connection kept to it.
    fn observe<'a>(&'a self, peer: &'a Contact, store: &'a Store, hash: Hash) -> Sent<'a, Seen>;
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
    /// The `raw` sockets on a share's `port`, and what took `conn`, the door's connection to it ([`crate::uid::port`]);
    /// read off the async runtime.
    fn read_port(&self, raw: Raw, port: u16, conn: Option<Conn>) -> Later<'_, PortRead>;
    /// What answers on a share's `port`, to approve, and the start now of
    /// `pid` ([`crate::uid::answering`]): read off the async runtime.
    fn answering(&self, raw: Raw, port: u16, pid: Option<u32>) -> Later<'_, PortAnswer>;
    /// The user unit `unit` now, to renew a lend kept to it: read off the runtime, kept per cgroup `took` names, so one
    /// held lend asks its user manager once.
    fn job(&self, unit: String, took: Option<u64>) -> Later<'_, crate::job::Read>;
    /// A bi-stream to `device` on its ALPN, on the connection kept to it, else one dialled within the door's wait; none
    /// where none was made.
    fn device<'a>(&'a self, device: &'a Device) -> Later<'a, Option<Box<dyn Duplex>>>;
    /// What this computer's key finds dialling `device` afresh, and the device's words ([`crate::device::admits`]), the
    /// one kept let go.
    fn device_admits<'a>(&'a self, device: &'a Device) -> Later<'a, (Admits, String)>;
}

/// A holder's bitfields of a hash as [`Net::observe`] reads them.
pub type Seen = BoxStream<std::io::Result<iroh_blobs::api::proto::Bitfield>>;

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
    /// `req` sent to `peer` on `alpn` over a kept or fresh connection: its head, body still to read, so streams carry
    /// whole; a failed connection is let go.
    fn send<'a>(&'a self, peer: &'a Contact, alpn: Alpn, req: Request) -> Sent<'a, Streamed> {
        Box::pin(async move {
            let conn = self.kept(peer, alpn, crate::dial::DIAL_WITHIN).await?;
            let answered = on_stream(&conn, req).await;
            answered.inspect_err(|_| self.let_go(&peer.key, alpn))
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
    fn direct<'a>(&'a self, peer: &'a Contact, within: Duration) -> Later<'a, bool> {
        Box::pin(async move {
            let kept = self.kept(peer, Alpn::Blobs, crate::node::ANSWER_WITHIN);
            let Ok(conn) = kept.await else {
                return false;
            };
            let direct =
                |l: &iroh::endpoint::PathList| l.iter().any(|p| p.is_selected() && !p.is_relay());
            let went = async {
                use n0_future::StreamExt as _;
                let mut paths = std::pin::pin!(conn.paths_stream());
                while let Some(l) = paths.next().await {
                    if direct(&l) {
                        return true;
                    }
                }
                false
            };
            let went = tokio::time::timeout(within, went).await;
            let went = went.unwrap_or(direct(&conn.paths()));
            if !went {
                conn.close(0u32.into(), b"not direct");
                self.let_go(&peer.key, Alpn::Blobs);
            }
            tracing::debug!(target: "transport", peer = %peer.key.fmt_short(), went, "iroh: the Blobs connection's path direct, else closed and let go (B4)");
            went
        })
    }
    fn observe<'a>(&'a self, peer: &'a Contact, store: &'a Store, hash: Hash) -> Sent<'a, Seen> {
        Box::pin(async move {
            let conn = (self.kept(peer, Alpn::Blobs, crate::node::ANSWER_WITHIN)).await?;
            Ok(Box::pin(store.remote().observe(conn, ObserveRequest::new(hash))) as Seen)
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
    /// The dial target from the contact's relays and direct addrs plus test-seeded ones; `None` with no relay, address,
    /// or address lookup for the key.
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
        // A bare key resolves only by an address lookup, built only with `n0_services` or one a test adds; a closed
        // endpoint has none.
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
    fn device<'a>(&'a self, device: &'a Device) -> Later<'a, Option<Box<dyn Duplex>>> {
        Box::pin(async move {
            let at = (device.ticket.0.id, device.alpn.clone());
            let kept = self.devices.borrow().get(&at).cloned();
            let conn = match kept.filter(|c| c.close_reason().is_none()) {
                Some(conn) => conn,
                None => {
                    // A device's key stands in no group, so no dial in of its is ever astray to dial afresh for.
                    let (to, alpn) = (device.ticket.0.clone(), device.alpn.as_str().as_bytes());
                    let within = Some(crate::door::bound::CONNECT_WITHIN);
                    let conn = dialled(&self.endpoint, to, alpn, within).await.ok()?;
                    self.devices
                        .send_modify(|m| drop(m.insert(at, conn.clone())));
                    conn
                }
            };
            let opened = conn.open_bi().await;
            let opened = opened.inspect_err(|e| tracing::debug!(target: "device", device = device.short(), error = %e, "device: no stream opened on the connection kept to it"));
            let (send, recv) = opened.ok()?;
            Some(Box::new(tokio::io::join(recv, send)) as Box<dyn Duplex>)
        })
    }
    fn device_admits<'a>(&'a self, device: &'a Device) -> Later<'a, (Admits, String)> {
        let at = (device.ticket.0.id, device.alpn.clone());
        self.devices.send_if_modified(|m| m.remove(&at).is_some());
        Box::pin(crate::device::admits(&self.endpoint, device))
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

/// A TCP connection's two ends, as [`Net::owner`] reads whose they are.
pub(crate) fn ends(stream: &tokio::net::TcpStream) -> std::io::Result<Conn> {
    Ok(Conn {
        local: stream.local_addr()?,
        peer: stream.peer_addr()?,
    })
}

/// A Blobs fetcher's per-stream window: it bounds the holder's uplink queue (ping p95 110 ms, not 261; svrn-docs rings/demo/runs/swarm/2026-11-08).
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

/// How long a request read whole waits for its answer, the dial included: ten seconds, as the round's old reqwest
/// client had.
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

/// `answer` read whole within [`ANSWERED_WITHIN`], no larger than a sync body may be ([`crate::peer_wire::READ_MOST`]);
/// longer is no answer.
pub(crate) async fn whole(
    answer: impl Future<Output = Result<Streamed, Unsent>>,
) -> Result<Whole, Unsent> {
    use http_body_util::{BodyExt, Limited};
    let read = async {
        let (head, body) = answer.await?.into_parts();
        let body = Limited::new(body, crate::peer_wire::READ_MOST);
        let body = body.collect().await.map_err(|e| e.to_string());
        Ok(Whole::from_parts(
            head,
            body.map_err(Unsent::Failed)?.to_bytes(),
        ))
    };
    let late = Unsent::Late(ANSWERED_WITHIN);
    timeout(ANSWERED_WITHIN, read).await.unwrap_or(Err(late))
}

/// A connection to `to` on `alpn`, dialled within `within` when given, then held as a phone's page holds it, so a
/// silent peer is asleep within the cap.
pub(crate) async fn dialled(
    e: &Endpoint,
    to: EndpointAddr,
    alpn: &[u8],
    within: Option<Duration>,
) -> Result<Connection, Unsent> {
    let (peer, cap) = (to.id.fmt_short(), within.unwrap_or(Duration::MAX));
    // Held only when capped, since a joiner's dial is not; only a fetcher's Blobs dial shrinks the sender's queue, to
    // keep the household uplink free.
    let window = (alpn == Alpn::Blobs.bytes()).then_some(BLOBS_RECEIVE_WINDOW);
    let held = within.map_or_else(Default::default, |_| crate::dial::held(window));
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
    if let Ok(conn) = &dialled {
        selections(conn);
    }
    dialled
}

/// Each path iroh selects for `conn` until it closes, traced only while transport=debug is on, with whether it is
/// Tailscale's: it steers nothing.
fn selections(conn: &Connection) {
    if !tracing::enabled!(target: "transport", tracing::Level::DEBUG) {
        return;
    }
    let (peer, mut events) = (conn.remote_id(), conn.path_events());
    tokio::spawn(async move {
        use n0_future::StreamExt as _;
        while let Some(event) = events.next().await {
            let iroh::endpoint::PathEvent::Selected { remote_addr, .. } = event else {
                continue;
            };
            let ip = match &remote_addr {
                TransportAddr::Ip(a) => Some(a.ip().to_canonical()),
                _ => None,
            };
            let tailscale = matches!(ip, Some(IpAddr::V4(v4)) if crate::network::shared(v4));
            tracing::debug!(target: "transport", peer = %peer.fmt_short(), ?remote_addr, tailscale, "iroh: the path a connection sends on changed; tailscale is whether it is in 100.64.0.0/10");
        }
    });
}

/// Why an unfinished handshake is no connection; a capped dial's idle timeout and the dial's own timeout are one cause,
/// [`Unsent::Asleep`].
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

/// `req` on a new bi-stream of `conn`, HTTP/1 with upgrades, `Host` added if absent; a close as [`NOT_ADMITTED`] reads
/// as [`Unsent::NotAdmitted`].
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

/// Whether the far end closes `conn` as [`NOT_ADMITTED`] within [`CLOSED_WITHIN`]: it answered, and knows this computer
/// in no group it holds.
pub(crate) async fn closed_unadmitted(conn: &Connection) -> bool {
    let closed = timeout(CLOSED_WITHIN, conn.closed()).await.ok();
    let unadmitted = matches!(&closed, Some(iroh::endpoint::ConnectionError::ApplicationClosed(c)) if c.reason.as_ref() == NOT_ADMITTED);
    tracing::debug!(target: "transport", peer = %conn.remote_id().fmt_short(), unadmitted, ?closed, "iroh: whether the peer closes this computer's connection as not admitted");
    unadmitted
}

/// The close reason for a connection not admitted ([`Unsent::NotAdmitted`]): the one answer a stranger gets, at the
/// connection, never in HTTP.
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
    /// Hand the connection to iroh-blobs' provider (gf-1): a shared folder's bytes by hash; each connection and get is
    /// told to the folder's events to decide.
    Blobs(Store, iroh_blobs::provider::events::EventSender, Conns),
    /// Hand the connection to the door's raw half (give-udp, give-tcp): a
    /// lent port's datagrams, or its connections, a stream each.
    Port(Box<crate::door::Door>),
    /// Close the connection before any stream is read: no HTTP answer.
    Refuse,
}

/// The key iroh's handshake verified for a request's connection; only this crate builds one, so `Extension<Dialer>`
/// reads the connection, never a header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dialer(pub(crate) PublicKey);

impl Dialer {
    /// The record's actor: the key's lowercase hex, as
    /// [`actor_of`](svrngs_core::actor_of) spells a signer.
    pub fn actor(&self) -> String {
        key_actor(&self.0)
    }
}

/// The connection a request came on, beside its [`Dialer`]: what the door reads of its path (u3-6). Inserted by
/// [`IrohAcceptor`] as an extension.
#[derive(Debug, Clone)]
pub struct Via(pub(crate) iroh::endpoint::Connection);

/// A connection's selected path now, as iroh's `Connection::paths()` and `PathStats` report it: use, never capacity
/// (PLAN §4, U3's iroh_path row).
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
    /// The selected path iroh sends on, or `None`; classifying addresses read direct-plus-relay as relayed
    /// (commonwealth-transport iroh_path.rs:56-68).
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

/// Server half: accepts iroh connections and serves each admitted bi-stream with hyper's HTTP/1 and the caller's
/// router, until dropped.
pub type IrohAcceptor = AbortOnDropHandle<()>;

/// The accept loop: `admit` decides each connection by ALPN and verified key, never the public dial string; asked per
/// connection, so live state counts.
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
                // A fully accepted connection has a negotiated ALPN and a verified dialer key from the peer's TLS
                // certificate; its streams are admitted by both.
                let alpn = conn.alpn().to_vec();
                let dialer = Dialer(conn.remote_id());
                tracing::debug!(target: "transport", dialer = %dialer.actor(), kx = ?crate::dial::kx_group(&conn), "iroh acceptor: a handshake done, on this key exchange group");
                selections(&conn);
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
                    Admit::Blobs(store, events, conns) => {
                        tracing::debug!(target: "transport", dialer = %dialer.actor(), "iroh acceptor: dialer admitted — its connection handed to the blobs provider");
                        conns.send(conn.clone()).ok();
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
                let (why, stats) = (conn.close_reason(), conn.stats());
                tracing::debug!(target: "transport", dialer = %dialer.actor(), ?why, ?stats, "iroh acceptor: the connection ended");
            });
        }
    });
    AbortOnDropHandle::new(task)
}

/// Counts flushes: Hyper flushes once its buffer is written (hyper proto/h1/io.rs `poll_flush`), so the door knows a frame left.
struct Flushing<S>(S, tokio::sync::watch::Sender<u64>);

impl<S: tokio::io::AsyncWrite + Unpin> tokio::io::AsyncWrite for Flushing<S> {
    fn poll_write(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        std::pin::Pin::new(&mut self.0).poll_write(cx, buf)
    }

    fn poll_flush(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        self.1.send_modify(|n| *n += 1);
        std::pin::Pin::new(&mut self.0).poll_flush(cx)
    }

    fn poll_shutdown(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.0).poll_shutdown(cx)
    }
}

/// One bi-stream is one HTTP/1 connection: each request gets the dialer as [`Dialer`], its connection as [`Via`], and
/// `router` answers.
async fn serve_stream(
    send: iroh::endpoint::SendStream,
    recv: iroh::endpoint::RecvStream,
    dialer: Dialer,
    via: Via,
    router: axum::Router,
) {
    use tower::ServiceExt;
    let (flushed, told) = tokio::sync::watch::channel(0);
    let io = hyper_util::rt::TokioIo::new(tokio::io::join(recv, Flushing(send, flushed)));
    let service =
        hyper::service::service_fn(move |mut req: hyper::Request<hyper::body::Incoming>| {
            req.extensions_mut().insert(dialer);
            req.extensions_mut().insert(via.clone());
            req.extensions_mut()
                .insert(crate::door::Flushed(told.clone()));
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

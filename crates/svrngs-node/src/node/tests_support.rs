// SPDX-License-Identifier: AGPL-3.0-or-later
//! Test-only [`Node`] helpers behind `test-support`; no product path reaches them.

use super::*;
use crate::door::bound::Unchecked;
use crate::iroh::Endpoint;
use crate::uid::{Conn, Owner};
use eudoxia_community::binding;

impl Node {
    /// This node's journals, signed with its key.
    pub fn rail(&self) -> &Arc<RingRail> {
        &self.host.rail
    }

    /// This computer's folders, where `new` and `join` place a group's.
    pub fn folders(&self) -> &crate::folder::Folders {
        &self.asking.door.folders
    }

    /// A group made as `svrngs new` asks the svrngs running here for one,
    /// at [`crate::group::NEW_ROUTE`] ([`Asking::made`]).
    pub async fn made(&self, asked: crate::group::NewAsk) -> Result<crate::group::NewMade, String> {
        self.asking.made(asked).await
    }

    /// A link made as `svrngs link` asks the svrngs running here for one,
    /// at [`crate::home::LINKS_ROUTE`] ([`Asking::linked`]).
    pub async fn linked(
        &self,
        asked: crate::home::Linking,
    ) -> Result<crate::home::LinkMade, crate::home::Unlinked> {
        self.asking.linked(asked).await
    }

    /// How many of its rounds have begun and ended, as its door waits on
    /// them ([`crate::ring_sync::Progress`]): a test waits on a round's
    /// end, never a time.
    pub fn rounds(&self) -> tokio::sync::watch::Receiver<crate::ring_sync::Progress> {
        self.asking.door.ring.rounds.clone()
    }

    /// Hold a deliberately historical or synthetic journal fixture still
    /// while exercising its live routes. Normal startup and writes wake sync.
    pub fn stop_sync(&self) {
        self._round.abort();
    }

    /// [`Node::start_every`] with the product's round; only tests start a node with no relays of its own. Folders go in
    /// `data_dir`'s `svrngs`.
    pub async fn start(
        data_dir: PathBuf,
        key: SigningKey,
        relay: &RelayConfig,
        seeds: SeedText,
        api: SocketAddr,
    ) -> Result<Self, NodeError> {
        let none = Self::keeps_nothing();
        Self::start_keeping(data_dir, key, relay, seeds, api, none).await
    }

    /// A [`KeepStarter`] that keeps nothing: a test's node's.
    pub fn keeps_nothing() -> KeepStarter {
        Box::new(|| Err("a test's node keeps nothing".into()))
    }

    /// [`Node::start`], its Keep started by `keep` before its first answer.
    pub async fn start_keeping(
        data_dir: PathBuf,
        key: SigningKey,
        relay: &RelayConfig,
        seeds: SeedText,
        api: SocketAddr,
        keep: KeepStarter,
    ) -> Result<Self, NodeError> {
        let every = crate::ring_sync::DEFAULT_RING_SYNC_INTERVAL;
        let places = Some(data_dir.join("svrngs"));
        Self::start_every(
            (data_dir, places),
            key,
            relay,
            &[],
            seeds,
            api,
            (every, keep),
        )
        .await
    }

    /// This node's folders, a group's placed under `places` instead: two
    /// computers sharing one home, as two data dirs on one computer do.
    pub fn placing_in(&self, places: PathBuf) -> crate::folder::Folders {
        let mut folders = self.asking.door.folders.clone();
        folders.places = Some(places);
        folders
    }

    /// The routes served at [`Node::api_addr`], behind their loopback
    /// check: what a test hands a request whose caller it names.
    pub fn api_routes(&self) -> axum::Router {
        self.routes.clone()
    }

    /// The token a program on this computer shows the record, read from
    /// the file beside the `api` file as a program reads it
    /// ([`crate::api::TOKEN_FILE`]).
    pub fn token(&self) -> String {
        let file = self.asking.door.data_dir.join(crate::api::TOKEN_FILE);
        std::fs::read_to_string(file).expect("a started node keeps its token")
    }

    /// Asks this node's API at `path` as you, as svrngs's command does ([`crate::api::asked`]): posts `body` as JSON,
    /// or gets. A wired node uses [`as_you`].
    pub async fn ask_as_you(&self, path: &str, body: Option<serde_json::Value>) -> (u16, String) {
        let (at, token) = (format!("http://{}", self.api_addr()), self.token());
        let asked = crate::api::asked(&at, path, &token, body.map(|b| b.to_string()));
        let (status, said) = asked.await.expect("svrngs proves itself and answers");
        (status, String::from_utf8_lossy(&said).into_owned())
    }

    /// A read capability for protocol tests, independent of browser enrollment.
    /// The origin still checks the app's declared reads and the person's choice.
    pub fn read_capability(
        &self,
        app: &svrngs_core::pass::Label,
        read: &svrngs_core::pass::Label,
    ) -> String {
        self.asking.sessions.cap(app, read)
    }

    /// The dial-by-key transport the round dials through; seed a member's addresses here when no lookup can find it.
    /// None for a node on a test network.
    pub fn transport(&self) -> &IrohTransport {
        let net: &dyn std::any::Any = &*self.host.transport;
        net.downcast_ref().expect("a node started over iroh")
    }

    /// The endpoint this node dials and is dialled on: its transport's.
    pub fn endpoint(&self) -> &Endpoint {
        &self.transport().endpoint
    }

    /// What the endpoint holds now as [`crate::tiers`] spells it: the tier and relays a move test reads, which iroh
    /// hides once the map changes (2db4a71f).
    pub fn tier_held(&self) -> String {
        format!("{:?}", *self.host.held.borrow())
    }

    /// The relays this computer's endpoint is given now, per [`crate::tiers`]: what an emergency test reads, n0's
    /// absent while ours answers.
    pub fn relays_held(&self) -> Vec<String> {
        self.host
            .held
            .borrow()
            .relays
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    /// Why this computer meets `group` the backup way, as the home page is told ([`crate::node::Host::at_fallback`]);
    /// `None` when it meets at its own.
    pub fn fallback_of(&self, group: &str) -> Option<crate::tiers::Away> {
        self.host.at_fallback(group)
    }

    /// The relays this computer dials `actor` at, each way: a fetch and a lend's origin ([`Host::contact`]), then the
    /// round and lend asks (#127).
    pub fn relays_dialled(&self, actor: &str) -> [Vec<String>; 2] {
        let groups = self.host.rail.standings().unwrap_or_default();
        let said = |c: crate::iroh::Contact| c.relays.iter().map(ToString::to_string).collect();
        let round = (self.host.standing_peers(&groups).into_iter())
            .find_map(|(a, _, contact)| (a == actor).then_some(contact));
        [
            self.host.contact(actor).map_or(Vec::new(), said),
            round.map_or(Vec::new(), said),
        ]
    }

    /// A one-time code the door's authorize path would mint, for tests reaching the token route; for a pair the door
    /// refuses (non-S256), none is minted.
    #[allow(clippy::too_many_arguments)]
    pub fn oidc_code(
        &self,
        lend: &str,
        client: &str,
        sub: &str,
        name: &str,
        username: &str,
        group: svrngs_core::token::Group,
        redirect: &str,
        challenge: Option<&str>,
        method: Option<&str>,
        nonce: Option<&str>,
    ) -> String {
        let Ok(challenge) = crate::oidc::provider::S256Challenge::parse(challenge, method) else {
            return "no-code-the-door-refuses-this-pkce-method".into();
        };
        let who = svrngs_core::token::Subject {
            sub: sub.into(),
            name: name.into(),
            username: username.into(),
            group,
        };
        // Through the first group the lend is lent to, as the door lets in.
        let lend = crate::lend::LendName::parse(lend).expect("a test's lend name");
        let read = crate::lend::read(&self.asking.door.data_dir, &lend)
            .ok()
            .flatten();
        let through = read.and_then(|l| l.terms.audience.ids()?.first().cloned());
        let minted = self.asking.door.oidc.mint(crate::oidc::Code {
            lend,
            client: client.into(),
            device: who.sub.clone(),
            who,
            group: through.unwrap_or_default(),
            redirect: redirect.into(),
            challenge,
            nonce: nonce.map(Into::into),
        });
        minted.expect("a test's clock is read")
    }

    /// Run one round now, beside the interval's, and say what it moved.
    pub async fn round(&self) -> crate::ring_sync::RoundOutcome {
        crate::ring_sync::run_one_round(&self.asking.door.folders, &|| {}, &mut Default::default())
            .await
    }
}

/// A loopback port splicing each connection to a bi-stream to `to` on `alpn`, as `endpoint`'s key. Test-only: in the
/// product any program would be you.
pub async fn splice(endpoint: Endpoint, to: EndpointAddr, alpn: &'static [u8]) -> SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a loopback port");
    let at = listener.local_addr().expect("a bound port");
    tokio::spawn(async move {
        while let Ok((tcp, _)) = listener.accept().await {
            let (endpoint, to) = (endpoint.clone(), to.clone());
            tokio::spawn(async move {
                use tokio::io::AsyncWriteExt;
                let Ok(conn) = endpoint.connect(to, alpn).await else {
                    return;
                };
                let Ok((mut send, mut recv)) = conn.open_bi().await else {
                    return;
                };
                let (mut from, mut to) = tcp.into_split();
                // Each way on its own, as the bridge's pump copied: a door
                // that answers 413 and stops reading still has its answer read.
                let up = async {
                    let _ = tokio::io::copy(&mut from, &mut send).await;
                    let _ = send.shutdown().await;
                };
                let down = async {
                    let _ = tokio::io::copy(&mut recv, &mut to).await;
                    let _ = to.shutdown().await;
                };
                tokio::join!(up, down);
            });
        }
    });
    at
}

impl IrohTransport {
    /// A [`splice`] to member `peer` on the members' protocol, as `http://<port>`; `None` with no path to it.
    pub async fn spliced(&self, peer: &Contact) -> Option<String> {
        let to = self.endpoint_addr_for(peer)?;
        Some(format!(
            "http://{}",
            splice(self.endpoint.clone(), to, crate::iroh::ALPN).await
        ))
    }
}

/// A test's computers met in-process, no endpoint or socket (CHECKS.md, harness 3). It decides nothing: every admission
/// and route is the node's own.
#[derive(Clone, Default)]
pub struct Wire(
    #[expect(
        clippy::disallowed_types,
        reason = "a test's in-process network, shared by its nodes"
    )]
    Arc<std::sync::Mutex<Met>>,
);

/// Who is on a [`Wire`]: acceptor decisions, parted pairs, asleep keys, keys whose fetch panics, and services listening
/// at ports.
#[derive(Default)]
struct Met {
    admits: std::collections::BTreeMap<[u8; 32], crate::iroh::Admitting>,
    parted: std::collections::BTreeSet<([u8; 32], [u8; 32])>,
    asleep: std::collections::BTreeSet<[u8; 32]>,
    /// Computers with no direct address ([`Wire::relay_only`]): met only at a relay of theirs a dial names.
    relay_only: std::collections::BTreeSet<[u8; 32]>,
    panics: std::collections::BTreeSet<[u8; 32]>,
    services: std::collections::BTreeMap<([u8; 32], u16), Listening>,
    /// Whose each computer's socket at a port is, where a test says
    /// ([`Wire::owns`]); else this account's.
    owners: std::collections::BTreeMap<([u8; 32], u16), crate::uid::Owner>,
    /// What each computer reads on a share's port, where a test says
    /// ([`Wire::reads`], [`Wire::answers`]); else [`approval`]'s socket.
    reads: std::collections::BTreeMap<([u8; 32], u16), crate::iroh::PortRead>,
    /// How long each computer's read of a port takes, where a test says
    /// ([`Wire::slow`]); else none.
    slow: std::collections::BTreeMap<([u8; 32], u16), std::time::Duration>,
    answers: std::collections::BTreeMap<([u8; 32], u16), crate::iroh::PortAnswer>,
    /// What each computer's user manager says of a unit, where a test says
    /// ([`Wire::jobs`]); else that it doesn't know it.
    jobs: std::collections::BTreeMap<([u8; 32], String), crate::job::Read>,
    /// Each unit's read asked of each computer, with the cgroup that took
    /// the connection, in order ([`Wire::asked_jobs`]).
    asked_jobs: Vec<([u8; 32], String, Option<u64>)>,
    holders: std::collections::BTreeMap<[u8; 32], Holding>,
    relays: std::collections::BTreeMap<crate::iroh::RelayUrl, Relaying>,
    /// Each computer's relays held, as its endpoint was given them
    /// ([`Net::relays`]).
    held: std::collections::BTreeMap<[u8; 32], std::collections::BTreeSet<crate::iroh::RelayUrl>>,
    /// Each computer's count of relay connections its relay reported rate
    /// limited, as its share reads it ([`Net::ratelimited`]).
    ratelimited: std::collections::BTreeMap<[u8; 32], u64>,
    /// Told of every change to a relay or to what a computer holds, so a
    /// computer's homes are read again.
    changed: Changed,
}

/// [`Met`]'s change, which a computer's homes are read again on.
struct Changed(tokio::sync::watch::Sender<u64>);

impl Default for Changed {
    fn default() -> Self {
        Self(tokio::sync::watch::Sender::new(0))
    }
}

/// What a relay on a [`Wire`] does now ([`Wire::relay`]), as a relay
/// process, a way to one, or a server that is none would.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relaying {
    /// Answers svrngs's ask and registers every endpoint that holds it.
    Up,
    /// Answers the ask and registers nobody, as a captive portal does.
    Pings,
    /// The way to it cut: the ask waits out [`crate::tiers::ANSWERS_WITHIN`]
    /// unanswered, and nobody is registered.
    Cut,
    /// Nothing there: the ask is refused at once, nobody registered.
    Down,
}

/// Where [`Wire::listen`]'s connections arrive, one pipe's end each.
type Listening = tokio::sync::mpsc::UnboundedSender<tokio::io::DuplexStream>;

/// Where [`Wire::holder`]'s gets arrive: the ask to read, the answer to
/// write, each one end of a pipe.
type Holding =
    tokio::sync::mpsc::UnboundedSender<(tokio::io::DuplexStream, tokio::io::DuplexStream)>;

impl Wire {
    /// No path from `from`'s computer to `to`'s: each ask is [`Unsent::NoPath`]. `to` still reaches `from`.
    pub fn part(&self, from: PublicKey, to: PublicKey) {
        let mut met = self.0.lock().unwrap();
        met.parted.insert((*from.as_bytes(), *to.as_bytes()));
    }

    /// `key`'s computer answers no dial: each ask waits the dial's cap ([`crate::dial::DIAL_WITHIN`]), then is
    /// [`Unsent::Asleep`], as [`IrohTransport`]'s is.
    pub fn asleep(&self, key: PublicKey) {
        self.0.lock().unwrap().asleep.insert(*key.as_bytes());
    }

    /// `key`'s computer has no direct address: a dial reaches it only at a home of its the contact names, else
    /// [`Unsent::NoPath`].
    pub fn relay_only(&self, key: PublicKey) {
        self.0.lock().unwrap().relay_only.insert(*key.as_bytes());
    }

    /// A fault in the asker: each [`Fetch`] of `key` panics in its task before sending, so a fan-out's join is watched
    /// taking a task that never returned.
    pub fn panics(&self, key: PublicKey) {
        self.0.lock().unwrap().panics.insert(*key.as_bytes());
    }

    /// `url` does as `now` says from here on, each computer's homes read
    /// again: a relay a test starts, cuts the way to, stops or brings back.
    pub fn relay(&self, url: &crate::iroh::RelayUrl, now: Relaying) {
        let mut met = self.0.lock().unwrap();
        met.relays.insert(url.clone(), now);
        met.changed.0.send_modify(|n| *n += 1);
    }

    /// The relays `key`'s computer holds that register it now, in order:
    /// its homes, the first the one its address names.
    fn homes_of(&self, key: &PublicKey) -> Vec<crate::iroh::RelayUrl> {
        let met = self.0.lock().unwrap();
        let held = met.held.get(key.as_bytes()).into_iter().flatten();
        let up = |r: &&crate::iroh::RelayUrl| met.relays.get(*r) == Some(&Relaying::Up);
        held.filter(up).cloned().collect()
    }

    /// A service on `key`'s computer at `port`, answered in-process (CHECKS.md, harness 2); nothing listening refuses a
    /// connection as a closed port.
    pub fn listen(
        &self,
        key: PublicKey,
        port: u16,
    ) -> tokio::sync::mpsc::UnboundedReceiver<tokio::io::DuplexStream> {
        let (to, at) = tokio::sync::mpsc::unbounded_channel();
        let mut met = self.0.lock().unwrap();
        met.services.insert((*key.as_bytes(), port), to);
        at
    }

    /// From here on the socket at `port` on `key`'s computer is `owner`'s ([`Net::owner`]); unsaid, every socket is
    /// this account's.
    pub fn owns(&self, key: PublicKey, port: u16, owner: crate::uid::Owner) {
        let mut met = self.0.lock().unwrap();
        met.owners.insert((*key.as_bytes(), port), owner);
    }

    /// `key`'s computer's transport on this wire, for a test that asks it
    /// alone, as the door's flows do.
    pub fn net(&self, key: PublicKey) -> OnWire {
        OnWire {
            key,
            wire: self.clone(),
        }
    }

    /// From here on `key`'s computer reads `read` on the share's `port`, as the door checks it ([`Net::read_port`]);
    /// unsaid, [`approval`]'s socket.
    pub fn reads(&self, key: PublicKey, port: u16, read: crate::iroh::PortRead) {
        let mut met = self.0.lock().unwrap();
        met.reads.insert((*key.as_bytes(), port), read);
    }

    /// `key`'s computer's user manager says `read` of `unit` from here on,
    /// as a renewal reads it ([`Net::job`]).
    pub fn jobs(&self, key: PublicKey, unit: &str, read: crate::job::Read) {
        let mut met = self.0.lock().unwrap();
        met.jobs.insert((*key.as_bytes(), unit.into()), read);
    }

    /// Each unit `key`'s computer read to renew, with the cgroup that took
    /// the connection, in order.
    pub fn asked_jobs(&self, key: PublicKey) -> Vec<(String, Option<u64>)> {
        let met = self.0.lock().unwrap();
        let of = met.asked_jobs.iter().filter(|(k, ..)| k == key.as_bytes());
        of.map(|(_, unit, took)| (unit.clone(), *took)).collect()
    }

    /// `key`'s computer's reads of the share's `port` take `long` from here
    /// on, as a Mac's slowest do: a check a test drops while it reads.
    pub fn slow(&self, key: PublicKey, port: u16, long: std::time::Duration) {
        let mut met = self.0.lock().unwrap();
        met.slow.insert((*key.as_bytes(), port), long);
    }

    /// `key`'s computer reads `read` on the share's `port` from here on, as
    /// an approval reads it ([`Net::answering`]). Unsaid, [`answering`]'s.
    pub fn answers(&self, key: PublicKey, port: u16, read: crate::iroh::PortAnswer) {
        let mut met = self.0.lock().unwrap();
        met.answers.insert((*key.as_bytes(), port), read);
    }

    /// A scripted Blobs holder at `key`: each get arrives here as raw stream bytes, so a test answers silent, slow or
    /// corrupted; the asker's store verifies.
    pub fn holder(
        &self,
        key: PublicKey,
    ) -> tokio::sync::mpsc::UnboundedReceiver<(tokio::io::DuplexStream, tokio::io::DuplexStream)>
    {
        let (to, at) = tokio::sync::mpsc::unbounded_channel();
        self.0.lock().unwrap().holders.insert(*key.as_bytes(), to);
        at
    }

    /// The relay reports `key`'s computer's connection rate limited: one
    /// more connection its share's count names ([`Net::ratelimited`];
    /// share-refusal).
    pub fn ratelimited(&self, key: PublicKey) {
        *self
            .0
            .lock()
            .unwrap()
            .ratelimited
            .entry(*key.as_bytes())
            .or_default() += 1;
    }
}

/// One computer's place on a [`Wire`]: its key.
pub struct OnWire {
    key: PublicKey,
    wire: Wire,
}

impl OnWire {
    /// Now, then each change on its wire ([`Changed`]).
    fn changes(&self) -> n0_future::boxed::BoxStream<()> {
        let mut changed = self.wire.0.lock().unwrap().changed.0.subscribe();
        changed.mark_changed();
        Box::pin(n0_future::stream::unfold(changed, |mut c| async move {
            c.changed().await.ok()?;
            Some(((), c))
        }))
    }

    /// What `peer`'s acceptor decides for this computer on `alpn`, or why nothing answers: absent, no path, asleep, or
    /// refusing.
    async fn admitted(&self, peer: &PublicKey, alpn: Alpn) -> Result<Admit, Unsent> {
        let asleep = self.wire.0.lock().unwrap().asleep.contains(peer.as_bytes());
        if asleep {
            tokio::time::sleep(crate::dial::DIAL_WITHIN).await;
            return Err(Unsent::Asleep(crate::dial::DIAL_WITHIN));
        }
        let met = self.wire.0.lock().unwrap();
        let parted = met
            .parted
            .contains(&(*self.key.as_bytes(), *peer.as_bytes()));
        let admit = (!parted).then(|| met.admits.get(peer.as_bytes()).cloned());
        drop(met);
        match admit.flatten().ok_or(Unsent::NoPath)?(alpn.bytes(), &self.key) {
            Admit::Refuse => Err(Unsent::NotAdmitted),
            admitted => Ok(admitted),
        }
    }

    /// `req` answered by the router `peer`'s acceptor serves this computer
    /// on `alpn`, its `Dialer` inserted as the acceptor inserts it.
    async fn ask(
        &self,
        peer: &PublicKey,
        alpn: Alpn,
        mut req: crate::iroh::Request,
    ) -> Result<crate::iroh::Streamed, Unsent> {
        use tower::ServiceExt;
        let Admit::Serve(router) = self.admitted(peer, alpn).await? else {
            return Err(Unsent::Failed(format!("not served on {alpn:?}")));
        };
        req.extensions_mut().insert(Dialer(self.key));
        Ok(router
            .oneshot(req)
            .await
            .unwrap_or_else(|never| match never {}))
    }
}

impl Wire {
    /// `req` asked of `peer` on `alpn` by a key on no computer of the wire (a phone's holder, or a member's key apart
    /// from its node); `peer` decides it.
    pub async fn ask_as(
        &self,
        key: &SigningKey,
        peer: &PublicKey,
        alpn: Alpn,
        req: crate::iroh::Request,
    ) -> Result<crate::iroh::Streamed, Unsent> {
        let asker = OnWire {
            key: SecretKey::from_bytes(&key.to_bytes()).public(),
            wire: self.clone(),
        };
        asker.ask(peer, alpn, req).await
    }
}

impl Fetch for OnWire {
    fn fetch<'a>(
        &'a self,
        peer: &'a Contact,
        req: crate::iroh::WholeRequest,
    ) -> crate::iroh::Fetched<'a> {
        Box::pin(async move {
            // Read and let go before the panic, so the wire's lock is not
            // poisoned for every other computer on it.
            let panics = self
                .wire
                .0
                .lock()
                .unwrap()
                .panics
                .contains(peer.key.as_bytes());
            if panics {
                panic!(
                    "a fault planted in the fetch of {} (Wire::panics)",
                    peer.key.fmt_short()
                );
            }
            let (head, body) = self
                .send(peer, Alpn::Member, req.map(Into::into))
                .await?
                .into_parts();
            let body = axum::body::to_bytes(body, usize::MAX).await;
            Ok(crate::iroh::Whole::from_parts(
                head,
                body.map_err(|e| Unsent::Failed(e.to_string()))?,
            ))
        })
    }
}

/// One end of a pipe, as iroh-blobs reads or writes a QUIC stream's half, and the code its writer reset it with.
struct Half<T>(T, Arc<std::sync::OnceLock<iroh::endpoint::VarInt>>);

/// A pipe one way, its writer's end and its reader's: a reset's code reaches the reader at the end, as QUIC's does.
fn pipe() -> (Half<tokio::io::DuplexStream>, Half<tokio::io::DuplexStream>) {
    let (write, read) = tokio::io::duplex(64 * 1024);
    let code = Arc::new(std::sync::OnceLock::new());
    (Half(write, code.clone()), Half(read, code))
}

/// A reset pipe ends in `ReadError::Reset`, so an asker reads a holder's code (`ERR_LIMIT`: turned away) as over QUIC.
impl tokio::io::AsyncRead for Half<tokio::io::DuplexStream> {
    fn poll_read(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        let before = buf.filled().len();
        let read = std::pin::Pin::new(&mut self.0).poll_read(cx, buf);
        let ended = buf.filled().len() == before && buf.remaining() > 0;
        match (read, self.1.get()) {
            (std::task::Poll::Ready(Ok(())), Some(code)) if ended => {
                let reset = iroh::endpoint::ReadError::Reset(*code);
                std::task::Poll::Ready(Err(std::io::Error::other(reset)))
            }
            (read, _) => read,
        }
    }
}

impl iroh_blobs::util::AsyncReadRecvStreamExtra for Half<tokio::io::DuplexStream> {
    fn inner(&mut self) -> &mut (impl tokio::io::AsyncRead + Unpin + Send) {
        self
    }
    fn stop(&mut self, _: iroh::endpoint::VarInt) -> std::io::Result<()> {
        Ok(())
    }
    fn id(&self) -> u64 {
        0
    }
}

impl iroh_blobs::util::AsyncWriteSendStreamExtra for Half<tokio::io::DuplexStream> {
    fn inner(&mut self) -> &mut (impl tokio::io::AsyncWrite + Unpin + Send) {
        &mut self.0
    }
    fn reset(&mut self, code: iroh::endpoint::VarInt) -> std::io::Result<()> {
        self.1.set(code).ok();
        Ok(())
    }
    async fn stopped(&mut self) -> std::io::Result<Option<iroh::endpoint::VarInt>> {
        std::future::pending().await
    }
    fn id(&self) -> u64 {
        0
    }
}

impl Net for OnWire {
    /// [`Wire::listen`]'s service at `at`'s port on this computer, a pipe's
    /// end. Its two ends as a loopback connection's, this side's port none.
    fn service(&self, at: SocketAddr) -> crate::iroh::Later<'_, std::io::Result<Unchecked>> {
        let port = at.port();
        let (ours, theirs) = tokio::io::duplex(64 * 1024);
        let met = self.wire.0.lock().unwrap();
        let to = met.services.get(&(*self.key.as_bytes(), port));
        let taken = to.is_some_and(|to| to.send(theirs).is_ok());
        drop(met);
        let at = |port| SocketAddr::from(([127, 0, 0, 1], port));
        let conn = Conn {
            local: at(0),
            peer: at(port),
        };
        Box::pin(async move {
            match taken {
                true => Ok(Unchecked::new(Box::new(ours), conn)),
                false => Err(std::io::ErrorKind::ConnectionRefused.into()),
            }
        })
    }
    /// What [`Wire::owns`] says of the far end's port, else this account's.
    fn owner(&self, conn: Conn) -> crate::iroh::Later<'_, Owner> {
        let port = conn.peer.port();
        let met = self.wire.0.lock().unwrap();
        let said = met.owners.get(&(*self.key.as_bytes(), port)).cloned();
        let owner =
            said.unwrap_or_else(|| crate::uid::mine().map_or_else(Owner::Unjudged, Owner::Uid));
        Box::pin(async move { owner })
    }
    /// The port's read: what [`Wire::reads`] says, else a real socket there ([`real`]), else [`approval`]'s socket
    /// alone.
    fn read_port(
        &self,
        raw: crate::lend::Raw,
        port: u16,
        conn: Option<Conn>,
    ) -> crate::iroh::Later<'_, crate::iroh::PortRead> {
        let met = self.wire.0.lock().unwrap();
        let took = match conn {
            Some(_) => binding::Took::Waiting,
            None => binding::Took::Datagram,
        };
        // A TCP read with no connection names no taker: Linux's uid::port says Took::Datagram there.
        let untaken = |(read, said)| match (raw, conn) {
            (crate::lend::Raw::Tcp, None) => (read, binding::Took::Datagram),
            _ => (read, said),
        };
        let said = met.reads.get(&(*self.key.as_bytes(), port)).cloned();
        let said = said.map(|r| r.map(untaken));
        let read = said.unwrap_or_else(|| Ok(real(raw, port).unwrap_or((read(), took))));
        let slow = met.slow.get(&(*self.key.as_bytes(), port)).copied();
        Box::pin(async move {
            tokio::time::sleep(slow.unwrap_or_default()).await;
            read
        })
    }
    /// No device is on the wire: a device lend's door is a real endpoint's (device_tests.rs, tests/esp32_lamp.rs).
    fn device<'a>(
        &'a self,
        _: &'a crate::device::Device,
    ) -> crate::iroh::Later<'a, Option<Box<dyn crate::iroh::Duplex>>> {
        Box::pin(async { None })
    }
    fn device_admits<'a>(
        &'a self,
        _: &'a crate::device::Device,
    ) -> crate::iroh::Later<'a, (crate::device::Admits, String)> {
        Box::pin(async { (crate::device::Admits::Off, "no device on the wire".into()) })
    }
    /// What [`Wire::jobs`] says of `unit`, else that it isn't known.
    fn job(&self, unit: String, took: Option<u64>) -> crate::iroh::Later<'_, crate::job::Read> {
        let mut met = self.wire.0.lock().unwrap();
        let read = met.jobs.get(&(*self.key.as_bytes(), unit.clone())).cloned();
        met.asked_jobs.push((*self.key.as_bytes(), unit, took));
        Box::pin(async move { read.unwrap_or(Err("its user manager doesn't know it")) })
    }
    /// What [`Wire::answers`] says of the port, else [`answering`].
    fn answering(
        &self,
        _: crate::lend::Raw,
        port: u16,
        _: Option<u32>,
    ) -> crate::iroh::Later<'_, crate::iroh::PortAnswer> {
        let met = self.wire.0.lock().unwrap();
        let said = met.answers.get(&(*self.key.as_bytes(), port)).cloned();
        let read = said.unwrap_or_else(|| Ok(answering()));
        Box::pin(async move { read })
    }
    fn id(&self) -> PublicKey {
        self.key
    }
    /// Its key, at its first home on the wire when it has one.
    fn addr(&self) -> EndpointAddr {
        let home = self.wire.homes_of(&self.key).into_iter().next();
        let addr = EndpointAddr::new(self.key);
        home.map_or(addr.clone(), |h| addr.with_relay_url(h))
    }
    fn addrs(&self) -> n0_future::boxed::BoxStream<EndpointAddr> {
        use n0_future::StreamExt as _;
        let (wire, key) = (self.wire.clone(), self.key);
        let at = move |_| {
            OnWire {
                key,
                wire: wire.clone(),
            }
            .addr()
        };
        Box::pin(self.changes().map(at))
    }
    /// The relays it holds that are up on the wire, at each change.
    fn homes(&self) -> n0_future::boxed::BoxStream<Vec<crate::iroh::RelayUrl>> {
        use n0_future::StreamExt as _;
        let (wire, key) = (self.wire.clone(), self.key);
        Box::pin(self.changes().map(move |_| wire.homes_of(&key)))
    }
    /// As [`Wire::relay`] says `relay` does: an unknown one is down.
    fn answers<'a>(&'a self, relay: &'a svrngs_core::relay::Url) -> crate::iroh::Later<'a, bool> {
        let url = crate::iroh::RelayUrl::from(relay.clone());
        let now = self.wire.0.lock().unwrap().relays.get(&url).copied();
        Box::pin(async move {
            match now.unwrap_or(Relaying::Down) {
                Relaying::Up | Relaying::Pings => true,
                Relaying::Cut => {
                    tokio::time::sleep(crate::tiers::ANSWERS_WITHIN).await;
                    false
                }
                Relaying::Down => false,
            }
        })
    }
    /// Resolves once a relay it holds is up on the wire, as an endpoint is online once it has a home; holding none that
    /// answers, it waits.
    fn online(&self) -> crate::iroh::Later<'_, ()> {
        use n0_future::StreamExt as _;
        let mut homes = self.homes();
        Box::pin(async move {
            while let Some(now) = homes.next().await {
                if !now.is_empty() {
                    return;
                }
            }
            std::future::pending().await
        })
    }
    /// As [`Wire::ratelimited`] says, none until a test says one.
    fn ratelimited(&self) -> u64 {
        *self
            .wire
            .0
            .lock()
            .unwrap()
            .ratelimited
            .get(self.key.as_bytes())
            .unwrap_or(&0)
    }
    /// Held on the wire, its homes read again.
    fn relays(
        &self,
        add: Vec<crate::iroh::RelayUrl>,
        drop: Vec<crate::iroh::RelayUrl>,
    ) -> crate::iroh::Later<'_, ()> {
        let mut met = self.wire.0.lock().unwrap();
        let held = met.held.entry(*self.key.as_bytes()).or_default();
        held.extend(add);
        held.retain(|r| !drop.contains(r));
        met.changed.0.send_modify(|n| *n += 1);
        Box::pin(async {})
    }
    fn send<'a>(
        &'a self,
        peer: &'a Contact,
        alpn: Alpn,
        req: crate::iroh::Request,
    ) -> crate::iroh::Sent<'a, crate::iroh::Streamed> {
        let only = (self.wire.0.lock().unwrap().relay_only).contains(peer.key.as_bytes());
        let homes = self.wire.homes_of(&peer.key);
        let met = !only || homes.into_iter().any(|h| peer.relays.contains(&h.into()));
        Box::pin(async move {
            if !met {
                return Err(Unsent::NoPath);
            }
            self.ask(&peer.key, alpn, req).await
        })
    }
    fn dial(
        &self,
        _: EndpointAddr,
        alpn: Alpn,
        _: Option<Duration>,
    ) -> crate::iroh::Sent<'_, iroh::endpoint::Connection> {
        Box::pin(async move {
            Err(Unsent::Failed(format!(
                "no QUIC connection on a wire, {alpn:?}"
            )))
        })
    }
    /// Asked of `to`'s router on `alpn`, as a fresh connection's one stream is; an asker with no direct address and no
    /// home gets no reply.
    fn ask_once(
        &self,
        to: EndpointAddr,
        alpn: Alpn,
        req: crate::iroh::Request,
    ) -> crate::iroh::Sent<'_, crate::iroh::Streamed> {
        let only = (self.wire.0.lock().unwrap().relay_only).contains(self.key.as_bytes());
        let homeless = only && self.wire.homes_of(&self.key).is_empty();
        Box::pin(async move {
            if homeless {
                return Err(Unsent::NoPath);
            }
            self.ask(&to.id, alpn, req).await
        })
    }
    fn get<'a>(
        &'a self,
        peer: &'a Contact,
        store: &'a iroh_blobs::api::Store,
        request: iroh_blobs::protocol::GetRequest,
    ) -> crate::iroh::Sent<'a, iroh_blobs::api::remote::GetProgress> {
        Box::pin(async move {
            use iroh_blobs::util::{AsyncReadRecvStream, AsyncWriteSendStream};
            let scripted = (self.wire.0.lock().unwrap().holders)
                .get(peer.key.as_bytes())
                .cloned();
            if let Some(holding) = scripted {
                // A test's holder ([`Wire::holder`]): the same two pipes,
                // their far ends handed to its script.
                let ((asks, their_read), (their_write, answers)) = (pipe(), pipe());
                let gone = |_| Unsent::Failed("the test's holder is gone".into());
                holding.send((their_read.0, their_write.0)).map_err(gone)?;
                let asked = iroh_blobs::get::StreamPair::new(
                    0,
                    AsyncReadRecvStream::new(answers),
                    AsyncWriteSendStream::new(asks),
                );
                return Ok(store.remote().execute_get(asked, request));
            }
            let Admit::Blobs(theirs, events, _) = self.admitted(&peer.key, Alpn::Blobs).await?
            else {
                return Err(Unsent::Failed("not served on the Blobs protocol".into()));
            };
            // Told to the holder's events as a QUIC connection is, by the
            // asker's key, which decide whether it is served.
            static CONNECTIONS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            let id = CONNECTIONS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let connected = || iroh_blobs::provider::events::ClientConnected {
                connection_id: id,
                endpoint_id: Some(self.key),
            };
            if events.client_connected(connected).await.is_err() {
                return Err(Unsent::NotAdmitted);
            }
            // One pipe each way, as a QUIC stream's halves: the provider reads the ask to its end (the asker's dropped
            // writer), and the asker reads the answer.
            let ((asks, their_read), (their_write, answers)) = (pipe(), pipe());
            let served = iroh_blobs::provider::StreamPair::new(
                id,
                AsyncReadRecvStream::new(their_read),
                AsyncWriteSendStream::new(their_write),
                events,
            );
            tokio::spawn(iroh_blobs::provider::handle_stream(served, theirs));
            let asked = iroh_blobs::get::StreamPair::new(
                id,
                AsyncReadRecvStream::new(answers),
                AsyncWriteSendStream::new(asks),
            );
            Ok(store.remote().execute_get(asked, request))
        })
    }
    /// Direct unless a test made it reached by relay alone ([`Wire::relay_only`]).
    fn direct<'a>(&'a self, peer: &'a Contact, _: Duration) -> crate::iroh::Later<'a, bool> {
        let only = (self.wire.0.lock().unwrap().relay_only).contains(peer.key.as_bytes());
        Box::pin(async move { !only })
    }
    fn observe<'a>(
        &'a self,
        _: &'a Contact,
        _: &'a iroh_blobs::api::Store,
        _: iroh_blobs::Hash,
    ) -> crate::iroh::Sent<'a, crate::iroh::Seen> {
        // One pipe per get: a holder here says nothing of what it holds, and a fetch asks it as an old version's.
        Box::pin(async { Err(Unsent::Failed("the wire carries no observe".into())) })
    }
    fn let_go(&self, _: &PublicKey, _: Alpn) {}
    fn add_known_peer(&self, _: PublicKey, _: Vec<std::net::SocketAddr>) {}
    fn endpoint_addr_for(&self, peer: &Contact) -> Option<EndpointAddr> {
        Some(EndpointAddr::new(peer.key))
    }
    fn accept(&self, admit: crate::iroh::Admitting) -> crate::iroh::IrohAcceptor {
        let mut met = self.wire.0.lock().unwrap();
        met.admits.insert(*self.key.as_bytes(), admit);
        n0_future::task::AbortOnDropHandle::new(tokio::spawn(async {}))
    }
    fn close(&self) -> crate::iroh::Later<'_, ()> {
        self.wire
            .0
            .lock()
            .unwrap()
            .admits
            .remove(self.key.as_bytes());
        Box::pin(async {})
    }
}

impl Node {
    /// A node over `data_dir` on `wire`, signing as `key`: no endpoint, relay or API listener; its record API asked by
    /// [`Node::api_routes`].
    pub async fn on_wire(
        wire: &Wire,
        data_dir: PathBuf,
        key: SigningKey,
        seeds: SeedText,
    ) -> Result<Self, NodeError> {
        // A distinct unbound port per key, so a test tells nodes' APIs apart by address; two bytes of it, since one
        // byte gave keys 1 and 6 the same port.
        let public = SecretKey::from_bytes(&key.to_bytes()).public();
        let [hi, lo, ..] = *public.as_bytes();
        let port = 1024 + u16::from_be_bytes([hi, lo]) % 64_000;
        let unbound: Serve = Box::new(move |_| {
            Ok(crate::api::Serving {
                addr: SocketAddr::from(([127, 0, 0, 1], port)),
                _tasks: Vec::new(),
            })
        });
        let every = crate::ring_sync::DEFAULT_RING_SYNC_INTERVAL;
        Self::on_wire_serving(wire, (data_dir, key, seeds), (port, unbound), every).await
    }

    /// [`Node::on_wire`] with its record API on loopback `api`, named in `data_dir`'s `api` file, for an out-of-process
    /// program such as an app's canary.
    pub async fn on_wire_listening(
        wire: &Wire,
        data_dir: PathBuf,
        key: SigningKey,
        seeds: SeedText,
        api: SocketAddr,
        every: Duration,
    ) -> Result<Self, NodeError> {
        let bound = crate::api::bind(api).await?;
        let (port, dir) = (bound.addr.port(), data_dir.clone());
        let serve: Serve = Box::new(move |routes| {
            let api = crate::api::serve(routes, bound);
            crate::api::write_address(&dir, crate::api::API_FILE, api.addr).map(|()| api)
        });
        Self::on_wire_serving(wire, (data_dir, key, seeds), (port, serve), every).await
    }

    /// [`Node::on_wire`] met at `relay`'s build relays and `asked`, its tiers decided as a started node's
    /// ([`crate::tiers`]), relays answered by the wire.
    pub async fn on_wire_relayed(
        wire: &Wire,
        (data_dir, key): (PathBuf, SigningKey),
        relay: &RelayConfig,
        asked: &[Url],
        every: Duration,
    ) -> Result<Self, NodeError> {
        let public = SecretKey::from_bytes(&key.to_bytes()).public();
        let [hi, lo, ..] = *public.as_bytes();
        let port = 1024 + u16::from_be_bytes([hi, lo]) % 64_000;
        let unbound: Serve = Box::new(move |_| {
            Ok(crate::api::Serving {
                addr: SocketAddr::from(([127, 0, 0, 1], port)),
                _tasks: Vec::new(),
            })
        });
        let net = Arc::new(OnWire {
            key: public,
            wire: wire.clone(),
        });
        let rail = super::rail_at(&data_dir, key);
        let token = crate::api::kept_token(&data_dir)?;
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
        net.relays(relays.into_iter().map(Into::into).collect(), Vec::new())
            .await;
        let places = Some(data_dir.join("svrngs"));
        let seeds: SeedText = |_| Ok(None);
        // A test's network has no wire; the handle is what the acceptor's
        // WebRTC route answers through, and it binds nothing until an offer
        // comes (webrtc-node).
        let direct = data_dir.join(crate::webrtc::direct::DIRECT_FILE);
        let (webrtc, _wire) = crate::webrtc::WebRtc::new(net.id().as_bytes(), direct);
        Self::start_on(
            net,
            (data_dir, places),
            rail,
            (relay, held),
            seeds,
            (token, port, unbound),
            (every, Self::keeps_nothing()),
            webrtc,
        )
        .await
    }

    /// A node on `wire` whose record API, at `port`, `serve` serves, its
    /// round every `every`.
    async fn on_wire_serving(
        wire: &Wire,
        (data_dir, key, seeds): (PathBuf, SigningKey, SeedText),
        (port, serve): (u16, Serve),
        every: Duration,
    ) -> Result<Self, NodeError> {
        crate::declared::secret_dir(&data_dir).map_err(|source| NodeError::DataDir {
            path: data_dir.clone(),
            source,
        })?;
        let net = Arc::new(OnWire {
            key: SecretKey::from_bytes(&key.to_bytes()).public(),
            wire: wire.clone(),
        });
        let rail = super::rail_at(&data_dir, key);
        let token = crate::api::kept_token(&data_dir)?;
        let (held, _) = crate::tiers::Held::built(
            svrngs_core::relay::Meeting::of([], &[], &[]),
            Default::default(),
        );
        let relay = RelayConfig {
            relay_urls: Vec::new(),
            n0_services: false,
            loopback_only: true,
        };
        let places = Some(data_dir.join("svrngs"));
        let direct = data_dir.join(crate::webrtc::direct::DIRECT_FILE);
        let (webrtc, _wire) = crate::webrtc::WebRtc::new(net.id().as_bytes(), direct);
        Self::start_on(
            net,
            (data_dir, places),
            rail,
            (&relay, held),
            seeds,
            (token, port, serve),
            (every, Self::keeps_nothing()),
            webrtc,
        )
        .await
    }
}

/// The socket a test's share port holds unless a test says otherwise ([`Wire::reads`]): socket 1, process 1 started at
/// 1, program `test` in `~/test`.
fn read() -> binding::Read {
    let socket = binding::Socket {
        id: 1,
        cgroup: None,
        holders: [(1, 1)].into(),
        at: std::net::Ipv4Addr::LOCALHOST.into(),
        dual: false,
        peer: binding::Peer::Unread,
    };
    binding::Read {
        boot: None,
        lasting: true,
        sockets: vec![socket],
        unlisted: false,
    }
}

/// [`read`] as an approval reads it, process 1 shown, and asked for, at 1.
pub fn answering() -> crate::uid::Answering {
    let shown = crate::lend::Answer::Program {
        pid: 1,
        start: 1,
        program: "test".into(),
        folder: Some("~/test".into()),
    };
    crate::uid::Answering {
        read: read(),
        parents: Default::default(),
        start: Some(1),
        shown: vec![(1, shown)],
        beside: false,
        follows: None,
    }
}

/// What a test's share approves: [`read`]'s socket.
pub fn approval() -> binding::Approved {
    binding::approve(&read(), None).expect("a socket is approved")
}

/// [`approval`] as a lend's file keeps it, for a test that writes one: its
/// socket by its id, and, as it carries no cgroup, its holder beside it.
pub fn approved() -> serde_json::Value {
    serde_json::json!({ "sockets": [1], "processes": [[1, 1]], "at": "127.0.0.1" })
}

/// `lend`'s file as a test writes it, with what answers on its port approved when it names a port and no approval, as
/// [`real`] reads it.
pub fn approving(lend: &serde_json::Value) -> String {
    let mut lend = lend.clone();
    let port = lend["port"].as_u64().and_then(|p| u16::try_from(p).ok());
    let raw = match lend["raw"].as_str() {
        Some("udp") => crate::lend::Raw::Udp,
        _ => crate::lend::Raw::Tcp,
    };
    if let Some(port) = port.filter(|_| lend.get("approved").is_none()) {
        let read = real(raw, port).map(|(read, _)| crate::uid::Answering {
            read,
            ..answering()
        });
        let read = read.unwrap_or_else(answering);
        let approved = binding::approve(&read.read, None).expect("a socket is approved");
        lend["approved"] = serde_json::to_value(approved).expect("an approval serializes");
    }
    lend.to_string()
}

/// `lend` approved as `svrngs share` approves it here: what this computer's
/// own reader reads on its port now ([`real`]), else [`read`]'s socket.
pub fn approve(lend: &mut crate::lend::Lend) {
    let port = lend.port().expect("a port's lend");
    let read = real(lend.raw(), port.get()).map_or_else(read, |(read, _)| read);
    lend.terms.approved = binding::approve(&read, None).ok();
}

/// What this computer's reader reads on `port` when a test's real socket is on it; none otherwise. A failed read is no
/// answer to stand in for.
fn real(raw: crate::lend::Raw, port: u16) -> Option<(binding::Read, binding::Took)> {
    match crate::uid::port(raw, port, None) {
        Ok(read) => (!read.0.sockets.is_empty()).then_some(read),
        Err(crate::uid::Unread::NoReader) => None,
        Err(failed) => panic!("this computer's reader failed on port {port}, so the share can't be approved as svrngs share would: {failed:?}"),
    }
}

/// A stand-in a test writes where a program asks svrngs as its person (V1.13.3); its transport replaces it with the
/// proved code. Never a code itself.
pub const AS_YOU: &str = "Authorization: Svrngs as-you\r\n";

/// [`AS_YOU`]'s value, as a header holds it.
pub const AS_YOU_VALUE: &str = "Svrngs as-you";

/// Asks `routes` in-process as a program asks svrngs as its person: proof first (`POST /v1/proof`), checked, then
/// `request` with the nonce's code.
pub async fn as_you(
    routes: &axum::Router,
    token: &str,
    mut request: axum::extract::Request,
    (caller, server): (SocketAddr, SocketAddr),
) -> axum::response::Response {
    use tower::ServiceExt as _;
    let line = crate::api::Line::new(Some(server));
    let challenge = "5a".repeat(32);
    let proving = axum::http::Request::post("/v1/proof")
        .header("host", server.to_string())
        .header("content-type", "application/json")
        .extension(axum::extract::ConnectInfo(caller))
        .extension(line.clone());
    let proving = proving.body(axum::body::Body::from(format!(
        r#"{{"challenge":"{challenge}"}}"#
    )));
    let proved = routes.clone().oneshot(proving.unwrap()).await;
    let Ok(proved) = proved;
    let said = axum::body::to_bytes(proved.into_body(), 4096)
        .await
        .unwrap();
    let (proof, code) = codes(token, &challenge, &said, (caller, server));
    assert_eq!(proof, "proved", "svrngs's proof on a connection of its own");
    let headers = request.headers_mut();
    headers.insert("authorization", code.parse().unwrap());
    request
        .extensions_mut()
        .insert(axum::extract::ConnectInfo(caller));
    request.extensions_mut().insert(line);
    let Ok(answer) = routes.clone().oneshot(request).await;
    answer
}

/// The `Authorization` line for `stream` once svrngs proves it holds `token`, checked against the socket's two ends;
/// sent in [`AS_YOU`]'s place.
pub async fn as_you_on(stream: &mut tokio::net::TcpStream, token: &str) -> String {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    let ends = (stream.local_addr().unwrap(), stream.peer_addr().unwrap());
    let challenge = "5a".repeat(32);
    let body = format!(r#"{{"challenge":"{challenge}"}}"#);
    let asked = format!("POST /v1/proof HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", ends.1, body.len());
    stream.write_all(asked.as_bytes()).await.unwrap();
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        head.push(stream.read_u8().await.expect("svrngs answers its proof"));
    }
    let head = String::from_utf8(head).unwrap().to_ascii_lowercase();
    let length = (head.lines().find_map(|l| l.strip_prefix("content-length:")))
        .and_then(|n| n.trim().parse().ok())
        .expect("a proof's answer says its length");
    let mut said = vec![0; length];
    stream.read_exact(&mut said).await.unwrap();
    let (proof, code) = codes(token, &challenge, &said, ends);
    assert_eq!(proof, "proved", "svrngs's proof on this socket: {head}");
    format!("Authorization: {code}\r\n")
}

/// `request` asked of svrngs's API at `api` as you on its own connection, once svrngs proves itself ([`as_you_on`]):
/// its answer, body read whole.
#[expect(
    clippy::disallowed_methods,
    reason = "a test's dial of svrngs's own API"
)]
pub async fn as_you_at(
    api: SocketAddr,
    token: &str,
    mut request: axum::http::Request<String>,
) -> axum::http::Response<axum::body::Bytes> {
    let mut stream = tokio::net::TcpStream::connect(api).await.unwrap();
    let line = as_you_on(&mut stream, token).await;
    let code = line.trim_end().trim_start_matches("Authorization: ");
    request
        .headers_mut()
        .insert("authorization", code.parse().unwrap());
    let mut on = crate::share::http_on(stream).await.unwrap();
    let (head, body) = on.send_request(request).await.unwrap().into_parts();
    let body = http_body_util::BodyExt::collect(body)
        .await
        .unwrap()
        .to_bytes();
    axum::http::Response::from_parts(head, body)
}

/// [`as_you_on`] on a blocking socket, for a test whose svrngs answers on
/// another thread or in another process.
pub fn as_you_on_std(stream: &mut std::net::TcpStream, token: &str) -> String {
    use std::io::{Read as _, Write as _};
    let ends = (stream.local_addr().unwrap(), stream.peer_addr().unwrap());
    let challenge = "5a".repeat(32);
    let body = format!(r#"{{"challenge":"{challenge}"}}"#);
    let asked = format!("POST /v1/proof HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", ends.1, body.len());
    stream.write_all(asked.as_bytes()).unwrap();
    let (mut head, mut byte) = (Vec::new(), [0u8]);
    while !head.ends_with(b"\r\n\r\n") {
        stream
            .read_exact(&mut byte)
            .expect("svrngs answers its proof");
        head.push(byte[0]);
    }
    let head = String::from_utf8(head).unwrap().to_ascii_lowercase();
    let length = (head.lines().find_map(|l| l.strip_prefix("content-length:")))
        .and_then(|n| n.trim().parse().ok())
        .expect("a proof's answer says its length");
    let mut said = vec![0; length];
    stream.read_exact(&mut said).unwrap();
    let (proof, code) = codes(token, &challenge, &said, ends);
    assert_eq!(proof, "proved", "svrngs's proof on this socket: {head}");
    format!("Authorization: {code}\r\n")
}

/// What `said`, svrngs's answer to `challenge` on the `client`-to-`server` connection, proves, and the `Authorization`
/// value its nonce makes for it.
fn codes(
    token: &str,
    challenge: &str,
    said: &[u8],
    (client, server): (SocketAddr, SocketAddr),
) -> (&'static str, String) {
    let said: serde_json::Value = serde_json::from_slice(said).unwrap_or_default();
    let challenge = crate::api::Challenge::try_from(challenge.to_string()).unwrap();
    let wanted = crate::api::proof(token, &challenge, client, server);
    let proof = if said["proof"] == wanted.as_str() {
        "proved"
    } else {
        "unproven"
    };
    let nonce = said["nonce"].as_str().unwrap_or_default().to_string();
    let nonce = crate::api::Challenge::try_from(nonce).expect("a nonce for this connection");
    (
        proof,
        format!("Svrngs {}", crate::api::ask(token, &nonce, client, server)),
    )
}

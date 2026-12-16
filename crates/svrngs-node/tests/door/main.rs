// SPDX-License-Identifier: AGPL-3.0-or-later
// The identity tests: ported from commonwealth-ai commonwealth/crates/commonwealth-transport/src/iroh_identity_forward.rs@e1a43bcd2
//! The member door, through it (DESIGN §3; PLAN §4; u3-4; CHECKS.md unit 2): the door applies its rules to a verified
//! dialer, refusing before a service.

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]
mod borrow;
mod catalogue;
mod club;
mod code;
#[path = "../common/mod.rs"]
mod common;
mod curator;
mod house;
mod key;
mod lists;
mod live;
mod mine;
#[path = "../common/model.rs"]
mod model;
mod newcomer;
mod oidc;
#[path = "../common/on_wire.rs"]
mod on_wire;
mod origins;
mod provider;
mod refusals;
#[path = "../common/timing.rs"]
mod timing;
#[path = "../common/unjudged.rs"]
mod unjudged;

use std::net::SocketAddr;
use std::path::Path;
use std::time::Duration;
use svrngs_node::iroh::Net as _;

use common::{bridge_as, loopback_sockets};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use svrngs_node::iroh::{Contact, RelayConfig};
use svrngs_node::lend::{self, LendName};
use svrngs_node::node::Node;
use svrngs_node::{actor_of, declared, Person, RailAct, Roster, SigningKey};

const NS: &str = "house";

/// A's credential for its own service: Jellyfin 12's form, an inner space
/// and two quotes (iroh_identity_forward.rs:664-687).
const SECRET: &str = r#"MediaBrowser Token="a-key-1234""#;

fn signing(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

/// No link is asked about here.
fn no_seed(_: &std::path::Path) -> Result<Option<String>, String> {
    Ok(None)
}

/// A node of this binary: no relay, listening on 127.0.0.1 alone (#33).
async fn start(seed: u8, dir: &std::path::Path) -> Node {
    start_on(seed, dir, true).await
}

/// [`start`], its peers listened for on this host's network too unless `loopback_only`.
async fn start_on(seed: u8, dir: &std::path::Path, loopback_only: bool) -> Node {
    Node::start(
        dir.to_path_buf(),
        signing(seed),
        &RelayConfig {
            relay_urls: Vec::new(),
            n0_services: false,
            loopback_only,
        },
        no_seed,
        "127.0.0.1:0".parse().unwrap(),
    )
    .await
    .expect("a node starts")
}

/// A lender and a member of its group, and the member's bridge to it.
struct Pair {
    a: Node,
    b: Node,
    dir: tempfile::TempDir,
    _db: tempfile::TempDir,
    bridge: SocketAddr,
    /// Whether A and B meet on this test's wire ([`Pair::on_wire`]).
    wire: bool,
}

impl Pair {
    /// A founds the group as ada and admits bo, B's key.
    async fn new() -> Self {
        Self::of(false).await
    }

    /// [`Pair::new`] with A and B on this test's wire, A's services
    /// answered there (harness 2), B's bridge a wire's: no socket.
    async fn on_wire() -> Self {
        Self::of(true).await
    }

    async fn of(wire: bool) -> Self {
        let (dir, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (a, b) = match wire {
            true => (
                on_wire::start(1, dir.path()).await,
                on_wire::start(2, db.path()).await,
            ),
            false => (start(1, dir.path()).await, start(2, db.path()).await),
        };
        let seed = Roster::new(
            [(Person::parse("ada").unwrap(), vec![actor_of(&signing(1))])]
                .into_iter()
                .collect(),
        );
        a.rail().set_seed(NS, &seed).unwrap();
        svrngs_core::tests_support::let_in_by(NS, &signing(2), "bo", |act| {
            let act = svrngs_core::tests_support::Fixture { act };
            a.rail().commit(NS, &act).unwrap().unwrap().lines()[0]
                .id
                .clone()
        });
        if wire {
            answer_at_a();
            let bo = signing(2);
            let bridge = on_wire::bridge_as(&bo, &a, svrngs_core::alpn::Alpn::Member);
            let bridge = bridge.await.local_addr();
            return Pair {
                a,
                b,
                dir,
                _db: db,
                bridge,
                wire,
            };
        }
        Self::dialling(a, b, dir, db).await
    }

    /// B's bridge to A, once A stands with it.
    async fn dialling(a: Node, b: Node, dir: tempfile::TempDir, db: tempfile::TempDir) -> Self {
        let base = b
            .transport()
            .spliced(&Contact {
                key: a.endpoint().id(),
                relays: Default::default(),
                iroh_direct_addrs: loopback_sockets(a.endpoint()),
            })
            .await
            .expect("a contact with an address resolves");
        let bridge = base.trim_start_matches("http://").parse().unwrap();
        Pair {
            a,
            b,
            dir,
            _db: db,
            bridge,
            wire: false,
        }
    }

    /// A declares the lend `name` on `port`, refusing `refused`.
    fn lend(&self, name: &str, port: u16, refused: &[&str]) {
        let dir = lend::lends_dir(self.dir.path());
        std::fs::create_dir_all(&dir).unwrap();
        let body = serde_json::json!({ "port": port, "kind": "k", "limit": 3, "refused": refused, "groups": [NS] });
        let body = svrngs_node::node::approving(&body);
        std::fs::write(dir.join(format!("{name}.json")), body).unwrap();
    }

    /// A keeps `value` as the lend's secret, sent as `header`.
    fn secret(&self, name: &str, header: &str, value: &str) {
        let dir = lend::secret_dir(self.dir.path(), &LendName::parse(name).unwrap());
        declared::write_declared_in(&dir, header, value).unwrap();
    }

    /// One raw request through B's bridge; the whole reply, scanned.
    async fn raw(&self, request: &[u8]) -> Reply {
        if self.wire {
            return raw_to(self.bridge, String::from_utf8_lossy(request).into_owned()).await;
        }
        let mut sock = tokio::net::TcpStream::connect(self.bridge).await.unwrap();
        sock.write_all(request).await.unwrap();
        let mut reply = Vec::new();
        tokio::time::timeout(timing::HANG_GUARD, sock.read_to_end(&mut reply))
            .await
            .expect("the door answers")
            .unwrap();
        Reply::of(reply)
    }

    /// Where B dials A: its key, and on loopback its sockets.
    fn addr(&self) -> svrngs_node::iroh::EndpointAddr {
        let mut addr = svrngs_node::iroh::EndpointAddr::new(self.a.net().id());
        if !self.wire {
            for at in loopback_sockets(self.a.endpoint()) {
                addr = addr.with_ip_addr(at);
            }
        }
        addr
    }

    async fn get(&self, path: &str, headers: &str) -> Reply {
        self.raw(
            format!("GET {path} HTTP/1.1\r\nHost: local\r\n{headers}Connection: close\r\n\r\n")
                .as_bytes(),
        )
        .await
    }

    async fn close(self) {
        self.a.net().close().await;
    }
}

/// What B received: its status, and the bytes, every one of which has been
/// scanned for A's secret.
struct Reply {
    status: u16,
    text: String,
}

impl Reply {
    fn of(bytes: Vec<u8>) -> Self {
        clean(&bytes);
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let status = text
            .split_whitespace()
            .nth(1)
            .and_then(|c| c.parse().ok())
            .unwrap_or_else(|| panic!("no status line in the reply: {text:?}"));
        Reply { status, text }
    }
}

/// No byte a member receives holds the secret, or its token alone.
fn clean(bytes: &[u8]) {
    for needle in [SECRET.as_bytes(), b"a-key-1234", b"the-holders-key"] {
        assert!(
            !bytes.windows(needle.len()).any(|w| w == needle),
            "a member received the lender's secret: {:?}",
            String::from_utf8_lossy(bytes)
        );
    }
}

fn header_values<'a>(head: &'a str, name: &str) -> Vec<&'a str> {
    head.lines()
        .filter_map(|l| l.split_once(':'))
        .filter(|(n, _)| n.trim().eq_ignore_ascii_case(name))
        .map(|(_, v)| v.trim())
        .collect()
}

/// A, lending the head-keeping origin as `shelf` with [`SECRET`].
async fn lending_heads(wire: bool) -> (Pair, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    let pair = Pair::of(wire).await;
    let (origin, heads) = origins::head_origin().await;
    pair.lend("shelf", origin.port(), &["/Auth/Keys"]);
    pair.secret("shelf", "authorization", SECRET);
    (pair, heads)
}

fn last(heads: &std::sync::Mutex<Vec<String>>) -> String {
    heads
        .lock()
        .unwrap()
        .last()
        .cloned()
        .expect("the service was asked")
}

/// Ada's computer, A (key 1), and its groups, seeded before it starts: house, trip, yard, bos and gone. `before` writes
/// declarations A finds at start.
struct World {
    a: Node,
    dir: tempfile::TempDir,
    /// Whether A is on this test's wire (common/on_wire.rs), its services
    /// answered there: each key's ask is then a wire's bridge.
    wire: bool,
}

impl World {
    async fn new(before: impl FnOnce(&std::path::Path)) -> Self {
        Self::of(before, false).await
    }

    /// [`World::new`] with A on this test's wire, each stub of origins.rs
    /// answered at A's ports there (harness 2): no socket, endpoint or
    /// relay.
    async fn on_wire(before: impl FnOnce(&std::path::Path)) -> Self {
        Self::of(before, true).await
    }

    /// [`World::new`] with A listening on this host's network too: a dial at its private address is at A's home.
    async fn on_lan(before: impl FnOnce(&std::path::Path)) -> Self {
        Self::started(before, false, false).await
    }

    async fn of(before: impl FnOnce(&std::path::Path), wire: bool) -> Self {
        Self::started(before, wire, true).await
    }

    async fn started(before: impl FnOnce(&std::path::Path), wire: bool, loopback: bool) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let rail = svrngs_runtime::RingRail::new(dir.path(), std::sync::Arc::new(signing(1)));
        let people = |list: &[(&str, &[u8])]| {
            Roster::new(
                list.iter()
                    .map(|(p, keys)| {
                        let keys = keys.iter().map(|k| actor_of(&signing(*k))).collect();
                        (Person::parse(p).unwrap(), keys)
                    })
                    .collect(),
            )
        };
        let ada_bo: &[(&str, &[u8])] = &[("ada", &[1]), ("bo", &[2])];
        for (group, roster) in [
            (NS, people(&[("ada", &[1]), ("bo", &[2, 6])])),
            ("trip", people(ada_bo)),
            ("yard", people(&[("ada", &[1]), ("cy", &[3])])),
            ("bos", people(&[("bo", &[2])])),
            ("gone", people(&[("cy", &[3])])),
        ] {
            rail.set_seed(group, &roster).unwrap();
        }
        drop(rail);
        before(dir.path());
        let a = match wire {
            true => on_wire::start(1, dir.path()).await,
            false => start_on(1, dir.path(), loopback).await,
        };
        if wire && !origins::answering() {
            answer_at_a();
        }
        World { a, dir, wire }
    }

    /// A stopped and started again over its data dir (kept.rs's restart), its peers listened for on this host's network
    /// too unless `loopback_only`.
    async fn restarted(self, loopback_only: bool) -> Self {
        self.restarted_after(loopback_only, |_| {}).await
    }

    /// [`Self::restarted`], `between` done to its data dir while it is down.
    async fn restarted_after(self, loopback_only: bool, between: impl FnOnce(&Path)) -> Self {
        let World { a, dir, wire } = self;
        a.net().close().await;
        drop(a);
        between(dir.path());
        let a = match wire {
            true => on_wire::start(1, dir.path()).await,
            false => start_on(1, dir.path(), loopback_only).await,
        };
        World { a, dir, wire }
    }

    /// A lends `name` as `body` declares it.
    fn lend(&self, name: &str, mut body: serde_json::Value) {
        let dir = lend::lends_dir(self.dir.path());
        std::fs::create_dir_all(&dir).unwrap();
        // The id svrngs mints when a lend is first declared, here by name so a test's group settings can name it.
        body["thing"] = format!("{name}-thing").into();
        let body = svrngs_node::node::approving(&body);
        std::fs::write(dir.join(format!("{name}.json")), body).unwrap();
    }

    /// A keeps `value` as the lend's secret, sent as `header`.
    fn secret(&self, name: &str, header: &str, value: &str) {
        let dir = lend::secret_dir(self.dir.path(), &LendName::parse(name).unwrap());
        declared::write_declared_in(&dir, header, value).unwrap();
    }

    /// A port that dials A as `key` on `alpn`.
    async fn as_key(&self, key: u8, alpn: svrngs_core::alpn::Alpn) -> SocketAddr {
        match self.wire {
            true => (on_wire::bridge_as(&signing(key), &self.a, alpn).await).local_addr(),
            false => bridge_as(&signing(key), &self.a, alpn).await.local_addr(),
        }
    }

    /// The label of A's lend `name`.
    fn label(&self, name: &str) -> svrngs_core::pass::Label {
        svrngs_core::pass::Label::of(self.a.net().id().as_bytes(), name)
    }

    /// `person`, key `seed`, let into `ns` by A's keeper.
    fn let_in(&self, ns: &str, seed: u8, person: &str) {
        svrngs_core::tests_support::let_in_by(ns, &signing(seed), person, |act| {
            let act = svrngs_core::tests_support::Fixture { act };
            self.a.rail().commit(ns, &act).unwrap().unwrap().lines()[0]
                .id
                .clone()
        });
    }

    /// Ada has Sam (visit key 9) over until tomorrow, opening `opens` of
    /// hers: the visit's id.
    fn visit(&self, opens: &[&str]) -> svrngs_node::OpId {
        let mut named = std::collections::BTreeMap::new();
        named.insert(
            actor_of(&signing(1)),
            opens.iter().map(|o| o.to_string()).collect(),
        );
        let act = RailAct::Visit(svrngs_node::Visit {
            guest: Person::parse("Sam").unwrap(),
            key: actor_of(&signing(SAM)),
            opens: named,
            until: unix_now() + 24 * 3600,
            consent: svrngs_core::tests_support::consent(
                &signing(SAM),
                &actor_of(self.a.rail().signer()),
            ),
            under: None,
        });
        let fixture = svrngs_core::tests_support::Fixture { act };
        let recorded = self.a.rail().commit(NS, &fixture).unwrap().unwrap();
        recorded.lines()[0].id.clone()
    }
}

/// This thread's stubs answered at A's ports on the wire (origins.rs
/// `answer_on`), A being key 1 whether or not it has started.
fn answer_at_a() {
    let key = svrngs_node::iroh::SecretKey::from_bytes(&signing(1).to_bytes()).public();
    origins::answer_on(move |port| on_wire::listen(key, port));
}

/// Sam's visit key, which Sam's page makes fresh for a visit.
const SAM: u8 = 9;

/// `by`'s pass to `holder` for the app `app`, reading `reads`, until
/// `until`, as the header a request carries.
fn pass(
    by: u8,
    holder: u8,
    app: &svrngs_core::pass::Label,
    reads: &[&svrngs_core::pass::Label],
    until: i64,
) -> String {
    let reads = reads.iter().map(|l| (*l).clone()).collect();
    let pass = svrngs_core::pass::Pass::sign(
        &signing(by),
        &actor_of(&signing(holder)),
        (app.clone(), reads),
        until,
    );
    format!("x-svrngs-pass: {}\r\n", pass.encode())
}

/// `method` of `path` through the bridge at `at`, `headers` added, with no
/// body.
async fn ask(at: SocketAddr, method: &str, path: &str, headers: &str) -> Reply {
    let body = if method == "GET" || method == "HEAD" {
        ""
    } else {
        "Content-Length: 0\r\n"
    };
    raw_to(
        at,
        format!(
            "{method} {path} HTTP/1.1\r\nHost: local\r\n{headers}{body}Connection: close\r\n\r\n"
        ),
    )
    .await
}

/// The kind svrngs marked an answer with, if it is its own.
fn kind(reply: &Reply) -> Option<String> {
    header_values(&reply.text, "x-svrngs-refused")
        .first()
        .map(|k| k.to_string())
}

const FILE_BYTES: u64 = 64 * 1024 * 1024;

/// Read a reply's body off `resp` chunk by chunk: its length and SHA-256,
/// each byte checked against [`origins::byte_at`] from `start`, and scanned.
async fn drain(mut resp: reqwest::Response, start: u64) -> (u64, [u8; 32]) {
    let (mut sha, mut at) = (Sha256::new(), start);
    while let Some(chunk) = resp.chunk().await.unwrap() {
        for (i, b) in chunk.iter().enumerate() {
            assert_eq!(
                *b,
                origins::byte_at(at + i as u64),
                "byte {} is wrong",
                at + i as u64
            );
        }
        clean(&chunk);
        sha.update(&chunk);
        at += chunk.len() as u64;
    }
    (at - start, sha.finalize().into())
}

fn sha_of(range: std::ops::Range<u64>) -> [u8; 32] {
    let bytes: Vec<u8> = range.map(origins::byte_at).collect();
    Sha256::digest(&bytes).into()
}

/// Bytes cross the door over QUIC both ways, sha-exact; an upload's first byte reaches the service before its tail.
/// Planted: `Range` dropped; buffering.
#[tokio::test]
async fn a_range_is_served_206_and_416_through_the_door_sha_exact() {
    let pair = Pair::new().await;
    let file = pair.dir.path().join("title.bin");
    std::fs::write(
        &file,
        (0..FILE_BYTES).map(origins::byte_at).collect::<Vec<u8>>(),
    )
    .unwrap();
    let origin = origins::range_origin(file, FILE_BYTES).await;
    pair.lend("shelf", origin.port(), &[]);
    pair.secret("shelf", "authorization", SECRET);
    let url = format!("http://{}/lend/shelf/title.bin", pair.bridge);
    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    let scan = |r: &reqwest::Response| {
        for (n, v) in r.headers() {
            clean(n.as_str().as_bytes());
            clean(v.as_bytes());
        }
    };

    let whole = http.get(&url).send().await.unwrap();
    scan(&whole);
    assert_eq!(whole.status(), 200);
    assert_eq!(drain(whole, 0).await, (FILE_BYTES, sha_of(0..FILE_BYTES)));

    let (from, to) = (1_000, 9_000_000 - 1);
    let part = http
        .get(&url)
        .header("Range", format!("bytes={from}-{to}"))
        .send()
        .await
        .unwrap();
    scan(&part);
    assert_eq!(part.status(), 206);
    assert_eq!(
        part.headers()["content-range"],
        format!("bytes {from}-{to}/{FILE_BYTES}").as_str()
    );
    assert_eq!(
        drain(part, from).await,
        (to - from + 1, sha_of(from..to + 1))
    );

    let past = http
        .get(&url)
        .header("Range", format!("bytes={FILE_BYTES}-"))
        .send()
        .await
        .unwrap();
    scan(&past);
    assert_eq!(past.status(), 416);
    assert_eq!(
        past.headers()["content-range"],
        format!("bytes */{FILE_BYTES}").as_str()
    );

    let (sink, first) = origins::upload_origin().await;
    pair.lend("sink", sink.port(), &[]);
    let body: Vec<u8> = (0..FILE_BYTES).map(origins::byte_at).collect();
    let (head, tail) = body.split_at(1024 * 1024);

    let mut sock = tokio::net::TcpStream::connect(pair.bridge).await.unwrap();
    sock.write_all(
        format!("POST /lend/sink/up HTTP/1.1\r\nHost: local\r\nContent-Length: {FILE_BYTES}\r\nConnection: close\r\n\r\n")
            .as_bytes(),
    )
    .await
    .unwrap();
    sock.write_all(head).await.unwrap();
    tokio::time::timeout(timing::HANG_GUARD, first)
        .await
        .expect("the service saw no byte of the upload before its tail was sent: the door holds the body")
        .unwrap();
    sock.write_all(tail).await.unwrap();
    let mut reply = Vec::new();
    tokio::time::timeout(Duration::from_secs(60), sock.read_to_end(&mut reply))
        .await
        .expect("the service answers the upload")
        .unwrap();
    let reply = Reply::of(reply);
    assert_eq!(reply.status, 200, "{}", reply.text);
    let want = format!("{FILE_BYTES} {}", hex::encode(Sha256::digest(&body)));
    assert!(reply.text.ends_with(&want), "{}", reply.text);
    // Programmatic uploads and ranged reads pass the same door as a browser; the SHA check judges the bytes; the ledger
    // counts them, answers unchanged.
    let db = rusqlite::Connection::open(pair.dir.path().join("usage.sqlite")).unwrap();
    tokio::time::timeout(timing::HANG_GUARD, async {
        loop {
            let row = db.query_row(
                "SELECT requests, errors, in_bytes, out_bytes FROM usage WHERE lend='sink'",
                [],
                |r| {
                    Ok((
                        r.get::<_, u64>(0)?,
                        r.get::<_, u64>(1)?,
                        r.get::<_, u64>(2)?,
                        r.get::<_, u64>(3)?,
                    ))
                },
            );
            if let Ok((1, 0, FILE_BYTES, sent)) = row {
                assert!(sent > 0, "the upload answer's body was counted");
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the upload appears in the usage ledger");
    pair.close().await;
}

/// A, its computer lending `name` on `port`, as [`Pair::lend`] declares one.
fn lends_on(dir: &std::path::Path, name: &str, port: u16) {
    let lends = lend::lends_dir(dir);
    std::fs::create_dir_all(&lends).unwrap();
    let body =
        serde_json::json!({ "port": port, "kind": "k", "limit": 3, "refused": [], "groups": [NS] });
    let body = svrngs_node::node::approving(&body);
    std::fs::write(lends.join(format!("{name}.json")), body).unwrap();
}

/// `node` stands in `ns`, founded by ada, and A knows where it listens.
async fn beside(pair: &Pair, ns: &str, seed: u8, person: &str) -> (Node, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let node = match pair.wire {
        true => on_wire::start(seed, dir.path()).await,
        false => start(seed, dir.path()).await,
    };
    let roster = Roster::new(
        [(Person::parse("ada").unwrap(), vec![actor_of(&signing(1))])]
            .into_iter()
            .collect(),
    );
    node.rail().set_seed(ns, &roster).unwrap();
    if ns != NS {
        pair.a.rail().set_seed(ns, &roster).unwrap();
    }
    svrngs_core::tests_support::let_in_by(ns, &signing(seed), person, |act| {
        let act = svrngs_core::tests_support::Fixture { act };
        pair.a.rail().commit(ns, &act).unwrap().unwrap().lines()[0]
            .id
            .clone()
    });
    if !pair.wire {
        pair.a
            .transport()
            .add_known_peer(node.endpoint().id(), loopback_sockets(node.endpoint()));
    }
    // Its admission in its own record too, synced from A: a computer its record does not name lends nothing through
    // that group (door.rs `lends`, `reached`).
    let a = pair.addr();
    let synced = node.host().sync_with(ns, &a).await;
    assert!(synced.stop.is_none(), "{synced:?}");
    (node, dir)
}

/// One raw request to `addr`; the whole reply, scanned.
async fn raw_to(addr: SocketAddr, request: String) -> Reply {
    if on_wire::bridged(addr) {
        let (head, body) = on_wire::raw(addr, &request).await;
        return Reply::of(format!("{head}{body}").into_bytes());
    }
    let mut sock = tokio::net::TcpStream::connect(addr).await.unwrap();
    sock.write_all(request.as_bytes()).await.unwrap();
    let mut reply = Vec::new();
    tokio::time::timeout(timing::HANG_GUARD, sock.read_to_end(&mut reply))
        .await
        .expect("the door answers")
        .unwrap();
    Reply::of(reply)
}

#[allow(clippy::disallowed_methods)]
fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

/// **What a lend's service and a member receive through the door** (scripts/trust_floor.txt): a forged identity header
/// replaced by the verified one.
#[tokio::test]
async fn a_forged_identity_header_is_replaced_by_the_verified_one() {
    use svrngs_core::alpn::Alpn;
    let world = World::new(|_| {}).await;
    let (origin, heads) = origins::head_origin().await;
    let port = origin.port();
    let shelf_json = serde_json::json!({ "port": port, "kind": "k", "refused": ["/Auth/Keys"], "groups": [NS, "yard"] });
    world.lend("shelf", shelf_json.clone());
    world.secret("shelf", "authorization", SECRET);
    let shelf = world.label("shelf");
    let (bo, bo6) = (
        world.as_key(2, Alpn::Member).await,
        world.as_key(6, Alpn::Member).await,
    );
    let actor = |seed: u8| actor_of(&signing(seed));

    // THE failing input (main.rs:233-241 at 5e20d0b3).
    let forged = "x-svrngs-person: forged\r\nX-SVRNGS-KEY: forged\r\nX-Svrngs-Anything: nope\r\n";
    let reply = ask(bo, "GET", "/lend/shelf/whoami", forged).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let head = last(&heads);
    assert!(head.starts_with("GET /whoami HTTP/1.1\r\n"), "{head}");
    assert_eq!(header_values(&head, "x-svrngs-person"), vec!["bo"]);
    assert_eq!(header_values(&head, "x-svrngs-key"), vec![actor(2)]);
    assert!(
        header_values(&head, "x-svrngs-anything").is_empty(),
        "{head}"
    );
    // the_service_is_told_only_the_groups_the_lend_reaches (scope.rs:101-106).
    let pages = header_values(&head, "x-svrngs-pages").join(" ");
    assert!(pages.starts_with(&format!("{NS}=")), "{pages}");
    assert!(
        !pages.contains("trip") && !pages.contains("yard"),
        "{pages}"
    );
    // An app writes a link into itself from its label and group's page, `none` where the group keeps none (events-links
    // (a); browser/main.rs at 58b950a3).
    assert_eq!(pages, format!("{NS}=none"), "{head}");
    assert_eq!(
        header_values(&head, "x-svrngs-label"),
        [shelf.as_str()],
        "{head}"
    );
    let told = |head: &str| {
        let one = |n| header_values(head, n).join(",");
        (
            one("x-svrngs-key"),
            one("x-svrngs-user"),
            one("x-svrngs-device"),
        )
    };
    let from_2 = told(&head);

    // one_persons_two_devices_are_one_account_to_a_lend (main.rs:355-358).
    let reply = ask(bo6, "GET", "/lend/shelf/whoami", "").await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let from_6 = told(&last(&heads));
    assert_eq!(
        (&from_6.0, &from_6.1),
        (&from_2.0, &from_2.1),
        "one key, one account"
    );
    assert_eq!(
        [from_2.2.as_str(), from_6.2.as_str()],
        [actor(2), actor(6)],
        "each device"
    );

    // two_keys_of_one_name_are_two_accounts_to_a_lend (main.rs:266-273).
    world.let_in(NS, 4, "bo");
    let other_bo = world.as_key(4, Alpn::Member).await;
    let reply = ask(other_bo, "GET", "/lend/shelf/whoami", "").await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let head = last(&heads);
    assert_eq!(header_values(&head, "x-svrngs-person"), vec!["bo"]);
    let user = header_values(&head, "x-svrngs-user").join(",");
    assert!(
        !user.is_empty() && user != from_2.1,
        "each key its own account: {user}"
    );

    // range_if_range_and_cookie_pass_untouched (main.rs:376-382).
    let seek = "Range: bytes=10-19\r\nIf-Range: \"etag-1\"\r\nCookie: c=1\r\n";
    let reply = ask(bo, "GET", "/lend/shelf/library/title.bin?x=1", seek).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let head = last(&heads);
    assert!(
        head.starts_with("GET /library/title.bin?x=1 HTTP/1.1\r\n"),
        "{head}"
    );
    assert_eq!(header_values(&head, "range"), vec!["bytes=10-19"]);
    assert_eq!(header_values(&head, "if-range"), vec!["\"etag-1\""]);
    assert_eq!(header_values(&head, "cookie"), vec!["c=1"]);

    // a_declared_credential_displaces_the_client_s_and_arrives_verbatim (main.rs:399).
    let viewer = "Authorization: MediaBrowser Token=\"the-viewers\"\r\n";
    assert_eq!(
        ask(bo, "GET", "/lend/shelf/Items", viewer).await.status,
        200
    );
    assert_eq!(header_values(&last(&heads), "authorization"), vec![SECRET]);

    // three_client_spellings_never_reach_the_service (main.rs:414-425).
    let asked = heads.lock().unwrap().len();
    let reply = ask(bo, "GET", "/lend/shelf/", "AUTHORIZATION: viewer-upper\r\n").await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    assert_eq!(header_values(&last(&heads), "authorization"), vec![SECRET]);
    for spelling in [
        "  authorization  : viewer-pad\r\n",
        "Authoriz\u{7f}ation: viewer-ctl\r\n",
    ] {
        let reply = ask(bo, "GET", "/lend/shelf/", spelling).await;
        assert_eq!(reply.status, 400, "{spelling:?}: {}", reply.text);
    }
    assert_eq!(
        heads.lock().unwrap().len(),
        asked + 1,
        "only the first reached the service"
    );
    assert!(!heads.lock().unwrap().iter().any(|h| h.contains("viewer-")));

    // a_secret_the_service_echoes_never_reaches_the_member (main.rs:437-446):
    // the service echoes it in x-seen-authorization, and [`clean`] scans.
    let reply = ask(bo, "GET", "/lend/shelf/Users", "").await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    assert_eq!(
        header_values(&last(&heads), "authorization"),
        vec![SECRET],
        "control: sent"
    );
    assert!(
        header_values(&reply.text, "x-seen-authorization").is_empty(),
        "{}",
        reply.text
    );

    // a_picky_service_answers_401_without_the_secret_and_200_with_it (main.rs:459-461).
    let picky = origins::picky_origin("x-emby-token", "the-holders-key").await;
    world.lend(
        "picky",
        serde_json::json!({ "port": picky.port(), "kind": "k", "groups": [NS] }),
    );
    let viewers = "X-Emby-Token: the-viewers-key\r\n";
    assert_eq!(
        ask(bo, "GET", "/lend/picky/Items", viewers).await.status,
        401
    );
    world.secret("picky", "X-Emby-Token", "the-holders-key");
    assert_eq!(
        ask(bo, "GET", "/lend/picky/Items", viewers).await.status,
        200
    );

    // the_service_is_asked_on_its_own_address_and_its_redirect_comes_back_a_path (main.rs:1646-1651); off-origin
    // redirects never a path (1667-1680).
    let guarded = origins::host_origin().await.port();
    world.lend(
        "guarded",
        serde_json::json!({ "port": guarded, "kind": "k", "groups": [NS] }),
    );
    for (path, location) in [
        ("/lend/guarded/go", "/landed?x=1".to_string()),
        (
            "/lend/guarded/away",
            format!("http://localhost:{guarded}//evil.example/cb"),
        ),
        (
            "/lend/guarded/away-back",
            format!("http://localhost:{guarded}/\\evil.example/cb"),
        ),
    ] {
        let reply = ask(bo, "GET", path, "").await;
        assert_eq!(reply.status, 302, "{path}: {}", reply.text);
        assert_eq!(
            header_values(&reply.text, "location"),
            vec![location.as_str()],
            "{path}"
        );
    }

    // a_service_is_told_one_address_for_itself (main.rs:1712-1727).
    let host = format!("{shelf}.localhost:6473");
    let request = format!(
        "GET /lend/shelf/whoami HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{host}\r\n\
         x-forwarded-host: evil.example\r\nX-Forwarded-Proto: https\r\nConnection: close\r\n\r\n"
    );
    assert_eq!(raw_to(bo, request).await.status, 200);
    let head = last(&heads);
    assert!(
        header_values(&head, "x-forwarded-host").is_empty(),
        "{head}"
    );
    assert!(
        header_values(&head, "x-forwarded-proto").is_empty(),
        "{head}"
    );
    let own = format!("localhost:{port}");
    assert_eq!(header_values(&head, "host"), vec![own.as_str()], "{head}");
    assert_eq!(
        header_values(&head, "origin"),
        vec![format!("http://{own}").as_str()],
        "{head}"
    );

    // the_browser_origin_is_told_to_the_service_as_forwarded_headers (oidc.rs:632-645) and
    // a_rooms_address_is_told_http_and_..._authorize (669).
    let (media, media_heads) = origins::head_origin().await;
    world.lend(
        "media",
        serde_json::json!({ "port": media.port(), "kind": "k", "groups": [NS],
            "sign_in_with_svrngs": { "client_id": "svrngs-media", "client_secret": "media-secret_2026.10" } }),
    );
    let label = world.label("media");
    for (host, proto) in [
        (format!("{label}.localhost:6473"), "http"),
        (format!("{label}.svrngs.example"), "https"),
        ("192.168.1.20:7123".to_string(), "http"),
    ] {
        let request = format!(
            "GET /lend/media/whoami HTTP/1.1\r\nHost: {host}\r\nx-forwarded-host: evil.example\r\n\
             X-Forwarded-Proto: https\r\nConnection: close\r\n\r\n"
        );
        assert_eq!(raw_to(bo, request).await.status, 200, "{host}");
        let head = last(&media_heads);
        assert_eq!(
            header_values(&head, "x-forwarded-host"),
            vec![host.as_str()],
            "{head}"
        );
        assert_eq!(
            header_values(&head, "x-forwarded-proto"),
            vec![proto],
            "{head}"
        );
        let own = format!("localhost:{}", media.port());
        assert_eq!(header_values(&head, "host"), vec![own.as_str()], "{head}");
    }

    // A lend shared `--tells-origin` is told the browser's origin with no sign-in; shelf, above, is told none.
    // Plant: the flag ignored.
    let (dev, dev_heads) = origins::head_origin().await;
    world.lend(
        "dev",
        serde_json::json!({ "port": dev.port(), "kind": "k", "groups": [NS], "tells_origin": true }),
    );
    let host = format!("{}.localhost:7876", world.label("dev"));
    let request =
        format!("GET /lend/dev/whoami HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
    assert_eq!(raw_to(bo, request).await.status, 200);
    let head = last(&dev_heads);
    assert_eq!(
        header_values(&head, "x-forwarded-host"),
        vec![host.as_str()],
        "{head}"
    );
    assert_eq!(
        header_values(&head, "x-forwarded-proto"),
        vec!["http"],
        "{head}"
    );

    // a_pass_opens_only_the_lend_it_names_to_the_key_holding_it (main.rs:1153-1172).
    let (holder, endpoint) = (
        world.as_key(19, Alpn::Lend).await,
        world.as_key(10, Alpn::Lend).await,
    );
    let bos = pass(2, 19, &shelf, &[], unix_now() + 3600);
    let reply = ask(holder, "GET", &format!("/lend/{shelf}/whoami"), &bos).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let head = last(&heads);
    assert!(head.starts_with("GET /whoami HTTP/1.1\r\n"), "{head}");
    assert_eq!(
        header_values(&head, "x-svrngs-person"),
        vec!["bo"],
        "{head}"
    );
    assert_eq!(
        header_values(&head, "x-svrngs-key"),
        vec![actor(2)],
        "{head}"
    );
    assert!(header_values(&head, "x-svrngs-pass").is_empty(), "{head}");
    assert_eq!(
        header_values(&head, "authorization"),
        vec![SECRET],
        "{head}"
    );

    // a_link_carries_a_pass_to_the_key_dialling_and_no_further (main.rs:1278-1287).
    let carried = svrngs_core::pass::Pass::sign(
        &signing(2),
        &actor(19),
        (shelf.clone(), vec![]),
        unix_now() + 3600,
    );
    let mut link = carried.link(&actor(10));
    link.sig = svrngs_core::sign_message(&signing(19), &link.message());
    let linked = format!(
        "x-svrngs-pass: {}\r\nx-svrngs-link: {}\r\n",
        carried.encode(),
        link.encode()
    );
    let reply = ask(endpoint, "GET", &format!("/lend/{shelf}/whoami"), &linked).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let head = last(&heads);
    assert_eq!(
        header_values(&head, "x-svrngs-person"),
        vec!["bo"],
        "{head}"
    );
    assert!(header_values(&head, "x-svrngs-link").is_empty(), "{head}");
    assert!(header_values(&head, "x-svrngs-pass").is_empty(), "{head}");

    // an_app_reads_a_lend_bare_and_never_writes_or_upgrades_it (main.rs:1359-1375).
    let picks = world.label("picks");
    for (how, at, pass) in [
        (
            "a phone's pass",
            holder,
            pass(2, 19, &picks, &[&shelf], unix_now() + 3600),
        ),
        (
            "a computer's own pass",
            bo,
            pass(2, 2, &picks, &[&shelf], unix_now() + 3600),
        ),
    ] {
        let path = format!("/lend/{shelf}/whoami");
        let get = ask(at, "GET", &path, &pass).await;
        assert_eq!(get.status, 200, "{how}: {}", get.text);
        assert!(
            header_values(&last(&heads), "authorization").is_empty(),
            "{how}: own secret sent"
        );
        let upgrade = format!("{pass}Upgrade: websocket\r\n");
        let raw = ask(at, "GET", &path, &upgrade).await;
        assert_eq!(raw.status, 200, "{how}: {}", raw.text);
        assert!(
            header_values(&last(&heads), "upgrade").is_empty(),
            "{how}: only that GET"
        );
    }

    // a_pass_s_app_is_told_and_a_client_s_own_stripped (main.rs:1559-1612).
    let forged = format!(
        "{}X-Svrngs-App: forged\r\n",
        pass(2, 19, &picks, &[&shelf], unix_now() + 3600)
    );
    assert_eq!(
        ask(holder, "GET", &format!("/lend/{shelf}/whoami"), &forged)
            .await
            .status,
        200
    );
    let head = last(&heads);
    assert_eq!(
        header_values(&head, "x-svrngs-app"),
        vec![picks.as_str()],
        "{head}"
    );
    assert_eq!(
        header_values(&head, "x-svrngs-person"),
        vec!["bo"],
        "{head}"
    );
    assert_eq!(
        ask(bo, "GET", "/lend/shelf/whoami", "X-Svrngs-App: forged\r\n")
            .await
            .status,
        200
    );
    assert!(header_values(&last(&heads), "x-svrngs-app").is_empty());
    let own = pass(2, 2, &picks, &[&shelf], unix_now() + 300);
    assert_eq!(ask(bo, "GET", "/lend/shelf/whoami", &own).await.status, 200);
    let head = last(&heads);
    assert_eq!(
        header_values(&head, "x-svrngs-app"),
        vec![picks.as_str()],
        "{head}"
    );

    // a_send_is_a_carried_app_s_from_its_person_s_own_computer (main.rs:1837-1844).
    let mut sends = shelf_json.clone();
    sends["sends"] = serde_json::json!(["POST /whoami"]);
    world.lend("shelf", sends);
    let taste = svrngs_core::pass::Label::carried("Taste", NS);
    let own = pass(2, 2, &taste, &[&shelf], unix_now() + 300);
    let sent = ask(bo, "POST", &format!("/lend/{shelf}/whoami"), &own).await;
    assert_eq!(sent.status, 200, "{}", sent.text);
    let head = last(&heads);
    assert!(head.starts_with("POST /whoami HTTP/1.1\r\n"), "{head}");
    assert!(
        header_values(&head, "authorization").is_empty(),
        "as no one: {head}"
    );
    world.lend("shelf", shelf_json);

    // a_readers_key_goes_in_its_own_header_only_on_another_app_s_read (main.rs:1428-1442) and
    // the_readers_secret_goes_only_to_another_app_s_get (1477-1519).
    const KEY: &str = "immich-api-key-for-apps";
    const READERS: &str = r#"MediaBrowser Token="the-group""#;
    let readers = lend::readers_dir(world.dir.path(), &LendName::parse("shelf").unwrap());
    declared::write_declared_in(&readers, "x-api-key", KEY).unwrap();
    declared::write_declared_in(&readers, "authorization", READERS).unwrap();
    for (why, app, method, sent, key) in [
        ("another app's GET", &picks, "GET", READERS, true),
        ("another app's HEAD", &picks, "HEAD", READERS, true),
        ("the lend's own page", &shelf, "GET", SECRET, false),
        ("the lend's own page's POST", &shelf, "POST", SECRET, false),
    ] {
        // Another app's page sends its own key, which never reaches the service.
        let page_s_own = if key {
            "x-api-key: the-page-s-own\r\n"
        } else {
            ""
        };
        let headers = format!(
            "{}{page_s_own}",
            pass(2, 19, app, &[&shelf], unix_now() + 3600)
        );
        let reply = ask(holder, method, &format!("/lend/{shelf}/whoami"), &headers).await;
        assert_eq!(reply.status, 200, "{why}: {}", reply.text);
        let head = last(&heads);
        assert_eq!(header_values(&head, "authorization"), vec![sent], "{why}");
        let want: Vec<&str> = if key { vec![KEY] } else { vec![] };
        assert_eq!(header_values(&head, "x-api-key"), want, "{why}: {head}");
        assert!(!head.contains("the-page-s-own"), "{why}: {head}");
    }
    for (why, method) in [("a member's GET", "GET"), ("a member's own POST", "POST")] {
        let member = ask(bo, method, "/lend/shelf/whoami", "").await;
        assert_eq!(member.status, 200, "{why}: {}", member.text);
        assert_eq!(
            header_values(&last(&heads), "authorization"),
            vec![SECRET],
            "{why}"
        );
    }

    // sam_opens_kims_jellyfin_as_kims_guest (guests.rs:109-127), and Sam's open told no group's page
    // (guests.rs:316-319).
    world.visit(&["shelf"]);
    let sams_holder = world.as_key(11, Alpn::Lend).await;
    let sams = pass(SAM, 11, &shelf, &[], unix_now() + 3600);
    let opened = ask(sams_holder, "GET", &format!("/lend/{shelf}/whoami"), &sams).await;
    assert_eq!(opened.status, 200, "{}", opened.text);
    let head = last(&heads);
    let sam = actor(SAM);
    assert_eq!(
        header_values(&head, "x-svrngs-person"),
        ["Sam (ada's guest)"],
        "{head}"
    );
    assert_eq!(
        header_values(&head, "x-svrngs-key"),
        [sam.as_str()],
        "{head}"
    );
    assert_eq!(
        header_values(&head, "x-svrngs-device"),
        [sam.as_str()],
        "{head}"
    );
    let user = format!("Sam-{}.guest", &sam[..16]);
    assert_eq!(
        header_values(&head, "x-svrngs-user"),
        [user.as_str()],
        "{head}"
    );
    assert!(
        !head.contains(&actor(1)),
        "ada's key reached the service: {head}"
    );
    let pages = header_values(&head, "x-svrngs-pages").join(" ");
    assert!(
        !pages.contains(NS),
        "Sam's open was told the group's page: {pages}"
    );
    world.a.net().close().await;
}

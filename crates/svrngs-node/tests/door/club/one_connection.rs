// SPDX-License-Identifier: AGPL-3.0-or-later
//! One held QUIC connection, several requests on it (LENDING_CLUB_FIRST_PROOF,
//! C3: "no new request for that enrollment is admitted, on an existing
//! connection or a fresh one"). A [`bridge_as`] port dials afresh for each
//! TCP connection made to it (`node/tests_support.rs` `splice`), so nothing
//! sent through one is on a connection already held. [`Held`] dials once
//! and opens a stream of that connection for each request, as the door
//! serves them: one bi-stream, one HTTP/1 connection (`iroh.rs`
//! `serve_stream`).
//!
//! [`Held::one`] says it was one connection from iroh's own count of the
//! connections its endpoint opened, not from the helper's bookkeeping, so a
//! helper that dials again for a later request fails it.
//!
//! [`bridge_as`]: super::super::common::bridge_as

use std::time::Duration;

use iroh::endpoint::{Builder as EndpointBuilder, Connection, Endpoint, RecvStream, SendStream};
use svrngs_node::guest::ring_crypto_provider;
use svrngs_node::iroh::{EndpointAddr, SecretKey};
use svrngs_node::node::Node;

use super::super::common::loopback_sockets;
use super::super::{ask, origins, pass, signing, unix_now, Reply, World, NS};

/// A connection dialed once to a computer, kept for every request a test
/// sends on it.
pub(crate) struct Held {
    endpoint: Endpoint,
    conn: Connection,
    /// The connection each request was sent on, in order.
    sent_on: Vec<usize>,
}

/// A request's stream on the held connection, its answer still to read.
pub(crate) struct Asked {
    /// Kept open until the answer is read: the door's half-close is the
    /// answer's end, not the asker's.
    _send: SendStream,
    pub(crate) recv: RecvStream,
}

#[allow(
    dead_code,
    reason = "the scene (club-scene) reads an answer as it streams; this file's test reads each whole"
)]
impl Held {
    /// Dial `to` as `key` on `alpn`, once.
    pub(crate) async fn dial(key: u8, to: &Node, alpn: svrngs_core::alpn::Alpn) -> Self {
        let endpoint = EndpointBuilder::empty()
            .crypto_provider(ring_crypto_provider())
            .secret_key(SecretKey::from_bytes(&signing(key).to_bytes()))
            .bind()
            .await
            .unwrap();
        let mut target = EndpointAddr::new(to.endpoint().id());
        for sock in loopback_sockets(to.endpoint()) {
            target = target.with_ip_addr(sock);
        }
        let conn = endpoint
            .connect(target, alpn.bytes())
            .await
            .expect("the computer answers a dial");
        Held {
            endpoint,
            conn,
            sent_on: Vec::new(),
        }
    }

    /// `request`, raw, on a new stream of the held connection.
    pub(crate) async fn send(&mut self, request: &[u8]) -> Asked {
        let (mut send, recv) = self
            .conn
            .open_bi()
            .await
            .expect("the held connection is open");
        send.write_all(request).await.unwrap();
        self.sent_on.push(self.conn.stable_id());
        Asked { _send: send, recv }
    }

    /// `method` of `path` with `headers` and no body, its whole answer read
    /// and scanned as every reply here is ([`Reply::of`]).
    pub(crate) async fn ask(&mut self, method: &str, path: &str, headers: &str) -> Reply {
        let body = if method == "GET" || method == "HEAD" {
            ""
        } else {
            "Content-Length: 0\r\n"
        };
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: local\r\n{headers}{body}Connection: close\r\n\r\n"
        );
        let mut asked = self.send(request.as_bytes()).await;
        let reply = tokio::time::timeout(Duration::from_secs(30), asked.recv.read_to_end(1 << 20))
            .await
            .expect("the door answers")
            .expect("the answer's stream ends cleanly");
        Reply::of(reply)
    }

    /// Every request so far went on the one connection this dialed, and
    /// there were at least two.
    pub(crate) fn one(&self) {
        assert!(
            self.sent_on.len() >= 2,
            "one request is no test of a held connection"
        );
        assert_eq!(
            self.endpoint.metrics().socket.num_conns_opened.get(),
            1,
            "the asker's endpoint opened more than the one connection"
        );
        assert!(
            self.sent_on.iter().all(|id| *id == self.conn.stable_id()),
            "a request went on another connection: {:?}, held {}",
            self.sent_on,
            self.conn.stable_id()
        );
        assert!(
            self.conn.close_reason().is_none(),
            "the held connection closed: {:?}",
            self.conn.close_reason()
        );
    }
}

/// A pass holder asks a lend twice on one held connection, and both are
/// answered; the lender's computer accepted one connection for the two,
/// where a bridge's port accepts one a request.
#[tokio::test]
async fn two_requests_share_one_held_connection() {
    use svrngs_core::alpn::Alpn;
    let world = World::new(|_| {}).await;
    let (origin, heads) = origins::head_origin().await;
    world.lend(
        "shelf",
        serde_json::json!({ "port": origin.port(), "kind": "k", "limit": 3, "refused": [], "groups": [NS] }),
    );
    let shelf = world.label("shelf");
    let bos = pass(2, 19, &shelf, &[], unix_now() + 3600);
    let accepted = || world.a.endpoint().metrics().socket.num_conns_opened.get();

    let before = accepted();
    let mut held = Held::dial(19, &world.a, Alpn::Lend).await;
    for n in 0..2 {
        let reply = held.ask("GET", &format!("/lend/{shelf}/x"), &bos).await;
        assert_eq!(reply.status, 200, "request {n}: {}", reply.text);
    }
    assert_eq!(
        heads.lock().unwrap().len(),
        2,
        "the service was asked each time"
    );
    held.one();
    assert_eq!(
        accepted() - before,
        1,
        "the lender accepted more than one connection"
    );

    // Control: two requests through a bridge's port are two connections.
    let before = accepted();
    let bridge = world.as_key(19, Alpn::Lend).await;
    for n in 0..2 {
        let reply = ask(bridge, "GET", &format!("/lend/{shelf}/x"), &bos).await;
        assert_eq!(reply.status, 200, "bridged request {n}: {}", reply.text);
    }
    assert_eq!(
        accepted() - before,
        2,
        "a bridge's port dials once a request"
    );
    world.a.net().close().await;
}

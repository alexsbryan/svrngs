//! The command's verbs on the wire (docs/CHECKS.md, harness 3; the
//! ledger's unit 7): each claim whose decision is a verb's, its function
//! called in this process, as `made::new_group` asks the node, on computers met on one
//! [`Wire`]: no endpoint, no relay, no socket. What stays on a real one is
//! each source file's seam: a process asked while it runs, a relay, a
//! listener (docs/seams.tsv names where each claim went).

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

mod home;
mod join;
mod leave;
mod meet;
mod new;
mod open;
mod remove;
mod share;

use std::net::SocketAddr;

use axum::http::StatusCode;
use std::num::NonZeroU16;
use svrngs::cli;
use svrngs::group::{self, Name};
use svrngs_node::door::bound::{Bound, Unsent};
use svrngs_node::iroh::RelayConfig;
use svrngs_node::lend::Raw;
use svrngs_node::node::{Node, Wire};
use svrngs_node::uid::{Answering, Unread};

/// What a test's `Here` reads of a port to approve.
pub type Answered = Result<Answering, Unread>;
/// What a test's `Here` checks of a lend's port.
pub type Checked = Result<Bound, Unsent>;
use svrngs_node::SigningKey;

#[path = "../common/made.rs"]
mod made;

/// svrngs-node's tests' shared helpers: `heard`, a test's own trace.
#[path = "../../../svrngs-node/tests/common/mod.rs"]
#[allow(dead_code)]
mod node_common;
#[path = "../../../svrngs-node/tests/common/timing.rs"]
mod timing;

/// One person's computer on a [`Wire`]: its node, its key and its data dir.
pub struct Computer {
    pub node: Node,
    pub key: SigningKey,
    pub dir: tempfile::TempDir,
}

/// The computer `seed` signs as, on `wire`, its groups' seeds kept as the
/// command keeps them.
pub async fn computer(wire: &Wire, seed: u8) -> Computer {
    let dir = tempfile::tempdir().unwrap();
    let key = SigningKey::from_bytes(&[seed; 32]);
    let node = Node::on_wire(
        wire,
        dir.path().to_path_buf(),
        key.clone(),
        group::seed_text,
    )
    .await
    .expect("a node starts on the wire");
    Computer { node, key, dir }
}

/// What the command is given when no relay is named: none, here.
pub fn no_relay() -> RelayConfig {
    RelayConfig {
        relay_urls: Vec::new(),
        n0_services: false,
        loopback_only: false,
    }
}

pub fn name(s: &str) -> Name {
    Name::parse(s).unwrap()
}

/// `method` of `path` asked of `node`'s record API, as the command asks svrngs
/// running here (cli.rs `Here::asked`): as you, on a connection svrngs
/// proved itself on first (svrngs-node's `as_you`), the caller on
/// loopback, the routes asked by `oneshot`. The status and the body.
pub async fn ask(
    node: &Node,
    method: &str,
    path: &str,
    body: &serde_json::Value,
) -> (StatusCode, String) {
    let req = axum::http::Request::builder()
        .method(method)
        .uri(path)
        .header("host", node.api_addr().to_string())
        .header("content-type", "application/json");
    let req = req.body(axum::body::Body::from(body.to_string())).unwrap();
    let ends = (SocketAddr::from(([127, 0, 0, 1], 50_000)), node.api_addr());
    let answer = svrngs_node::node::as_you(&node.api_routes(), &node.token(), req, ends).await;
    let status = answer.status();
    let body = axum::body::to_bytes(answer.into_body(), usize::MAX).await;
    (status, String::from_utf8(body.unwrap().to_vec()).unwrap())
}

/// svrngs running over `0`'s data dir as the command reaches it
/// (cli.rs `Here`): each ask answered by its node's routes, as [`ask`]
/// asks them, the API's socket aside; every port said to listen, and
/// nobody at the terminal.
pub struct Running<'a>(pub &'a Computer);

impl cli::Here for Running<'_> {
    fn root(&self) -> &std::path::Path {
        self.0.dir.path()
    }
    async fn asked(&self, route: &str, body: Option<String>) -> cli::Answered {
        let method = if body.is_some() { "POST" } else { "GET" };
        let body = body.map_or(serde_json::Value::Null, |b| {
            serde_json::from_str(&b).unwrap()
        });
        let (status, text) = ask(&self.0.node, method, route, &body).await;
        Ok((status.as_u16(), text))
    }
    /// What answers on every port is the wire's test socket, as svrngs-node's
    /// on-wire computers read it (`node::answering`): a test of a lend says
    /// what its service is.
    fn answering(&self, _: Raw, _: NonZeroU16, _: Option<u32>) -> Answered {
        Ok(svrngs_node::node::answering())
    }
    /// This computer's own check of a lend's port, as the command's.
    async fn bound(&self, lend: &svrngs_node::lend::Lend) -> Checked {
        svrngs_node::door::bound::here(self.root(), lend).await
    }
    /// Nobody types.
    fn prompt(&self, _: &svrngs_node::lend::LendName, _: &str, _: bool) -> cli::Prompted {
        Ok(None)
    }
    /// No browser opens here: what would be opened is shown.
    fn browse(&self, _: &std::ffi::OsStr) -> bool {
        false
    }
}

// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai sovereign/crates/sovereign-daemon/src/routes_rail_live.rs@e1a43bcd2
//! The ring rail's live lane: delivery, not record, for presence the durable lane can't serve (ring-apps-shelf.md
//! §gossip). The payload is opaque text.

use crate::iroh::{Contact, Fetch};

// svrngs: `LIVE_PAYLOAD_MAX_BYTES` is rail.rs's, the same number, so the
// lane has one cap (ARCH §10.6); the push door that reads it is there.

/// How long one peer has to take a live payload: short, since a late cursor is worth nothing and the page makes this
/// request every 100 ms.
const LIVE_PUSH_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(2);

/// Moved to `sovereign_peer_wire` (pb-rails-parity): cw-rails' `/internal/ring/live` reads the same body. (svrngs:
/// forked whole, crate::peer_wire.)
use crate::peer_wire::LiveEnvelope;

/// One peer to offer a payload to: its key's hex, its name, and the contact the transport dials. (svrngs: upstream read
/// each from a mesh `MemberRecord`.)
#[derive(Debug, Clone)]
pub struct LivePeer {
    pub node: String,
    pub name: Option<String>,
    pub contact: Contact,
}

/// What happened when one peer was offered a payload.
#[derive(Debug, serde::Serialize)]
pub struct PeerDelivery {
    pub node: String,
    pub name: Option<String>,
    pub delivered: bool,
    /// Why not, in the words of whatever refused. Present iff `delivered` is false, so the page shows a half-up lane
    /// rather than trusting a 200.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// POSTs `bytes` to each peer's `/internal/ring/live` concurrently; direct fan-out, not gossip, since every pair
/// already holds a connection (§gossip).
pub async fn push_ephemeral(
    transport: &dyn Fetch,
    peers: Vec<LivePeer>,
    namespace: &str,
    payload: &str,
) -> Vec<PeerDelivery> {
    let envelope = serde_json::to_string(&LiveEnvelope {
        namespace: namespace.to_string(),
        payload: payload.to_string(),
    })
    .expect("a struct of two Strings always serializes");
    let offers = peers
        .into_iter()
        .map(|peer| offer_peer(transport, &envelope, peer));
    n0_future::join_all(offers).await
}

/// Offer `envelope` to one peer, which has [`LIVE_PUSH_TIMEOUT`] to take it.
async fn offer_peer(transport: &dyn Fetch, envelope: &str, peer: LivePeer) -> PeerDelivery {
    let offer = crate::iroh::posted("/internal/ring/live", envelope.to_string());
    let taken =
        tokio::time::timeout(LIVE_PUSH_TIMEOUT, transport.fetch(&peer.contact, offer)).await;
    let error = match taken {
        Ok(Ok(a)) if a.status().is_success() => None,
        Ok(Ok(a)) => Some(a.status().to_string()),
        Ok(Err(e)) => Some(e.to_string()),
        Err(_) => Some(format!("not taken within {LIVE_PUSH_TIMEOUT:?}")),
    };
    if let Some(error) = &error {
        tracing::debug!(node = peer.node, error, "rail live: peer not reached");
    }
    PeerDelivery {
        node: peer.node,
        name: peer.name,
        delivered: error.is_none(),
        error,
    }
}

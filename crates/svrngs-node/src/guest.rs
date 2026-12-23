// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai mesh-reach/src/guest.rs@e1a43bcd2
//! The guest dialer: how a non-member reaches a lender's mesh over iroh, holding a dial string and bearer, never a
//! membership (phase-b-29 Q5).

use std::net::SocketAddr;
use std::sync::Arc;

use iroh::endpoint::presets;
use iroh::endpoint::Builder as EndpointBuilder;
use iroh::{Endpoint, RelayUrl, SecretKey};

use crate::relay::{self, DotlessLookup};

#[cfg(test)]
mod tests;

/// The rustls provider iroh's `Builder::empty()` needs to bind: aws-lc-rs, hybrid X25519MLKEM768 first, classical
/// groups after; elsewhere stays ring.
pub fn crypto_provider() -> Arc<rustls::crypto::CryptoProvider> {
    use rustls::crypto::aws_lc_rs::{default_provider, kx_group};
    let mut provider = default_provider();
    provider.kx_groups = vec![
        kx_group::X25519MLKEM768,
        kx_group::X25519,
        kx_group::SECP256R1,
        kx_group::SECP384R1,
    ];
    Arc::new(provider)
}

/// How an endpoint reaches the wider network, the sovereignty knob (enterprise-hardening H1); one struct so new options
/// change no signatures.
#[derive(Debug, Clone)]
pub struct RelayConfig {
    /// Custom relay URLs. Empty means the posture's default: n0's public relays under `n0_services`, else no relay,
    /// direct addresses only.
    pub relay_urls: Vec<String>,
    /// n0's DNS/pkarr lookup, and n0's relays if `relay_urls` is empty. `false` drops both; n0's relays stay a node's
    /// emergency tier behind ours.
    pub n0_services: bool,
    /// Listen on 127.0.0.1 alone, offering no other address, so test nodes sharing a computer aren't moved to an
    /// address guessed home (REVIEW_FINDINGS #33).
    pub loopback_only: bool,
}

impl RelayConfig {
    /// The relays an endpoint is built with: the build's, where this computer meets every group beside its own, as
    /// [`relayed_endpoint_builder`] chooses.
    pub fn build(&self) -> Vec<svrngs_core::relay::Url> {
        let map = self.relay_mode().relay_map();
        map.urls::<Vec<RelayUrl>>()
            .into_iter()
            .map(Into::into)
            .collect()
    }

    /// The relays named, else n0's with `n0_services`, else none: the one
    /// choice both [`Self::build`] and the endpoint read.
    fn relay_mode(&self) -> iroh::RelayMode {
        match parse_relay_mode(&self.relay_urls) {
            Some(mode) => mode,
            // n0_services with no custom relays: n0's default relays, dotless so the advertised relay is one WebKit
            // reaches (crate::relay, u4-9).
            None if self.n0_services => iroh::RelayMode::Custom(relay::n0_relays()),
            // Sovereign mode, no custom relay: relays disabled, peers reached by gossiped direct addrs only; explicit
            // though Minimal has none, so intent is clear.
            None => iroh::RelayMode::Disabled,
        }
    }
}

/// The one iroh endpoint constructor: `presets::N0` with n0_services, else `presets::Minimal`; `relay_urls` override;
/// always honours `HTTP(S)_PROXY`.
pub async fn build_relayed_endpoint(
    secret_key: SecretKey,
    alpns: Vec<Vec<u8>>,
    cfg: &RelayConfig,
) -> Result<Endpoint, String> {
    build_relayed_endpoint_with(secret_key, alpns, cfg, None, None).await
}

/// [`build_relayed_endpoint`] with the node's custom transport and path timing: the WebRTC wire a page's offer is
/// answered over (webrtc-node).
pub async fn build_relayed_endpoint_with(
    secret_key: SecretKey,
    alpns: Vec<Vec<u8>>,
    cfg: &RelayConfig,
    wire: Option<Arc<dyn iroh::endpoint::transports::CustomTransport>>,
    paths: Option<iroh::endpoint::QuicTransportConfig>,
) -> Result<Endpoint, String> {
    let mut builder = relayed_endpoint_builder(secret_key, alpns, cfg)?;
    if let Some(wire) = wire {
        builder = builder.add_custom_transport(wire);
    }
    if let Some(paths) = paths {
        builder = builder.transport_config(paths);
    }
    builder
        .bind()
        .await
        .map_err(|e| format!("iroh endpoint bind failed: {e}"))
}

/// The shared builder behind [`build_relayed_endpoint`] — preset/relay/proxy
/// policy lives exactly once.
fn relayed_endpoint_builder(
    secret_key: SecretKey,
    alpns: Vec<Vec<u8>>,
    cfg: &RelayConfig,
) -> Result<EndpointBuilder, String> {
    let preset_builder = if cfg.n0_services {
        // svrngs: the two lookups `presets::N0` adds, with answers read dotless (crate::relay, u4-9; iroh-1.0.2
        // endpoint/presets.rs:116-136).
        EndpointBuilder::new(presets::N0)
            .clear_address_lookup()
            .address_lookup(iroh::address_lookup::PkarrPublisher::n0_dns())
            .address_lookup(DotlessLookup(
                iroh::address_lookup::DnsAddressLookup::n0_dns(),
            ))
    } else {
        // Minimal = crypto only: no n0 DNS, and n0's relays only where named,
        // as a node's emergency tier names them (crate::tiers).
        EndpointBuilder::new(presets::Minimal)
    };
    let mut builder = preset_builder
        .crypto_provider(crypto_provider())
        .secret_key(secret_key)
        .alpns(alpns)
        // Honor corporate HTTP(S) proxies on the relay dial. No-op when
        // the env vars are unset, so it's safe on every deployment.
        .proxy_from_env();
    // Glassbox the egress posture: which relays this node uses, from the log,
    // not by inference. (svrngs: upstream's proxy reading went, arch-peer.)
    tracing::info!(target: "transport", n0_services = cfg.n0_services, loopback_only = cfg.loopback_only, relays = ?cfg.relay_urls,
        "iroh egress posture (no relay named is n0's with n0_services, none without it; n0_services=false: no n0 lookup, n0's relays only where named, as a node's emergency tier)");
    builder = builder.relay_mode(cfg.relay_mode());
    if cfg.loopback_only {
        builder = builder
            .clear_ip_transports()
            .bind_addr(SocketAddr::from(([127, 0, 0, 1], 0)))
            .map_err(|e| format!("iroh loopback address refused: {e}"))?;
    }
    Ok(builder)
}

/// Relay URL strings to a custom [`RelayMode`]; `None` keeps the preset. Unparseable entries are logged and skipped so
/// a typo never takes a node offline.
fn parse_relay_mode(relay_urls: &[String]) -> Option<iroh::RelayMode> {
    if relay_urls.is_empty() {
        return None;
    }
    let parsed: Vec<RelayUrl> = relay_urls
        .iter()
        .filter_map(|u| {
            let parsed = relay::parse(u).inspect_err(|e| {
                tracing::warn!(
                    target: "transport",
                    url = %u,
                    error = %e,
                    "iroh: ignoring unparseable relay_url — falling back to remaining/default relays"
                );
            });
            parsed.ok()
        })
        .collect();
    if parsed.is_empty() {
        tracing::warn!(
            target: "transport",
            "iroh: all configured relay_urls were unparseable — using default relays"
        );
        return None;
    }
    Some(iroh::RelayMode::custom(parsed))
}

// SPDX-License-Identifier: AGPL-3.0-or-later
//! `svrngs relay` (DESIGN §3): iroh-relay 1.6.0 at a name with Let's Encrypt, plain HTTP at an address; only group
//! members and their workers, or all.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use iroh_relay::defaults::{
    DEFAULT_HTTPS_PORT, DEFAULT_HTTP_PORT, DEFAULT_METRICS_PORT, DEFAULT_RELAY_QUIC_PORT,
};
use iroh_relay::server::{
    Access, AccessControl, AcmeConfig, CertConfig, ClientRateLimit, ClientRequest, QuicConfig,
    RelayConfig, Server, ServerConfig, TlsConfig,
};
use svrngs_node::pass::{presented, Pass};
use svrngs_node::{authority::resolve, door::as_guest};
use svrngs_node::{namespaces_in, Person, RailError, RingRail, SigningKey};
use tokio::task::JoinError;

use crate::cli::{Refusal, Refused, Unjudged};
use crate::identity;

/// An `--open` relay's per-computer rate, bytes a second (~1 Mbit/s), measured: an AI answer passes whole; a film is
/// held once the burst is spent.
pub const SHARE_RATE: NonZeroU32 = NonZeroU32::new(125_000).unwrap();

/// The most one may send before [`SHARE_RATE`] holds it: 8 MiB, a whole first open. The door's number, so the door
/// refuses what this burst won't carry.
pub const SHARE_BURST: NonZeroU32 = NonZeroU32::new(svrngs_node::door::OVER_SHARE).unwrap();

/// `svrngs relay`'s log with no `RUST_LOG`: warnings only, so a capped journal keeps faults, never debug keys and
/// addresses (RELAY_COMMONS design 3).
pub const FILTER: &str = "relay=warn,iroh_relay=warn";

/// What `svrngs relay` was asked.
#[derive(Debug, PartialEq, Eq)]
pub struct Relay {
    pub at: At,
    /// `--open`: everyone, each held to the share, [`SHARE_RATE`] with a
    /// [`SHARE_BURST`].
    pub open: bool,
}

/// Where it is reached.
#[derive(Debug, PartialEq, Eq)]
pub enum At {
    /// `https://<name>/`, its certificate from Let's Encrypt, from its
    /// staging service with `--staging`.
    Name { name: String, staging: bool },
    /// Plain HTTP at an address, no certificate: for tests and unlisted `--at` on an offline LAN. Still iroh's
    /// end-to-end QUIC; admission the same.
    Here(SocketAddr),
}

/// `raw` as the name a relay is reached at, lower case; an address is
/// refused, saying why.
pub fn name(raw: &str) -> Result<String, String> {
    if raw.trim_matches(['[', ']']).parse::<IpAddr>().is_ok() {
        return Err(format!("`{raw}` is an address, and a relay's certificate is for a name: give it a name that leads to this computer"));
    }
    let label = |l: &str| !l.is_empty() && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    (raw.contains('.') && raw.split('.').all(label))
        .then(|| raw.to_ascii_lowercase())
        .ok_or_else(|| {
            format!("`{raw}` is not a name a relay is reached at, as relay.example.org is")
        })
}

/// Who the relay lets through: everyone, or those standing in a group held under the data dir, plus a key a pass and
/// its holder's link name (self-host).
#[derive(Debug)]
struct Admits(Option<(PathBuf, Arc<SigningKey>)>);

impl AccessControl for Admits {
    async fn on_connect(&self, request: &ClientRequest) -> Access {
        let key = hex::encode(request.endpoint_id().as_bytes());
        let Some((root, signer)) = self.0.clone() else {
            tracing::debug!(target: "relay", key, "relay: admitted — the relay is open");
            return Access::Allow;
        };
        // A lend's worker dials from a key in no group: admitted by its person's pass and the holder's link naming it,
        // as the door would; empty tokens refused.
        let held = match request.auth_token().map(|token| pass_holds(&key, &token)) {
            Some(None) => return Access::Deny { reason: None },
            held => held.flatten(),
        };
        let person = held.as_ref().map(|(pass, _)| pass.person.clone());
        let asked = person.clone().unwrap_or_else(|| key.clone());
        // The record is read from disk, off the relay's own tasks.
        let stands = tokio::task::spawn_blocking(move || {
            let rail = RingRail::new(root, signer);
            match rail.standing_anywhere(&asked) {
                Some((group, member)) => Some((group, member.person, None)),
                None => held.and_then(|(pass, now)| guest(&rail, &pass, now)),
            }
        });
        verdict(&key, person.as_deref(), stands.await)
    }
}

/// The pass `key` acts by via `token`, and when judged: read and judged as the door judges the pair ([`resolve`]).
/// `None` for any other token, traced.
fn pass_holds(key: &str, token: &str) -> Option<(Pass, i64)> {
    let (read, clock) = (presented(token), svrngs_node::door::unix_now());
    // Nothing to judge, the trace saying which: no pass and link that
    // read, or no clock to judge them on.
    let (Some((pass, link)), Some(now)) = (&read, clock) else {
        tracing::debug!(target: "relay", key, token_reads = read.is_some(), clock_reads = clock.is_some(), "relay: refused — the token is not a pass, nor a pass and its link, that reads, or this computer's clock cannot be read");
        return None;
    };
    // The lend asked is the pass's own app: a relay opens no lend, and a pair the door takes for any lend the pass
    // names it takes for its app.
    if let Err(why) = resolve(pass, link.as_ref(), key, &pass.app, now, || ()) {
        tracing::debug!(target: "relay", key, person = %pass.person, ?why, "relay: refused — a pass that does not admit this dialer");
        return None;
    }
    Some((pass.clone(), now))
}

/// The guest `pass`'s person is by a visit held here, as the lend's door would let them in at `now` (door.rs
/// `as_guest`); a relay holds no declaration.
fn guest(rail: &RingRail, pass: &Pass, now: i64) -> Option<(String, Person, Option<Person>)> {
    let guest = as_guest(rail, &pass.person, (&pass.app, None), now)?;
    let (group, host, guest) = guest.ok()?;
    Some((group, guest, Some(host)))
}

/// Whether `key` is let through by where it, or a pass's person, stands or visits. A panicked or cancelled read refuses
/// as that, not as no group (#129).
fn verdict(
    key: &str,
    person: Option<&str>,
    read: Result<Option<(String, Person, Option<Person>)>, JoinError>,
) -> Access {
    match (read, person) {
        (Ok(Some((group, name, _))), None) => {
            tracing::debug!(target: "relay", key, group, person = %name, "relay: admitted — the key stands in a group held here");
            return Access::Allow;
        }
        (Ok(Some((group, name, host))), Some(person)) => {
            tracing::debug!(target: "relay", key, person, group, %name, ?host, "relay: admitted — a key acting for a pass's person, who stands in a group held here, or, with a host, is their guest there by a visit that opens the pass's lend");
            return Access::Allow;
        }
        (Ok(None), None) => {
            tracing::debug!(target: "relay", key, "relay: refused — the key stands in no group held here")
        }
        (Ok(None), Some(person)) => {
            tracing::debug!(target: "relay", key, person, "relay: refused — the person a pass names stands in no group held here, nor is a guest there whom the lend's door would let in")
        }
        (Err(e), _) => {
            tracing::warn!(target: "relay", key, error = %e, "relay: refused — the record could not be read")
        }
    }
    Access::Deny { reason: None }
}

/// The relay `relay` asks for over `root` until shut down. Refused when this computer is in no group, and when groups
/// can't be read, said so (#128).
pub async fn spawn(relay: &Relay, root: &Path) -> Result<Server, Refusal> {
    let unread = |e: RailError| {
        tracing::debug!(target: "relay", root = %root.display(), error = %e, "relay: refused — the groups this computer holds cannot be read");
        Unjudged::GroupsUnread(e.to_string())
    };
    let admits = if relay.open {
        Admits(None)
    } else if namespaces_in(root).map_err(unread)?.is_empty() {
        tracing::debug!(target: "relay", root = %root.display(), "relay: refused — this computer holds no group");
        return Err(Refused::RelayForNobody.into());
    } else {
        let key = identity::load_or_generate_node_key(root)?;
        Admits(Some((root.to_path_buf(), Arc::new(key))))
    };
    let any = |port| SocketAddr::from((Ipv6Addr::UNSPECIFIED, port));
    let (http, tls, quic, metrics) = match &relay.at {
        At::Here(addr) => {
            tracing::debug!(target: "relay", %addr, "relay: plain HTTP at the address given, with no certificate");
            (*addr, None, None, None)
        }
        At::Name { name, staging } => {
            tracing::debug!(target: "relay", name, staging, "relay: HTTPS at the name, its certificate Let's Encrypt's");
            let ring = Arc::new(rustls::crypto::ring::default_provider());
            let builder = rustls::ServerConfig::builder_with_provider(ring)
                .with_safe_default_protocol_versions()
                .expect("ring's protocols")
                .with_no_client_auth();
            let acme = AcmeConfig::letsencrypt(!staging)
                .domains(vec![name.clone()])
                .cache_path(root.join("relay"));
            let cert = CertConfig::LetsEncrypt {
                acme_config: acme,
                server_config_builder: builder,
            };
            // Metrics on loopback, for the box alone; two `--at` relays on one computer (tests, a local network) would
            // collide on that one port.
            let metrics = SocketAddr::from((Ipv4Addr::LOCALHOST, DEFAULT_METRICS_PORT));
            (
                any(DEFAULT_HTTP_PORT),
                Some(TlsConfig::new(any(DEFAULT_HTTPS_PORT), cert)),
                Some(QuicConfig::new(any(DEFAULT_RELAY_QUIC_PORT))),
                Some(metrics),
            )
        }
    };
    let mut config = RelayConfig::new(http);
    config.tls = tls;
    if relay.open {
        let mut share = ClientRateLimit::new(SHARE_RATE);
        share.max_burst_bytes = Some(SHARE_BURST);
        config.limits.client_rx = Some(share);
    }
    tracing::debug!(target: "relay", ?relay, ?admits, "relay: starting");
    config.access = Arc::new(admits);
    let mut server = ServerConfig::default();
    server.relay = Some(config);
    server.quic = quic;
    server.metrics_addr = metrics;
    Server::spawn(server).await.map_err(|e| {
        tracing::debug!(target: "relay", error = %e, "relay: refused — it did not start");
        Unjudged::RelayStart(e.to_string()).into()
    })
}

/// `svrngs relay`: start it, say so, and run until Ctrl-C.
pub async fn run(relay: Relay, root: &Path) -> Result<(), Refusal> {
    let mut server = spawn(&relay, root).await?;
    let at = match &relay.at {
        At::Name { name, .. } => format!("https://{name}/"),
        At::Here(_) => format!("http://{}/", server.http_addr().expect("it serves HTTP")),
    };
    let whom = if relay.open {
        format!(
            "every computer and phone that reaches it, each held to {} Mbit/s, in {} MiB bursts",
            SHARE_RATE.get() * 8 / 1_000_000,
            SHARE_BURST.get() / (1024 * 1024)
        )
    } else {
        "the computers and phones of the groups this computer is in".to_string()
    };
    println!("Relaying at {at} for {whom}. Leave this running.");
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        ended = server.join() => tracing::debug!(target: "relay", ?ended, "relay: it stopped"),
    }
    if let Err(e) = server.shutdown().await {
        tracing::debug!(target: "relay", error = %e, "relay: it did not stop cleanly");
    }
    Ok(())
}

#[cfg(test)]
#[path = "relay_tests.rs"]
mod tests;

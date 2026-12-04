//! Which key exchange group two endpoints settle on: two in one process on
//! 127.0.0.1, no relay and no lookup, each built with the provider named, and
//! the group read off each end's connection (`svrngs_node::dial::kx_group`).
//! An upgraded endpoint is the product's (`guest::crypto_provider`); one not
//! yet upgraded is ring's, as every endpoint was; the page's is svrngs-kx's.
//! The plant is the end that takes only the hybrid: it refuses a ring end,
//! so a handshake that names the hybrid did not fall back unseen.

mod common;
#[path = "common/timing.rs"]
mod timing;
use common::loopback_sockets;

use std::sync::Arc;

use iroh::endpoint::Builder as EndpointBuilder;
use rustls::crypto::{aws_lc_rs, CryptoProvider};
use rustls::NamedGroup;
use svrngs_node::dial::kx_group;
use svrngs_node::guest::{build_relayed_endpoint, crypto_provider, RelayConfig};
use svrngs_node::iroh::{
    Admit, Contact, Endpoint, EndpointAddr, Fetch, IrohTransport, SecretKey, ALPN,
};

const HYBRID: Result<[NamedGroup; 2], String> = Ok([NamedGroup::X25519MLKEM768; 2]);
const CLASSICAL: Result<[NamedGroup; 2], String> = Ok([NamedGroup::X25519; 2]);

/// An endpoint not yet upgraded: ring's groups, with no hybrid.
fn ring() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// An end that takes the hybrid and nothing else.
fn only_hybrid() -> Arc<CryptoProvider> {
    Arc::new(CryptoProvider {
        kx_groups: vec![aws_lc_rs::kx_group::X25519MLKEM768],
        ..aws_lc_rs::default_provider()
    })
}

async fn endpoint(seed: u8, provider: Arc<CryptoProvider>) -> Endpoint {
    EndpointBuilder::empty()
        .crypto_provider(provider)
        .secret_key(SecretKey::from_bytes(&[seed; 32]))
        .alpns(vec![ALPN.to_vec()])
        .bind()
        .await
        .expect("hermetic endpoint bind")
}

/// An endpoint of `dialer`'s dials one of `answerer`'s: the group each end's
/// connection settled on, the dialer's first, or the first refusal either
/// end made. A refusal ends it at once, whichever end makes it, so no
/// verdict here waits on a clock; the hang guard only fails.
async fn settled(
    dialer: Arc<CryptoProvider>,
    answerer: Arc<CryptoProvider>,
) -> Result<[NamedGroup; 2], String> {
    let (dialer, answerer) = (endpoint(1, dialer).await, endpoint(2, answerer).await);
    let mut to = EndpointAddr::new(answerer.id());
    for at in loopback_sockets(&answerer) {
        to = to.with_ip_addr(at);
    }
    let dialled = async { dialer.connect(to, ALPN).await.map_err(|e| format!("{e:#}")) };
    let accepted = async {
        let incoming = answerer.accept().await.ok_or("the answerer closed")?;
        incoming.await.map_err(|e| format!("{e:#}"))
    };
    let both = async { tokio::try_join!(dialled, accepted) };
    let (dialled, accepted) = tokio::time::timeout(timing::HANG_GUARD, both)
        .await
        .expect("a handshake done or refused inside the hang guard")?;
    let group = |conn| kx_group(conn).expect("a rustls handshake names its group");
    Ok([group(&dialled), group(&accepted)])
}

#[tokio::test]
async fn two_upgraded_endpoints_settle_on_the_hybrid() {
    assert_eq!(settled(crypto_provider(), crypto_provider()).await, HYBRID);
}

#[tokio::test]
async fn an_upgraded_dialer_falls_back_to_x25519_with_a_ring_answerer() {
    assert_eq!(settled(crypto_provider(), ring()).await, CLASSICAL);
}

#[tokio::test]
async fn a_ring_dialer_falls_back_to_x25519_with_an_upgraded_answerer() {
    assert_eq!(settled(ring(), crypto_provider()).await, CLASSICAL);
}

/// The page's group in Rust alone (svrngs-kx), dialing as a phone does: its
/// hello is past one QUIC packet, and a computer's aws-lc answers it.
#[tokio::test]
async fn the_pages_provider_dialing_an_upgraded_endpoint_settles_on_the_hybrid() {
    let page = Arc::new(svrngs_kx::provider());
    assert_eq!(settled(page.clone(), crypto_provider()).await, HYBRID);
    assert_eq!(settled(page, ring()).await, CLASSICAL);
}

/// The plant: the negotiation is real. With no group in common there is no
/// connection, whichever end dials, and the refusal says so; the same end
/// does reach an upgraded one, on the hybrid.
#[tokio::test]
async fn an_end_that_takes_only_the_hybrid_refuses_a_ring_end() {
    for (dialer, answerer) in [(only_hybrid(), ring()), (ring(), only_hybrid())] {
        let refused = settled(dialer, answerer).await;
        let why = refused.expect_err("a ring end has no hybrid to settle on");
        assert!(why.contains("NoKxGroupsInCommon"), "{why}");
    }
    assert_eq!(settled(only_hybrid(), crypto_provider()).await, HYBRID);
    assert_eq!(settled(crypto_provider(), only_hybrid()).await, HYBRID);
}

/// The product's own path: two endpoints as the node builds them
/// (`build_relayed_endpoint`), its accept loop and its transport's dial, and
/// the group in each one's debug line. Planted: an endpoint built with
/// ring's provider (guest.rs as it was) says `kx=Some(X25519)` in both.
#[tokio::test]
async fn the_nodes_endpoints_trace_the_hybrid_at_both_ends() {
    let (said, _heard) = common::heard("transport=debug");
    let cfg = RelayConfig {
        relay_urls: vec![],
        n0_services: false,
        loopback_only: true,
    };
    let key = |seed: u8| SecretKey::from_bytes(&[seed; 32]);
    let a = build_relayed_endpoint(key(3), vec![ALPN.to_vec()], &cfg);
    let b = build_relayed_endpoint(key(4), vec![], &cfg);
    let (a, b) = (a.await.unwrap(), b.await.unwrap());
    let router = axum::Router::new().route("/hello", axum::routing::get(|| async { "hello" }));
    let admit = move |_: &[u8], _: &_| Admit::Serve(router.clone());
    let _acceptor = svrngs_node::iroh::spawn_acceptor(a.clone(), Default::default(), admit);
    let peer = Contact {
        key: a.id(),
        relays: Default::default(),
        iroh_direct_addrs: a.bound_sockets(),
    };
    let ask = axum::http::Request::get("/hello")
        .body(axum::body::Bytes::new())
        .unwrap();
    let transport = IrohTransport::new(b);
    let answer = tokio::time::timeout(timing::HANG_GUARD, transport.fetch(&peer, ask))
        .await
        .expect("an answer inside the hang guard")
        .expect("answered");
    assert_eq!(answer.body().as_ref(), b"hello");

    let log = String::from_utf8_lossy(&said.0.lock().unwrap()).into_owned();
    for end in ["iroh: a dial", "iroh acceptor: a handshake done"] {
        let line = log.lines().find(|line| line.contains(end));
        let line = line.unwrap_or_else(|| panic!("no line for {end:?} in:\n{log}"));
        assert!(line.contains("kx=Some(X25519MLKEM768)"), "{line}");
    }
    // The changelog's picture (RELEASES.md V1.18.0): both ends' lines as said.
    if let Some(pictures) = std::env::var_os("SVRNGS_PICTURES") {
        let shown: Vec<&str> = log.lines().filter(|l| l.contains("kx=")).collect();
        std::fs::write(
            std::path::Path::new(&pictures).join("hybrid.txt"),
            shown.join("\n"),
        )
        .unwrap();
    }
}

// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai mesh-reach/src/guest/tests.rs@e1a43bcd2
//! Unit tests of the guest dialer's private helpers, moved from commonwealth-transport iroh.rs, and one bridge.

use super::*;
use crate::alpn::ALPN;
use crate::iroh::tests::Said;

#[test]
fn parse_relay_mode_empty_is_default() {
    // Empty config = leave the caller on the preset (n0) relays.
    assert!(parse_relay_mode(&[]).is_none());
}

#[test]
fn parse_relay_mode_valid_urls_build_custom() {
    let mode = parse_relay_mode(&[
        "https://relay.corp.example:443".to_string(),
        "https://relay2.corp.example".to_string(),
    ]);
    assert!(
        matches!(mode, Some(iroh::RelayMode::Custom(_))),
        "valid relay URLs must build a custom relay map"
    );
}

#[test]
fn parse_relay_mode_all_invalid_falls_back_to_default() {
    // A fat-fingered relay URL must not abort — fall back to the
    // default relays rather than take the node offline.
    assert!(parse_relay_mode(&["not a url".to_string()]).is_none());
}

#[test]
fn parse_relay_mode_skips_bad_keeps_good() {
    let mode = parse_relay_mode(&[
        "://broken".to_string(),
        "https://relay.corp.example:443".to_string(),
    ]);
    assert!(
        matches!(mode, Some(iroh::RelayMode::Custom(_))),
        "one valid URL among bad ones still yields a custom map"
    );
}

/// Building an endpoint says its n0 posture, loopback-only and relays in one info line, nothing of a proxy. Planted:
/// upstream's `log_egress_posture`.
#[test]
fn the_egress_posture_is_one_info_line_naming_no_proxy() {
    let said = Said::default();
    let writer = said.clone();
    let kept = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new("transport=info"))
        .with_writer(move || writer.clone())
        .with_ansi(false)
        .finish();
    let cfg = RelayConfig {
        relay_urls: vec![],
        n0_services: false,
        loopback_only: true,
    };
    let key = SecretKey::from_bytes(&[5; 32]);
    let built = tracing::subscriber::with_default(kept, || {
        relayed_endpoint_builder(key, vec![], &cfg).is_ok()
    });
    let traced = String::from_utf8_lossy(&said.0.lock().unwrap()).into_owned();
    let posture: Vec<&str> = traced
        .lines()
        .filter(|l| l.contains("egress posture"))
        .collect();
    assert!(built, "{traced}");
    assert_eq!(posture.len(), 1, "{traced}");
    for field in ["n0_services=false", "loopback_only=true", "relays=[]"] {
        assert!(posture[0].contains(field), "{field}: {traced}");
    }
    assert!(!posture[0].contains("proxy="), "{traced}");
}

#[tokio::test]
async fn build_relayed_endpoint_with_custom_relay_binds() {
    // A self-hosted relay must not break endpoint construction: bind is local and the relay connection a background
    // task, so this succeeds offline.
    let ep = build_relayed_endpoint(
        SecretKey::from_bytes(&[77u8; 32]),
        vec![ALPN.to_vec()],
        &RelayConfig {
            relay_urls: vec!["https://relay.corp.example:443".to_string()],
            n0_services: true,
            loopback_only: false,
        },
    )
    .await
    .expect("custom-relay endpoint must bind");
    assert!(
        !ep.bound_sockets().is_empty(),
        "endpoint must bind a socket"
    );
}

/// A loopback-only endpoint binds 127.0.0.1 alone, offering a peer no other address of this computer (#33). Planted:
/// the wildcard bound.
#[tokio::test]
async fn a_loopback_only_endpoint_binds_loopback_alone() {
    let ep = build_relayed_endpoint(
        SecretKey::from_bytes(&[79u8; 32]),
        vec![ALPN.to_vec()],
        &RelayConfig {
            relay_urls: Vec::new(),
            n0_services: false,
            loopback_only: true,
        },
    )
    .await
    .expect("a loopback-only endpoint binds");
    let bound = ep.bound_sockets();
    assert!(!bound.is_empty(), "endpoint must bind a socket");
    assert!(
        bound.iter().all(|a| a.ip().is_loopback()),
        "bound beyond loopback: {bound:?}"
    );
}

/// One place opens a stream to a peer's door, `on_stream`, one to a device, `Net::device`; the needle split off itself.
#[test]
fn one_place_opens_a_stream_to_a_peer() {
    fn rs_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                rs_files(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    rs_files(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    let sites = |needle: &str| -> Vec<String> {
        files
            .iter()
            .flat_map(|f| {
                let text = std::fs::read_to_string(f).unwrap();
                // By `/`, as the halves are asked for, Windows's walk too.
                let name = f.display().to_string().replace('\\', "/");
                text.lines()
                    .enumerate()
                    .filter(|(_, l)| l.contains(needle))
                    .map(|(i, _)| format!("{name}:{}", i + 1))
                    .collect::<Vec<_>>()
            })
            .collect()
    };
    let opened = sites(concat!("open_bi", "()"));
    assert_eq!(
        opened.len(),
        5,
        "the request on the stream, a device's, a raw lend's opening, a TCP lend's connection and the tests' splice: {opened:?}"
    );
    let in_iroh = opened.iter().filter(|b| b.contains("/iroh.rs:")).count();
    assert_eq!(in_iroh, 2, "`on_stream` and `Net::device`: {opened:?}");
    for half in ["door/udp.rs", "door/tcp.rs"] {
        assert!(opened.iter().any(|b| b.contains(half)), "{opened:?}");
    }
    assert!(
        opened.iter().any(|b| b.contains("tests_support.rs")),
        "{opened:?}"
    );
}

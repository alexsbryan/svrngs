// SPDX-License-Identifier: AGPL-3.0-or-later
#![allow(clippy::disallowed_methods)]
//! The WebRTC half's unit checks: a non-offer refused, the routes' one owner, direct connections (decider, setting,
//! cap, close on network change).

use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::network::{HardwareAddress, Here, Network, Unread};

use super::direct::{binds_at, kept, setting, turned};
use super::*;

#[allow(
    clippy::duplicate_mod,
    reason = "the one TIMING home; uid and blob tests load it too"
)]
#[path = "../../tests/common/timing.rs"]
mod timing;

/// A network for the tests: its router's hardware address.
fn network(text: &str) -> Network {
    Network(HardwareAddress::parse(text).unwrap())
}

/// A setting file with `enabled` kept, as the home page's route and each
/// offer read one.
fn file(enabled: Vec<Network>) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(direct::DIRECT_FILE);
    std::fs::write(&file, serde_json::to_vec(&enabled).unwrap()).unwrap();
    (dir, file)
}

/// An offer this computer can accept: one channel, a host candidate on
/// loopback (the test's own).
fn an_offer() -> Vec<u8> {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    let mut rtc = RtcConfig::new().build(Instant::now());
    rtc.add_local_candidate(Candidate::host(socket.local_addr().unwrap(), "udp").unwrap());
    let mut change = rtc.sdp_api();
    change.add_channel("a test".into());
    let (offer, _pending) = change.apply().expect("an offer");
    serde_json::to_vec(&offer).unwrap()
}

/// An offer that is not one is refused with why, never answered with a peer (spike native/src/main.rs:197). Watched red
/// with parse failure answered Ok.
#[tokio::test]
async fn an_offer_that_is_not_one_is_refused() {
    let (_dir, file) = file(vec![]);
    let (webrtc, _wire) = WebRtc::new(&[1; 32], file);
    let here = Here {
        network: Err(Unread::NoRouter),
        address: None,
        tunnel: None,
    };
    let said = webrtc.answer(b"not an offer", [2; 32], &here).unwrap_err();
    assert!(said.contains("not an offer"), "{said}");
}

/// The routes' one owner: iroh's datagrams reach a key's open channel; after its end, or with none, dropped (RUST_ARCH
/// 3). Watched red on a kept entry.
#[tokio::test(flavor = "multi_thread")]
async fn a_datagram_for_a_key_with_no_channel_is_dropped() {
    let (routes, told) = unbounded_channel();
    tokio::spawn(routed(told));
    let (out, got) = std::sync::mpsc::channel();
    routes.send(Route::Opened([3; 32], out)).unwrap();
    routes.send(Route::Send([3; 32], b"one".to_vec())).unwrap();
    routes
        .send(Route::Send([4; 32], b"nowhere".to_vec()))
        .unwrap();
    assert_eq!(
        got.recv_timeout(timing::HANG_GUARD)
            .expect("the datagram for the key with a channel arrives, inside the hang guard"),
        b"one".to_vec()
    );
    routes.send(Route::Ended([3; 32])).unwrap();
    routes.send(Route::Send([3; 32], b"two".to_vec())).unwrap();
    // The end drops the channel's sender, so its receiver disconnects: a
    // state, not a quiet window; anything else inside the hang guard fails.
    let after = got.recv_timeout(timing::HANG_GUARD);
    assert_eq!(
        after,
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected),
        "the ended channel let go, and no datagram arrived after its end"
    );
}

/// An offer is answered only on a network the lender enabled, known by its router's hardware address, never by private
/// address. Watched red on address.
#[test]
fn an_offer_is_answered_only_on_a_network_the_lender_enabled() {
    let (home, cafe) = (network("e4:f4:c6:0a:5e:a1"), network("02:00:5e:00:53:01"));
    let address = Ipv4Addr::new(192, 168, 1, 42);
    let at = |network| Here {
        network,
        address: Some(address),
        tunnel: None,
    };
    let (_dir, file) = file(vec![home]);
    assert_eq!(
        binds_at(&file, &at(Ok(home))),
        Ok((home, address)),
        "an enabled network answers at the address picked there"
    );
    let refused = binds_at(&file, &at(Ok(cafe))).unwrap_err();
    assert!(refused.contains("not on for this WiFi"), "{refused}");
}

/// An offer is refused while the network or the setting is unread: nothing is bound on a guess. Watched red with an
/// unread network answered.
#[test]
fn an_offer_is_refused_while_the_network_is_unread() {
    let home = network("e4:f4:c6:0a:5e:a1");
    let (_dir, file) = file(vec![home]);
    let unread = Here {
        network: Err(Unread::NoRouter),
        address: Some(Ipv4Addr::new(192, 168, 1, 42)),
        tunnel: None,
    };
    let refused = binds_at(&file, &unread).unwrap_err();
    assert!(refused.contains("cannot tell which WiFi"), "{refused}");
    // The home page offers no turn there, as `turn` would refuse it (#25).
    assert!(!setting(&file, &unread).turns);
    let here = Here {
        network: Ok(home),
        address: unread.address,
        tunnel: None,
    };
    std::fs::write(&file, b"not json").unwrap();
    let refused = binds_at(&file, &here).unwrap_err();
    assert!(
        refused.contains("cannot read the direct connections"),
        "{refused}"
    );
}

/// The setting is kept whole and read back; an unreadable one is said, never read as none. Watched red with `turned`
/// keeping nothing.
#[test]
fn the_setting_is_kept_whole_and_read_back() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(direct::DIRECT_FILE);
    let (home, cafe) = (network("e4:f4:c6:0a:5e:a1"), network("02:00:5e:00:53:01"));
    let at = |network| Here {
        network: Ok(network),
        address: Some(Ipv4Addr::new(192, 168, 1, 42)),
        tunnel: None,
    };
    assert_eq!(kept(&file), Ok(vec![]));
    assert_eq!(turned(&file, home, true), vec![home]);
    assert_eq!(turned(&file, cafe, true), vec![home, cafe]);
    assert_eq!(kept(&file), Ok(vec![home, cafe]));
    assert!(setting(&file, &at(home)).on && setting(&file, &at(home)).turns);
    assert_eq!(turned(&file, home, false), vec![cafe]);
    assert!(!setting(&file, &at(home)).on);
    std::fs::write(&file, b"not json").unwrap();
    assert!(kept(&file).is_err());
    assert!(!setting(&file, &at(home)).on);
}

/// Attempts past the cap are refused (operator: "cap outstanding attempts"): four peers fill it, the fifth stays on the
/// relay. Watched red without a cap.
#[tokio::test(flavor = "multi_thread")]
async fn attempts_past_the_cap_are_refused() {
    // Traces each peer's end where a focused run asks (SVRNGS_TEST_LOG): on Windows a fifth offer was answered (run
    // 46489981791), so the four had ended.
    if let Ok(filter) = std::env::var("SVRNGS_TEST_LOG") {
        let fmt = tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_ansi(false);
        let _ = fmt.with_writer(std::io::stderr).try_init();
    }
    let home = network("e4:f4:c6:0a:5e:a1");
    let (_dir, file) = file(vec![home]);
    let (webrtc, _wire) = WebRtc::new(&[1; 32], file);
    let here = Here {
        network: Ok(home),
        address: Some(Ipv4Addr::LOCALHOST),
        tunnel: None,
    };
    let offer = an_offer();
    for _ in 0..MAX_ATTEMPTS {
        webrtc.answer(&offer, [7; 32], &here).expect("answered");
    }
    let refused = webrtc.answer(&offer, [8; 32], &here).unwrap_err();
    assert!(refused.contains("already being set up"), "{refused}");
}

/// The peer's socket closes once this computer is no longer read on the network it was answered on. Watched red with no
/// watch: the loop never ended.
#[test]
fn the_peer_s_socket_closes_when_the_network_changes() {
    let (home, cafe) = (network("e4:f4:c6:0a:5e:a1"), network("02:00:5e:00:53:01"));
    let moved = Arc::new(AtomicBool::new(false));
    let told = moved.clone();
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    let rtc = RtcConfig::new().build(Instant::now());
    let (arrived, _arrivals) = unbounded_channel();
    let (_out, outgoing) = std::sync::mpsc::channel();
    let ended = std::thread::spawn(move || {
        run(
            rtc,
            socket,
            [1; 32],
            arrived,
            outgoing,
            home,
            || {
                Ok(if told.load(Ordering::Relaxed) {
                    cafe
                } else {
                    home
                })
            },
            Duration::from_millis(20),
        )
    });
    std::thread::sleep(Duration::from_millis(100));
    moved.store(true, Ordering::Relaxed);
    assert_eq!(ended.join().unwrap().unwrap(), "network changed");
}

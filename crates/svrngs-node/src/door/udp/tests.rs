// SPDX-License-Identifier: AGPL-3.0-or-later
//! The UDP door's frame, its reassembly and its flows (give-udp), the time
//! an argument.

#![allow(clippy::disallowed_methods)]

use std::time::{Duration, Instant};

use axum::body::Bytes;

use super::{framed, past, reassembled, take, Fragments, Frame, HEAD, IDLE, SWEEP, WHOLE_WITHIN};
use crate::iroh::tests::Said;

/// What a path carries in one datagram, about QUIC's floor.
const MAX: usize = 1_200;

fn frames(flow: u32, number: u32, packet: &[u8]) -> Vec<Bytes> {
    let framed = framed(flow, number, packet, MAX).expect("it fits in 255 datagrams");
    assert!(
        framed.iter().all(|d| Frame::parse(d.clone()).is_some()),
        "each a frame"
    );
    framed
}

#[test]
fn a_packet_is_cut_to_fit_and_made_whole_again() {
    let packet: Vec<u8> = (0..5_000u32).map(|i| (i % 251) as u8).collect();
    let parts = frames(7, 1, &packet);
    assert_eq!(parts.len(), packet.len().div_ceil(MAX - HEAD));
    let (mut whole, now) = (Fragments::new(), Instant::now());
    let mut got = None;
    // Unordered, as datagrams arrive.
    for f in parts.into_iter().rev() {
        assert!(got.is_none(), "whole before its last fragment");
        got = take(&mut whole, f, now);
    }
    assert_eq!(got, Some((7, packet)));
    assert_eq!(frames(7, 2, b"").len(), 1, "an empty packet is one frame");
    assert_eq!(Frame::parse(vec![0; HEAD - 1].into()), None, "too short");
}

/// A lost fragment loses its packet alone: the flow's next packet is whole, and the one missing a fragment drops after
/// [`WHOLE_WITHIN`].
#[test]
fn a_dropped_fragment_drops_that_packet_alone() {
    let (mut whole, now) = (Fragments::new(), Instant::now());
    let mut lost = frames(3, 1, &[1; 3_000]);
    let late = lost.remove(1);
    for f in lost {
        let got = take(&mut whole, f, now);
        assert_eq!(got, None, "a packet missing a fragment is never passed on");
    }
    let second = frames(3, 2, &[2; 3_000]);
    let got = second.into_iter().find_map(|f| take(&mut whole, f, now));
    assert_eq!(got, Some((3, vec![2; 3_000])), "the next packet is whole");
    let after = now + WHOLE_WITHIN;
    assert_eq!(
        take(&mut whole, late, after),
        None,
        "the dropped packet waits no more"
    );
    assert_eq!(
        whole.len(),
        1,
        "only its late fragment waits, as a packet of its own"
    );
}

/// A burst whose last packet lost a piece, then silence: the timer drops it and says so, its pieces freed. Planted: the
/// burst's last fragment withheld.
#[tokio::test(start_paused = true)]
async fn a_burst_ending_in_a_lost_piece_is_swept_and_said() {
    let said = Said::default();
    let writer = said.clone();
    let kept = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new("door=debug"))
        .with_writer(move || writer.clone())
        .with_ansi(false)
        .finish();
    // Two dispatchers, so a line's interest isn't cached from whichever thread hits it first (tracing-core callsite.rs:555).
    let _second = tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default());
    let _kept = tracing::subscriber::set_default(kept);
    let burst = (1..=3u8).flat_map(|n| frames(5, u32::from(n), &[n; 4_000]));
    let mut burst: Vec<Bytes> = burst.collect();
    burst.pop();
    let (sent, mut datagrams) = tokio::sync::mpsc::unbounded_channel();
    burst
        .into_iter()
        .for_each(|d| sent.send(d).expect("held open"));
    let (mut whole, mut every) = (Fragments::new(), tokio::time::interval(SWEEP));
    let (mut made, until) = (
        vec![],
        tokio::time::Instant::now() + WHOLE_WITHIN + SWEEP * 2,
    );
    while tokio::time::Instant::now() < until {
        let read = async { datagrams.recv().await.ok_or(()) };
        made.extend(
            reassembled(&mut whole, &mut every, read)
                .await
                .expect("the sender is held"),
        );
    }
    assert_eq!(
        made,
        vec![(5, vec![1; 4_000]), (5, vec![2; 4_000])],
        "the whole packets passed on"
    );
    assert!(whole.is_empty(), "the lost packet's pieces freed");
    let traced = String::from_utf8_lossy(&said.0.lock().unwrap()).into_owned();
    let dropped: Vec<&str> = traced
        .lines()
        .filter(|l| l.contains("udp: a packet dropped"))
        .collect();
    assert_eq!(dropped.len(), 1, "{traced}");
    for field in ["flow=5", "number=3", "got=3570", "missing=1", "cut_into=4"] {
        assert!(dropped[0].contains(field), "{field}: {traced}");
    }
    drop(sent);
}

/// A flow with no packet either way for [`IDLE`] closes; one that carried
/// a packet since stays.
#[test]
fn a_flow_idle_past_its_expiry_closes() {
    let t0 = Instant::now();
    assert!(!past(t0, IDLE, t0 + IDLE - Duration::from_secs(1)));
    assert!(past(t0, IDLE, t0 + IDLE));
    assert!(
        !past(t0 + IDLE / 2, IDLE, t0 + IDLE),
        "a packet since keeps it open"
    );
}

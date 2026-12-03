// SPDX-License-Identifier: AGPL-3.0-or-later
//! How long a dial to a lend's computer waits to be answered (events-asleep):
//! one constant for both dials, a running computer's to each member
//! (`iroh.rs`, `Net::send`) and a
//! phone's page's dial to a lender (`web/src/lib.rs` `Endpoint::dial` and
//! `dial_lend`; the page compiles this file by `#[path]`). An asleep
//! computer answers no dial, and iroh gave one up after 30 s on both sides,
//! so a person was told only then (`demo/runs/asleep/2026-10-14/README.md`,
//! 3 and 4). A joiner's dial to the computer its link names is not capped:
//! the measurement did not cover it, and a computer just started answered
//! its first in 3.03 s (`crates/svrngs/tests/home_group.rs`, at 883fca8).
//! A member's page's dial to that computer is, by [`LINK_WITHIN`].
//!
//! **4 s, from the measurements, by a rule written before them**
//! (`demo/runs/asleep/2026-10-14/PREDICTIONS.md`, "The cap"): the slowest
//! working dial on this host, times 3, rounded up to a whole second. The
//! measurement's slowest was 347 ms (a computer's first dial, before iroh had
//! chosen a path; a phone's through n0's relay took 66–103 ms), which gave
//! 2 s; the capped take's was 1,013 ms, a computer's first dial to one just
//! started, under a load of 12–13.6 on 12 cores (that README, "What the
//! capped take found", 1), which gives 4 s (the operator, 2026-10-14: "4 s,
//! by the same rule"). The margin is for a slower path than this host's: a
//! relay farther than the one n0 gives it, a busier one, a loaded computer.
//! It is not for a phone on cellular, a second host or a release build, none
//! of which was measured: those are the operator's, and a dial slower than
//! this is said away when it would have answered.

/// How long a dial to a lend's computer waits for its handshake before the
/// computer is taken as asleep.
pub const DIAL_WITHIN: std::time::Duration = std::time::Duration::from_secs(4);

/// How long a phone's page waits for the computer that made its link to
/// answer its dial as a member (v1ui-reach (b); `web/src/lib.rs`
/// `Endpoint::dial_link`), dialled at once with the lenders' computers,
/// each within its own cap, so the page goes through whichever answers
/// first (v1ui-race (a)); and how long an endpoint waits for any relay to
/// answer before it is closed and the bind refused (`bind`, relay
/// fallbacks).
/// **10 s, by [`DIAL_WITHIN`]'s rule, written before the measurement**
/// (`demo/runs/reach/2026-10-14/`, PREDICTIONS.md, "The cap"): the slowest
/// working dial, 3,057 ms, times 3, rounded up to a whole second; the
/// constant above did not fit. That dial was to a computer just woken,
/// through a relay on this host: all five such took 3,047-3,057 ms, where a
/// warm one took 9-24 ms there and 73-187 ms through n0's; asleep, iroh gave
/// one up at 30 s (that README). Cellular, a second host and a release build
/// were not measured, and are the operator's. The joiner's redeem dial stays
/// uncapped (5c097eb).
pub const LINK_WITHIN: std::time::Duration = std::time::Duration::from_secs(10);

/// How a phone's page holds its dial to a lender (events-wait (b)): given up
/// once the computer has sent nothing for [`DIAL_WITHIN`], as a dial it does
/// not answer is, with a keep-alive every quarter of that, so a computer that
/// answers is never that silent: three keep-alives may go unanswered and the
/// fourth still keep it. iroh's own are 30 s and 5 s, so a phone holding a
/// dial to a computer that froze, as a lid closing, was told only after 30 s
/// (`demo/runs/wait/2026-10-14/`, the plant take). A computer's connection
/// to a member is held so too, since it is kept across requests
/// (arch-peer, `iroh.rs` `dialled`). `window` bounds what its sender may
/// queue on one stream (a fetcher's Blobs dial, `iroh.rs`), `queued` on
/// the whole connection (a page's dial to a lender, [`QUEUED`]); none is
/// iroh's, 1.25 MB a stream (noq-proto 1.4.0 `TransportConfig::default`).
pub fn held(window: Option<u32>, queued: Option<u32>) -> iroh::endpoint::QuicTransportConfig {
    let idle = iroh::endpoint::VarInt::from_u32(DIAL_WITHIN.as_millis() as u32);
    let held = iroh::endpoint::QuicTransportConfig::builder().max_idle_timeout(Some(idle.into()));
    let held = match window {
        Some(window) => held.stream_receive_window(window.into()),
        None => held,
    };
    // Unbounded, noq's own `receive_window`, when none is named.
    let held = held.receive_window(queued.map_or(iroh::endpoint::VarInt::MAX, Into::into));
    held.keep_alive_interval(DIAL_WITHIN / 4).build()
}

/// The most a lender may send a page's dial ahead of the page's reading,
/// across every answer on the connection: what a seek's first bytes wait
/// behind (demo/runs/phone-home/2026-11-20, "What it found" 2). The bytes
/// a lender sends over a relay queue below QUIC, in the relay's own
/// connection, where no abort reaches them: at the relay's share,
/// 125,000 bytes a second (`crates/svrngs/src/relay.rs` `SHARE_RATE`),
/// with iroh's 1.25 MB a stream and two answers read on, the queue grows
/// as long as the reading goes on, a seek 12 s in waiting 12.4 s for its
/// first bytes; with this, 2.2-4.1 s (`tests/relay_tiers.rs`, the seek's
/// scenes).
/// Sized for the direct path too, which a data endpoint carries on the
/// same connection: 256 KiB keeps the 3.8 MB/s the phone's direct path
/// carried (that run's trace, 05:36:48-05:37:00) up to a 69 ms round trip.
pub const QUEUED: u32 = 256 * 1024;

/// The key exchange group a dial's handshake settled on, as rustls names
/// it: `X25519MLKEM768` between two ends that offer the hybrid (a computer,
/// `guest.rs` `crypto_provider`; a phone's page, svrngs-kx), `X25519` with
/// one that does not. One reader for both, and each traces what it reads
/// (`iroh.rs`, `kx=`; `web/src/lib.rs`, `LAYER tls/kx`). iroh hands the
/// handshake's data back as `dyn Any`; `None` were it not rustls's.
pub fn kx_group(conn: &iroh::endpoint::Connection) -> Option<noq_proto::rustls::NamedGroup> {
    let data = conn.handshake_data()?;
    let data = data.downcast::<noq_proto::crypto::rustls::HandshakeData>();
    data.ok()?.negotiated_key_exchange_group
}

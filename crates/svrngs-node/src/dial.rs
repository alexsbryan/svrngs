// SPDX-License-Identifier: AGPL-3.0-or-later
//! How long a dial to a lend's computer waits (events-asleep): 4 s, the slowest working dial x3 rounded up
//! (asleep/2026-10-14/PREDICTIONS.md, "The cap").

/// How long a dial to a lend's computer waits for its handshake before the
/// computer is taken as asleep.
pub const DIAL_WITHIN: std::time::Duration = std::time::Duration::from_secs(4);

/// How long a page waits for its link's computer, and an endpoint for a relay: 10 s, the slowest dial (3,057 ms, just
/// woken) x3 (reach/2026-10-14).
pub const LINK_WITHIN: std::time::Duration = std::time::Duration::from_secs(10);

/// Gives a dial up after [`DIAL_WITHIN`] of silence, keep-alive each quarter (iroh's 30 s told a frozen lid too late).
/// `window`, `queued` cap the queues.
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

/// Most a lender may send ahead of a page's reading on one connection; relay queues no abort reaches made seeks wait 12
/// s (phone-home/2026-11-20).
pub const QUEUED: u32 = 256 * 1024;

/// The key exchange group a handshake settled on: `X25519MLKEM768` when both offer the hybrid, else `X25519`; `None`
/// were the handshake not rustls's.
pub fn kx_group(conn: &iroh::endpoint::Connection) -> Option<noq_proto::rustls::NamedGroup> {
    let data = conn.handshake_data()?;
    let data = data.downcast::<noq_proto::crypto::rustls::HandshakeData>();
    data.ok()?.negotiated_key_exchange_group
}

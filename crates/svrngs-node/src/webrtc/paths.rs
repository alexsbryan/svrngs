// SPDX-License-Identifier: AGPL-3.0-or-later
//! What both ends of a WebRTC path spell alike, node and page (web/src/lib.rs via `#[path]`; RELAY_COMMONS design 4):
//! path timing and the offer route.

/// How long a silent path is given up after (spike's `PATH_IDLE_MS` 3000; RELAY_COMMONS design 4): inside any player's
/// buffer, slack for lossy Wi-Fi.
pub const PATH_IDLE: std::time::Duration = std::time::Duration::from_secs(3);

/// The keep-alive every path sends, a third of [`PATH_IDLE`] (the spike's
/// `ms / 3`), so a live path is never idle that long.
pub const KEEP_ALIVE: std::time::Duration = std::time::Duration::from_secs(1);

/// The path timing a WebRTC endpoint is built with, and the most its sender may queue on a connection when `queued`
/// names it; none leaves iroh's.
pub fn quick_paths(queued: Option<u32>) -> iroh::endpoint::QuicTransportConfig {
    iroh::endpoint::QuicTransportConfig::builder()
        .default_path_max_idle_timeout(PATH_IDLE)
        .default_path_keep_alive_interval(KEEP_ALIVE)
        // Unbounded, noq's own `receive_window`, when none is named.
        .receive_window(queued.map_or(iroh::endpoint::VarInt::MAX, Into::into))
        .build()
}

/// The route an offer and answer cross on `Alpn::WebRtc`, JSON in and out, as the spike's `S` stream was
/// (native/src/main.rs:135-148).
pub const OFFER_ROUTE: &str = "/offer";

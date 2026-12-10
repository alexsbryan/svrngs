// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai sovereign/crates/sovereign-cli-mesh/src/publish_cmd.rs@e1a43bcd2
//! `svrngs share` (PLAN §4, U3), shaped as upstream's `svrn publish`; probe, table and decision are
//! [`svrngs_node::share`]'s, asked by the home page too.

use std::num::NonZeroU16;

pub use svrngs_node::share::*;

pub mod code;

/// `5000` is port 5000 on this computer; the door dials 127.0.0.1. Loopback-only is the point: a `0.0.0.0` target would
/// be on the LAN with no identity.
pub fn resolve_target(port: &str) -> Result<NonZeroU16, String> {
    target(port, |_| false)
}

pub fn target(port: &str, _answers: impl Fn(&NonZeroU16) -> bool) -> Result<NonZeroU16, String> {
    let p = port.parse::<u16>().ok().and_then(NonZeroU16::new);
    p.ok_or_else(|| format!("`{port}` is not a port on this computer: a number from 1 to 65535"))
}

#[cfg(test)]
mod tests;

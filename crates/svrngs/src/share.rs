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
    target(port, answers)
}

/// As [`resolve_target`], `answers` saying whether something on this computer answers at a port; a host's port is
/// refused naming the one step that works.
pub fn target(port: &str, answers: impl Fn(&NonZeroU16) -> bool) -> Result<NonZeroU16, String> {
    let number = |p: &str| p.parse::<u16>().ok().and_then(NonZeroU16::new);
    if let Some(p) = number(port) {
        return Ok(p);
    }
    let host_port = port.rsplit_once(':').filter(|(h, _)| !h.is_empty());
    let host_port = host_port.and_then(|(h, p)| Some((h, number(p)?)));
    let Some((host, p)) = host_port else {
        return Err(format!(
            "`{port}` is not a port on this computer: a number from 1 to 65535"
        ));
    };
    let place = Host::of(host);
    tracing::debug!(target: "share", host, port = p, ?place, "share: refused — a host's port, not a port alone");
    let said = match place {
        Host::This => {
            return Err(format!(
                "{port} is this computer: give the port alone, `svrngs share {p}`."
            ))
        }
        Host::Container => {
            let this = if cfg!(target_os = "macos") {
                "Mac"
            } else {
                "computer"
            };
            format!("{host} looks like a container on this {this}. svrngs lends what this computer serves on itself: give the container a port here (`-p 127.0.0.1:{p}:{p}` when you start it), then `svrngs share {p}`.")
        }
        Host::Another => {
            format!("{host} is another computer. Install svrngs there and lend it from that one.")
        }
    };
    let here = answers(&p);
    tracing::debug!(target: "share", port = p, here, "share: whether something on this computer answers at that port");
    Err(match here {
        true => format!(
            "{said} Something on this computer already answers at port {p}: `svrngs share {p}`."
        ),
        false => said,
    })
}

/// Where a `host:port` typed to `share` points, as its host reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Host {
    /// Loopback, `localhost`, or every address of this computer.
    This,
    /// A `.local` name (OrbStack's `.orb.local` too), or one word, as a container's name is.
    Container,
    /// An address or a name of another computer.
    Another,
}

impl Host {
    fn of(host: &str) -> Self {
        let bare = host.trim_start_matches('[').trim_end_matches(']');
        let lower = bare.to_ascii_lowercase();
        match bare.parse::<std::net::IpAddr>() {
            Ok(ip) if ip.is_loopback() || ip.is_unspecified() => Self::This,
            Ok(_) => Self::Another,
            Err(_) if lower == "localhost" => Self::This,
            Err(_) if lower.ends_with(".local") || !lower.contains('.') => Self::Container,
            Err(_) => Self::Another,
        }
    }
}

#[cfg(test)]
mod tests;

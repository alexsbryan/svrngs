//! svrngs-keeper: a card kept running on this computer in rootless podman (HOSTING_AND_GIVE_BOUNDARY.md). It knows no
//! group and names no svrngs type.
#![deny(unsafe_code)]

pub mod card;
pub mod given;
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub mod host;
pub mod kept;
pub mod machine;
pub mod podman;
pub mod promote;
pub mod rules;
pub mod runtime;
pub mod unit;
// A fork of commonwealth-ai's host-kit keeps its format (DESIGN §4); edition 2024 let-chains make clippy ask to
// collapse an `if let` 2021 could not.
#[rustfmt::skip]
#[allow(clippy::collapsible_if)]
pub mod systemd;

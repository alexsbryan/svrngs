// SPDX-License-Identifier: AGPL-3.0-or-later
//! What this computer keeps running: svrngs-keeper's controller, and what svrngs adds: Keep's runs (mine.rs) and what
//! was kept before (adopt.rs).

pub mod adopt;
pub mod mine;

pub use svrngs_keeper::keep::*;

#[cfg(all(test, target_os = "macos"))]
mod launchd_tests;

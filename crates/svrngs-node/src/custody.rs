// SPDX-License-Identifier: AGPL-3.0-or-later
//! Custody: which group apps this computer keeps, read by Give's one fold and planned by its one plan
//! (HOSTING_AND_GIVE_BOUNDARY.md, option A).

pub mod adopt;
pub mod cards;
pub mod run;

use std::num::NonZeroU64;

pub use give_fold::plan::{plan, readiness, resay, Heard, Held, Running, Step, EVERY};
pub use give_fold::KEEP;

/// The app whose acts custody reads and says: Give's, the record's
/// `give/` kinds.
pub const APP: &str = "give";

/// Whether svrngs has heard from its groups since it came up: rounds ended and exchanges answered since, as
/// `/v1/groups` says it.
pub fn heard(ended: u64, answered: u64) -> Heard {
    match (ended, NonZeroU64::new(answered)) {
        (0, _) => Heard::NotYet,
        (_, Some(answered)) => Heard::From(answered),
        (_, None) => Heard::FromNone,
    }
}

#[cfg(test)]
mod tests;

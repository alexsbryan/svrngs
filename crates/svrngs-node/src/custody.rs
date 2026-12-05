// SPDX-License-Identifier: AGPL-3.0-or-later
//! Custody: which of a group's apps this computer keeps for the group, read
//! from the group's record by Give's one fold ([`give_fold`]), the fold
//! Give's page reads by too (svrn-docs rings/current/HOSTING_AND_GIVE_BOUNDARY.md,
//! "The architecture from first principles", option A: custody is a
//! platform primitive over lends, Give's page an app over it).
//!
//! What to do is Give's one plan ([`give_fold::plan`]), pure over each
//! group's fold, whether svrngs has heard from the group ([`heard`]), and
//! what this computer keeps and holds now; `give keep` decides by it too
//! until that program goes. [`run`] does each step at the edge, by the
//! node's controller, its record and its lends; [`cards`] reads the card a
//! start names from the group's folder. The acts it says are Give's
//! (`give/` in the record), a contract every page and computer of the
//! group reads.

pub mod cards;
pub mod run;

use std::num::NonZeroU64;

pub use give_fold::plan::{plan, readiness, resay, Heard, Held, Running, Step, EVERY};
pub use give_fold::KEEP;

/// The app whose acts custody reads and says: Give's, the record's
/// `give/` kinds (apps/give/src/record.rs `PREFIX`).
pub const APP: &str = "give";

/// Whether svrngs has heard from its groups since it came up, from its
/// rounds ([`crate::ring_sync::Progress`]): how many have ended, and how
/// many exchanges members answered since, as `/v1/groups` says it
/// (surface.rs, `answered`) for a program that reads it there.
pub fn heard(ended: u64, answered: u64) -> Heard {
    match (ended, NonZeroU64::new(answered)) {
        (0, _) => Heard::NotYet,
        (_, Some(answered)) => Heard::From(answered),
        (_, None) => Heard::FromNone,
    }
}

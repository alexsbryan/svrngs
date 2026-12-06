// SPDX-License-Identifier: AGPL-3.0-or-later
//! This build's version and the one check of it (arch-version; AUDIT §2.5): an answer with less, or none, is from an
//! older svrngs. Raised via [`STEPS`].

/// What a version does to computers one behind. No default: raising the version is a choice, so no raise reaches older
/// computers by accident.
pub enum Behind {
    /// They go on working, read as they were.
    Reads,
    /// They are cut off until they upgrade. The file named says who goes
    /// first and in what order, and names this version
    /// (`tests/wire_versions.rs`).
    FlagDay(&'static str),
}

/// Every version there has been, oldest first: a raise is one more entry.
pub const STEPS: &[Behind] = &[
    Behind::Reads,
    Behind::Reads,
    Behind::Reads,
    Behind::FlagDay("docs/DESIGN.md"),
    Behind::FlagDay("docs/LENDING_SCOPE.md"),
    // 6: a carried app is one label in its group (`Label::carried`); a computer below 6 lists and serves its copy at
    // its own label ([`carried_once`]).
    Behind::Reads,
];

/// This build's version, as its answers carry it.
pub const VERSION: u32 = STEPS.len() as u32;

/// Header declaring selected-group scope (LENDING_SCOPE), valued [`VERSION`]. Compatibility, never authorization:
/// lenders refuse discovery without it.
pub const SCOPE_HEADER: &str = "x-svrngs-version";

/// Whether an answer with `version` (or none) is from an svrngs older than any read here: below the last flag day in
/// [`STEPS`], so `Reads` cuts no one.
pub fn older(version: Option<u32>) -> bool {
    let read = STEPS
        .iter()
        .rposition(|s| matches!(s, Behind::FlagDay(_)))
        .map_or(0, |i| i + 1);
    version.is_none_or(|v| (v as usize) < read)
}

/// Whether a computer sending `version` in [`SCOPE_HEADER`] speaks selected-group scope, which began at 5: a later
/// raise cuts no computer at 5 off.
pub fn scoped(version: Option<u32>) -> bool {
    version.is_some_and(|v| v >= 5)
}

/// Whether a computer whose answer carries `version` serves a carried app
/// at the group's one label, not its copy's own.
pub fn carried_once(version: Option<u32>) -> bool {
    version.is_some_and(|v| v >= 6)
}

/// Whether a computer whose answer carries `version` takes a pass carried
/// by a link (capability-signed).
pub fn links(version: Option<u32>) -> bool {
    version.is_some_and(|v| v >= 2)
}

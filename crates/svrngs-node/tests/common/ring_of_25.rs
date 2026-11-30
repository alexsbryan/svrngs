//! The group the gate holds at a group's core size (svrn-docs
//! rings/current/RING_OF_25.md §3; docs/CHECKS.md, "The group of 25"): one
//! home for its two numbers, read by scale.rs's workflows and by the
//! browser's home page on that group (browser/group_of_25.rs), each of
//! which includes this file by path. Fixed here, never read from the
//! environment, so every run asserts the same counts.

/// The group the gate holds: 25 computers.
pub const GROUP_OF: usize = 25;

/// Of them asleep, endpoints closed: a group with closed laptops is the
/// usual one.
pub const ASLEEP_IN_IT: usize = 5;

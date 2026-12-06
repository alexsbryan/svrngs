//! The group the gate holds at a group's core size (RING_OF_25.md §3; docs/CHECKS.md): fixed, never from the
//! environment, so every run asserts the same.

/// The group the gate holds: 25 computers.
pub const GROUP_OF: usize = 25;

/// Of them asleep, endpoints closed: a group with closed laptops is the
/// usual one.
pub const ASLEEP_IN_IT: usize = 5;

//! The acceptance suite of Keep and Give (svrn-docs rings/current/
//! HOSTING_AND_GIVE_BOUNDARY.md, "The acceptance suite"; each scenario
//! named by its id in keeper-give-economize/acceptance-catalog.md). It is
//! written once, against what outlives the rewrite of Keep and Give into
//! one controller inside svrngs, so the same scenarios judge today's code
//! and the rewrite's.
//!
//! A scenario drives only what a person drives: the `svrngs` command, the
//! home page's routes as the page calls them, the carried page's
//! `svrngs/acts`, the group's record and its synced folder. It reads only
//! what a person or their group sees (words, rows, acts, copies, what
//! answers on a port) and what the person's own tools say of their
//! computer (`systemctl --user show`, `ss --cgroup`, `podman ps`). It finds
//! the job holding a port, never a job by its name, and never asserts which
//! commands ran. It never drives `svrngs-keeper` or `give` itself: Give is
//! turned on, and brought to a group, only through the catalog's adapter
//! seam (computer.rs `give_on`, `give_brought`), which the rewrite changes.
//!
//! The computers are real ([`computer`]): each its own systemd user manager,
//! D-Bus, cgroup, home and Podman storage, svrngs kept running in it as a
//! person's login keeps it, in the gate image (scripts/gate). No simulator.
//! A wait guards a hang only (can-831cdf60283f): nothing passes or fails on
//! a time load can move. Where today's code fails a scenario, the scenario
//! says what is right and is marked a known failure (docs/CHECKS.md, "A
//! known failure").

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

// Each computer's svrngs, this binary run as `main` meeting at a relay on
// 127.0.0.1 (docs/CHECKS.md harness 8).
#[path = "../common/as_main.rs"]
mod as_main;
// The one helper that proves a request as home/session-worker.js does.
#[path = "../../../svrngs-node/tests/common/mod.rs"]
#[allow(dead_code)]
mod common;
#[path = "../../../svrngs-node/tests/common/timing.rs"]
mod timing;
#[path = "../../../svrngs-node/tests/common/unjudged.rs"]
mod unjudged;

mod computer;
#[cfg(target_os = "linux")]
mod linux;
// The operating system a computer is, as a scenario reaches it.
mod os;

// Keep: run, verify, refuse (catalog §2.1), and what Keep's scenarios share.
mod keep;
// Keep: rules, its person first (§2.2).
mod rules;
// Keep: lifecycle, start, stop, remove (§2.3).
mod lifecycle;
// Keep: crash, restart, svrngs gone (§2.4).
mod crash;
// Keep: adopting an update, from the last release's Keeper (§2.6).
mod upgrade;
// The controller under Keep and Give, driven by a test's own intent.
#[cfg(target_os = "linux")]
mod controller;
// Share as it meets Keep and Give (§2.7).
mod share;
// Give: what each Give scenario shares (§2.8, its cast).
mod give;
// Give: set up and start for the group (§2.8).
mod give_start;
// Give: open and move (§2.9, §2.10).
mod give_move;
// Give: takeover, and a returning keeper (§2.11, §2.12).
mod give_take;
// Give: stop with a copy, and start again (§2.13).
mod give_stop;
// Give: crash, reboot, shutdown (§2.14).
mod give_crash;
// Give: what turns on its own minute, its faults, and its upgrade (§2.6-2.14).
mod give_clock;

/// svrngs itself, as each computer's login runs it ([`as_main::main`]).
#[test]
#[ignore = "a process of its own: each computer's svrngs runs it as svrngs"]
fn svrngs_here() {
    as_main::main()
}

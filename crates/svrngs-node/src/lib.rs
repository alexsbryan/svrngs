// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai commonwealth/crates/commonwealth-rail/src/lib.rs@e1a43bcd2
//! The ring journal on disk; [`svrngs_core`] is the I/O-free fold. The journal is truth; `MeshStore` is in-memory in
//! production, only a transport buffer.

#![deny(unsafe_code)]

pub use svrngs_runtime::*;

// The dialling half of sync, forked in U1 (docs/PLAN.md §4): sync bodies, the ALPN, the relayed endpoint and the
// dial-by-key client.
pub use svrngs_core::alpn;
// How long a dial to a lend's computer waits (events-asleep); the page
// compiles it too.
pub mod dial;
pub mod guest;
pub mod iroh;
pub mod peer_wire;
// Every relay URL without the DNS root's dot, so WebKit reaches it (u4-9).
pub mod relay;

// Ring sync and its route, forked in U1 (docs/PLAN.md §4): the round, the exchange and the sync route served as an
// `axum::Router`.
pub mod ring_routes;
pub mod ring_sync;

// The register, U1's (docs/DESIGN.md §6): who stands in a group, the one
// answer the round, the acceptor, the sync route and the door ask.

// Redeeming a link, U2's (docs/DESIGN.md §6): the route served on the
// second ALPN, and the joiner's call to it.
pub mod redeem;

// The record over loopback, U3's (docs/PLAN.md §4): the rail's append, log and live doors, on a loopback-only listener,
// and the live lane's fan-out.
pub mod api;
pub mod live;
pub mod rail;
// What an app asks beside the record, u5-1's (docs/DESIGN.md §3): the groups this computer holds and what their people
// lend, on the loopback listener.
pub mod surface;
// Every lend at an origin of its own on this computer's loopback, u5-2's
// (docs/DESIGN.md §3, "Lent apps", call 1), on the same listener.
/// The home page at `svrngs.localhost` (sup-2).
pub mod home;
pub mod origin;
// A browser told from a program at both: an open's session, or the token.
mod session;
// Where this computer is, and on which network: the router's hardware
// address, this computer's address there, a caller's (the room; the door).
pub mod network;
// Whose a socket on this computer is: the account holding it (LEND_OWNER.md §2); and a share's port as read for its
// binding (SHARE_BINDING).
pub mod uid;
// The systemd user unit a lend's program runs in: named, granted and
// renewed through its restarts (svrn-docs KEEP_SHARING_ON_RESTART).
pub mod job;
// What this computer keeps running: Keeper's one controller, driven here,
// and what svrngs layers over it (keep.rs); where Keeper's controller builds.
#[cfg(unix)]
pub mod keep;
// Which of a group's apps this computer keeps for it, read from the
// group's record by Give's fold, beside the controller it keeps them by.
#[cfg(unix)]
pub mod custody;
// Which program may receive a share's traffic: Eudoxia's decisions over what `uid` read; here as `iroh::PortRead` and
// `lend::Approved` carry its types.
pub use eudoxia_community::binding;
// The room, u6-1's (docs/DESIGN.md §3, "The room"): the lends a person
// turns on, served by the running node on the network each was turned on at.
pub mod room;
// Play, give-play's (svrn-docs rings/current/GIVE.md §6): a port a member
// lends, opened on this computer's 127.0.0.1 while its person has Play on.
pub mod play;
// What a lend is decided from: the probe, the well-known table (v1ui-lend (a)).
pub mod plan;
pub mod share;
// How a lent service says it is used: its own links on `/`, read for `svrngs check` and at its lender's yes.
pub mod described;
// What the app contract marks deprecated, told so, and its uses counted (INTERFACE §15.3).
pub mod going;
// A lend's code, shown to the groups it reaches on its lender's yes: the rules, the walk, and the routes reading it.
pub mod source;

// The member door, U3's (docs/PLAN.md §4): the route carrying a member's request to a lend's service, the declaration,
// and the lender's secret.
pub mod declared;
// The one HTTP client the command's page check and the update share.
pub mod door;
// What this computer keeps of its lends' story: starts, writes, the door's
// verdicts and a friend's lend's answers, in events.jsonl.
pub mod events;
pub mod http;
pub mod lend;
// A device that runs iroh, lent by its ticket through a pipe of the node's.
pub mod device;
// A borrow link: the key a group borrows one lend by (borrow-link).
pub mod borrow;

// The node, U1's (docs/PLAN.md §4): the rail, the endpoint, the accept loop
// serving the sync route and the round, in place of upstream's `RailsDaemon`.
pub mod folder;
// A group's seed kept on this computer, and the group kept (start-group).
pub mod group;
// Where this computer meets its groups, in tiers (relay fallbacks).
pub mod invite;
mod publication;
pub mod tiers;
// The WebRTC path: the carrier and, in the node's half, the offer it
// answers (webrtc-node; RELAY_COMMONS design 4).
pub mod webrtc;
// Joining a group by its link (arch-command (a)).
pub mod join;
pub mod node;
// Sign in with svrngs: the lender's ES256 key and the tokens it signs.
pub mod oidc;
// Removal as this computer's person asks it (U7, DESIGN §6).
pub mod removal;
// This build's version, which every answer a page reads carries, and the
// one check made of it (arch-version); the page compiles it too.
pub mod version;
// The release's examples, which the home page's Add an app installs (docs/EXAMPLE_DISTRIBUTION.md).
pub mod pack;
// The newest svrngs from the page this computer came from, and the home
// page's update button (PLAN §1, the update row).
pub mod update;

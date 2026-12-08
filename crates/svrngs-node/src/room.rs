// SPDX-License-Identifier: AGPL-3.0-or-later
//! The room (u6-1; DESIGN §3): lends served to this computer's own network at a private address, only on the network
//! each was turned on at.

use std::net::{Ipv4Addr, SocketAddr};

use serde::{Deserialize, Serialize};
use svrngs_core::pass::Label;

use crate::lend::LendName;
use crate::network::{Network, Unread};
use crate::Person;

pub(crate) mod kept;
pub(crate) mod owner;
pub(crate) mod route;

pub use owner::{withdraw, withdraw_stopped};

/// Where the room is read and turned on and off: the home page's button
/// and `svrngs room` (cli.rs) ask here.
pub const ROUTE: &str = "/v1/room";

/// The file in the data dir that keeps which lends are on for the room.
pub const ROOM_FILE: &str = "room.json";

/// The room's port for `label`: the same every run, so a device is typed the address once; below macOS's ephemeral
/// range. Taken: [`Served::Taken`].
pub fn port_of(label: &Label) -> u16 {
    let h = label
        .as_str()
        .bytes()
        .fold(0u32, |h, b| h.wrapping_mul(31) ^ u32::from(b));
    40_000 + (h % 9_000) as u16
}

/// Connect's port for a lend at an address: below Linux's own range (32768 up) too, as no address of these was
/// saved before they had ports.
pub fn page_port_of(label: &Label) -> u16 {
    20_000 + port_of(label) % 5_000
}

/// Where a lend on for the room is now: a closed set (AGENTS 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Served {
    /// Served at this address, to this computer's network.
    At(SocketAddr),
    /// This computer is on another network than the one it was turned on at.
    Elsewhere,
    /// Which network this computer is on cannot be read.
    Unread,
    /// This computer has no private address on its network ([`pick`]).
    NoAddress,
    /// Another program on this computer holds its port.
    Taken,
}

impl Served {
    /// The one wording the home page and `svrngs room` say: served, only where; exposure and to whom are said beside it
    /// (#25: a state, not a sentence).
    pub fn said(&self) -> String {
        match self {
            Served::At(at) => format!("Type http://{at}/ into an app or a browser on a device on this WiFi, such as your TV, a phone or another computer."),
            Served::Elsewhere => "Closed for now: this computer is on another WiFi than the one where you turned it on. It opens again when you are there again.".into(),
            Served::Unread => "Closed for now: this computer cannot tell which WiFi it is on, so it opens it to nobody.".into(),
            Served::NoAddress => "Closed for now: this computer is on no WiFi or home network. Join one, or plug it in.".into(),
            Served::Taken => "Closed for now: another program on this computer holds the port it needs. Stop that program, and it opens again.".into(),
        }
    }

    /// [`Served::said`], plus, when a VPN carries the traffic, that it may keep local devices out and what to allow;
    /// the VPN's settings are its person's.
    pub fn said_beside(&self, tunnel: Option<&str>) -> String {
        const VPN: &str = " This computer's traffic goes through a VPN, which may keep devices on this WiFi from reaching it: if one cannot open it, allow local network sharing (LAN access) in your VPN's settings.";
        match (self, tunnel) {
            (Served::At(_), Some(_)) => self.said() + VPN,
            _ => self.said(),
        }
    }
}

/// Whether a lend turned on at `kept` is served at `port` now: only on the network it was turned on at, never on an
/// unreadable one. Pure.
pub fn serves(
    kept: &Network,
    now: Result<&Network, &Unread>,
    at: Option<Ipv4Addr>,
    port: u16,
) -> Served {
    let served = match (now, at) {
        (Err(_), _) => Served::Unread,
        (Ok(now), _) if now != kept => Served::Elsewhere,
        (Ok(_), None) => Served::NoAddress,
        (Ok(_), Some(at)) => Served::At(SocketAddr::new(at.into(), port)),
    };
    tracing::debug!(target: "room", ?kept, ?now, ?at, ?served, "room: served only on the network it was turned on at, and only one read");
    served
}

/// A lend on for the room, as [`ROOM_FILE`] keeps it: the lender's key, the
/// lend's name, and the network it was turned on at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct On {
    key: String,
    name: LendName,
    network: Network,
}

/// A lend on for the room, as [`ROUTE`] answers it: whose it is (`None` if no held group names the key), its name,
/// where served or why not, in words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InRoom {
    pub person: Option<Person>,
    pub key: String,
    pub name: LendName,
    pub served: Served,
    pub said: String,
}

/// What the room is asked at [`ROUTE`].
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RoomAsk {
    /// Every lend of these names, lent to this computer now or on already:
    /// `svrngs room <name>...`.
    Names(Vec<LendName>),
    /// The lend `name` of the computer whose key is `key`, turned on: the
    /// home page's button.
    On { key: String, name: LendName },
    /// That lend, turned off.
    Off { key: String, name: LendName },
}

/// A change to the room, sent to its owner.
pub(crate) type Turn = kept::Turn<On>;

#[cfg(test)]
#[path = "room_tests.rs"]
mod tests;

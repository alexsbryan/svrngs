// SPDX-License-Identifier: AGPL-3.0-or-later
//! Where this computer is and on which network, for "the network where this was set" and "a caller on my network"
//! (DESIGN §3, "The room").

use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// How often a caller re-reads the network: the room's listeners and WebRTC sockets hold a read this long, the longest
/// either stays on a network left.
pub const LOOK_EVERY: Duration = Duration::from_secs(5);

/// A device's hardware (MAC) address: six bytes, said as six pairs of hex
/// digits, `e4:f4:c6:0a:5e:a1`, and kept so.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct HardwareAddress([u8; 6]);

impl HardwareAddress {
    /// Parses six hex octets between colons, one digit or two (macOS writes `a` for `0a`); `None` otherwise, and for
    /// all zeros (an unresolved ARP entry).
    pub fn parse(text: &str) -> Option<Self> {
        let octets = text.split(':').map(|o| u8::from_str_radix(o, 16).ok());
        let octets: [u8; 6] = octets.collect::<Option<Vec<u8>>>()?.try_into().ok()?;
        (octets != [0; 6]).then_some(Self(octets))
    }
}

impl std::fmt::Display for HardwareAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [a, b, c, d, e, g] = self.0;
        write!(f, "{a:02x}:{b:02x}:{c:02x}:{d:02x}:{e:02x}:{g:02x}")
    }
}

impl From<HardwareAddress> for String {
    fn from(address: HardwareAddress) -> String {
        address.to_string()
    }
}

impl TryFrom<String> for HardwareAddress {
    type Error = String;
    fn try_from(text: String) -> Result<Self, String> {
        Self::parse(&text).ok_or(text)
    }
}

/// A network, by its router's hardware address: what tells home from a
/// café whose router gives this computer the same private address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Network(pub HardwareAddress);

/// Why the network this computer is on cannot be read: a closed set
/// (AGENTS 9), so a caller can say which.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unread {
    /// No default route, or no router on it.
    NoRouter,
    /// The outward route is a tunnel and several networks beside it have a router (WiFi and cable): which one the
    /// devices are on is not told, so not guessed.
    SeveralNetworks,
    /// The router's hardware address is not kept here, or not resolved.
    NoHardwareAddress,
    /// The read stopped before it answered.
    Stopped,
}

/// Where this computer is now: its network or why unreadable, its address for nearby devices ([`pick`]), and the VPN
/// tunnel its outward route uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Here {
    pub network: Result<Network, Unread>,
    pub address: Option<Ipv4Addr>,
    pub tunnel: Option<String>,
}

/// The interface whose router names this computer's network, and the outward tunnel when that differs: a VPN moves
/// traffic, not which network it's on.
pub fn lan<'a>(
    default: Option<&'a Face>,
    all: &'a [Face],
) -> Result<(&'a Face, Option<&'a str>), Unread> {
    if let Some(face) = default.filter(|f| on_a_network(f)) {
        return Ok((face, None));
    }
    let tunnel = default.filter(|f| tunnel(f)).map(|f| f.name.as_str());
    let beside: Vec<&Face> = all.iter().filter(|f| on_a_network(f)).collect();
    tracing::debug!(target: "network", default = ?default.map(|f| &f.name), ?tunnel, beside = ?beside.iter().map(|f| &f.name).collect::<Vec<_>>(),
        "network: the outward route's interface when it is on a network, else the one beside it that is, or why none");
    match beside[..] {
        [one] => Ok((one, tunnel)),
        [] => Err(Unread::NoRouter),
        _ => Err(Unread::SeveralNetworks),
    }
}

/// An interface, as netdev reads it.
pub type Face = netdev::Interface;

/// Whether a router on `face` can be told by its hardware address: an interface on a network devices stand on, not a
/// tunnel to one far off.
fn on_a_network(face: &Face) -> bool {
    face.is_up() && !face.is_loopback() && !tunnel(face) && router_of(face).is_some()
}

/// Point-to-point, as every tunnel is (WireGuard's and OpenVPN's tun on
/// Linux, macOS's utun), or with no hardware address, which none has.
fn tunnel(face: &Face) -> bool {
    face.is_point_to_point() || face.mac_addr.is_none_or(|m| m.octets() == [0; 6])
}

/// `face`'s router, the default route's gateway on it.
fn router_of(face: &Face) -> Option<Ipv4Addr> {
    face.gateway.as_ref()?.ipv4.first().copied()
}

/// Where this computer is now ([`Here`]): the interface [`lan`] picks, its router's hardware address and its address
/// there. The one read, never a guess.
pub fn here() -> Here {
    let (default, all) = (netdev::get_default_interface(), netdev::get_interfaces());
    let chosen = lan(default.as_ref().ok(), &all);
    let face = chosen.as_ref().ok().map(|(f, _)| *f);
    let listed: Vec<IpAddr> =
        face.map_or(vec![], |f| f.ipv4.iter().map(|n| n.addr().into()).collect());
    let tunnel = chosen.as_ref().ok().and_then(|(_, t)| t.map(String::from));
    let network = chosen.and_then(|(f, _)| {
        router_hardware(f)
            .map(Network)
            .ok_or(Unread::NoHardwareAddress)
    });
    tracing::debug!(target: "network", error = ?default.err(), ?network, ?listed, ?tunnel, "network: read by its router's hardware address, or why not");
    Here {
        network,
        address: pick(&listed, route()),
        tunnel,
    }
}

/// [`here`], read off the async runtime, as its callers ask it.
pub async fn now() -> Here {
    let read = tokio::task::spawn_blocking(here).await;
    read.unwrap_or(Here {
        network: Err(Unread::Stopped),
        address: None,
        tunnel: None,
    })
}

/// `face`'s router's hardware address; on Windows, which keeps no ARP file, the one netdev resolved by SendARP
/// (netdev-0.45.0), all zeros unresolved.
#[cfg(windows)]
fn router_hardware(face: &Face) -> Option<HardwareAddress> {
    let mac = face.gateway.as_ref()?.mac_addr.octets();
    (mac != [0; 6]).then_some(HardwareAddress(mac))
}
#[cfg(not(windows))]
fn router_hardware(face: &Face) -> Option<HardwareAddress> {
    hardware_in(&routers(&face.name)?, router_of(face)?)
}

/// Where this computer keeps its router's hardware address: macOS, configd via `scutil` (the ARP table is hidden from
/// programs); Linux, `/proc/net/arp`.
#[cfg(target_os = "macos")]
fn routers(iface: &str) -> Option<String> {
    use std::process::{Command, Stdio};
    let scutil = |command: &str| {
        let mut scutil = Command::new("/usr/sbin/scutil");
        let mut scutil = (scutil.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()).ok()?;
        std::io::Write::write_all(&mut scutil.stdin.take()?, format!("{command}\n").as_bytes())
            .ok()?;
        String::from_utf8(scutil.wait_with_output().ok()?.stdout).ok()
    };
    service_on(iface, scutil)
}
#[cfg(not(any(target_os = "macos", windows)))]
fn routers(_iface: &str) -> Option<String> {
    std::fs::read_to_string("/proc/net/arp").ok()
}

/// The IPv4 state of the network service on `iface` via `scutil`: the primary's when on `iface`, else the one naming
/// `iface` (a VPN's is primary).
#[cfg(any(target_os = "macos", test))]
fn service_on(iface: &str, scutil: impl Fn(&str) -> Option<String>) -> Option<String> {
    // The value `scutil` prints after `key : ` in `text`.
    let value = |text: &str, key: &str| {
        text.lines()
            .find_map(|l| Some(l.trim().strip_prefix(key)?.to_string()))
    };
    let global = scutil("show State:/Network/Global/IPv4")?;
    let primary =
        value(&global, "PrimaryService : ").map(|s| format!("State:/Network/Service/{s}/IPv4"));
    let listed = scutil("list State:/Network/Service/[^/]+/IPv4").unwrap_or_default();
    let keys = listed
        .lines()
        .filter_map(|l| Some(l.split(" = ").nth(1)?.trim().to_string()));
    let on = |state: &String| value(state, "InterfaceName : ").as_deref() == Some(iface);
    let mut services = primary.into_iter().chain(keys);
    let found = services.find_map(|key| scutil(&format!("show {key}")).filter(on));
    tracing::debug!(target: "network", iface, found = found.is_some(), "network: the service on the interface, the primary's first");
    found
}

/// The hardware address of `router` in `text`: configd's `ARPResolvedHardwareAddress` (macOS) or its ARP row (Linux);
/// `None` if absent or all zeros.
pub fn hardware_in(text: &str, router: Ipv4Addr) -> Option<HardwareAddress> {
    let router = router.to_string();
    let word = text
        .lines()
        .find_map(|l| match l.split_whitespace().collect::<Vec<_>>()[..] {
            ["ARPResolvedHardwareAddress", ":", mac] => Some(mac),
            [ip, _, _, mac, ..] if ip == router => Some(mac),
            _ => None,
        })?;
    HardwareAddress::parse(word)
}

/// Whether `a` is in 100.64.0.0/10, the carrier-shared range (RFC 6598) Tailscale gives its addresses from.
pub(crate) fn shared(a: Ipv4Addr) -> bool {
    let [first, second, ..] = a.octets();
    first == 100 && (second & 0b1100_0000) == 0b0100_0000
}

/// The private IPv4 address a room's devices reach this computer at, the route's first; never loopback,
/// link-local, tailscale's ([`shared`]) or public.
pub fn pick(listed: &[IpAddr], route: Option<IpAddr>) -> Option<Ipv4Addr> {
    let v4 = |a: &IpAddr| match a.to_canonical() {
        IpAddr::V4(v4) if v4.is_private() && !shared(v4) => Some(v4),
        _ => None,
    };
    let private: Vec<Ipv4Addr> = listed.iter().filter_map(v4).collect();
    let routed = route.as_ref().and_then(v4).filter(|r| private.contains(r));
    let picked = routed.or((private.len() == 1).then(|| private[0]));
    tracing::debug!(target: "network", ?listed, ?route, ?private, ?picked, "network: the address picked — the route's if private and listed, else the one private, else none");
    picked
}

/// The address this computer's outward route leaves from: a UDP socket connected to a public address, which sends
/// nothing (upstream's fallback).
#[expect(clippy::disallowed_methods, reason = "dial: the route out")]
pub fn route() -> Option<IpAddr> {
    let probe = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    probe.connect("1.1.1.1:80").ok()?;
    probe.local_addr().ok().map(|a| a.ip())
}

/// Where the door guesses a viewer is, from their path's address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whereabouts {
    /// In the lender's home: a private, link-local or unique-local address.
    Home,
    /// Anywhere else — a public address, a relayed path, or no path seen.
    Away,
}

/// Home when `addr` is private, link-local or unique-local (IPv4-mapped read as IPv4); else away, loopback included.
/// `None`: a relay or no address seen.
pub fn guess(addr: Option<IpAddr>) -> Whereabouts {
    let home = match addr.map(|a| a.to_canonical()) {
        Some(IpAddr::V4(v4)) => v4.is_private() || v4.is_link_local(),
        Some(IpAddr::V6(v6)) => v6.is_unique_local() || v6.is_unicast_link_local(),
        None => false,
    };
    if home {
        Whereabouts::Home
    } else {
        Whereabouts::Away
    }
}

#[cfg(test)]
#[path = "network_tests.rs"]
mod tests;

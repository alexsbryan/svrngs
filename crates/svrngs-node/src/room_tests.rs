//! The room door's decisions, over planted inputs (the u6-1 row): the
//! address picked from an interface list a node built on loopback alone
//! cannot show, and the request let in or refused, by its caller and by
//! the address it asks for. The listeners themselves
//! are judged in `tests/room.rs`.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use axum::extract::ConnectInfo;
use axum::http::header::HOST;
use axum::http::{Request, StatusCode};
use axum::middleware::Next;
use tower::ServiceExt;

use super::owner::{from_this_network, IN_ROOM};
use super::{serves, Served};
use crate::network::{pick, HardwareAddress, Network, Unread};

fn ips(raw: &[&str]) -> Vec<IpAddr> {
    raw.iter().map(|a| a.parse().unwrap()).collect()
}

/// Loopback, a container's bridge, tailscale, public, link-local and the
/// home network's, tailscale first, as `ip_addrs()` may list them.
const EVERY: [&str; 7] = [
    "100.101.12.7",
    "127.0.0.1",
    "172.17.0.1",
    "203.0.113.9",
    "169.254.10.3",
    "192.168.1.4",
    "fe80::1",
];

/// **The private LAN's address, or none.** With the route leaving by the
/// home network, that address, never tailscale's though it is listed first,
/// nor the bridge's, though it is private too; with the route unknown and
/// the bridge beside the LAN, absence, never a guess; with the bridge gone,
/// the one private address; with no private address at all, absence.
/// Planted, each watched failing: tailscale picked first (`is_shared`
/// accepted beside `is_private`), and the first private listed taken over
/// the route's.
#[test]
fn picks_the_private_lan_address_or_none() {
    let every = ips(&EVERY);
    let lan = Some("192.168.1.4".parse().unwrap());
    assert_eq!(
        pick(&every, lan).map(|a| a.to_string()).as_deref(),
        Some("192.168.1.4")
    );
    assert_eq!(
        pick(&every, None),
        None,
        "the bridge and the LAN, and no route to tell them apart"
    );
    let no_bridge = ips(&[
        "100.101.12.7",
        "127.0.0.1",
        "203.0.113.9",
        "169.254.10.3",
        "192.168.1.4",
    ]);
    assert_eq!(
        pick(&no_bridge, None).map(|a| a.to_string()).as_deref(),
        Some("192.168.1.4")
    );
    let tailscale = Some("100.101.12.7".parse().unwrap());
    assert_eq!(
        pick(&no_bridge, tailscale)
            .map(|a| a.to_string())
            .as_deref(),
        Some("192.168.1.4")
    );
    let none = ips(&[
        "100.101.12.7",
        "127.0.0.1",
        "203.0.113.9",
        "169.254.10.3",
        "fe80::1",
    ]);
    assert_eq!(pick(&none, tailscale), None, "no private address: absent");
    assert_eq!(pick(&none, Some("203.0.113.9".parse().unwrap())), None);
    assert_eq!(pick(&[], None), None);
}

/// The address the room door under test is bound at, and says to type.
const AT: &str = "192.168.1.4:40123";

/// What the room door bound at [`AT`] answers a caller at `caller`, or
/// with no address, asking for `host` in its `Host`, or with none.
async fn answered(caller: Option<&str>, host: Option<&str>) -> StatusCode {
    let mut request = Request::new(axum::body::Body::empty());
    if let Some(host) = host {
        request.headers_mut().insert(HOST, host.parse().unwrap());
    }
    answered_to(caller, request).await
}

/// What the room door bound at [`AT`] answers `request` from `caller`.
async fn answered_to(caller: Option<&str>, mut request: Request<axum::body::Body>) -> StatusCode {
    let at: SocketAddr = AT.parse().unwrap();
    let door = move |request, next: Next| from_this_network(at, request, next);
    let routes = axum::Router::new()
        .fallback(|| async { "the lend" })
        .layer(axum::middleware::from_fn(door));
    if let Some(caller) = caller {
        let addr: SocketAddr = caller.parse().unwrap();
        request.extensions_mut().insert(ConnectInfo(addr));
    }
    routes.oneshot(request).await.unwrap().status()
}

/// **A request from off this network is refused** (the u6-1 row): a
/// public caller, a tailscale one, loopback and one whose address is
/// unknown are refused 403; one on the home network is let in. Planted,
/// watched failing: an off-network source let in (the check answering
/// every caller).
#[tokio::test]
async fn a_caller_off_this_network_is_refused() {
    for off in ["203.0.113.9:5000", "100.101.12.7:5000", "127.0.0.1:5000"] {
        let refused = answered(Some(off), Some(AT)).await;
        assert_eq!(refused, StatusCode::FORBIDDEN, "{off}");
    }
    let unknown = answered(None, Some(AT)).await;
    assert_eq!(unknown, StatusCode::FORBIDDEN, "no address");
    let home = answered(Some("192.168.1.9:5000"), Some(AT)).await;
    assert_eq!(home, StatusCode::OK);
}

/// **A request not addressed to the room by its address is refused**,
/// though its caller is on this network: one whose `Host` is a name, at
/// the room's port or none, the room's address at another port, another
/// private address, or no `Host` at all, is refused 403 before any lend
/// is reached; one whose `Host` is the address the room is bound at, the
/// one it says to type (`Served::said`), is let in, and so is one naming
/// that address in its target alone, as HTTP/2 does. Planted, watched
/// failing on 096fd6a6f: the door judging the caller's address alone,
/// which let `Host: evil.example:40123` in.
#[tokio::test]
async fn a_request_not_addressed_to_the_room_is_refused() {
    let home = Some("192.168.1.9:5000");
    let names = [
        "evil.example:40123",
        "evil.example",
        "localhost:40123",
        "192.168.1.4:80",
        "192.168.1.4",
        "192.168.1.5:40123",
    ];
    for host in names {
        let refused = answered(home, Some(host)).await;
        assert_eq!(refused, StatusCode::FORBIDDEN, "{host}");
    }
    assert_eq!(answered(home, None).await, StatusCode::FORBIDDEN, "no Host");
    assert_eq!(answered(home, Some(AT)).await, StatusCode::OK);
    let target = Request::get(format!("http://{AT}/")).body(axum::body::Body::empty());
    assert_eq!(answered_to(home, target.unwrap()).await, StatusCode::OK);
}

/// **Served only on the network it was turned on at, and one read** (the
/// operator: kept across restarts, on the home network alone). Turned on
/// at home's router: on home's, with an address, served there at its port;
/// on a café's router, though this computer has the same address there,
/// not served, `Elsewhere`; with the network unread, not served, `Unread`
/// (AGENTS 6: never a guess); at home with no private address,
/// `NoAddress`. Each said in a person's words, the one wording the page
/// and the command say. Planted, each watched failing: the network not
/// compared (`now != kept` dropped), and an unread one read as home's.
#[test]
fn served_only_on_the_network_it_was_turned_on_at() {
    let home = Network(HardwareAddress::parse("e4:f4:c6:0a:5e:a1").unwrap());
    let cafe = Network(HardwareAddress::parse("02:00:5e:00:53:01").unwrap());
    let at: Ipv4Addr = "192.168.1.4".parse().unwrap();
    let served = SocketAddr::new(at.into(), 41_234);
    assert_eq!(
        serves(&home, Ok(&home), Some(at), 41_234),
        Served::At(served)
    );
    assert_eq!(
        serves(&home, Ok(&cafe), Some(at), 41_234),
        Served::Elsewhere
    );
    assert_eq!(
        serves(&home, Err(&Unread::NoHardwareAddress), Some(at), 41_234),
        Served::Unread
    );
    assert_eq!(serves(&home, Ok(&home), None, 41_234), Served::NoAddress);
    assert!(Served::Elsewhere.said().contains("another WiFi"));
    assert!(Served::Unread.said().contains("cannot tell which WiFi"));
    assert!(Served::At(served)
        .said()
        .contains("http://192.168.1.4:41234/"));
    // Served while a VPN carries the traffic, it says the VPN may refuse
    // the devices here and what to allow in it; closed, nothing of a VPN.
    let beside = Served::At(served).said_beside(Some("wg0-mullvad"));
    assert!(beside.starts_with(&Served::At(served).said()));
    assert!(beside.contains("allow local network sharing"));
    assert_eq!(
        Served::At(served).said_beside(None),
        Served::At(served).said()
    );
    assert_eq!(
        Served::Unread.said_beside(Some("wg0-mullvad")),
        Served::Unread.said()
    );
}

/// **The room door consents to no entry.** Its one check is of the
/// caller's address and the one it asks for, which prove no person, so a lend's answer there naming entries
/// to write as this computer's person is refused, of every kind, and says
/// so (`origin::Unconsented::NetworkOnly`). Planted, watched failing: the
/// room's value set to `Appending::Granted`, what `origin::reach` assumed
/// when a door named none.
#[test]
fn the_room_door_consents_to_no_entry() {
    use crate::origin::{Appending, Unconsented};
    for kind in ["events", "Money", "model"] {
        let kind = crate::lend::Program::parse(kind).unwrap();
        assert!(!IN_ROOM.permits(&kind), "{kind:?} written from the room");
    }
    assert!(matches!(
        IN_ROOM,
        Appending::Denied(Unconsented::NetworkOnly)
    ));
}

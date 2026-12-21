// SPDX-License-Identifier: AGPL-3.0-or-later
//! Play (GIVE.md §3, §6): a lent UDP or TCP port opened on 127.0.0.1 at the lend's stable port; closed while off or
//! once Alex leaves the group.

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

#[path = "common/made.rs"]
mod made;
#[path = "../../svrngs-node/tests/common/timing.rs"]
mod timing;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;
use std::time::Duration;

use serde_json::{json, Value};
use svrngs::group::{Name, Seed};
use svrngs_core::pass::Label;
use svrngs_node::iroh::{EndpointAddr, MemoryLookup, RelayConfig};
use svrngs_node::link::Link;
use svrngs_node::node::Node;
use svrngs_node::{actor_of, SigningKey};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::time::timeout;

/// How long a wait in these tests holds before it says what it waited for
/// did not come: the hang guard (common/timing.rs), never the claim.
const WAIT: Duration = timing::HANG_GUARD;

fn no_relay() -> RelayConfig {
    RelayConfig {
        relay_urls: Vec::new(),
        n0_services: false,
        loopback_only: true,
    }
}

fn name(s: &str) -> Name {
    Name::parse(s).unwrap()
}

fn signing(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

async fn start(seed: u8, dir: &Path) -> Node {
    Node::start(
        dir.to_path_buf(),
        signing(seed),
        &no_relay(),
        svrngs::group::seed_text,
        "127.0.0.1:0".parse().unwrap(),
    )
    .await
    .expect("a node starts")
}

/// Where `node` is reached on 127.0.0.1.
fn at(node: &Node) -> EndpointAddr {
    let mut addr = EndpointAddr::new(node.endpoint().id());
    for mut a in node.endpoint().bound_sockets() {
        if a.ip().is_unspecified() {
            a.set_ip(Ipv4Addr::LOCALHOST.into());
        }
        addr = addr.with_ip_addr(a);
    }
    addr
}

/// `node` told where `other` listens, as an address lookup would.
fn knows(node: &Node, other: &Node) {
    let book = MemoryLookup::new();
    book.add_endpoint_info(at(other));
    node.endpoint().address_lookup().unwrap().add(book);
}

/// Sam (key 1) makes house and lets Alex (key 2) in by Sam's link.
async fn house(sam: &Path, alex: &Path) -> (Node, Node, Seed) {
    let sam = start(1, sam).await;
    let made = made::new_group(&sam, name("house"), name("Sam"), None, &[]);
    let (seed, printed) = made.await.expect("Sam makes house");
    let alex = start(2, alex).await;
    knows(&alex, &sam);
    knows(&sam, &alex);
    let link = Link::parse(&printed.client).unwrap();
    let joined = made::join_group(&alex, &link, &name("Alex")).await;
    joined.expect("Alex is let in");
    (sam, alex, seed)
}

/// A UDP program on Sam's computer that answers each packet with itself.
async fn udp_echo() -> u16 {
    let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let port = socket.local_addr().unwrap().port();
    tokio::spawn(async move {
        let mut buf = vec![0; 65_535];
        while let Ok((n, from)) = socket.recv_from(&mut buf).await {
            let _ = socket.send_to(&buf[..n], from).await;
        }
    });
    port
}

/// A TCP program on Sam's computer that answers each connection with what
/// it is sent.
async fn tcp_echo() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut c, _)) = listener.accept().await {
            tokio::spawn(async move {
                let (mut from, mut to) = c.split();
                let _ = tokio::io::copy(&mut from, &mut to).await;
            });
        }
    });
    port
}

/// Sam lends `port` as `name`, a raw port of the way `raw` says, as
/// `svrngs share <port> --udp` or `--tcp` declares it, lent to the groups
/// Sam holds.
fn lend(sam: &Path, lend: &str, port: u16, raw: &str) {
    let lends = svrngs_node::lend::lends_dir(sam);
    std::fs::create_dir_all(&lends).unwrap();
    let groups: Vec<_> = svrngs::group::groups(sam).iter().map(|s| s.id()).collect();
    let body = json!({ "port": port, "raw": raw, "kind": "echo", "limit": 3, "groups": groups });
    std::fs::write(
        lends.join(format!("{lend}.json")),
        svrngs_node::node::approving(&body),
    )
    .unwrap();
}

/// Where Alex's computer opens Sam's `lend`: the room's port for its label.
fn kept(lend: &str) -> SocketAddr {
    let label = Label::of(signing(1).verifying_key().as_bytes(), lend);
    (Ipv4Addr::LOCALHOST, svrngs_node::room::port_of(&label)).into()
}

/// Where Alex's computer serves Sam's `lend` at an address: Connect's port for its label.
fn served(lend: &str) -> SocketAddr {
    let label = Label::of(signing(1).verifying_key().as_bytes(), lend);
    (Ipv4Addr::LOCALHOST, svrngs_node::room::page_port_of(&label)).into()
}

/// `/v1/play` on `node`, as the home page asks it: `ask` posted, or the
/// Plays read, as you; its status and its answer.
async fn play(node: &Node, ask: Option<Value>) -> (u16, Value) {
    let (status, body) = node.ask_as_you("/v1/play", ask).await;
    (
        status,
        serde_json::from_str(&body).unwrap_or(Value::String(body)),
    )
}

/// Play turned `on` (or `off`) for Sam's `lend` on Alex's computer.
fn turn(on: &str, lend: &str) -> Option<Value> {
    Some(json!({ on: { "key": actor_of(&signing(1)), "name": lend } }))
}

/// A packet sent to `to` from a program on Alex's computer, and what comes
/// back, half a second a try, inside the hang guard (common/timing.rs).
async fn udp_asks(to: SocketAddr, said: &[u8]) -> Option<Vec<u8>> {
    let program = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let mut buf = vec![0; 65_535];
    let began = std::time::Instant::now();
    while began.elapsed() < timing::HANG_GUARD {
        program.send_to(said, to).await.ok()?;
        let heard = timeout(Duration::from_millis(500), program.recv_from(&mut buf));
        if let Ok(Ok((n, _))) = heard.await {
            return Some(buf[..n].to_vec());
        }
    }
    None
}

/// What a TCP program on Alex's computer hears back from `to`.
async fn tcp_asks(to: SocketAddr, said: &[u8]) -> Option<Vec<u8>> {
    let mut program = TcpStream::connect(to).await.ok()?;
    program.write_all(said).await.ok()?;
    let mut heard = vec![0; said.len()];
    timeout(timing::HANG_GUARD, program.read_exact(&mut heard))
        .await
        .ok()?
        .ok()?;
    Some(heard)
}

/// Whether nothing listens at `to`, UDP and TCP: each binds there.
async fn nothing_at(to: SocketAddr) -> bool {
    UdpSocket::bind(to).await.is_ok() && TcpListener::bind(to).await.is_ok()
}

/// Within [`WAIT`], `until` holds.
async fn within<F: std::future::Future<Output = bool>>(mut until: impl FnMut() -> F) -> bool {
    timeout(WAIT, async {
        while !until().await {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .is_ok()
}

/// Play opens a lent port at its kept address, UDP or TCP as lent: nothing listens before; pressed, a program's packets
/// reach Sam's and come back.
#[tokio::test(flavor = "multi_thread")]
async fn play_opens_a_lent_port_at_its_kept_address_udp_or_tcp() {
    let (sam_dir, alex_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (_sam, alex, _) = house(sam_dir.path(), alex_dir.path()).await;
    lend(sam_dir.path(), "pudp", udp_echo().await, "udp");
    lend(sam_dir.path(), "ptcp", tcp_echo().await, "tcp");
    let (udp, tcp) = (kept("pudp"), kept("ptcp"));
    assert!(
        nothing_at(udp).await && nothing_at(tcp).await,
        "nothing listens before Play"
    );

    let (status, on) = play(&alex, turn("on", "pudp")).await;
    assert_eq!(status, 200, "{on}");
    let said = format!("Connect to {udp}");
    assert!(on.to_string().contains(&said), "{on}");
    assert_eq!(
        udp_asks(udp, b"hello by UDP").await.as_deref(),
        Some(&b"hello by UDP"[..])
    );

    let (status, on) = play(&alex, turn("on", "ptcp")).await;
    assert_eq!(status, 200, "{on}");
    assert!(
        on.to_string().contains(&format!("Connect to {tcp}")),
        "{on}"
    );
    assert_eq!(
        tcp_asks(tcp, b"hello by TCP").await.as_deref(),
        Some(&b"hello by TCP"[..])
    );
}

/// Past its end a lent port carries nothing, TCP or UDP, and an open connection is cut. Planted: the end left out of
/// door/mine.rs `facing`, `past_grace`.
#[tokio::test(flavor = "multi_thread")]
async fn a_lent_port_past_its_end_carries_nothing_and_what_is_open_is_cut() {
    let (sam_dir, alex_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (_sam, alex, _) = house(sam_dir.path(), alex_dir.path()).await;
    let lends = svrngs_node::lend::lends_dir(sam_dir.path());
    std::fs::create_dir_all(&lends).unwrap();
    let groups: Vec<_> = (svrngs::group::groups(sam_dir.path()).iter())
        .map(|s| s.id())
        .collect();
    let ends = svrngs_node::door::unix_now().unwrap() + 6;
    for (name, port, raw) in [
        ("eudp", udp_echo().await, "udp"),
        ("etcp", tcp_echo().await, "tcp"),
    ] {
        let body =
            json!({ "port": port, "raw": raw, "kind": "echo", "groups": groups, "ends": ends });
        let file = lends.join(format!("{name}.json"));
        std::fs::write(file, svrngs_node::node::approving(&body)).unwrap();
        let (status, on) = play(&alex, turn("on", name)).await;
        assert_eq!(status, 200, "{on}");
    }
    let (udp, tcp) = (kept("eudp"), kept("etcp"));
    let game = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let mut heard = vec![0; 64];
    let mut echoed = async |said: &[u8], within: Duration| {
        game.send_to(said, udp).await.unwrap();
        matches!(timeout(within, game.recv_from(&mut heard)).await, Ok(Ok(_)))
    };
    assert!(
        echoed(b"before", WAIT).await,
        "UDP is carried before its end"
    );
    let mut program = TcpStream::connect(tcp).await.unwrap();
    program.write_all(b"before").await.unwrap();
    let read = timeout(WAIT, program.read_exact(&mut [0; 6])).await;
    assert!(matches!(read, Ok(Ok(_))), "TCP is carried before its end");

    // The open connection ends, by its lender's door: nothing else closes it.
    let cut = timeout(WAIT, program.read(&mut [0; 1])).await;
    assert!(matches!(cut, Ok(Ok(0) | Err(_))), "left open: {cut:?}");
    let now = svrngs_node::door::unix_now().unwrap();
    assert!(now >= ends, "cut {} s before its end", ends - now);
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(
        !echoed(b"after", Duration::from_secs(2)).await,
        "UDP carried after its end"
    );
    let mut late = TcpStream::connect(tcp).await.unwrap();
    late.write_all(b"after").await.unwrap();
    let read = timeout(Duration::from_secs(2), late.read_exact(&mut [0; 5])).await;
    assert!(!matches!(read, Ok(Ok(_))), "TCP carried after its end");
    let said = within(|| async {
        let (_, read) = play(&alex, None).await;
        read.to_string().contains("Sam lent etcp until")
    });
    assert!(said.await, "Play says whose it was and that it ended");
}

/// Play restores both its usual port and a fixed port. Plant: the old
/// Play ignores `local_port` and keeps listening on the usual port.
#[tokio::test(flavor = "multi_thread")]
async fn play_stays_on_at_the_same_port_across_a_restart() {
    let (sam_dir, alex_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (sam, alex, _) = house(sam_dir.path(), alex_dir.path()).await;
    lend(sam_dir.path(), "rudp", udp_echo().await, "udp");
    lend(sam_dir.path(), "rtcp", tcp_echo().await, "tcp");
    let (status, on) = play(&alex, turn("on", "rudp")).await;
    assert_eq!(status, 200, "{on}");
    let to = kept("rudp");
    assert!(udp_asks(to, b"before").await.is_some(), "Play is on: {on}");

    let usual = kept("rtcp");
    let (status, on) = play(&alex, turn("on", "rtcp")).await;
    assert_eq!(status, 200, "{on}");
    assert!(tcp_asks(usual, b"usual").await.is_some(), "{on}");
    let occupied = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let fixed = occupied.local_addr().unwrap();
    let mut ask = turn("on", "rtcp").unwrap();
    ask["on"]["local_port"] = json!(fixed.port());
    let (status, on) = play(&alex, Some(ask)).await;
    assert_eq!(status, 200, "{on}");
    let tcp = on
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == "rtcp")
        .unwrap();
    assert_eq!(tcp["at"], fixed.to_string());
    assert_eq!(tcp["open"]["is"], "taken", "{tcp}");
    assert!(within(|| nothing_at(usual)).await, "old listener closes");
    drop(occupied);
    play(&alex, None).await;
    assert_eq!(
        tcp_asks(fixed, b"fixed").await.as_deref(),
        Some(&b"fixed"[..])
    );

    drop(alex);
    assert!(
        within(|| async { nothing_at(to).await && nothing_at(fixed).await }).await,
        "neither port listens while svrngs is off"
    );
    // Restart from a copy of the data dir: a node dropped in-process leaves a blocking task, so a start on the same dir
    // hangs (`BlockingPool::shutdown`).
    let again = tempfile::tempdir().unwrap();
    let copied = std::process::Command::new("cp")
        .arg("-R")
        .arg(alex_dir.path().join("."))
        .arg(again.path())
        .status();
    assert!(copied.unwrap().success());
    let alex = start(2, again.path()).await;
    knows(&alex, &sam);
    let again = within(|| async { udp_asks(to, b"after").await.as_deref() == Some(&b"after"[..]) });
    assert!(
        again.await,
        "Play is on again at {to}: {:?}",
        play(&alex, None).await
    );
    play(&alex, None).await;
    assert_eq!(
        tcp_asks(fixed, b"again").await.as_deref(),
        Some(&b"again"[..])
    );
    play(&alex, turn("off", "rtcp")).await;
    assert!(
        within(|| nothing_at(fixed)).await,
        "Stop closes the fixed port"
    );
}

/// Stop unbinds the port and nothing listens while off: a raw port carries no token, so a stray listener lets any local
/// program reach Sam's lend as Alex.
#[tokio::test(flavor = "multi_thread")]
async fn stop_closes_it_and_nothing_listens_while_it_is_off() {
    let (sam_dir, alex_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (_sam, alex, _) = house(sam_dir.path(), alex_dir.path()).await;
    lend(sam_dir.path(), "sudp", udp_echo().await, "udp");
    lend(sam_dir.path(), "stcp", tcp_echo().await, "tcp");
    for lend in ["sudp", "stcp"] {
        let (status, on) = play(&alex, turn("on", lend)).await;
        assert_eq!(status, 200, "{on}");
    }
    assert!(tcp_asks(kept("stcp"), b"on").await.is_some());
    for lend in ["sudp", "stcp"] {
        let (status, off) = play(&alex, turn("off", lend)).await;
        assert_eq!(status, 200, "{off}");
        assert!(!off.to_string().contains(lend), "{lend} is off: {off}");
        // Stop answers before a worker aborts the socket's task on a loaded host, so the port is polled until free; a
        // listener left on still fails.
        assert!(
            within(|| nothing_at(kept(lend))).await,
            "nothing listens at {lend}'s port once off"
        );
    }
    let (_, read) = play(&alex, None).await;
    assert_eq!(read, json!([]), "no Play on");
}

/// Apart from Sam, Alex's ports stay held until Stop, a raw one saying why. Plants: no idle bind, no wait
/// for the carrier, the page let go, no accept.
#[tokio::test(flavor = "multi_thread")]
async fn a_member_who_stops_standing_is_carried_nothing_at_ports_still_held() {
    let (sam_dir, alex_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (sam, alex, seed) = house(sam_dir.path(), alex_dir.path()).await;
    lend(sam_dir.path(), "xtcp", tcp_echo().await, "tcp");
    let (page, heads) = http_ok().await;
    lend_at_an_address(sam_dir.path(), "xsite", page);
    for lend in ["xtcp", "xsite"] {
        let (status, on) = play(&alex, turn("on", lend)).await;
        assert_eq!(status, 200, "{on}");
    }
    let (to, url) = (kept("xtcp"), format!("http://{}/", served("xsite")));
    let (_, on) = play(&alex, None).await;
    assert!(tcp_asks(to, b"in").await.is_some(), "Play is on: {on}");
    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    assert_eq!(http.get(&url).send().await.unwrap().status(), 200);

    let removal = json!({ "group": seed.id(), "person": "Alex" });
    let (status, removed) = sam.ask_as_you("/v1/removals", Some(removal)).await;
    assert!((200..300).contains(&status), "{removed}");
    let apart = within(|| async {
        let (_, read) = play(&alex, None).await;
        read.to_string().matches("no group together").count() == 2
    });
    assert!(apart.await, "both say why they are closed");
    // From the look that said so, with no look after it: the carrier was waited for, then its port bound idle.
    for _ in 0..50 {
        let free = TcpListener::bind(to).await.is_ok();
        assert!(!free, "the raw lend's port is held while Play is on");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    // A program there is told at once why, and closed: never left waiting (vaultwarden run 2026-12-20, 6c).
    let mut program = TcpStream::connect(to).await.unwrap();
    let mut heard = String::new();
    let told = timeout(Duration::from_secs(1), program.read_to_string(&mut heard)).await;
    assert!(
        matches!(told, Ok(Ok(_))),
        "the held port left a program waiting: {told:?}"
    );
    assert!(heard.contains("no group together"), "{heard}");
    // Still svrngs's own answer at the page lend's port: the door's refusal, in its words.
    let refused = http.get(&url).send().await.unwrap();
    let (status, said) = (refused.status().as_u16(), refused.text().await.unwrap());
    assert_eq!(status, 403, "{said}");
    assert!(said.contains("no longer in this group"), "{said}");
    assert_eq!(
        heads.lock().unwrap().len(),
        1,
        "Sam's program was asked after Alex was removed"
    );

    for (lend, at) in [("xtcp", to), ("xsite", served("xsite"))] {
        play(&alex, turn("off", lend)).await;
        let free = within(|| nothing_at(at)).await;
        assert!(free, "Stop lets go of {lend}'s port");
    }
}

/// An HTTP program on Sam's computer: each request's head kept, and
/// answered `ok`.
async fn http_ok() -> (u16, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let heads: std::sync::Arc<std::sync::Mutex<Vec<String>>> = Default::default();
    let kept = heads.clone();
    tokio::spawn(async move {
        while let Ok((mut c, _)) = listener.accept().await {
            let kept = kept.clone();
            tokio::spawn(async move {
                let mut head = Vec::new();
                let mut byte = [0; 1];
                while !head.ends_with(b"\r\n\r\n") && c.read_exact(&mut byte).await.is_ok() {
                    head.push(byte[0]);
                }
                // svrngs's own look at whether its program answers sends
                // nothing; only a request's head is kept.
                if !head.is_empty() {
                    let head = String::from_utf8_lossy(&head).into_owned();
                    kept.lock().unwrap().push(head);
                }
                let ok = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok";
                let _ = c.write_all(ok.as_bytes()).await;
            });
        }
    });
    (port, heads)
}

/// Sam lends `port` as `name`, a lend at an address, to the groups Sam
/// holds.
fn lend_at_an_address(sam: &Path, name: &str, port: u16) {
    let lends = svrngs_node::lend::lends_dir(sam);
    std::fs::create_dir_all(&lends).unwrap();
    let groups: Vec<_> = svrngs::group::groups(sam).iter().map(|s| s.id()).collect();
    let body = json!({ "port": port, "kind": "echo", "limit": 3, "groups": groups });
    let declared = svrngs_node::node::approving(&body);
    std::fs::write(lends.join(format!("{name}.json")), declared).unwrap();
}

/// Sam's `lend` at an address with Play on for it on Alex's computer: its own origin, and the heads Sam's program got.
async fn played_at_an_address(
    lend: &str,
) -> (
    String,
    std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    [Node; 2],
    [tempfile::TempDir; 2],
) {
    let (sam_dir, alex_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (sam, alex, _) = house(sam_dir.path(), alex_dir.path()).await;
    let (port, heads) = http_ok().await;
    lend_at_an_address(sam_dir.path(), lend, port);
    let (status, on) = play(&alex, turn("on", lend)).await;
    assert_eq!(status, 200, "{on}");
    let label = Label::of(signing(1).verifying_key().as_bytes(), lend);
    let address = format!("http://{label}.localhost:{}/", alex.api_addr().port());
    assert_eq!(on[0]["at"], format!("http://{}/", served(lend)), "{on}");
    assert_eq!(
        on[0]["said"],
        format!("Connect to http://{}/.", served(lend)),
        "{on}"
    );
    (address, heads, [sam, alex], [sam_dir, alex_dir])
}

/// With Play on, a lend's address answers a local program on 127.0.0.1 and ::1, and no key header reaches Sam's.
/// Plants: v4 only; `Authorization` only.
#[tokio::test(flavor = "multi_thread")]
async fn play_lets_a_program_in_at_a_lend_s_address_on_either_loopback() {
    let (address, heads, [_sam, alex], _dirs) = played_at_an_address("chat").await;
    let host = address
        .trim_start_matches("http://")
        .split(':')
        .next()
        .unwrap()
        .to_string();
    let port = alex.api_addr().port();
    for at in [
        SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
        (std::net::Ipv6Addr::LOCALHOST, port).into(),
    ] {
        let http = reqwest::Client::builder()
            .no_proxy()
            .resolve(&host, at)
            .build()
            .unwrap();
        let asked = http
            .get(format!("{address}v1/models"))
            .bearer_auth("any-text-at-all")
            .header("X-Api-Key", "an-anthropic-key")
            .header("api-key", "an-azure-key")
            .header("X-GOOG-API-KEY", "a-google-key");
        let answer = asked.send().await.unwrap_or_else(|e| panic!("{at}: {e}"));
        let status = answer.status().as_u16();
        assert_eq!(
            (status, answer.text().await.unwrap()),
            (200, "ok".into()),
            "at {at}"
        );
    }
    let heads = heads.lock().unwrap();
    assert_eq!(heads.len(), 2, "{heads:?}");
    for key in [
        "any-text-at-all",
        "an-anthropic-key",
        "an-azure-key",
        "a-google-key",
    ] {
        assert!(!heads.iter().any(|h| h.contains(key)), "{key}: {heads:?}");
    }
}

/// Play's port for a lend at an address answers a program asking for it alone, on both loopbacks. Plants: no
/// `named`; no `paged`; kept past Stop; no ::1.
#[tokio::test(flavor = "multi_thread")]
async fn play_serves_a_lend_at_an_address_at_a_port_to_programs_asking_for_it_alone() {
    let (_named, heads, [_sam, alex], _dirs) = played_at_an_address("port").await;
    let (at, http) = (
        served("port"),
        reqwest::Client::builder().no_proxy().build().unwrap(),
    );
    let below = (20_000..25_000).contains(&at.port());
    assert!(below, "{at}: below every system's own range of ports");
    let url = format!("http://{at}/v1/models");
    let asked = http
        .get(&url)
        .bearer_auth("any-text-at-all")
        .header("X-Api-Key", "a-key");
    let answer = asked.send().await.unwrap();
    assert_eq!(
        (answer.status().as_u16(), answer.text().await.unwrap()),
        (200, "ok".into())
    );
    for (header, value) in [
        ("Host", format!("attacker.example:{}", at.port())),
        ("Host", format!("localhost:{}", at.port())),
        ("Origin", "https://attacker.example".to_string()),
        ("Sec-Fetch-Site", "none".to_string()),
    ] {
        let answer = http.get(&url).header(header, &value).send().await.unwrap();
        let (status, said) = (answer.status().as_u16(), answer.text().await.unwrap());
        assert_eq!(status, 403, "{header}: {value}: {said}");
        assert!(
            said.contains("never a page in a browser or a name"),
            "{header}: {said}"
        );
    }
    {
        let heads = heads.lock().unwrap();
        assert_eq!(
            heads.len(),
            1,
            "only the program asking for the port itself reached Sam's: {heads:?}"
        );
        assert!(
            !heads[0].contains("any-text-at-all") && !heads[0].contains("a-key"),
            "{heads:?}"
        );
    }
    // On ::1 too, so no other account's program answers `localhost` there: held, and answering its own address alone.
    let six = SocketAddr::from((std::net::Ipv6Addr::LOCALHOST, at.port()));
    let held = TcpListener::bind(six).await.is_err();
    assert!(held, "{six} is svrngs's while Play is on");
    let url = format!("http://{six}/v1/models");
    assert_eq!(http.get(&url).send().await.unwrap().status(), 200, "{url}");
    let named = http
        .get(&url)
        .header("Host", format!("localhost:{}", at.port()));
    assert_eq!(named.send().await.unwrap().status(), 403, "a name at {six}");
    let (status, off) = play(&alex, turn("off", "port")).await;
    assert_eq!(status, 200, "{off}");
    let free = within(|| async { nothing_at(at).await && nothing_at(six).await });
    assert!(free.await, "nothing listens at its port once off");
}

/// With Play on, a program reaches the lend but none of svrngs's own addresses at it, refused in words; Sam's program
/// gets nothing. Plant: V1.13.3's.
#[tokio::test(flavor = "multi_thread")]
async fn play_reaches_the_lend_and_none_of_svrngs_s_own_addresses_at_it() {
    let (address, heads, [_sam, alex], _dirs) = played_at_an_address("own").await;
    let host = address.trim_start_matches("http://").split(':').next();
    let host = host.unwrap().to_string();
    let http = reqwest::Client::builder()
        .no_proxy()
        .resolve(&host, alex.api_addr())
        .build()
        .unwrap();
    let label = host.trim_end_matches(".localhost");
    for (path, post) in [
        ("svrngs-reads".to_string(), false),
        (format!("svrngs-reads/{label}/svrngs-stop"), true),
        ("svrngs-to?lender=a&lend=b".into(), false),
        (format!("svrngs-lend/{label}/v1/models"), false),
        ("svrngs-as/a-capability/v1/models".into(), false),
    ] {
        let url = format!("{address}{path}");
        let asked = if post {
            http.post(&url)
        } else {
            http.get(&url)
        };
        let answer = asked.send().await.unwrap();
        let (status, said) = (answer.status().as_u16(), answer.text().await.unwrap());
        assert_eq!(status, 403, "{path}: {said}");
        // What does answer there, never the token it no longer takes.
        let answers = "or a program asking as you through apps/client/svrngs.mjs";
        assert!(said.contains("svrngs’s own address"), "{path}: {said}");
        assert!(said.contains(answers), "{path}: {said}");
    }
    assert!(
        heads.lock().unwrap().is_empty(),
        "Sam's program was sent one"
    );
    let models = http
        .get(format!("{address}v1/models"))
        .send()
        .await
        .unwrap();
    assert_eq!(models.text().await.unwrap(), "ok", "the lend's own path");
}

/// curl and Node reach a lend's `<label>.localhost` with Play on, resolving ::1 first on Mac and Linux; the programs on
/// PATH, as the gate image has them.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "run by name by scripts/check.sh: linux host, in the gate image"]
async fn curl_and_node_reach_a_lend_s_address_with_play_on() {
    let (address, _heads, _nodes, _dirs) = played_at_an_address("talk").await;
    // Its own origin, which each program looks up, then the port Play serves it at, which none has to.
    for url in [
        format!("{address}v1/models"),
        format!("http://{}/v1/models", served("talk")),
    ] {
        let curl = tokio::process::Command::new("curl")
            .args([
                "-sS",
                "--noproxy",
                "*",
                "-H",
                "Authorization: Bearer none",
                &url,
            ])
            .output();
        let curl = curl.await.expect("curl runs");
        let said = String::from_utf8_lossy(&curl.stdout);
        assert_eq!(
            said,
            "ok",
            "curl: {}",
            String::from_utf8_lossy(&curl.stderr)
        );
        let script = "fetch(process.argv[1], { headers: { authorization: 'Bearer none' } }).then(r => r.text()).then(t => process.stdout.write(t))";
        let node = tokio::process::Command::new("node")
            .args(["-e", script, &url])
            .output();
        let node = node.await.expect("node runs");
        let said = String::from_utf8_lossy(&node.stdout);
        assert_eq!(
            said,
            "ok",
            "node: {}",
            String::from_utf8_lossy(&node.stderr)
        );
        eprintln!("RESULT: curl and node reached {url}");
    }
}

/// python3 as another account: on Linux a uid of this one's range; on a Mac `SVRNGS_TEST_OTHER_ACCOUNT`'s,
/// by `sudo -n` after `sudo -v`.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn as_another_account() -> tokio::process::Command {
    let python = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .map(|dir| dir.join("python3"))
        .find(|p| p.is_file())
        .expect("python3 on PATH");
    #[cfg(target_os = "linux")]
    let (program, args) = (
        "unshare",
        "--map-auto --map-root-user setpriv --reuid=1 --regid=1 --clear-groups".to_string(),
    );
    #[cfg(target_os = "macos")]
    let (program, args) = (
        "sudo",
        format!(
            "-n -u {}",
            std::env::var("SVRNGS_TEST_OTHER_ACCOUNT").expect("SVRNGS_TEST_OTHER_ACCOUNT names it")
        ),
    );
    let mut command = tokio::process::Command::new(program);
    command.args(args.split(' ')).arg(python);
    command
}

/// Another account's program ([`as_another_account`]) is refused at a lend's address with Play on; on Linux
/// read by sock_diag.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[tokio::test(flavor = "multi_thread")]
#[ignore = "run by name by scripts/check.sh: linux host, in the gate image"]
async fn another_account_s_program_is_refused_at_a_lend_s_address() {
    let (address, heads, [_sam, alex], _dirs) = played_at_an_address("fond").await;
    let host = address
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_string();
    let script = "import sys, urllib.request as u\nr = u.Request('http://' + sys.argv[1] + '/v1/models', headers={'Host': sys.argv[2], 'Authorization': 'Bearer none'})\ntry:\n    print(u.urlopen(r).status, flush=True)\nexcept Exception as e:\n    print(e.code, e.read().decode(), flush=True)";
    // At its own origin on svrngs's port, then at the port Play serves it at on each loopback, asked for by that address.
    let at = served("fond");
    let six = SocketAddr::from((std::net::Ipv6Addr::LOCALHOST, at.port()));
    for (to, host) in [
        (
            format!("127.0.0.1:{}", alex.api_addr().port()),
            host.clone(),
        ),
        (at.to_string(), at.to_string()),
        (six.to_string(), six.to_string()),
    ] {
        let theirs = as_another_account()
            .args(["-I", "-c", script, &to, &host])
            .output();
        let theirs = theirs.await.expect("the other account's python3 runs");
        let said = String::from_utf8_lossy(&theirs.stdout);
        eprintln!(
            "another account's program at {host}: {said} {}",
            String::from_utf8_lossy(&theirs.stderr)
        );
        assert!(said.starts_with("403"), "{host}: {said}");
        assert!(
            said.contains("this came from another account"),
            "{host}: {said}"
        );
    }
    assert!(
        heads.lock().unwrap().is_empty(),
        "another account's program reached Sam's"
    );
    let http = reqwest::Client::builder()
        .no_proxy()
        .resolve(host.split(':').next().unwrap(), alex.api_addr())
        .build()
        .unwrap();
    let ours = http
        .get(format!("{address}v1/models"))
        .send()
        .await
        .unwrap();
    assert_eq!(ours.status(), 200, "this account's program, beside it");
    eprintln!("RESULT: another account's program refused at {address}, this account's answered");
}

/// Starts `script` (Python, `ARGS` as `args`) as another standard account: windows-probe.yml's task `svrngs-another`,
/// in `SVRNGS_TEST_ANOTHER`.
#[cfg(windows)]
async fn as_another(script: &str, args: &[String]) {
    let dir = std::env::var("SVRNGS_TEST_ANOTHER").expect("SVRNGS_TEST_ANOTHER: the task's folder");
    let out = Path::new(&dir).join("job.txt");
    // The task before this one may still hold its output open as it ends.
    let gone = within(|| async { !out.exists() || std::fs::remove_file(&out).is_ok() });
    assert!(gone.await, "the last task's output is let go");
    std::fs::write(
        Path::new(&dir).join("job.py"),
        format!("ARGS = {args:?}\n{script}"),
    )
    .unwrap();
    let run = tokio::process::Command::new("schtasks")
        .args(["/run", "/tn", "svrngs-another"])
        .output();
    let run = run.await.expect("schtasks runs");
    let refused = String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "the task did not start: {refused}");
}

/// What the program [`as_another`] started has printed, once it prints the line `until`.
#[cfg(windows)]
async fn another_said(until: &str) -> String {
    let out = Path::new(&std::env::var("SVRNGS_TEST_ANOTHER").unwrap()).join("job.txt");
    let said = || String::from_utf8_lossy(&std::fs::read(&out).unwrap_or_default()).into_owned();
    let came = within(|| async { said().lines().any(|l| l == until) }).await;
    assert!(
        came,
        "another account's program never said {until}: {}",
        said()
    );
    said()
}

/// On Windows another standard account's program is refused at a lend's port and origin, this account's answered.
/// Plant: `let_in` judging no owner.
#[cfg(windows)]
#[tokio::test(flavor = "multi_thread")]
#[ignore = "run on demand by .github/workflows/windows-probe.yml: probe=another-account, as another standard account"]
async fn another_account_s_program_on_windows_is_refused_at_a_lend_s_address() {
    let (address, heads, [_sam, alex], _dirs) = played_at_an_address("wfond").await;
    let host = address.trim_start_matches("http://").trim_end_matches('/');
    let at = served("wfond");
    let api = alex.api_addr().port().to_string();
    let asks = [api, host.to_string(), at.port().to_string(), at.to_string()];
    as_another(include_str!("another/ask.py"), &asks).await;
    let said = another_said("done").await;
    eprintln!("another account's program said:\n{said}");
    assert!(said.contains("account svrngs-another"), "{said}");
    for asked in [host, &at.to_string()] {
        let line = said.lines().find(|l| l.starts_with(&format!("{asked} ")));
        let line = line.unwrap_or_else(|| panic!("nothing said of {asked}: {said}"));
        assert!(line.starts_with(&format!("{asked} 403 ")), "{line}");
        assert!(line.contains("this came from another account"), "{line}");
    }
    assert!(
        heads.lock().unwrap().is_empty(),
        "another account's program reached Sam's"
    );
    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    let ours = http.get(format!("http://{at}/v1/models")).send();
    assert_eq!(
        ours.await.unwrap().status(),
        200,
        "this account's program, beside it"
    );
    eprintln!("RESULT: another account's program refused at {address} and at {at}, this account's answered");
}

/// On Windows another standard account binds 127.0.0.1 at no port svrngs holds, and answers no program there.
/// Plant: `SO_REUSEADDR` on svrngs's port.
#[cfg(windows)]
#[tokio::test(flavor = "multi_thread")]
#[ignore = "run on demand by .github/workflows/windows-probe.yml: probe=another-account, as another standard account"]
async fn another_account_on_windows_takes_no_port_svrngs_holds() {
    let (sam_dir, alex_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (sam, alex, seed) = house(sam_dir.path(), alex_dir.path()).await;
    lend(sam_dir.path(), "wtcp", tcp_echo().await, "tcp");
    lend(sam_dir.path(), "wudp", udp_echo().await, "udp");
    let (page, _heads) = http_ok().await;
    lend_at_an_address(sam_dir.path(), "wsite", page);
    for lend in ["wtcp", "wudp", "wsite"] {
        let (status, on) = play(&alex, turn("on", lend)).await;
        assert_eq!(status, 200, "{on}");
    }
    let removal = json!({ "group": seed.id(), "person": "Alex" });
    let (status, removed) = sam.ask_as_you("/v1/removals", Some(removal)).await;
    assert!((200..300).contains(&status), "{removed}");
    let apart = within(|| async {
        let (_, read) = play(&alex, None).await;
        read.to_string().matches("no group together").count() == 3
    });
    assert!(apart.await, "each says why it is closed");
    // Two looks apart, so what holds each raw port is its idle socket, as in the hold test above.
    tokio::time::sleep(Duration::from_millis(500)).await;
    play(&alex, None).await;

    let api = alex.api_addr().port();
    let (tcp, udp, site) = (kept("wtcp"), kept("wudp"), served("wsite"));
    let ports = [
        ("tcp", api),
        ("tcp", tcp.port()),
        ("udp", udp.port()),
        ("tcp", site.port()),
    ];
    let ports: Vec<_> = ports
        .iter()
        .flat_map(|(k, p)| [k.to_string(), p.to_string()])
        .collect();
    as_another(include_str!("another/squat.py"), &ports).await;
    let said = another_said("tried").await;
    eprintln!("another account's binds:\n{said}");
    // It answers `B` at whatever it bound: a program of this account asking 127.0.0.1 hears svrngs alone.
    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    let refused = http.get(format!("http://{site}/")).send().await.unwrap();
    let (status, body) = (refused.status().as_u16(), refused.text().await.unwrap());
    assert!(
        status == 403 && body.contains("no longer in this group"),
        "{status} {body}"
    );
    let own = http
        .get(format!("http://127.0.0.1:{api}/"))
        .send()
        .await
        .unwrap();
    assert_ne!(own.text().await.unwrap(), "B", "svrngs's own port");
    let mut program = TcpStream::connect(tcp).await.unwrap();
    let mut heard = String::new();
    let told = timeout(Duration::from_secs(1), program.read_to_string(&mut heard)).await;
    assert!(
        matches!(told, Ok(Ok(_))) && heard.contains("no group together"),
        "the held TCP port is svrngs's, telling why: {told:?} {heard}"
    );
    let program = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    program.send_to(b"out", udp).await.unwrap();
    let heard = timeout(Duration::from_secs(1), program.recv_from(&mut [0; 8])).await;
    assert!(
        !matches!(heard, Ok(Ok(_))),
        "the held UDP port answered a program"
    );

    let tried: Vec<_> = said.lines().filter(|l| l.contains(" 127.0.0.1 ")).collect();
    assert_eq!(
        tried.len(),
        8,
        "four ports, each asked for plainly and with SO_REUSEADDR: {said}"
    );
    let took: Vec<_> = tried.iter().filter(|l| !l.contains(" refused ")).collect();
    assert!(
        took.is_empty(),
        "another account bound 127.0.0.1 where svrngs holds it: {took:?}"
    );
    let own = format!("tcp {api} ::1 ");
    let v6: Vec<_> = said.lines().filter(|l| l.starts_with(&own)).collect();
    assert!(
        v6.len() == 2 && v6.iter().all(|l| l.contains(" refused ")),
        "svrngs's own port on ::1: {v6:?}"
    );
    eprintln!("RESULT: another account bound 127.0.0.1 at none of {api}, {tcp}, {udp}, {site}, and answered none");
    // The task ends before another test starts it.
    another_said("done").await;
}

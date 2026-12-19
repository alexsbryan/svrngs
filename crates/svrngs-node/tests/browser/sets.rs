//! A friend connects to a set across two computers (GIVE §6.1, can-b1faba88d989 (3)): one row, one Connect, one
//! Stop.

use super::*;
use svrngs_node::lend::{LendName, Raw, Source};
use tokio::net::UdpSocket;

/// Two UDP programs on ada's computer, a port apart, each answering a datagram with itself: the set's ports.
async fn echoes() -> (u16, Vec<tokio::task::JoinHandle<()>>) {
    for _ in 0..50 {
        let first = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let port = first.local_addr().unwrap().port();
        let Ok(next) = UdpSocket::bind(("127.0.0.1", port + 1)).await else {
            continue;
        };
        let echo = |socket: UdpSocket| {
            tokio::spawn(async move {
                let mut buf = vec![0; 2048];
                while let Ok((n, from)) = socket.recv_from(&mut buf).await {
                    let _ = socket.send_to(&buf[..n], from).await;
                }
            })
        };
        return (port, vec![echo(first), echo(next)]);
    }
    panic!("no two free UDP ports a port apart on 127.0.0.1");
}

/// A datagram sent to `port` on 127.0.0.1 until it comes back, or `None` within the hang guard.
async fn answered(port: u16, packet: &[u8]) -> Option<Vec<u8>> {
    let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let mut buf = vec![0; 2048];
    for _ in 0..timing::HANG_GUARD.as_secs() {
        socket.send_to(packet, ("127.0.0.1", port)).await.unwrap();
        let heard = tokio::time::timeout(Duration::from_secs(1), socket.recv_from(&mut buf));
        if let Ok(Ok((n, _))) = heard.await {
            return Some(buf[..n].to_vec());
        }
    }
    None
}

in_both_engines!(
    /// **One row, one Connect (GIVE §6.1 #4-#6)**: both ports carry, a port apart; one Stop ends both. To plant:
    /// Connect turning on the main alone.
    a_friend_connects_to_a_set_once_and_stops_it_once
);
async fn a_friend_connects_to_a_set_once_and_stops_it_once(engine: Engine) {
    let relay = relay().await;
    let dirs: Vec<_> = (0..2).map(|_| tempfile::tempdir().unwrap()).collect();
    let ada = node(dirs[0].path(), &relay, &signing(7)).await;
    let cy = joined(dirs[1].path(), &relay, &ada, 2, "cy").await;
    let (port, _echoes) = echoes().await;
    let lends = svrngs_node::lend::lends_dir(dirs[0].path());
    std::fs::create_dir_all(&lends).unwrap();
    // Both engines run at once in one process: a name each, so their sets' labels, and so their ports, differ.
    let set = match engine {
        Engine::Chromium => "valheim",
        Engine::Webkit => "valheim-w",
    };
    let main = json!({ "port": port, "raw": "udp", "kind": "valheim", "groups": [NS] });
    let query = json!({ "port": port + 1, "raw": "udp", "kind": "valheim", "part_of": set });
    for (name, body) in [(set.to_string(), main), (format!("{set}-query"), query)] {
        let file = lends.join(format!("{name}.json"));
        std::fs::write(file, svrngs_node::node::approving(&body)).unwrap();
    }
    let connect = format!("button[aria-label='Connect ada’s {set}']");
    let seen = home_page(
        engine,
        &cy,
        json!({ "at": group_page(NS), "all": ".index li", "do": [[connect, null, true, "Also open"]] }),
    )
    .await;
    let before = seen["all"].to_string();
    assert!(
        before.contains(set) && !before.contains(&format!("{set}-query")),
        "one row: {seen:#}"
    );
    let on: Value =
        serde_json::from_slice(&std::fs::read(dirs[1].path().join("play.json")).unwrap()).unwrap();
    let ports: Vec<u64> = on
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|o| o["local_port"].as_u64())
        .collect();
    assert_eq!(
        ports.len(),
        2,
        "every port of the set written as its own: {on:#}"
    );
    assert_eq!(
        ports[1],
        ports[0] + 1,
        "a port apart, as on ada's computer: {on:#}"
    );
    let shown = seen["after"].to_string();
    assert!(
        shown.contains(&format!("Connect to 127.0.0.1:{}.", ports[0])),
        "{seen:#}"
    );
    assert!(
        shown.contains(&format!("Also open: {} (UDP).", ports[1])),
        "{seen:#}"
    );
    for at in &ports {
        let got = answered(u16::try_from(*at).unwrap(), b"a datagram").await;
        assert_eq!(
            got.as_deref(),
            Some(&b"a datagram"[..]),
            "port {at} carries to ada's: {on:#}"
        );
    }

    let stop = format!("button[aria-label='Stop ada’s {set}']");
    let stopped = home_page(
        engine,
        &cy,
        json!({ "at": group_page(NS), "all": ".index li", "do": [[stop, null, true, "Connect"]] }),
    )
    .await;
    let left = std::fs::read_to_string(dirs[1].path().join("play.json")).unwrap();
    assert_eq!(left, "[]", "one Stop ends the set: {stopped:#}");
    drop((ada, cy));
}

/// A UDP program on ada's computer at a port Find apps here offers (share.rs `OFFERED`), and a TCP one, held while the
/// test runs.
async fn a_game_here() -> (UdpSocket, tokio::net::TcpListener) {
    for port in 20_000..30_000 {
        if let Ok(udp) = UdpSocket::bind(("127.0.0.1", port)).await {
            return (udp, free_here(port + 1).await);
        }
    }
    panic!("no UDP port free from 20000 on this host");
}

in_both_engines!(
    /// **Find apps here lends a game's ports** (GIVE §6.1): a UDP row is a port, a TCP row asks a page or a port. To
    /// plant: `raw` never sent.
    the_home_page_lends_a_game_s_udp_and_tcp_ports
);
async fn the_home_page_lends_a_game_s_udp_and_tcp_ports(engine: Engine) {
    let relay = relay().await;
    let dir = tempfile::tempdir().unwrap();
    let ada = node(dir.path(), &relay, &signing(7)).await;
    let (udp, tcp) = a_game_here().await;
    let (udp, tcp) = (
        udp.local_addr().unwrap().port(),
        tcp.local_addr().unwrap().port(),
    );
    // Both engines run at once in one process: a name each.
    let game = match engine {
        Engine::Chromium => "sat",
        Engine::Webkit => "sat-w",
    };
    let press = |row: &str, words: &str| json!([format!("{row} button"), null, true, words]);
    let fill = |row: &str, key: &str, value: &str| json!([format!("{row} [name={key}]"), value]);
    let mut steps = vec![json!([
        "#lent > header button:has-text('Find apps here')",
        null,
        true,
        format!("UDP port {udp}")
    ])];
    for (row, name, port) in [
        (
            format!("#running li:has(> details > summary:has-text('UDP port {udp}'))"),
            format!("{game}-udp"),
            udp,
        ),
        (
            format!("#running li:has(> details > summary:has-text('localhost:{tcp}'))"),
            format!("{game}-tcp"),
            tcp,
        ),
    ] {
        steps.push(json!([format!("{row} summary"), null, "opens"]));
        if port == tcp {
            steps.push(fill(&row, "raw", "tcp"));
        }
        steps.extend([
            fill(&row, "name", &name),
            fill(&row, "kind", "satisfactory"),
            json!([format!("{row} input[type=checkbox]"), true]),
            press(&row, "Yes, lend it"),
            press(&row, "Lent to"),
        ]);
    }
    let seen = home_page(
        engine,
        &ada,
        json!({ "at": SHARE, "all": "#lent", "do": steps }),
    )
    .await;
    for (name, raw, port) in [("udp", Raw::Udp, udp), ("tcp", Raw::Tcp, tcp)] {
        let name = LendName::parse(&format!("{game}-{name}")).unwrap();
        let lent = svrngs_node::lend::read(dir.path(), &name).unwrap();
        let source = lent.map(|l| l.source);
        let at = std::num::NonZeroU16::new(port).unwrap();
        assert_eq!(
            source,
            Some(Source::Raw(raw, at)),
            "{name} lent as a port: {seen:#}"
        );
    }
    drop(ada);
}

in_both_engines!(
    /// **Bundle with** (GIVE §6.1 #7): picked from one list, said, one yes; a companion's groups and limit hidden;
    /// Unbundle leaves. Plant: boxes drawn.
    a_lend_goes_with_another_and_stands_alone_on_its_page
);
async fn a_lend_goes_with_another_and_stands_alone_on_its_page(engine: Engine) {
    let relay = relay().await;
    let dir = tempfile::tempdir().unwrap();
    let ada = node(dir.path(), &relay, &signing(7)).await;
    let (port, _echoes) = echoes().await;
    let lends = svrngs_node::lend::lends_dir(dir.path());
    std::fs::create_dir_all(&lends).unwrap();
    // Both engines run at once in one process: a name each.
    let set = match engine {
        Engine::Chromium => "heim",
        Engine::Webkit => "heim-w",
    };
    let query = format!("{set}-query");
    let main = json!({ "port": port, "raw": "udp", "kind": "valheim", "limit": 4, "groups": [NS] });
    let alone = json!({ "port": port + 1, "raw": "udp", "kind": "valheim", "groups": [] });
    for (name, body) in [(set, main), (query.as_str(), alone)] {
        let file = lends.join(format!("{name}.json"));
        std::fs::write(file, svrngs_node::node::approving(&body)).unwrap();
    }
    let part_of = || {
        let name = LendName::parse(&query).unwrap();
        let lent = svrngs_node::lend::read(dir.path(), &name).unwrap().unwrap();
        lent.terms.part_of.map(|m| m.to_string())
    };
    let more = json!(["#lent summary:has-text('More settings')", null, "opens"]);
    let page = format!("{COMPUTER}&lend={query}");
    let joined = home_page(
        engine,
        &ada,
        json!({
            "at": page, "all": "#lent",
            "do": [more, ["#lent select[name=with]", set], ["#lent button:text-is('Bundle')", null, true, "bundled with"],
                   [format!("button:has-text('Yes, bundle with {set}')"), null, true, format!("Bundled with {set},")]],
            "text": true,
        }),
    )
    .await;
    let asked = joined["after"][0].to_string();
    assert!(
        asked.contains(&format!(
            "{query} was for nobody yet; bundled with {set}, it is for "
        )) && asked.contains("4 at once"),
        "what changes, said before the yes: {joined:#}"
    );
    assert_eq!(part_of(), Some(set.to_string()), "{joined:#}");
    let shown = joined["text"].as_str().unwrap_or_default();
    assert!(
        !shown.contains("Who can open it") && !shown.contains("How many people at once"),
        "a companion's groups and limit are its main's, not shown: {shown}"
    );

    let left = home_page(
        engine,
        &ada,
        json!({
            "at": page, "all": "#lent",
            "do": [more, ["button:text-is('Unbundle')", null, true, "bundle, still for"],
                   ["button:has-text('Yes, unbundle')", null, true, "Who can open it"]],
        }),
    )
    .await;
    assert_eq!(part_of(), None, "{left:#}");
    drop(ada);
}

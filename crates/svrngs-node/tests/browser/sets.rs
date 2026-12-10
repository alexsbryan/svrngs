//! A friend connects to a set across two computers (GIVE §6.1, can-b1faba88d989 (3)): one row, one Connect, one
//! Stop.

use super::*;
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
        json!({ "at": group_page(NS), "all": ".index li", "do": [[connect, null, true, "also"]] }),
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
        shown.contains(&format!("also {} (UDP)", ports[1])),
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

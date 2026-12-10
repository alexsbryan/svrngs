//! A game's ports from the home page (GIVE §6.1, "The home page"): Lend apps lists and lends a UDP port as a port.

use svrngs_node::lend::{self, LendName, Raw, Source};

use super::{ask, on_wire, Browser, Got, NS};

/// A UDP socket on 127.0.0.1 at a port Lend apps offers (share.rs `OFFERED`), held while the test runs.
fn game() -> (std::net::UdpSocket, u16) {
    let from = 20_000 + u16::try_from(std::process::id() % 10_000).unwrap();
    let socket = (from..40_000)
        .find_map(|p| std::net::UdpSocket::bind(("127.0.0.1", p)).ok())
        .expect("a free UDP port among those offered");
    let port = socket.local_addr().unwrap().port();
    (socket, port)
}

/// The home page's own requests to `node`, as the page sends them.
async fn page(node: &svrngs_node::node::Node, method: &str, path: &str, body: &str) -> Got {
    let home = format!("svrngs.localhost:{}", node.api_addr().port());
    let own =
        format!("Sec-Fetch-Site: same-origin\r\nSec-Fetch-Mode: cors\r\nOrigin: http://{home}\r\n");
    ask(&Browser::of(node), method, &home, path, &own, body).await
}

/// **A UDP port is listed and lent as a port** (GIVE §6.1): with its holder, refused as a port, lent raw. Plant:
/// `raw: None` in `lend_one`.
#[tokio::test]
async fn a_game_s_udp_port_is_listed_and_lent_from_the_home_page() {
    let dir = tempfile::tempdir().unwrap();
    let alex = on_wire::start(1, dir.path()).await;
    let seed = svrngs_node::Roster::new(
        [(
            svrngs_node::Person::parse("alex").unwrap(),
            vec![svrngs_node::actor_of(&super::signing(1))],
        )]
        .into_iter()
        .collect(),
    );
    alex.rail().set_seed(NS, &seed).unwrap();
    let (_game, port) = game();
    let looked = page(&alex, "GET", "/running", "").await.json();
    let rows = looked["running"].as_array().unwrap();
    let row = rows.iter().find(|r| r["port"] == port && r["raw"] == "udp");
    let row = row.unwrap_or_else(|| panic!("a UDP row for {port}: {looked:#}"));
    assert_eq!(
        row["answer"]["program"], "test",
        "what holds it, shown: {row:#}"
    );
    assert_eq!(looked["unlisted"], serde_json::Value::Null, "{looked:#}");

    let body = format!(
        r#"{{"port":{port},"raw":"udp","name":"valheim","kind":"valheim","groups":["{NS}"],"pid":1,"start":1}}"#
    );
    on_wire::answers(&alex, port, Ok(svrngs_node::uid::Answering::default()));
    let silent = page(&alex, "POST", "/running", &body).await;
    assert_eq!(
        (silent.status, silent.json()["error"].as_str()),
        (
            400,
            Some(&*format!(
                "Nothing answers at UDP port {port} now: start it, then lend it."
            ))
        ),
        "a port, never http://localhost"
    );
    on_wire::answers(&alex, port, Ok(svrngs_node::node::answering()));
    let review = page(&alex, "POST", "/running", &body).await.json();
    let token = review["token"]
        .as_str()
        .unwrap_or_else(|| panic!("a review: {review:#}"));
    let confirm = format!(r#"{},"token":"{token}"}}"#, body.trim_end_matches('}'));
    let lent = page(&alex, "POST", "/running/confirm", &confirm).await;
    assert_eq!(lent.status, 200, "{}", lent.body);
    let name = LendName::parse("valheim").unwrap();
    let source = lend::read(dir.path(), &name).unwrap().unwrap().source;
    assert_eq!(source, Source::Raw(Raw::Udp, port.try_into().unwrap()));
    alex.net().close().await;
}

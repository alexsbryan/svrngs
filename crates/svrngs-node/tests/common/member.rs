//! One member of a group as a process of its own (perf-1's instrument, moved from tests/perf.rs at syp-4 (d)); its
//! environment as perf.rs's docs say.

use std::path::{Path, PathBuf};
use std::time::Duration;
use svrngs_node::iroh::Net as _;

use super::common::loopback_sockets;

// Its own copy: perf.rs, which loads this file too, has none.
#[allow(
    clippy::duplicate_mod,
    reason = "kept.rs, which loads this file, loads it too"
)]
#[path = "timing.rs"]
mod timing;
use svrngs_node::iroh::{EndpointAddr, MemoryLookup, PublicKey, RelayConfig};
use svrngs_node::node::Node;
use svrngs_node::seed::Seed;
use svrngs_node::{Name, SigningKey};

pub fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"))
}

pub fn signing(i: usize) -> SigningKey {
    SigningKey::from_bytes(&[i as u8 + 1; 32])
}

pub fn seed_file(dir: &Path) -> Result<Option<String>, String> {
    match std::fs::read_to_string(dir.join("seed.json")) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// The group every member is in: perf-1's, founded by member 0.
pub fn seed() -> Seed {
    Seed::from_parts(
        Name::parse("perf").unwrap(),
        Name::parse("p0").unwrap(),
        signing(0).verifying_key(),
        [9; 16],
    )
}

/// `node` holding [`seed`]'s group, as each member process does: the
/// group's id and its directory.
pub fn hold_seed(node: &Node) -> (String, PathBuf) {
    let seed = seed();
    let id = seed.id();
    node.rail().set_seed(&id, &seed.roster()).unwrap();
    let group = node.rail().group_dir(&id).unwrap();
    std::fs::write(group.join("seed.json"), seed.to_text()).unwrap();
    (id, group)
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Addr {
    pub me: usize,
    pub id: String,
    pub sockets: Vec<std::net::SocketAddr>,
    pub api: std::net::SocketAddr,
    /// The token its record asks of a program (give-token).
    pub token: String,
}

pub async fn node() {
    let (dir, me) = (
        PathBuf::from(env("PERF_DIR")),
        env("PERF_ME").parse().unwrap(),
    );
    let members: usize = env("PERF_MEMBERS").parse().unwrap();
    let path = env("PERF_PATH");
    let relay = match path.as_str() {
        "loopback" => RelayConfig {
            relay_urls: Vec::new(),
            n0_services: false,
            loopback_only: true,
        },
        "relay" => RelayConfig {
            relay_urls: vec![env("PERF_RELAY")],
            n0_services: false,
            loopback_only: true,
        },
        "n0" => RelayConfig {
            relay_urls: Vec::new(),
            n0_services: true,
            loopback_only: false,
        },
        // A computer of a shaped network's own namespace (svrn-docs rings/demo/runs/swarm):
        // no relay, no lookup, each told the others' PERF_IP sockets.
        "lan" => RelayConfig {
            relay_urls: Vec::new(),
            n0_services: false,
            loopback_only: false,
        },
        other => panic!("PERF_PATH {other}: loopback, relay, n0 or lan"),
    };
    let node = Node::start(
        dir.clone(),
        signing(me),
        &relay,
        seed_file,
        "127.0.0.1:0".parse().unwrap(),
    )
    .await
    .expect("a node starts");
    let (id, group) = hold_seed(&node);
    // The group's id, for the driver's `share --folder` ask (syp-4 a).
    std::fs::write(dir.join("group"), &id).unwrap();
    let admitted = group.join("perf-admitted");
    if me == 0 && !admitted.exists() {
        for i in 1..members {
            svrngs_core::tests_support::let_in_by(&id, &signing(i), &format!("p{i}"), |act| {
                let act = svrngs_core::tests_support::Fixture { act };
                node.rail().commit(&id, &act).unwrap().unwrap().lines()[0]
                    .id
                    .clone()
            });
        }
        std::fs::write(&admitted, b"").unwrap();
    }
    if path == "relay" {
        tokio::time::timeout(timing::HANG_GUARD, node.endpoint().online())
            .await
            .ok();
    }
    let mut sockets = loopback_sockets(node.endpoint());
    if path == "lan" {
        let ip: std::net::IpAddr = env("PERF_IP").parse().unwrap();
        sockets.retain(|a| a.is_ipv4());
        sockets.iter_mut().for_each(|a| a.set_ip(ip));
    }
    let addr = Addr {
        me,
        id: node.endpoint().id().to_string(),
        sockets,
        api: node.api_addr(),
        token: node.token(),
    };
    let at = dir.join("addr.json");
    std::fs::write(at.with_extension("tmp"), serde_json::to_vec(&addr).unwrap()).unwrap();
    std::fs::rename(at.with_extension("tmp"), &at).unwrap();
    let peers = dir.join("peers.json");
    let mut told = Vec::new();
    // Stopped as the command stops (syp-6 b): its endpoint closed.
    let told_of_peers = async {
        loop {
            if let Ok(text) = std::fs::read(&peers) {
                if text != told {
                    let all: Vec<Addr> = serde_json::from_slice(&text).unwrap();
                    let book = MemoryLookup::new();
                    for other in all.iter().filter(|a| a.me != me) {
                        let key: PublicKey = other.id.parse().unwrap();
                        let mut ea = EndpointAddr::new(key);
                        match path.as_str() {
                            "loopback" | "lan" => {
                                for s in &other.sockets {
                                    ea = ea.with_ip_addr(*s);
                                }
                                node.transport().add_known_peer(key, other.sockets.clone());
                            }
                            "relay" => ea = ea.with_relay_url(env("PERF_RELAY").parse().unwrap()),
                            _ => {}
                        }
                        book.add_endpoint_info(ea);
                    }
                    if path != "n0" {
                        node.endpoint().address_lookup().unwrap().add(book);
                    }
                    told = text;
                    eprintln!("PERF told of {} members", all.len() - 1);
                }
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    };
    // PERF_SHARE: a directory synced as `svrngs share` asks, here, since the API takes no bearer token (V1.13.3).
    let share = async {
        let Ok(at) = std::env::var("PERF_SHARE") else {
            return std::future::pending().await;
        };
        loop {
            let asked = serde_json::json!({ "dir": at, "group": id });
            let (status, said) = node.ask_as_you("/v1/folders", Some(asked)).await;
            if status == 200 {
                std::fs::write(dir.join("shared"), said).unwrap();
                return std::future::pending().await;
            }
            eprintln!("PERF share not yet: {status} {said}");
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    };
    tokio::select! {
        () = told_of_peers => {}
        () = share => {}
        () = svrngs_node::node::asked_to_stop() => {}
    }
    node.endpoint().close().await;
}

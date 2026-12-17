// SPDX-License-Identifier: AGPL-3.0-or-later
//! House access demo 1 at the door (HOUSE_ACCESS_RIGOR.md §1): a per-person allowance of answer bytes, held to its last byte.

use std::net::SocketAddr;
use std::sync::Arc;

use svrngs_core::alpn::Alpn;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::{actor_of, ask, common, kind, origins, pass, signing, start, timing, Pair, World};

/// The allowance a person has: a fixture the lender can change (HOUSE_ACCESS_RIGOR.md "Definition of done").
const ALLOWED: u64 = 10_000_000;
/// The origin's file, past any one person's allowance.
const FILE: u64 = 12_000_000;
/// What the door holds a block at a time (door.rs `BLOCK`): a lowered limit applies from the next block.
const BLOCK: u64 = 4_000_000;
/// The group the lend is lent to, held by A: ada, Kim on two devices (her phone her first key), Bo and Jo.
const YARD: &str = "yard";

fn seed_yard(pair: &Pair) {
    let keys = |seeds: &[u8]| seeds.iter().map(|s| actor_of(&signing(*s))).collect();
    let people = [
        ("ada", &[1][..]),
        ("kim", &[3, 4]),
        ("bo", &[2]),
        ("jo", &[5]),
    ];
    let members = people
        .iter()
        .map(|(name, seeds)| (svrngs_node::Person::parse(name).unwrap(), keys(seeds)));
    pair.a
        .rail()
        .set_seed(YARD, &svrngs_node::Roster::new(members.collect()))
        .unwrap();
}

/// The lend file's terms: `shelf` on `port` to the yard, with a per-person allowance of outbound body bytes.
fn lend_with_allowance(dir: &std::path::Path, port: u16, per_person: u64) {
    let lends = svrngs_node::lend::lends_dir(dir);
    std::fs::create_dir_all(&lends).unwrap();
    let body = serde_json::json!({
        "port": port, "kind": "k", "refused": [], "groups": [YARD],
        "allowances": [{ "measure": "http-body-out", "per_person": per_person, "reset": "explicit" }],
    });
    std::fs::write(
        lends.join("shelf.json"),
        svrngs_node::node::approving(&body),
    )
    .unwrap();
}

/// One GET's status, svrngs's refusal mark and body bytes, each checked against the origin's; a stream ended short is never padded.
#[derive(Debug, PartialEq)]
struct Got {
    status: u16,
    refused: Option<String>,
    bytes: u64,
}

/// A GET of the film from `from` through `bridge`, the reply read to its end.
async fn fetch(bridge: SocketAddr, from: u64) -> Got {
    let mut sock = tokio::net::TcpStream::connect(bridge).await.unwrap();
    let ask = format!("GET /lend/shelf/film.bin HTTP/1.1\r\nHost: local\r\nRange: bytes={from}-\r\nConnection: close\r\n\r\n");
    sock.write_all(ask.as_bytes()).await.unwrap();
    let mut reply = Vec::new();
    let _ = tokio::time::timeout(timing::HANG_GUARD, sock.read_to_end(&mut reply))
        .await
        .expect("the door answers or closes");
    let split = reply
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("an HTTP head");
    let head = String::from_utf8_lossy(&reply[..split]).into_owned();
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .expect("a status");
    let refused = super::header_values(&head, "x-svrngs-refused")
        .first()
        .map(|k| k.to_string());
    if !(200..300).contains(&status) {
        return Got {
            status,
            refused,
            bytes: 0,
        };
    }
    let data = &reply[split + 4..];
    for (i, b) in data.iter().enumerate() {
        assert_eq!(
            *b,
            origins::byte_at(from + i as u64),
            "byte {} is the origin's",
            from + i as u64
        );
    }
    Got {
        status,
        refused,
        bytes: data.len() as u64,
    }
}

/// The refusal of a spent allowance: 429, marked `limit`, no body byte.
fn spent() -> Got {
    Got {
        status: 429,
        refused: Some("limit".into()),
        bytes: 0,
    }
}

/// A over a 12,000,000-byte film, lent to the yard with [`ALLOWED`] each.
async fn lending() -> Pair {
    let pair = Pair::new().await;
    let file = pair.dir.path().join("film.bin");
    std::fs::write(&file, (0..FILE).map(origins::byte_at).collect::<Vec<u8>>()).unwrap();
    let origin = origins::range_origin(file, FILE).await;
    lend_with_allowance(pair.dir.path(), origin.port(), ALLOWED);
    seed_yard(&pair);
    pair
}

/// Kim's two devices share one allowance to its last byte, then are refused; Bo and Jo keep theirs, across A's restart.
#[tokio::test]
async fn kims_two_devices_share_one_byte_allowance_to_its_last_byte_and_bo_keeps_his() {
    common::traced();
    let pair = lending().await;
    let phone = common::bridge_as(&signing(3), &pair.a, Alpn::Member)
        .await
        .local_addr();
    let laptop = common::bridge_as(&signing(4), &pair.a, Alpn::Member)
        .await
        .local_addr();

    let (one, two) = tokio::join!(fetch(phone, 0), fetch(laptop, 0));
    assert_eq!(
        one.bytes + two.bytes,
        ALLOWED,
        "Kim's devices together reach the last allowed byte and no more: {one:?} {two:?}"
    );
    assert!(
        one.bytes > 0 && two.bytes > 0,
        "both of Kim's streams ran at once: {one:?} {two:?}"
    );
    for (device, bridge) in [("phone", phone), ("laptop", laptop)] {
        assert_eq!(
            fetch(bridge, 0).await,
            spent(),
            "Kim's {device} past the allowance"
        );
    }
    let bo = common::bridge_as(&signing(2), &pair.a, Alpn::Member)
        .await
        .local_addr();
    let got = fetch(bo, 0).await;
    assert_eq!(
        (got.status, got.bytes),
        (206, ALLOWED),
        "Bo's allowance is his own"
    );

    // The lender's computer restarts: Kim's spent balance is kept, never refilled; the lend itself still serves.
    let dir = pair.dir.path().to_path_buf();
    pair.a.net().close().await;
    drop(pair.a);
    let a = start(1, &dir).await;
    let phone = common::bridge_as(&signing(3), &a, Alpn::Member)
        .await
        .local_addr();
    assert_eq!(fetch(phone, 0).await, spent(), "Kim after the restart");
    let jo = common::bridge_as(&signing(5), &a, Alpn::Member)
        .await
        .local_addr();
    let got = fetch(jo, 0).await;
    assert_eq!(
        (got.status, got.bytes),
        (206, ALLOWED),
        "Jo, untouched, through the restarted lend"
    );
    a.net().close().await;
}

/// An origin that sends `first` bytes of a `total`-byte answer, then the rest only once `go` is notified.
async fn gated_origin(total: u64, first: u64, go: Arc<tokio::sync::Notify>) -> SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut sock, _) = listener.accept().await.unwrap();
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            let mut byte = [0u8; 1];
            if sock.read(&mut byte).await.unwrap_or(0) == 0 {
                return;
            }
            head.push(byte[0]);
        }
        let body: Vec<u8> = (0..total).map(origins::byte_at).collect();
        let reply = format!("HTTP/1.1 200 OK\r\nContent-Length: {total}\r\n\r\n");
        let _ = sock.write_all(reply.as_bytes()).await;
        let _ = sock.write_all(&body[..first as usize]).await;
        go.notified().await;
        let _ = sock.write_all(&body[first as usize..]).await;
    });
    addr
}

/// A limit lowered during Kim's open answer holds from the next block. Planted: the limit read once, at the ask.
#[tokio::test]
async fn a_limit_lowered_during_an_open_answer_holds_from_the_next_block() {
    let pair = Pair::new().await;
    seed_yard(&pair);
    let go = Arc::new(tokio::sync::Notify::new());
    let origin = gated_origin(FILE, 100_000, go.clone()).await;
    lend_with_allowance(pair.dir.path(), origin.port(), ALLOWED);
    let phone = common::bridge_as(&signing(3), &pair.a, Alpn::Member)
        .await
        .local_addr();
    let mut sock = tokio::net::TcpStream::connect(phone).await.unwrap();
    let ask = "GET /lend/shelf/film.bin HTTP/1.1\r\nHost: local\r\nConnection: close\r\n\r\n";
    sock.write_all(ask.as_bytes()).await.unwrap();
    let mut reply = Vec::new();
    while reply.len() < 100_000 {
        let mut chunk = [0u8; 16_384];
        let n = sock.read(&mut chunk).await.unwrap();
        assert!(
            n > 0,
            "the first bytes arrive while the origin holds the rest"
        );
        reply.extend_from_slice(&chunk[..n]);
    }
    lend_with_allowance(pair.dir.path(), origin.port(), BLOCK / 2);
    go.notify_one();
    let _ = tokio::time::timeout(timing::HANG_GUARD, sock.read_to_end(&mut reply))
        .await
        .expect("the answer ends");
    let split = reply.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    assert_eq!(
        (reply.len() - split - 4) as u64,
        BLOCK,
        "the first block, held under the old limit, and nothing past it"
    );
    assert_eq!(
        fetch(phone, 0).await,
        spent(),
        "Kim's next ask under the lowered limit"
    );
    pair.a.net().close().await;
}

/// A key's holder carries no person, so a lend with a per-person allowance refuses them before its service (APP_CONTRACT).
#[tokio::test]
async fn no_person_known_is_refused_where_each_person_has_an_allowance() {
    let world = World::new(|_| {}).await;
    let (origin, heads) = origins::head_origin().await;
    let entry = serde_json::json!({ "key": actor_of(&signing(30)), "name": "Film Club", "longest": 120, "since": 1 });
    world.lend(
        "shelf",
        serde_json::json!({ "port": origin.port(), "kind": "k", "refused": [], "groups": [super::NS], "keys": [entry],
            "allowances": [{ "measure": "http-body-out", "per_person": ALLOWED, "reset": "explicit" }] }),
    );
    let label = world.label("shelf");
    let nora = world.as_key(20, Alpn::Lend).await;
    let held = pass(30, 20, &label, &[], super::unix_now() + 60);
    let reply = ask(nora, "GET", &format!("/lend/{label}/film"), &held).await;
    assert_eq!(
        (reply.status, kind(&reply).as_deref()),
        (403, Some("closed")),
        "{}",
        reply.text
    );
    assert!(heads.lock().unwrap().is_empty(), "the service was asked");
}

/// A count that cannot be read gives no allowance: the ask is refused as a fault before its service, never let through.
#[tokio::test]
async fn an_unreadable_count_refuses_the_ask_as_a_fault_and_never_reaches_the_service() {
    // usage.sqlite a directory: the door's count cannot open it, as a full or broken disk would leave it.
    let world = World::new(|dir| std::fs::create_dir_all(dir.join("usage.sqlite")).unwrap()).await;
    let (origin, heads) = origins::head_origin().await;
    world.lend(
        "shelf",
        serde_json::json!({ "port": origin.port(), "kind": "k", "refused": [], "groups": [super::NS],
            "allowances": [{ "measure": "http-body-out", "per_person": ALLOWED, "reset": "explicit" }] }),
    );
    let bo = world.as_key(2, Alpn::Member).await;
    let reply = ask(bo, "GET", "/lend/shelf/film", "").await;
    assert_eq!(kind(&reply).as_deref(), Some("fault"), "{}", reply.text);
    assert!(heads.lock().unwrap().is_empty(), "the service was asked");
}

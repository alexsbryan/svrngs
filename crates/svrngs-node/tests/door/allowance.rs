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

/// A run's app-defined names: lend, group, lender, then Kim (keys 3, 4), Bo (2), Jo (5); the overfitting check renames them.
struct Names {
    lend: &'static str,
    group: &'static str,
    people: [&'static str; 4],
}

const FAMILIAR: Names = Names {
    lend: "shelf",
    group: "yard",
    people: ["ada", "kim", "bo", "jo"],
};
const UNFAMILIAR: Names = Names {
    lend: "quorl-7",
    group: "ombu",
    people: ["tesk", "vaun", "irl", "pemba"],
};

fn seed(pair: &Pair, names: &Names) {
    let keys = |seeds: &[u8]| seeds.iter().map(|s| actor_of(&signing(*s))).collect();
    let seeds: [&[u8]; 4] = [&[1], &[3, 4], &[2], &[5]];
    let members = (names.people.iter().zip(seeds))
        .map(|(name, s)| (svrngs_node::Person::parse(name).unwrap(), keys(s)));
    pair.a
        .rail()
        .set_seed(names.group, &svrngs_node::Roster::new(members.collect()))
        .unwrap();
}

/// The lend file's terms: the lend on `port` to the group, with a per-person allowance of outbound body bytes, after
/// `period` resets by its lender.
fn lend_with_allowance(
    dir: &std::path::Path,
    names: &Names,
    port: u16,
    (per_person, period): (u64, u32),
) {
    let lends = svrngs_node::lend::lends_dir(dir);
    std::fs::create_dir_all(&lends).unwrap();
    let allowance = serde_json::json!({ "measure": "http-body-out", "per_person": per_person, "reset": "explicit", "period": period });
    let body = serde_json::json!({ "port": port, "kind": "k", "refused": [], "groups": [names.group], "allowances": [allowance] });
    std::fs::write(
        lends.join(format!("{}.json", names.lend)),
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

/// A GET of the film from `from` through `bridge`, the reply read to its end, slowly.
async fn fetch(bridge: SocketAddr, lend: &str, from: u64) -> Got {
    let mut sock = tokio::net::TcpStream::connect(bridge).await.unwrap();
    let ask = format!("GET /lend/{lend}/film.bin HTTP/1.1\r\nHost: local\r\nRange: bytes={from}-\r\nConnection: close\r\n\r\n");
    sock.write_all(ask.as_bytes()).await.unwrap();
    let mut reply = Vec::new();
    // Read slowly, as over a slow link, so the door's stream is held back: an answer ended at the allowance still
    // brings its last byte.
    let slow = async {
        let mut buf = vec![0u8; 16 * 1024];
        while let Ok(n @ 1..) = sock.read(&mut buf).await {
            reply.extend_from_slice(&buf[..n]);
            tokio::time::sleep(std::time::Duration::from_micros(300)).await;
        }
    };
    tokio::time::timeout(timing::HANG_GUARD, slow)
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

/// Where `key` dials A as a member.
async fn at(a: &svrngs_node::node::Node, key: u8) -> SocketAddr {
    common::bridge_as(&signing(key), a, Alpn::Member)
        .await
        .local_addr()
}

/// The refusal of a spent allowance: 429, marked `limit`, no body byte.
fn spent() -> Got {
    Got {
        status: 429,
        refused: Some("limit".into()),
        bytes: 0,
    }
}

/// Kim's two devices share one allowance to its last byte; Bo and Jo keep theirs, across a restart; a reset starts it anew.
async fn the_byte_allowance_holds(names: Names) {
    common::traced();
    let pair = Pair::new().await;
    let file = pair.dir.path().join("film.bin");
    std::fs::write(&file, (0..FILE).map(origins::byte_at).collect::<Vec<u8>>()).unwrap();
    let origin = origins::range_origin(file, FILE).await;
    lend_with_allowance(pair.dir.path(), &names, origin.port(), (ALLOWED, 0));
    seed(&pair, &names);
    let (phone, laptop) = (at(&pair.a, 3).await, at(&pair.a, 4).await);

    let (one, two) = tokio::join!(fetch(phone, names.lend, 0), fetch(laptop, names.lend, 0));
    assert_eq!(
        one.bytes + two.bytes,
        ALLOWED,
        "Kim's devices together reach the last allowed byte: {one:?} {two:?}"
    );
    assert!(
        one.bytes > 0 && two.bytes > 0,
        "both of Kim's streams ran at once: {one:?} {two:?}"
    );
    for (device, bridge) in [("phone", phone), ("laptop", laptop)] {
        assert_eq!(
            fetch(bridge, names.lend, 0).await,
            spent(),
            "Kim's {device} past the allowance"
        );
    }
    let got = fetch(at(&pair.a, 2).await, names.lend, 0).await;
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
    assert_eq!(
        fetch(at(&a, 3).await, names.lend, 0).await,
        spent(),
        "Kim after the restart"
    );
    let got = fetch(at(&a, 5).await, names.lend, 0).await;
    assert_eq!(
        (got.status, got.bytes),
        (206, ALLOWED),
        "Jo, untouched, through the restarted lend"
    );

    // Its lender starts everyone again: a new balance for each, the old kept as it was.
    lend_with_allowance(&dir, &names, origin.port(), (ALLOWED, 1));
    let got = fetch(at(&a, 4).await, names.lend, 0).await;
    assert_eq!(
        (got.status, got.bytes),
        (206, ALLOWED),
        "Kim's laptop after her lender starts everyone again"
    );
    a.net().close().await;
}

#[tokio::test]
async fn kims_two_devices_share_one_byte_allowance_to_its_last_byte_and_bo_keeps_his() {
    the_byte_allowance_holds(FAMILIAR).await;
}

/// APP_CONTRACT's overfitting check 1: every app-defined name unfamiliar, the same decisions, balances and reasons.
#[tokio::test]
async fn the_byte_allowance_holds_the_same_under_names_no_code_has_seen() {
    the_byte_allowance_holds(UNFAMILIAR).await;
}

/// What `lend`'s own list tells the member dialing at `at` of their allowance: `given`, absent as null.
async fn given(at: SocketAddr, lend: &str) -> serde_json::Value {
    let reply = ask(at, "GET", "/lends", "x-svrngs-version: 5\r\n").await;
    let body = reply.text.split_once("\r\n\r\n").map_or("", |(_, b)| b);
    let lends: serde_json::Value = serde_json::from_str(body).expect(&reply.text);
    let listed = lends["lends"].as_array().expect(&reply.text);
    let lend = listed
        .iter()
        .find(|l| l["name"] == lend)
        .expect(&reply.text);
    lend["given"].clone()
}

/// A friend's list says what they have left, the same on each device; the refusal is in its lender's unit. Planted: a
/// balance per device; bytes.
#[tokio::test]
async fn a_friend_s_list_says_what_they_have_left_and_nothing_of_anyone_else_s() {
    let (pair, names) = (Pair::new().await, FAMILIAR);
    let file = pair.dir.path().join("film.bin");
    std::fs::write(&file, (0..FILE).map(origins::byte_at).collect::<Vec<u8>>()).unwrap();
    let origin = origins::range_origin(file, FILE).await;
    lend_with_allowance(pair.dir.path(), &names, origin.port(), (ALLOWED, 0));
    seed(&pair, &names);
    let (phone, laptop, bo) = (
        at(&pair.a, 3).await,
        at(&pair.a, 4).await,
        at(&pair.a, 2).await,
    );
    let left = |left: u64| serde_json::json!([{ "unit": "GB", "per": 1_000_000_000, "limit": ALLOWED, "left": left }]);
    assert_eq!(
        given(phone, names.lend).await,
        left(ALLOWED),
        "Kim, before any use"
    );

    const USED: u64 = 3_000_000;
    assert_eq!(fetch(phone, names.lend, FILE - USED).await.bytes, USED);
    // Her answer's hold is closed as its stream ends, so the figure may read a block low for a moment, never high.
    let settled = async {
        while given(phone, names.lend).await != left(ALLOWED - USED) {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(timing::HANG_GUARD, settled)
        .await
        .unwrap_or_else(|_| panic!("Kim's phone is told what she has left"));
    assert_eq!(
        given(laptop, names.lend).await,
        left(ALLOWED - USED),
        "Kim's laptop is told the same: the balance is the person's"
    );
    assert_eq!(
        given(bo, names.lend).await,
        left(ALLOWED),
        "Bo's list says his own, nothing of Kim's"
    );

    assert_eq!(fetch(laptop, names.lend, 0).await.bytes, ALLOWED - USED);
    assert_eq!(
        given(phone, names.lend).await,
        left(0),
        "Kim, with none left"
    );
    let refused = ask(phone, "GET", "/lend/shelf/film.bin", "").await;
    let words = "You’ve used the 0.01 GB of shelf that ada gives each person. ada can start it again: ask in your group’s chat.";
    assert!(
        refused.text.contains(words),
        "the lender's unit and the next step: {}",
        refused.text
    );
    pair.a.net().close().await;
}

/// The lender's list says what each person has used; a member's none of it. Planted: the lender listed; the read
/// sent to a member.
#[tokio::test]
async fn the_lender_s_list_says_who_has_used_how_much_and_a_member_s_none_of_it() {
    let (pair, names) = (Pair::new().await, FAMILIAR);
    let file = pair.dir.path().join("film.bin");
    std::fs::write(&file, (0..FILE).map(origins::byte_at).collect::<Vec<u8>>()).unwrap();
    let origin = origins::range_origin(file, FILE).await;
    lend_with_allowance(pair.dir.path(), &names, origin.port(), (ALLOWED, 0));
    seed(&pair, &names);
    let phone = at(&pair.a, 3).await;
    const USED: u64 = 3_000_000;
    assert_eq!(fetch(phone, names.lend, FILE - USED).await.bytes, USED);

    let own = || async {
        let asked = format!("/v1/lends?namespace={}", names.group);
        let (status, said) = pair.a.ask_as_you(&asked, None).await;
        assert_eq!(status, 200, "{said}");
        let body: serde_json::Value = serde_json::from_str(&said).unwrap();
        let lent = body["lent"].as_array().expect(&said);
        let lend = lent.iter().find(|l| l["name"] == names.lend).expect(&said);
        let mut used = lend["measured"]["used"].clone();
        let people = used["people"].as_array_mut().expect(&said);
        people.sort_by_key(|one| one["person"].as_str().map(str::to_string));
        used
    };
    let each = |kim: u64| {
        let people = serde_json::json!([{ "person": "bo", "used": 0 }, { "person": "jo", "used": 0 }, { "person": "kim", "used": kim }]);
        serde_json::json!({ "unit": "GB", "per": 1_000_000_000, "limit": ALLOWED, "people": people })
    };
    // Kim's hold is closed as her stream ends, so her use may read a block high for a moment, never low.
    let settled = async {
        while own().await != each(USED) {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(timing::HANG_GUARD, settled)
        .await
        .unwrap_or_else(|_| panic!("ada's own list says what each person has used"));

    let reply = ask(phone, "GET", "/lends", "x-svrngs-version: 5\r\n").await;
    assert!(
        !reply.text.contains("measured") && !reply.text.contains("\"used\""),
        "a member's list holds nobody's use: {}",
        reply.text
    );
    pair.a.net().close().await;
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
    seed(&pair, &FAMILIAR);
    let go = Arc::new(tokio::sync::Notify::new());
    let origin = gated_origin(FILE, 100_000, go.clone()).await;
    lend_with_allowance(pair.dir.path(), &FAMILIAR, origin.port(), (ALLOWED, 0));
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
    lend_with_allowance(pair.dir.path(), &FAMILIAR, origin.port(), (BLOCK / 2, 0));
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
        fetch(phone, FAMILIAR.lend, 0).await,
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

/// A declared lend's service is told its terms in `x-svrngs-terms`; others none; a client's own never. Planted: sent always.
#[tokio::test]
async fn the_service_is_told_its_lender_s_terms_only_where_it_declared_them() {
    let world = World::new(|_| {}).await;
    let (origin, heads) = origins::head_origin().await;
    let declared = serde_json::json!({ "port": origin.port(), "kind": "k", "refused": [], "groups": [super::NS],
        "declares": { "measures": ["tokens"], "readings": ["model.idle_seconds"] },
        "allowances": [{ "measure": { "service": "tokens" }, "per_person": 100_000, "reset": "explicit" }],
        "conditions": [{ "reading": "model.idle_seconds", "bound": { "at_least": 900 } }] });
    world.lend("model", declared);
    world.lend("plain", serde_json::json!({ "port": origin.port(), "kind": "k", "refused": [], "groups": [super::NS] }));
    let bo = world.as_key(2, Alpn::Member).await;
    let forged = "x-svrngs-terms: {\"allowances\":[]}\r\n";
    for lend in ["model", "plain"] {
        let reply = ask(bo, "GET", &format!("/lend/{lend}/v1/models"), forged).await;
        assert!(reply.status < 500, "{}", reply.text);
    }
    let told = heads.lock().unwrap().clone();
    let terms = |head: &str| {
        super::header_values(head, "x-svrngs-terms")
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>()
    };
    let want = serde_json::json!({
        "allowances": [{ "measure": { "service": "tokens" }, "per_person": 100_000, "reset": "explicit" }],
        "conditions": [{ "reading": "model.idle_seconds", "bound": { "at_least": 900 } }] });
    let model: Vec<serde_json::Value> = terms(&told[0])
        .iter()
        .map(|t| serde_json::from_str(t).unwrap())
        .collect();
    assert_eq!(
        model,
        [want],
        "the declared lend's service is told its terms, and only the door's"
    );
    assert!(
        terms(&told[1]).is_empty(),
        "the undeclared lend's service is told none: {}",
        told[1]
    );
}

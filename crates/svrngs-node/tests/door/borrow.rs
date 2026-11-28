// SPDX-License-Identifier: AGPL-3.0-or-later
//! A borrow link (svrn-docs rings/current/LENDING_CLUB_BORROW.md, B9): the
//! library makes a link for one group and one lend
//! (`svrngs_node::borrow::lend_to`), and a pass its key signs opens that
//! lend and nothing else the library lends. A lends `model` and `shelf`,
//! each to no group; Nora stands in no group held here.
//!
//! The reach (B2, B3): a member's computer keeps the pasted link
//! (`borrow::keep`) and opens the lend at its own origin, each pass signed
//! by the link's key, on one connection kept to the library.

use super::common::{as_you_in, heard, loopback_sockets, Browser};
use super::{actor_of, ask, header_values, origins, signing, start, unix_now, World, SECRET};
use std::time::Duration;
use svrngs_core::alpn::Alpn;
use svrngs_core::pass::{Label, Pass};
use svrngs_node::borrow::{self, lend_to, Borrow};
use svrngs_node::lend::{self, LendName};
use svrngs_node::node::Node;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const NORA: u8 = 20;

/// `by`'s pass to Nora for `label` alone, for a minute.
fn pass_for(by: &ed25519_dalek::SigningKey, label: &Label) -> String {
    let nora = actor_of(&super::signing(NORA));
    let pass = Pass::sign(by, &nora, (label.clone(), Vec::new()), unix_now() + 60);
    format!("x-svrngs-pass: {}\r\n", pass.encode())
}

/// **A link opens the one lend it was made for (B9).** Film Club's link
/// for `model` lists its key on `model` alone, in Film Club's name: its
/// pass opens `model` to Nora, and its pass for `shelf` is refused there,
/// the service never asked. The link reads back to its label and both
/// names, and no trace of the making carries the link or its secret.
/// Planted, watched failing: the key listed on `shelf` as well.
#[tokio::test]
async fn link_opens_the_one_lend_it_was_made_for() {
    let (heard, _heard) = super::common::heard("borrow=debug,lend=debug,door=debug");
    let world = World::new(|_| {}).await;
    let (origin, heads) = origins::head_origin().await;
    for name in ["model", "shelf"] {
        let body = serde_json::json!({ "port": origin.port(), "kind": "k", "groups": [] });
        world.lend(name, body);
    }
    let (dir, model) = (world.dir.path(), LendName::parse("model").unwrap());
    let at = (world.a.net().id(), Vec::new());
    let (film, library) = ("Film Club".to_string(), "Elm Street Library".to_string());
    let made = lend_to(dir, at, &model, film, library).unwrap().unwrap();

    let link = made.encode();
    let read = Borrow::parse(&link).expect("the link reads back");
    assert_eq!(
        (read.lend.as_str(), read.from.as_str()),
        ("model", "Elm Street Library")
    );
    assert_eq!(read.to, "Film Club");
    assert_eq!(read.token, made.token);
    let key = made.token.key();
    let keys = |name: &str| {
        let lent = lend::read(dir, &LendName::parse(name).unwrap())
            .unwrap()
            .unwrap();
        lent.terms
            .keys
            .into_iter()
            .map(|k| (k.key.to_string(), k.name))
            .collect::<Vec<_>>()
    };
    assert_eq!(keys("model"), [(actor_of(&key), "Film Club".to_string())]);
    assert_eq!(keys("shelf"), [], "listed on another lend");

    let nora = world.as_key(NORA, Alpn::Lend).await;
    let opened = async |name: &str| {
        let label = world.label(name);
        let pass = pass_for(&key, &label);
        ask(nora, "GET", &format!("/lend/{label}/"), &pass).await
    };
    let model = opened("model").await;
    assert_eq!(model.status, 200, "{}", model.text);
    let shelf = opened("shelf").await;
    assert_eq!(
        shelf.status, 403,
        "the link opened another lend: {}",
        shelf.text
    );
    assert_eq!(
        heads.lock().unwrap().len(),
        1,
        "the service was asked for shelf"
    );

    let traced = String::from_utf8_lossy(&heard.0.lock().unwrap()).into_owned();
    let secret: String = made
        .token
        .secret
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    for kept in [
        link.as_str(),
        &made.token.encode(),
        &secret,
        &hex::encode(key.to_bytes()),
    ] {
        assert!(
            !traced.contains(kept),
            "a trace carries the link or its secret: {kept}"
        );
    }
}

/// A lends `model` (the head-keeping origin, a secret, one declared send)
/// to `groups`, and makes Film Club's link for it.
async fn library(
    groups: &[&str],
) -> (World, std::sync::Arc<std::sync::Mutex<Vec<String>>>, Borrow) {
    let world = World::new(|_| {}).await;
    let (origin, heads) = origins::head_origin().await;
    let body = serde_json::json!({ "port": origin.port(), "kind": "k", "groups": groups,
        "sends": ["POST /v1/chat"] });
    world.lend("model", body);
    world.secret("model", "authorization", SECRET);
    let (dir, model) = (world.dir.path(), LendName::parse("model").unwrap());
    let at = (world.a.net().id(), Vec::new());
    let (film, library) = ("Film Club".to_string(), "Elm Street Library".to_string());
    let made = lend_to(dir, at, &model, film, library).unwrap().unwrap();
    (world, heads, made)
}

/// A computer of `seed`, its groups seeded by `before`, that has met A
/// only by its address, as a relay would let it.
async fn member(
    world: &World,
    seed: u8,
    before: impl FnOnce(&std::path::Path),
) -> (Node, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    before(dir.path());
    let node = start(seed, dir.path()).await;
    let a = world.a.endpoint();
    node.net().add_known_peer(a.id(), loopback_sockets(a));
    (node, dir)
}

/// `method path` asked of `on` at `host` as a program with the token: the
/// answer's head, and its body up to a second.
async fn asked(on: &Node, host: &str, method: &str, path: &str) -> (String, String) {
    let browser = Browser::of(on);
    let mut sock = tokio::net::TcpStream::connect(on.api_addr()).await.unwrap();
    let length = if method == "GET" {
        ""
    } else {
        "Content-Length: 0\r\n"
    };
    let text = format!(
        "{method} {path} HTTP/1.1\r\n{length}{}Host: {host}\r\nConnection: close\r\n\r\n",
        browser.as_you()
    );
    let text = as_you_in(&mut sock, browser.token(), &text).await;
    sock.write_all(text.as_bytes()).await.unwrap();
    let mut got = Vec::new();
    let read = tokio::time::timeout(Duration::from_secs(20), sock.read_to_end(&mut got));
    read.await.expect("an answer").unwrap();
    let got = String::from_utf8_lossy(&got).into_owned();
    let (head, body) = got.split_once("\r\n\r\n").unwrap_or((&got, ""));
    (head.to_string(), body.to_string())
}

/// `method path` of the lend `label` at `on`'s origin for it.
async fn at_origin(on: &Node, label: &Label, method: &str, path: &str) -> (String, String) {
    let host = format!("{label}.localhost:{}", on.api_addr().port());
    asked(on, &host, method, path).await
}

/// The last head the service was sent.
fn last(heads: &std::sync::Mutex<Vec<String>>) -> String {
    heads
        .lock()
        .unwrap()
        .last()
        .cloned()
        .expect("the service was asked")
}

/// No trace `heard` and no line of `extra` carries the link or its secret.
fn untold(made: &Borrow, heard: &super::common::Said, extra: &str) {
    let traced = String::from_utf8_lossy(&heard.0.lock().unwrap()).into_owned();
    let secret: String = made
        .token
        .secret
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let token = made.token.encode();
    let key = hex::encode(made.token.key().to_bytes());
    for kept in [made.encode().as_str(), &token, &secret, &key] {
        assert!(
            !traced.contains(kept),
            "a trace carries the link or its secret: {kept}"
        );
        assert!(
            !extra.contains(kept),
            "a line carries the link or its secret: {kept}"
        );
    }
}

/// **A member's computer opens a borrowed lend with the link (B2, B3).**
/// B, in no group with A, keeps Film Club's link, readable by its person
/// alone; keeping it again changes nothing. At B's origin a read and the
/// declared send pass, the service told the link's key and no person and
/// no secret; a write is refused in the lend's words; a label nothing was
/// borrowed as is 404. Every request went on one connection to A. No
/// trace carries the link. Planted, watched failing: the origin signing
/// with the computer's own key (403).
#[tokio::test]
async fn reach_opens_a_borrowed_lend_as_nobody_on_one_connection() {
    let (heard, _heard) = heard("debug");
    let (world, heads, made) = library(&[]).await;
    let (b, dir) = member(&world, 40, |_| {}).await;
    assert!(
        borrow::keep(dir.path(), &made).unwrap(),
        "the link is new here"
    );
    assert!(
        !borrow::keep(dir.path(), &made).unwrap(),
        "pasting it again changes something"
    );
    let file = dir.path().join("borrowed").join(made.label().as_str());
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(
        mode & 0o777,
        0o600,
        "the link is readable by another account"
    );
    let label = world.label("model");
    assert_eq!(made.label(), label);
    let accepted = || world.a.endpoint().metrics().socket.num_conns_opened.get();
    let before = accepted();

    let (head, body) = at_origin(&b, &label, "GET", "/x").await;
    assert!(head.starts_with("HTTP/1.1 200"), "a read: {head}\n{body}");
    let seen = last(&heads);
    let key = actor_of(&made.token.key());
    assert_eq!(header_values(&seen, "x-svrngs-vouched"), [key.as_str()]);
    assert_eq!(header_values(&seen, "x-svrngs-label"), [label.as_str()]);
    for absent in ["x-svrngs-person", "x-svrngs-key", "authorization"] {
        assert!(header_values(&seen, absent).is_empty(), "{absent}: {seen}");
    }
    assert!(!seen.contains("a-key-1234"), "{seen}");
    let (head, body) = at_origin(&b, &label, "POST", "/v1/chat").await;
    assert!(
        head.starts_with("HTTP/1.1 200"),
        "a declared send: {head}\n{body}"
    );
    let (head, body) = at_origin(&b, &label, "PUT", "/x").await;
    assert!(head.starts_with("HTTP/1.1 403"), "a write: {head}\n{body}");
    assert!(
        body.contains("to read and to send to, nothing else"),
        "{body}"
    );
    assert_eq!(
        heads.lock().unwrap().len(),
        2,
        "the service was asked for the write"
    );
    let (head, body) = at_origin(&b, &world.label("shelf"), "GET", "/x").await;
    assert!(
        head.starts_with("HTTP/1.1 404"),
        "nothing borrowed: {head}\n{body}"
    );

    assert_eq!(
        accepted() - before,
        1,
        "the library accepted more than one connection"
    );
    untold(&made, &heard, "");
}

/// **Two computers keeping one link both get in.** B and C each keep
/// Film Club's link, and each reads the lend under its key.
#[tokio::test]
async fn reach_lets_in_every_computer_that_keeps_the_link() {
    let (world, heads, made) = library(&[]).await;
    let label = world.label("model");
    for seed in [40, 41] {
        let (on, dir) = member(&world, seed, |_| {}).await;
        borrow::keep(dir.path(), &made).unwrap();
        let (head, body) = at_origin(&on, &label, "GET", "/x").await;
        assert!(
            head.starts_with("HTTP/1.1 200"),
            "computer {seed}: {head}\n{body}"
        );
        let key = actor_of(&made.token.key());
        assert_eq!(
            header_values(&last(&heads), "x-svrngs-vouched"),
            [key.as_str()]
        );
    }
}

/// **The link first, when the library is in a group here too.** Bo's
/// computer (key 2) stands in `trip` with A, and `model` is open to trip
/// as well as to Film Club's key: with the link kept, Bo's requests go as
/// nobody, under the link's key (B3); without it, as Bo, by the group.
/// No line of trip's record carries the link.
#[tokio::test]
async fn reach_by_the_link_first_when_the_library_is_in_a_group_here() {
    let (heard, _heard) = heard("debug");
    let (world, heads, made) = library(&["trip"]).await;
    let trip = |dir: &std::path::Path| {
        let rail = svrngs_runtime::RingRail::new(dir, std::sync::Arc::new(signing(2)));
        let people = [("ada", 1), ("bo", 2)].map(|(p, k)| {
            (
                svrngs_node::Person::parse(p).unwrap(),
                vec![actor_of(&signing(k))],
            )
        });
        rail.set_seed(
            "trip",
            &svrngs_node::Roster::new(people.into_iter().collect()),
        )
        .unwrap();
    };
    let (bo, dir) = member(&world, 2, trip).await;
    let label = world.label("model");

    let (head, body) = at_origin(&bo, &label, "GET", "/x").await;
    assert!(
        head.starts_with("HTTP/1.1 200"),
        "by the group: {head}\n{body}"
    );
    assert_eq!(
        header_values(&last(&heads), "x-svrngs-person"),
        ["bo"],
        "{}",
        last(&heads)
    );

    borrow::keep(dir.path(), &made).unwrap();
    let (head, body) = at_origin(&bo, &label, "GET", "/x").await;
    assert!(
        head.starts_with("HTTP/1.1 200"),
        "by the link: {head}\n{body}"
    );
    let seen = last(&heads);
    let key = actor_of(&made.token.key());
    assert_eq!(
        header_values(&seen, "x-svrngs-vouched"),
        [key.as_str()],
        "{seen}"
    );
    assert!(header_values(&seen, "x-svrngs-person").is_empty(), "{seen}");

    let api = bo.api_addr().to_string();
    let (head, log) = asked(&bo, &api, "GET", "/v1/rail/log?namespace=trip").await;
    assert!(head.starts_with("HTTP/1.1 200"), "{head}\n{log}");
    untold(&made, &heard, &log);
}

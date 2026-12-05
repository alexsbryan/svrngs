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
//!
//! The stop (B5, B6): the library takes a link's key away as `svrngs
//! unshare --key` does, its door cutting what is open under it as club
//! built, and the member's computer says who stopped lending it to whom,
//! from the names the link carries, and asks the library no more.
//!
//! The limit (B4): a key's entry may hold its group to so many computers
//! with an answer open at once, and the member's computer past it is told
//! so in the library's name and the group's, and asks nothing again itself.
//!
//! The key (B1): drawn as its link is made, one for each borrow, never the
//! library's computer's or person's.
//!
//! No new listener, route or protocol (B8) is a property of the change, held
//! by the gate rather than a run here: scripts/trust_check.py holds every
//! listener and page policy to scripts/trust_floor.txt, the reach rides
//! `Alpn::Lend`, a closed set in svrngs-core, and surface_list_tests.rs holds
//! every app route to scripts/surface.txt.
//!
//! The chat (new 5): llama-server lent under its shipped terms, nothing
//! typed, serves its own chat page through a borrowed lend, and `/slots`
//! and the model-loading routes kept back.
//!
//! Use, fully: a link's holder uses the lend as a member of its group does,
//! every method and path but what its lender keeps back from everyone, and
//! the door's own fixed refusals; Jellyfin's sign-in among them.

use super::common::{as_you_in, heard, loopback_sockets, Browser};
use super::key::carries;
use super::live::cut;
use super::{actor_of, ask, header_values, origins, signing, start, unix_now, World, SECRET};
use std::time::Duration;
use svrngs_core::alpn::Alpn;
use svrngs_core::pass::{Label, Pass};
use svrngs_node::borrow::{self, lend_to, Borrow};
use svrngs_node::lend::{self, LendName};
use svrngs_node::node::Node;
use svrngs_node::share;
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

/// **A link's key is made for its one borrow (B1).** Film Club's links for
/// `model` and for `shelf` are two links, each with a key of its own, and
/// neither is the library's computer's key or its person's: each is drawn
/// as its link is made. Planted, watched failing: `invite::draw` keeping
/// its secret all zeroes, so both links carry one key.
#[tokio::test]
async fn a_links_key_is_made_for_its_one_borrow() {
    let world = World::new(|_| {}).await;
    let (origin, _heads) = origins::head_origin().await;
    for name in ["model", "shelf"] {
        let body = serde_json::json!({ "port": origin.port(), "kind": "k", "groups": [] });
        world.lend(name, body);
    }
    let made = |name: &str| {
        let at = (world.a.net().id(), Vec::new());
        let (to, from) = ("Film Club".to_string(), "Elm Street Library".to_string());
        let name = LendName::parse(name).unwrap();
        lend_to(world.dir.path(), at, &name, to, from)
            .unwrap()
            .unwrap()
    };
    let (model, shelf) = (made("model"), made("shelf"));
    assert_ne!(model.encode(), shelf.encode(), "one link for two borrows");
    let (model, shelf) = (model.token.key(), shelf.token.key());
    assert_ne!(model.to_bytes(), shelf.to_bytes(), "two borrows, one key");
    let computer = *world.a.net().id().as_bytes();
    let person = signing(1).verifying_key().to_bytes();
    for key in [&model, &shelf] {
        let public = key.verifying_key().to_bytes();
        assert_ne!(public, computer, "a link carries the computer's key");
        assert_ne!(public, person, "a link carries the person's key");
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
    let read = tokio::time::timeout(super::timing::HANG_GUARD, sock.read_to_end(&mut got));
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
/// alone; keeping it again changes nothing. At B's origin a read, the
/// declared send and a write no `sends:` row names each reach the service,
/// told the link's key and no person and no secret; a label nothing was
/// borrowed as is 404. Every request went on one connection to A. No
/// trace carries the link. Planted, watched failing: the origin signing
/// with the computer's own key (403); the door before links used a lend
/// fully, the write refused (403).
#[cfg(unix)]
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
    assert!(head.starts_with("HTTP/1.1 200"), "a write: {head}\n{body}");
    let seen = last(&heads);
    assert!(seen.starts_with("PUT /x "), "{seen}");
    assert_eq!(header_values(&seen, "x-svrngs-vouched"), [key.as_str()]);
    for absent in ["x-svrngs-person", "x-svrngs-key", "authorization"] {
        assert!(header_values(&seen, absent).is_empty(), "{absent}: {seen}");
    }
    assert!(!seen.contains("a-key-1234"), "{seen}");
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

/// `GET /stream` of the lend `label` at `on`'s origin, as a program with
/// the token: the socket, its request sent, the answer to be read.
async fn streamed(on: &Node, label: &Label) -> tokio::net::TcpStream {
    let browser = Browser::of(on);
    let mut sock = tokio::net::TcpStream::connect(on.api_addr()).await.unwrap();
    let host = format!("{label}.localhost:{}", on.api_addr().port());
    let text = format!(
        "GET /stream HTTP/1.1\r\n{}Host: {host}\r\n\r\n",
        browser.as_you()
    );
    let text = as_you_in(&mut sock, browser.token(), &text).await;
    sock.write_all(text.as_bytes()).await.unwrap();
    sock
}

/// How many times the library's door has judged a pass from a key the
/// lend does not list: once for each time a stopped link was asked under.
fn asked_unlisted(heard: &super::common::Said) -> usize {
    let traced = String::from_utf8_lossy(&heard.0.lock().unwrap()).into_owned();
    traced
        .matches("the pass's signer is no key this lend lists")
        .count()
}

/// **A stop, said on the borrower's side (B5, B6).** B keeps Film Club's
/// link and C Waller Block's, and each streams `model` at its own
/// origin. The library takes Film Club's key away as `svrngs unshare
/// --key` does: from that on a monotonic clock, B's open answer ends
/// within 2 s, and C's goes on. B's next open is refused in the library's
/// name and the group's; the one after, and one after the same link is
/// pasted again, ask the library nothing. D, pasting the stopped link
/// after, is told the same. A new link for Film Club, pasted on B, takes
/// the stopped one's place and opens `model` under its new key.
/// Planted, watched failing: B asking the library again after the
/// refusal.
#[tokio::test]
async fn stopped_says_who_stopped_it_asks_no_more_and_a_new_link_opens_it() {
    let (heard, _heard) = heard("debug");
    let world = World::new(|_| {}).await;
    let origin = origins::released_origin().await;
    let body = serde_json::json!({ "port": origin.addr.port(), "kind": "k", "groups": [] });
    world.lend("model", body);
    let (dir, model) = (world.dir.path(), LendName::parse("model").unwrap());
    let link = |to: &str| {
        let at = (world.a.net().id(), Vec::new());
        let (to, library) = (to.to_string(), "Elm Street Library".to_string());
        lend_to(dir, at, &model, to, library).unwrap().unwrap()
    };
    let (film, waller) = (link("Film Club"), link("Waller Block"));
    let label = world.label("model");
    let (b, b_dir) = member(&world, 40, |_| {}).await;
    let (c, c_dir) = member(&world, 41, |_| {}).await;
    borrow::keep(b_dir.path(), &film).unwrap();
    borrow::keep(c_dir.path(), &waller).unwrap();
    let two = Duration::from_secs(2);

    let mut on_b = streamed(&b, &label).await;
    let b_chunks = origin.stream(0).await;
    let mut on_c = streamed(&c, &label).await;
    let c_chunks = origin.stream(1).await;
    b_chunks.release();
    c_chunks.release();
    carries(&mut on_b, "chunk 1\n", two).await;
    carries(&mut on_c, "chunk 1\n", two).await;

    // Film Club's key taken away, as `svrngs unshare model --key "Film Club"`.
    let taken = lend::mutate(dir, &model, svrngs_node::events::By::Test, |l| {
        l.terms.keys.retain(|k| k.name != "Film Club")
    });
    assert!(taken.unwrap());
    let began = std::time::Instant::now();
    b_chunks.release();
    cut(&mut on_b, began, "cut-key-taken-away", two).await;
    c_chunks.release();
    carries(&mut on_c, "chunk 2\n", two).await;

    let words = "The library this link names, “Elm Street Library”, does not take it for “Film Club”: it was stopped, or never lent.";
    let before = asked_unlisted(&heard);
    let (head, body) = at_origin(&b, &label, "GET", "/x").await;
    assert!(
        head.starts_with("HTTP/1.1 403"),
        "the next open: {head}\n{body}"
    );
    assert!(body.contains(words), "the next open: {body}");
    let asked = asked_unlisted(&heard);
    assert!(
        asked > before,
        "the library was not asked under the stopped link"
    );
    let (head, body) = at_origin(&b, &label, "GET", "/x").await;
    assert!(
        head.starts_with("HTTP/1.1 403") && body.contains(words),
        "again: {head}\n{body}"
    );
    assert!(
        !borrow::keep(b_dir.path(), &film).unwrap(),
        "the same link is new"
    );
    assert!(
        film.stopped(b_dir.path()),
        "pasting the link again forgot its stop"
    );
    let (head, body) = at_origin(&b, &label, "GET", "/x").await;
    assert!(
        head.starts_with("HTTP/1.1 403") && body.contains(words),
        "pasted again: {head}\n{body}"
    );
    assert_eq!(
        asked_unlisted(&heard),
        asked,
        "B asked the library again under the stopped link"
    );

    let (d, d_dir) = member(&world, 42, |_| {}).await;
    borrow::keep(d_dir.path(), &film).unwrap();
    let (head, body) = at_origin(&d, &label, "GET", "/x").await;
    assert!(
        head.starts_with("HTTP/1.1 403") && body.contains(words),
        "pasted after, on D: {head}\n{body}"
    );

    let fresh = link("Film Club");
    assert!(
        borrow::keep(b_dir.path(), &fresh).unwrap(),
        "the new link is not new"
    );
    assert!(
        !fresh.stopped(b_dir.path()),
        "the new link is marked stopped"
    );
    let (head, body) = at_origin(&b, &label, "GET", "/x").await;
    assert!(
        head.starts_with("HTTP/1.1 200"),
        "the new link: {head}\n{body}"
    );
    let key = actor_of(&fresh.token.key());
    assert_eq!(
        header_values(&last(&origin.heads), "x-svrngs-vouched"),
        [key.as_str()]
    );
    untold(&film, &heard, &body);
}

/// **A clock a few seconds ahead is not a stop.** A pass the link's key
/// signs on a member's computer whose clock reads 5 seconds ahead of the
/// library's, for as long as a borrowed pass lasts
/// (`origin::BORROWED_PASS_FOR`), opens the lend: a borrowed pass ends a
/// minute short of what the library accepts. Planted, watched failing: a
/// borrowed pass lasting a second short (`OWN_PASS_FOR - 1`), refused as
/// one that outlasts.
#[tokio::test]
async fn stopped_is_not_said_of_a_clock_a_few_seconds_ahead() {
    let (world, _heads, made) = library(&[]).await;
    let label = world.label("model");
    let nora = actor_of(&super::signing(NORA));
    let ahead = unix_now() + 5 + i64::from(svrngs_node::origin::BORROWED_PASS_FOR);
    let pass = Pass::sign(&made.token.key(), &nora, (label.clone(), Vec::new()), ahead);
    let pass = format!("x-svrngs-pass: {}\r\n", pass.encode());
    let on = world.as_key(NORA, Alpn::Lend).await;
    let reply = ask(on, "GET", &format!("/lend/{label}/x"), &pass).await;
    assert_eq!(reply.status, 200, "a clock 5 s ahead: {}", reply.text);
}

/// **A listed key's pass refused is not a stop (B5, B6).** The library
/// accepts Film Club's passes for 3 seconds less than a borrowed pass
/// lasts: what it sees of a member's clock more than a minute ahead. B's
/// open is refused with a kind of its own (`unvouched`), never the
/// `pass` an unlisted key gets; B is told in the link's names what
/// happened and to check its clock, and nothing is marked. Once the
/// library accepts what it accepted before, B's next open goes through.
/// Planted, watched failing: every `pass`-like refusal taken as a stop
/// (this row's start, where the door answered `pass` and B was told
/// "stopped lending" for good).
#[tokio::test]
async fn stopped_is_not_marked_on_a_listed_keys_pass_refused() {
    let (world, heads, made) = library(&[]).await;
    let (dir, model) = (world.dir.path(), LendName::parse("model").unwrap());
    let longest = |secs: u32| {
        let secs = std::num::NonZeroU32::new(secs).unwrap();
        let set = lend::mutate(dir, &model, svrngs_node::events::By::Test, |l| {
            l.terms.keys[0].longest = secs
        });
        assert!(set.unwrap());
    };
    longest(svrngs_node::origin::BORROWED_PASS_FOR - 3);
    let label = world.label("model");
    let (b, b_dir) = member(&world, 40, |_| {}).await;
    borrow::keep(b_dir.path(), &made).unwrap();

    let (head, body) = at_origin(&b, &label, "GET", "/x").await;
    assert!(head.starts_with("HTTP/1.1 403"), "{head}\n{body}");
    assert_eq!(
        header_values(&head, "x-svrngs-refused"),
        ["unvouched"],
        "{head}"
    );
    let words = "Elm Street Library did not take this computer's ask for model, though it still lends it to Film Club. Check that this computer sets its date and time automatically, then try again.";
    assert!(body.contains(words), "B is told: {body}");
    assert!(
        !made.stopped(b_dir.path()),
        "a listed key's pass refused marked the link stopped"
    );
    assert!(heads.lock().unwrap().is_empty(), "the service was asked");

    longest(svrngs_node::origin::OWN_PASS_FOR.get());
    let (head, body) = at_origin(&b, &label, "GET", "/x").await;
    assert!(
        head.starts_with("HTTP/1.1 200"),
        "the library's clock agreed again: {head}\n{body}"
    );
}

/// **A stopped link gives way to the group (the review's finding 2).**
/// Bo's computer stands in `trip` with A, which lends `model` to trip.
/// Someone in trip posts a link naming A and `model` whose key A lists
/// nowhere, and Bo keeps it: its first open is refused, and the link
/// marked stopped. From then on Bo's opens go by the group, as Bo, since
/// A is a contact here. Planted, watched failing: a stopped link kept
/// first whoever its computer is.
#[tokio::test]
async fn stopped_link_gives_way_to_a_group_its_computer_stands_in() {
    let (world, heads, _made) = library(&["trip"]).await;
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
    let crafted = Borrow {
        token: svrngs_node::invite::draw(world.a.net().id(), Vec::new()),
        lend: LendName::parse("model").unwrap(),
        from: "Ada".into(),
        to: "Trip".into(),
    };
    borrow::keep(dir.path(), &crafted).unwrap();
    let label = world.label("model");

    let (head, body) = at_origin(&bo, &label, "GET", "/x").await;
    assert!(
        head.starts_with("HTTP/1.1 403"),
        "the crafted link: {head}\n{body}"
    );
    assert!(
        crafted.stopped(dir.path()),
        "the crafted link is not marked stopped"
    );
    let (head, body) = at_origin(&bo, &label, "GET", "/x").await;
    assert!(
        head.starts_with("HTTP/1.1 200"),
        "by the group after: {head}\n{body}"
    );
    assert_eq!(
        header_values(&last(&heads), "x-svrngs-person"),
        ["bo"],
        "{}",
        last(&heads)
    );
}

/// **A key's limit counts computers (B4).** Film Club's key is held to 1
/// computer at once, Waller Block's to none. While B streams `model` under
/// Film Club's link, B's own second request goes through, and C, holding
/// the same link, is refused as busy in the library's name and the
/// group's; once B's answer closes, C is let in. Under Waller Block's link,
/// D and E have answers open together. Planted, watched failing: requests
/// counted, not computers (B's own second request refused under 1).
#[tokio::test]
async fn limit_counts_computers_with_an_answer_open_under_the_key() {
    let (heard, _heard) = heard("debug");
    let world = World::new(|_| {}).await;
    let origin = origins::released_origin().await;
    let body = serde_json::json!({ "port": origin.addr.port(), "kind": "k", "groups": [] });
    world.lend("model", body);
    let (dir, model) = (world.dir.path(), LendName::parse("model").unwrap());
    let link = |to: &str| {
        let at = (world.a.net().id(), Vec::new());
        let (to, library) = (to.to_string(), "Elm Street Library".to_string());
        lend_to(dir, at, &model, to, library).unwrap().unwrap()
    };
    let (film, waller) = (link("Film Club"), link("Waller Block"));
    // Film Club held to one computer at once, as its librarian may set it.
    let one = std::num::NonZeroU16::new(1);
    let set = lend::mutate(dir, &model, svrngs_node::events::By::Test, |l| {
        let film = l.terms.keys.iter_mut().find(|k| k.name == "Film Club");
        film.unwrap().at_once = one;
    });
    assert!(set.unwrap());
    let label = world.label("model");
    let mut members = Vec::new();
    for (seed, kept) in [(50, &film), (51, &film), (52, &waller), (53, &waller)] {
        let (node, node_dir) = member(&world, seed, |_| {}).await;
        borrow::keep(node_dir.path(), kept).unwrap();
        members.push((node, node_dir));
    }
    let [(b, _), (c, _), (d, _), (e, _)] = &members[..] else {
        unreachable!()
    };
    let two = Duration::from_secs(2);

    let mut on_b = streamed(b, &label).await;
    let b_chunks = origin.stream(0).await;
    b_chunks.release();
    carries(&mut on_b, "chunk 1\n", two).await;
    let (head, body) = at_origin(b, &label, "GET", "/x").await;
    assert!(
        head.starts_with("HTTP/1.1 200"),
        "B's own second request, its stream open: {head}\n{body}"
    );
    let (head, body) = at_origin(c, &label, "GET", "/x").await;
    assert!(
        head.starts_with("HTTP/1.1 503"),
        "C, B's answer open: {head}\n{body}"
    );
    let words = "Everyone Elm Street Library lets Film Club have at once is using model. Try again in a moment.";
    assert!(body.contains(words), "C is told: {body}");

    // B's answer closes: its reader goes, and the chunks after find it
    // gone (a write to a socket its reader closed fails only after the
    // first, which the peer's reset answers).
    // Let in is the claim, inside the hang guard; how soon a reading
    // against 2 s (common/timing.rs).
    drop(on_b);
    let began = std::time::Instant::now();
    let head = loop {
        b_chunks.release();
        let (head, body) = at_origin(c, &label, "GET", "/x").await;
        if !head.starts_with("HTTP/1.1 503") || began.elapsed() > super::timing::HANG_GUARD {
            break format!("{head}\n{body}");
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    assert!(
        head.starts_with("HTTP/1.1 200"),
        "C, B's answer closed: {head}"
    );
    super::timing::timing("let-in-after-close", began.elapsed(), Some(two));

    let mut on_d = streamed(d, &label).await;
    let d_chunks = origin.stream(1).await;
    d_chunks.release();
    carries(&mut on_d, "chunk 1\n", two).await;
    let (head, body) = at_origin(e, &label, "GET", "/x").await;
    assert!(
        head.starts_with("HTTP/1.1 200"),
        "E, under a key with no limit, D's answer open: {head}\n{body}"
    );
    untold(&film, &heard, &body);
}

/// A lends llama-server at `port` as `share --program llama-server` lends
/// it on its lender's yes to apps sending: the paths kept back and the
/// sends its shipped terms say (`programs/llama-server.txt`), nothing typed;
/// and Film Club's link for it.
fn lent_as_shipped(world: &World, port: u16) -> Borrow {
    let kind = lend::Program::parse("llama-server").unwrap();
    let body = serde_json::json!({ "port": port, "kind": "llama-server", "groups": [],
        "refused": share::kept_of(&kind, ""), "sends": share::sends_of(&kind, "") });
    world.lend("model", body);
    let (dir, model) = (world.dir.path(), LendName::parse("model").unwrap());
    let at = (world.a.net().id(), Vec::new());
    let (film, library) = ("Film Club".to_string(), "Elm Street Library".to_string());
    lend_to(dir, at, &model, film, library).unwrap().unwrap()
}

/// `method path` of the lend `label` at `on`'s origin, as a program with
/// the token, with `extra` headers and `body`: the answer's head and its
/// body's bytes, read to its end or for `wait`.
async fn sent(
    on: &Node,
    label: &Label,
    (method, path, extra): (&str, &str, &str),
    body: &[u8],
    wait: Duration,
) -> (String, Vec<u8>) {
    let browser = Browser::of(on);
    let mut sock = tokio::net::TcpStream::connect(on.api_addr()).await.unwrap();
    let host = format!("{label}.localhost:{}", on.api_addr().port());
    let text = format!(
        "{method} {path} HTTP/1.1\r\nContent-Length: {}\r\n{extra}{}Host: {host}\r\nConnection: close\r\n\r\n",
        body.len(),
        browser.as_you()
    );
    let text = as_you_in(&mut sock, browser.token(), &text).await;
    sock.write_all(text.as_bytes()).await.unwrap();
    sock.write_all(body).await.unwrap();
    let mut got = Vec::new();
    let _ = tokio::time::timeout(wait, sock.read_to_end(&mut got)).await;
    let at = got.windows(4).position(|w| w == b"\r\n\r\n");
    let at = at.expect("an answer's head");
    let head = String::from_utf8_lossy(&got[..at]).into_owned();
    let mut body = got[at + 4..].to_vec();
    if head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        body = dechunked(&body);
    }
    (head, body)
}

/// A chunked body's bytes, its framing gone.
fn dechunked(mut raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    while let Some(at) = raw.windows(2).position(|w| w == b"\r\n") {
        let size = String::from_utf8_lossy(&raw[..at]);
        let size = size.split(';').next().unwrap_or("").trim();
        let Ok(size) = usize::from_str_radix(size, 16) else {
            break;
        };
        let start = at + 2;
        if size == 0 || raw.len() < start + size {
            out.extend_from_slice(&raw[start.min(raw.len())..(start + size).min(raw.len())]);
            break;
        }
        out.extend_from_slice(&raw[start..start + size]);
        raw = &raw[(start + size + 2).min(raw.len())..];
    }
    out
}

/// The chat request llama-server's own page sends: JSON, its conversation
/// named, the answer streamed.
const CHAT_HEADERS: &str = "Content-Type: application/json\r\nX-Conversation-Id: borrow-chat\r\n";

/// A question the model answers in a few tokens.
const CHAT: &str = r#"{"messages":[{"role":"user","content":"Say hi in three words."}],"stream":true,"max_tokens":16}"#;

/// **llama-server's chat is a send its shipped terms declare (new 5).** A
/// lends llama-server as `share --program llama-server` does, nothing typed,
/// and B keeps Film Club's link: at B's origin the chat page's own requests,
/// `GET /props`, `GET /v1/models` and `POST /v1/chat/completions`, reach the
/// service; `/slots`, `/models/load` and `/v1/chat/completions/control` stay
/// kept back, refused before the service is asked, in the words a member is
/// told. Planted, watched failing: the terms as they were, with no chat
/// send (the chat is refused as a write); the door before links used a
/// lend fully, a kept path told "to read and to send to, nothing else".
#[tokio::test]
async fn chat_is_a_send_the_shipped_terms_declare() {
    let world = World::new(|_| {}).await;
    let (origin, heads) = origins::head_origin().await;
    let made = lent_as_shipped(&world, origin.port());
    let (b, dir) = member(&world, 40, |_| {}).await;
    borrow::keep(dir.path(), &made).unwrap();
    let label = world.label("model");
    let second = Duration::from_secs(5);
    let chat = ("POST", "/v1/chat/completions", CHAT_HEADERS);
    let (head, body) = sent(&b, &label, chat, CHAT.as_bytes(), second).await;
    let body = String::from_utf8_lossy(&body);
    assert!(head.starts_with("HTTP/1.1 200"), "the chat: {head}\n{body}");
    let seen = last(&heads);
    assert!(seen.starts_with("POST /v1/chat/completions "), "{seen}");
    for path in ["/props", "/v1/models"] {
        let (head, body) = at_origin(&b, &label, "GET", path).await;
        assert!(head.starts_with("HTTP/1.1 200"), "{path}: {head}\n{body}");
    }
    let asked = heads.lock().unwrap().len();
    for (method, path) in [
        ("GET", "/slots"),
        ("POST", "/models/load"),
        ("POST", "/v1/chat/completions/control"),
    ] {
        let (head, body) = at_origin(&b, &label, method, path).await;
        assert!(
            head.starts_with("HTTP/1.1 403"),
            "{method} {path}: {head}\n{body}"
        );
        assert!(body.contains("model is lent without /"), "{path}: {body}");
    }
    assert_eq!(
        heads.lock().unwrap().len(),
        asked,
        "the service was asked for a path kept back"
    );
}

/// **A lend from before chat was a send answers a link's chat, and its
/// lender allows apps to send in place.** A lends llama-server as v1.14.0
/// lent it, apps sending to its embeddings alone, and makes Film Club's
/// link on the home page: the group's line says where apps can't send yet.
/// At B's origin the chat and any other write reach the service: a link
/// uses the lend as its group does, `sends:` rows or none. `POST /lent`
/// `"sends"`, its lender's yes for apps, adds the sends its shipped terms
/// say, the link's key left as listed, and the line says no more of it.
/// Planted, watched failing: the door before links used a lend fully, the
/// chat refused (403, "can only be read here so far").
#[tokio::test]
async fn a_lend_from_before_chat_was_a_send_answers_a_link_and_allows_apps_in_place() {
    let world = World::new(|_| {}).await;
    let (origin, heads) = origins::head_origin().await;
    let kind = lend::Program::parse("llama-server").unwrap();
    let body = serde_json::json!({ "port": origin.port(), "kind": "llama-server", "groups": [],
        "refused": share::kept_of(&kind, ""), "sends": ["POST /v1/embeddings"] });
    world.lend("model", body);
    let (dir, model) = (world.dir.path(), LendName::parse("model").unwrap());
    let held = || lend::read(dir, &model).unwrap().unwrap().terms;
    let borrow = r#"{"lend":"model","to":{"borrow":["Film Club","Elm Street Library",false]}}"#;
    let (status, made) = lent(&world.a, Some(borrow)).await;
    assert_eq!(status, 200, "{made:#}");
    let made = Borrow::parse(made["link"].as_str().unwrap()).expect("a borrow link");
    let line = async || lent(&world.a, None).await.1["borrowing"]["model"][0].clone();
    assert_eq!(
        line().await["unsent"],
        serde_json::json!(["POST /v1/chat/completions"])
    );
    let keys = held().keys;

    let (b, kept) = member(&world, 40, |_| {}).await;
    borrow::keep(kept.path(), &made).unwrap();
    let label = world.label("model");
    let chat = ("POST", "/v1/chat/completions", CHAT_HEADERS);
    let second = Duration::from_secs(5);
    let (head, body) = sent(&b, &label, chat, CHAT.as_bytes(), second).await;
    let body = String::from_utf8_lossy(&body).into_owned();
    assert!(head.starts_with("HTTP/1.1 200"), "the chat: {head}\n{body}");
    assert!(last(&heads).starts_with("POST /v1/chat/completions "));
    let (head, body) = at_origin(&b, &label, "PUT", "/x").await;
    assert!(head.starts_with("HTTP/1.1 200"), "a write: {head}\n{body}");
    assert!(last(&heads).starts_with("PUT /x "));

    let (status, said) = lent(&world.a, Some(r#"{"lend":"model","to":"sends"}"#)).await;
    assert_eq!(status, 204, "{said:#}");
    assert_eq!(held().sends, share::sends_of(&kind, ""));
    assert_eq!(held().keys, keys, "allowing sends changed the link's key");
    assert_eq!(line().await["unsent"], serde_json::json!([]));
    let (head, body) = sent(&b, &label, chat, CHAT.as_bytes(), second).await;
    let body = String::from_utf8_lossy(&body);
    assert!(head.starts_with("HTTP/1.1 200"), "the chat: {head}\n{body}");
}

/// Jellyfin's own sign-in: its client named in `X-Emby-Authorization`, the
/// account's name and password in the body. Jellyfin reads its client from
/// either that or `Authorization`; this test's transport asks as a program
/// does, whose `Authorization` is svrngs's own, so it names the other.
const JELLYFIN_SIGN_IN: &str = "Content-Type: application/json\r\nX-Emby-Authorization: MediaBrowser Client=\"Jellyfin Web\", Device=\"Firefox\", DeviceId=\"mei-1\", Version=\"10.10.0\"\r\n";

/// The web page's own: its client and, once signed in, its token, in
/// `Authorization`, as Jellyfin Web 10.10 sends each request.
const JELLYFIN_PAGE_AUTH: &str = "MediaBrowser Client=\"Jellyfin Web\", Device=\"Firefox\", DeviceId=\"mei-1\", Version=\"10.10.0\", Token=\"mei-session-1\"";

/// `method path` of the lend `label` at `on`'s origin as a page there sends
/// it, with the session svrngs opened at that origin and `extra` headers
/// and `body`: the answer's head.
async fn as_page(
    on: &Node,
    label: &Label,
    (method, path, extra): (&str, &str, &str),
    body: &str,
) -> String {
    let browser = Browser::of(on);
    let host = format!("{label}.localhost:{}", on.api_addr().port());
    let page = format!(
        "Sec-Fetch-Site: same-origin\r\nSec-Fetch-Mode: cors\r\nOrigin: http://{host}\r\n{extra}"
    );
    let proof = browser.proof(method, &host, path, &page, body).await;
    assert!(!proof.is_empty(), "no session opened at {host}");
    let text = format!(
        "{method} {path} HTTP/1.1\r\nHost: {host}\r\n{page}{proof}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let mut sock = tokio::net::TcpStream::connect(on.api_addr()).await.unwrap();
    sock.write_all(text.as_bytes()).await.unwrap();
    let mut got = Vec::new();
    let read = tokio::time::timeout(super::timing::HANG_GUARD, sock.read_to_end(&mut got));
    read.await.expect("an answer").unwrap();
    let got = String::from_utf8_lossy(&got).into_owned();
    got.split_once("\r\n\r\n")
        .map_or(got.clone(), |(h, _)| h.to_string())
}

/// **A browser on a link signs in to Jellyfin, its own `Authorization` as
/// sent.** A lends Jellyfin as shipped, keeping an account for apps that
/// read it, and B keeps Film Club's link. At the lend's origin on B, the
/// page's `POST /Users/AuthenticateByName` and then `GET /Users/Me`, each
/// with Jellyfin Web's `Authorization: MediaBrowser Client=…, Token=…`,
/// reach the service with that header exactly as sent, one value, and
/// none of the lender's: not its readers' account. Planted, watched
/// failing: the door before links used a lend fully, the sign-in refused
/// (403 closed), the service never asked.
#[tokio::test]
async fn a_browser_on_a_link_signs_in_to_jellyfin_its_header_as_sent() {
    let world = World::new(|_| {}).await;
    let (origin, heads) = origins::head_origin().await;
    let kind = lend::Program::parse("jellyfin").unwrap();
    let body = serde_json::json!({ "port": origin.port(), "kind": "jellyfin", "groups": [],
        "refused": share::kept_of(&kind, ""), "sends": share::sends_of(&kind, "") });
    world.lend("jellyfin", body);
    let (dir, name) = (world.dir.path(), LendName::parse("jellyfin").unwrap());
    let readers = lend::readers_dir(dir, &name);
    let lenders = r#"MediaBrowser Token="the-readers-token""#;
    svrngs_node::declared::write_declared_in(&readers, "authorization", lenders).unwrap();
    let at = (world.a.net().id(), Vec::new());
    let (film, library) = ("Film Club".to_string(), "Elm Street Library".to_string());
    let made = lend_to(dir, at, &name, film, library).unwrap().unwrap();
    let (b, kept) = member(&world, 40, |_| {}).await;
    borrow::keep(kept.path(), &made).unwrap();
    let label = world.label("jellyfin");
    let auth = format!("Authorization: {JELLYFIN_PAGE_AUTH}\r\n");
    let json = format!("Content-Type: application/json\r\n{auth}");
    let asks = [
        (
            "POST",
            "/Users/AuthenticateByName",
            json.as_str(),
            r#"{"Username":"mei","Pw":"popcorn"}"#,
        ),
        ("GET", "/Users/Me", auth.as_str(), ""),
    ];
    for (method, path, extra, body) in asks {
        let head = as_page(&b, &label, (method, path, extra), body).await;
        assert!(head.starts_with("HTTP/1.1 200"), "{method} {path}: {head}");
        let seen = last(&heads);
        assert!(seen.starts_with(&format!("{method} {path} ")), "{seen}");
        assert_eq!(
            header_values(&seen, "authorization"),
            [JELLYFIN_PAGE_AUTH],
            "{seen}"
        );
        assert!(!seen.contains("the-readers-token"), "{seen}");
        assert!(header_values(&seen, "x-svrngs-person").is_empty(), "{seen}");
        eprintln!("{method} {path}: the service saw Authorization: {JELLYFIN_PAGE_AUTH}");
    }
}

/// **A link signs in to Jellyfin with an account its lender made.** A
/// lends Jellyfin as `share --program jellyfin` does, nothing typed, and B
/// keeps Film Club's link. At B's origin Jellyfin's sign-in, `POST
/// /Users/AuthenticateByName`, reaches the service with the client's own
/// header, as sent, and no person told; so does what its pages
/// send once signed in, `POST /Sessions/Playing`. Planted, watched failing:
/// the door before links used a lend fully, the sign-in refused (403, "to
/// read and to send to, nothing else"), the service never asked.
#[tokio::test]
async fn a_link_signs_in_to_jellyfin_with_an_account_its_lender_made() {
    let world = World::new(|_| {}).await;
    let (origin, heads) = origins::head_origin().await;
    let kind = lend::Program::parse("jellyfin").unwrap();
    let body = serde_json::json!({ "port": origin.port(), "kind": "jellyfin", "groups": [],
        "refused": share::kept_of(&kind, ""), "sends": share::sends_of(&kind, "") });
    world.lend("jellyfin", body);
    let (dir, name) = (world.dir.path(), LendName::parse("jellyfin").unwrap());
    let at = (world.a.net().id(), Vec::new());
    let (film, library) = ("Film Club".to_string(), "Elm Street Library".to_string());
    let made = lend_to(dir, at, &name, film, library).unwrap().unwrap();
    let (b, kept) = member(&world, 40, |_| {}).await;
    borrow::keep(kept.path(), &made).unwrap();
    let label = world.label("jellyfin");
    let second = Duration::from_secs(5);

    let sign_in = ("POST", "/Users/AuthenticateByName", JELLYFIN_SIGN_IN);
    let account = br#"{"Username":"mei","Pw":"popcorn"}"#;
    let (head, body) = sent(&b, &label, sign_in, account, second).await;
    let body = String::from_utf8_lossy(&body);
    assert!(
        head.starts_with("HTTP/1.1 200"),
        "the sign-in: {head}\n{body}"
    );
    let seen = last(&heads);
    assert!(
        seen.starts_with("POST /Users/AuthenticateByName "),
        "{seen}"
    );
    let client = header_values(&seen, "x-emby-authorization");
    assert_eq!(client.len(), 1, "{seen}");
    assert!(
        client[0].starts_with("MediaBrowser Client=\"Jellyfin Web\""),
        "{seen}"
    );
    let key = actor_of(&made.token.key());
    assert_eq!(header_values(&seen, "x-svrngs-vouched"), [key.as_str()]);
    for absent in ["x-svrngs-person", "x-svrngs-key", "x-svrngs-user"] {
        assert!(header_values(&seen, absent).is_empty(), "{absent}: {seen}");
    }

    let playing = ("POST", "/Sessions/Playing", JELLYFIN_SIGN_IN);
    let (head, body) = sent(&b, &label, playing, b"{}", second).await;
    let body = String::from_utf8_lossy(&body);
    assert!(head.starts_with("HTTP/1.1 200"), "playing: {head}\n{body}");
    assert!(last(&heads).starts_with("POST /Sessions/Playing "));
}

/// llama-server, `--port` free on loopback, its own chat page on, once
/// `/health` answers; why not, otherwise. Its log goes to `log`.
async fn llama_with_its_page(
    model: &crate::model::Model,
    log: &std::path::Path,
) -> Result<(tokio::process::Child, u16), String> {
    std::fs::File::create(log).map_err(|e| format!("{}: {e}", log.display()))?;
    let http = reqwest::Client::new();
    let mut last_exit = String::new();
    for attempt in 1..=3 {
        // The socket cannot be passed to llama-server. A caller can take this
        // ephemeral port between our bind(0) and its bind; the gate saw that
        // at 50737. Retry only if the child exits, with a fresh port each time.
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = free.local_addr().unwrap().port();
        drop(free);
        let out = std::fs::OpenOptions::new()
            .append(true)
            .open(log)
            .map_err(|e| format!("{}: {e}", log.display()))?;
        let mut child = tokio::process::Command::new(&model.server)
            .args(["-m", &model.gguf.to_string_lossy(), "--host", "127.0.0.1"])
            .args(["--port", &port.to_string(), "-c", "4096"])
            .stdout(out.try_clone().unwrap())
            .stderr(out)
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| format!("llama-server did not start: {e}"))?;
        let health = format!("http://127.0.0.1:{port}/health");
        let mut exited = false;
        for _ in 0..120 {
            if let Some(status) = child
                .try_wait()
                .map_err(|e| format!("llama-server status: {e}"))?
            {
                last_exit =
                    format!("llama-server exited {status} before /health, attempt {attempt}");
                eprintln!("{last_exit}; see {}", log.display());
                exited = true;
                break;
            }
            let up = http.get(&health).send().await;
            if up.is_ok_and(|a| a.status().is_success()) {
                return Ok((child, port));
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        if !exited {
            return Err(format!(
                "llama-server did not answer /health within a minute; see {}",
                log.display()
            ));
        }
    }
    Err(format!("{last_exit}; see {}", log.display()))
}

/// `gz`'s bytes unzipped by the system's `gunzip`, as text.
fn gunzipped(gz: &[u8]) -> String {
    let mut child = std::process::Command::new("gunzip")
        .arg("-c")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("gunzip");
    std::io::Write::write_all(&mut child.stdin.take().unwrap(), gz).unwrap();
    let out = child.wait_with_output().unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// **llama-server's own chat page through a borrowed lend, on the real
/// model (new 5; the trial's Q5).** Qwen2.5-0.5B-Instruct Q4_K_M under
/// llama-server, each where `crate::model::here` finds it, its page on, lent as `share
/// --program llama-server` lends it, nothing typed; B keeps Film Club's
/// link. At B's origin, what the page asks: `GET /` in gzip, the bundle it
/// names, `/props` and `/v1/models` are 200; `GET /slots` is 403, which the
/// page reads as every slot idle (`programs/llama-server.txt`); and the
/// page's chat request streams back events the model made, counted, never
/// read for their words. Never-ran, said with what was missing and how to
/// get it ([`crate::unjudged::never_ran`]), where the model or llama-server
/// is not here, and check.sh fails on it. Planted, watched failing: the
/// terms as they were (the chat is refused); the model's file moved away
/// (never-ran naming it, check.sh's `tests` step said never-ran).
///
/// `cargo test -p svrngs-node --test door borrow::chat -- --nocapture`
#[tokio::test]
async fn chat_on_the_real_model_through_a_borrowed_lend() {
    let up = match crate::model::here() {
        Ok(model) => {
            let log =
                std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("borrow-chat-llama.log");
            llama_with_its_page(&model, &log).await
        }
        Err(missing) => Err(missing),
    };
    let (_model, port) = match up {
        Ok(up) => up,
        Err(why) => return crate::unjudged::never_ran(&format!("door borrow::chat: {why}")),
    };
    let world = World::new(|_| {}).await;
    let made = lent_as_shipped(&world, port);
    let (b, dir) = member(&world, 40, |_| {}).await;
    borrow::keep(dir.path(), &made).unwrap();
    let label = world.label("model");
    let wait = Duration::from_secs(60);
    let get = |path| ("GET", path, "Accept-Encoding: gzip\r\n");

    let (head, page) = sent(&b, &label, get("/"), b"", wait).await;
    assert!(head.starts_with("HTTP/1.1 200"), "the page: {head}");
    let page = gunzipped(&page);
    let bundle = page
        .split('"')
        .find(|s| s.contains("/bundle.") && s.ends_with(".js"))
        .unwrap_or_else(|| panic!("the page names its bundle: {page}"));
    let bundle = bundle.trim_start_matches('.');
    for path in [bundle, "/props", "/v1/models"] {
        let (head, body) = sent(&b, &label, get(path), b"", wait).await;
        eprintln!(
            "GET {path}: {} ({} bytes)",
            head.lines().next().unwrap(),
            body.len()
        );
        assert!(head.starts_with("HTTP/1.1 200"), "{path}: {head}");
    }
    let (head, body) = sent(&b, &label, get("/slots"), b"", wait).await;
    let body = String::from_utf8_lossy(&body);
    eprintln!("GET /slots: {} {body}", head.lines().next().unwrap());
    assert!(head.starts_with("HTTP/1.1 403"), "/slots: {head}\n{body}");

    let chat = ("POST", "/v1/chat/completions", CHAT_HEADERS);
    let (head, body) = sent(&b, &label, chat, CHAT.as_bytes(), wait).await;
    let body = String::from_utf8_lossy(&body);
    // What the door carried, counted: the model's events, each a choice,
    // and the stream's end. Their words are the model's, not the door's.
    let events = body
        .lines()
        .filter_map(|l| l.strip_prefix("data: "))
        .filter_map(|d| serde_json::from_str::<serde_json::Value>(d).ok())
        .filter(|v| v["choices"].as_array().is_some_and(|c| !c.is_empty()))
        .count();
    eprintln!(
        "POST /v1/chat/completions: {} — {events} events streamed, {} bytes",
        head.lines().next().unwrap(),
        body.len()
    );
    assert!(head.starts_with("HTTP/1.1 200"), "the chat: {head}\n{body}");
    assert!(events > 0, "no event of the model's streamed: {body}");
    assert!(
        body.contains("data: [DONE]"),
        "the stream did not end: {body}"
    );
    eprintln!("BORROW_CHAT=passed");
}

/// **A chat reaches llama-server without its conversation's name, its
/// lender's own too** (`programs/llama-server.txt`, `drops:`): lent as
/// shipped, the chat page's request through Film Club's link reaches the
/// service with no `x-conversation-id`, and so does the same request at the
/// lend's origin on A, carried as its lender's own person (`Who::Own`, said
/// in the origin's trace), whose `/v1/stream` is kept back too, so the
/// header would only keep its Stop from ending the answer. Planted, each
/// watched failing: the row out of the table (both carry it); the door
/// sparing its lender's own person (A's carries it).
#[tokio::test]
async fn a_chat_reaches_llama_server_without_its_conversation_id_its_lenders_own_too() {
    let (heard, _heard) = heard("origin=debug");
    let world = World::new(|_| {}).await;
    let (origin, heads) = origins::head_origin().await;
    let made = lent_as_shipped(&world, origin.port());
    let (b, dir) = member(&world, 40, |_| {}).await;
    borrow::keep(dir.path(), &made).unwrap();
    let label = world.label("model");
    let chat = ("POST", "/v1/chat/completions", CHAT_HEADERS);
    let wait = Duration::from_secs(5);
    for (on, whose) in [(&b, "a friend's"), (&world.a, "its lender's own")] {
        let (head, _) = sent(on, &label, chat, CHAT.as_bytes(), wait).await;
        assert!(head.starts_with("HTTP/1.1 200"), "{whose}: {head}");
        let seen = last(&heads);
        let kept = header_values(&seen, "x-conversation-id");
        assert!(kept.is_empty(), "{whose}: {seen}");
    }
    // A's request reached its door as its lender's own person (origin.rs
    // `reach`, `Serving::Own`), so the drop holds there too.
    let traced = String::from_utf8_lossy(&heard.0.lock().unwrap()).into_owned();
    assert!(
        traced.contains("origin: this computer's own lend"),
        "{traced}"
    );
}

/// **A group's drop is taken off every request, as the table's** (`drops:`
/// in a group's own `programs/<word>.txt`, copied into the lend as it is
/// lent): A lends `notes`, a word svrngs ships no terms for, its group's
/// file dropping `x-session`; the request through Film Club's link and the
/// lender's own at the lend's origin each reach the service without it,
/// another header kept. Planted, watched failing: the door reading the
/// table's drops alone (both carry it).
#[tokio::test]
async fn a_group_s_drop_is_taken_off_every_request() {
    let world = World::new(|_| {}).await;
    let (origin, heads) = origins::head_origin().await;
    let body = serde_json::json!({ "port": origin.port(), "kind": "notes", "groups": [],
        "drops": ["x-session"] });
    world.lend("notes", body);
    let (dir, name) = (world.dir.path(), LendName::parse("notes").unwrap());
    let at = (world.a.net().id(), Vec::new());
    let (film, library) = ("Film Club".to_string(), "Elm Street Library".to_string());
    let made = lend_to(dir, at, &name, film, library).unwrap().unwrap();
    let (b, kept) = member(&world, 40, |_| {}).await;
    borrow::keep(kept.path(), &made).unwrap();
    let label = world.label("notes");
    let ask = (
        "POST",
        "/save",
        "X-Session: keep-going\r\nX-Other: kept\r\n",
    );
    let wait = Duration::from_secs(5);
    for (on, whose) in [(&b, "a friend's"), (&world.a, "its lender's own")] {
        let (head, _) = sent(on, &label, ask, b"{}", wait).await;
        assert!(head.starts_with("HTTP/1.1 200"), "{whose}: {head}");
        let seen = last(&heads);
        assert!(
            header_values(&seen, "x-session").is_empty(),
            "{whose}: {seen}"
        );
        assert_eq!(header_values(&seen, "x-other"), ["kept"], "{whose}: {seen}");
    }
}

/// What llama-server's log at `log` says once it says one of `said`, waited
/// for inside the hang guard; it never saying one is a failure.
async fn logged(log: &std::path::Path, said: &[&str]) -> String {
    let read = || std::fs::read_to_string(log).unwrap_or_default();
    let seen = async {
        loop {
            let text = read();
            if said.iter().any(|s| text.contains(s)) {
                return text;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    };
    let seen = tokio::time::timeout(super::timing::HANG_GUARD, seen).await;
    seen.unwrap_or_else(|_| panic!("llama-server's log said none of {said:?}: {}", read()))
}

/// A question llama-server's model answers at length, streamed as the chat
/// page asks: `ignore_eos` and 2,000 tokens, so it ends at that limit unless
/// it is stopped, never at the model's choice (a run without them saw the
/// model stop after 38 tokens, by itself, 0.2 s past the hold).
const LONG: &str = r#"{"messages":[{"role":"user","content":"Count from 1 to 3000, one number per line, nothing else."}],"stream":true,"ignore_eos":true,"max_tokens":2000}"#;

/// **A hold's cut frees llama-server from a friend's chat** (the operator,
/// 2026-11-30; `programs/llama-server.txt`, `drops:`). The real model
/// under llama-server, its page on, lent as shipped; B keeps Film Club's
/// link and sends the chat page's request, `X-Conversation-Id` and all,
/// asking for a long answer. Once the model is decoding it, A's lender
/// holds the lend, begun past its grace, and the door cuts the answer and
/// closes its connection to the service. llama-server must say `stop:
/// cancel task` (state, waited for inside the hang guard), never decode on
/// to the answer's end, which it does with the header carried. How long
/// the cancel took after the hold is a `TIMING` reading. Never-ran where
/// the model or llama-server is not here, as `borrow::chat`. Planted,
/// watched failing: the `drops:` row out of the table (the log says `stop
/// processing` with no cancel).
///
/// `cargo test -p svrngs-node --test door borrow::cut -- --nocapture`
#[tokio::test]
async fn cut_by_a_hold_a_friends_chat_frees_llama_server() {
    let log = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("borrow-cut-llama.log");
    let up = match crate::model::here() {
        Ok(model) => llama_with_its_page(&model, &log).await,
        Err(missing) => Err(missing),
    };
    let (_model, port) = match up {
        Ok(up) => up,
        Err(why) => return crate::unjudged::never_ran(&format!("door borrow::cut: {why}")),
    };
    let world = World::new(|_| {}).await;
    let made = lent_as_shipped(&world, port);
    let (b, dir) = member(&world, 40, |_| {}).await;
    borrow::keep(dir.path(), &made).unwrap();
    let label = world.label("model");
    let chat = ("POST", "/v1/chat/completions", CHAT_HEADERS);
    let asked = sent(&b, &label, chat, LONG.as_bytes(), super::timing::HANG_GUARD);
    let held = async {
        logged(&log, &["launch_slot_"]).await;
        let name = LendName::parse("model").unwrap();
        assert!(lend::keep_mine(world.dir.path(), &name, None, 0).unwrap());
        let back = Some(lend::Back::Done);
        assert!(lend::keep_mine(world.dir.path(), &name, back, unix_now() - 31).unwrap());
        let began = std::time::Instant::now();
        let ended = logged(&log, &["cancel task", "stop processing"]).await;
        super::timing::timing("llama-server-freed-past-the-hold", began.elapsed(), None);
        ended
    };
    let ((head, _), ended) = tokio::join!(asked, held);
    assert!(head.starts_with("HTTP/1.1 200"), "the chat: {head}");
    let ends = |l: &&str| l.contains("cancel task") || l.contains("stop processing");
    let ended: Vec<&str> = ended.lines().filter(ends).collect();
    eprintln!("llama-server: {ended:?}");
    assert!(
        ended
            .first()
            .is_some_and(|l| l.contains("stop: cancel task")),
        "llama-server decoded on past the hold's cut: {ended:?}"
    );
    eprintln!("BORROW_CUT=passed");
}

/// `body` sent to the home page's `/lent` on `on` as its page sends it,
/// `GET` with none: the answer's status and its JSON, `null` for none.
async fn lent(on: &Node, body: Option<&str>) -> (u16, serde_json::Value) {
    paged(on, "/lent", body).await
}

/// `body` sent to the home page's `route` on `on` as its page sends it,
/// `GET` with none, as [`lent`].
async fn paged(on: &Node, route: &str, body: Option<&str>) -> (u16, serde_json::Value) {
    let browser = Browser::of(on);
    let host = format!("svrngs.localhost:{}", on.api_addr().port());
    let extra =
        format!("Sec-Fetch-Site: same-origin\r\nSec-Fetch-Mode: cors\r\nOrigin: http://{host}\r\n");
    let (method, sent) = body.map_or(("GET", ""), |b| ("POST", b));
    let path = browser.path(&host, route, &extra);
    let proof = browser.proof(method, &host, &path, &extra, sent).await;
    let text = format!(
        "{method} {path} HTTP/1.1\r\nHost: {host}\r\n{extra}{proof}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{sent}",
        sent.len()
    );
    let mut sock = tokio::net::TcpStream::connect(on.api_addr()).await.unwrap();
    sock.write_all(text.as_bytes()).await.unwrap();
    let mut got = Vec::new();
    let read = tokio::time::timeout(super::timing::HANG_GUARD, sock.read_to_end(&mut got));
    read.await.expect("an answer").unwrap();
    let got = String::from_utf8_lossy(&got).into_owned();
    let (head, rest) = got.split_once("\r\n\r\n").unwrap_or((&got, ""));
    let status = head
        .split(' ')
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let rest = if head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        String::from_utf8_lossy(&dechunked(rest.as_bytes())).into_owned()
    } else {
        rest.to_string()
    };
    (
        status,
        serde_json::from_str(&rest).unwrap_or(serde_json::Value::Null),
    )
}

/// **The librarian's row, by the home page's own route (svrn-docs
/// LENDING_CLUB_BORROW.md, "What the librarian does" 1 to 4; B4, B7).**
/// Film Club's link and Waller Block's are made by `POST /lent`, carrying
/// the library's name and the group's; B keeps the first and C the
/// second, and each streams `model`. `GET /lent` gives each group's line:
/// one computer, its answer open, and never a computer's key or address.
/// A limit set on Film Club's line is kept and leaves B's answer open.
/// Stop lending for Film Club answers that one answer was stopped; B's
/// answer ends within 2 s and C's goes on. New link for Waller Block
/// stops its first link and answers a fresh one. Planted, watched
/// failing: a key's entry matched whole by the door's sweep (the limit
/// set cuts B's answer).
#[tokio::test]
async fn the_home_page_lends_stops_and_counts_each_group() {
    let world = World::new(|_| {}).await;
    let origin = origins::released_origin().await;
    let body = serde_json::json!({ "port": origin.addr.port(), "kind": "k", "groups": [] });
    world.lend("model", body);
    let (dir, model) = (world.dir.path(), LendName::parse("model").unwrap());
    let ask = |to: &str, from: Option<&str>, stop: bool| {
        serde_json::json!({ "lend": "model", "to": { "borrow": [to, from, stop] } }).to_string()
    };
    let mut links = Vec::new();
    for to in ["Film Club", "Waller Block"] {
        let (status, made) =
            lent(&world.a, Some(&ask(to, Some("Elm Street Library"), false))).await;
        assert_eq!(status, 200, "{made:#}");
        assert_eq!(
            (made["to"].as_str(), made["stop"].as_bool()),
            (Some(to), Some(false))
        );
        let link = Borrow::parse(made["link"].as_str().unwrap()).expect("a borrow link");
        assert_eq!(
            (link.from.as_str(), link.to.as_str()),
            ("Elm Street Library", to)
        );
        assert_eq!(link.lend, model);
        links.push(link);
    }
    let (status, again) = lent(
        &world.a,
        Some(&ask("Film Club", Some("Elm Street Library"), false)),
    )
    .await;
    assert_eq!(status, 403, "a second link for one group: {again:#}");
    assert!(
        again["error"]
            .as_str()
            .unwrap_or_default()
            .contains("press New link"),
        "{again:#}"
    );
    let label = world.label("model");
    let (b, b_dir) = member(&world, 60, |_| {}).await;
    let (c, c_dir) = member(&world, 61, |_| {}).await;
    borrow::keep(b_dir.path(), &links[0]).unwrap();
    borrow::keep(c_dir.path(), &links[1]).unwrap();
    let two = Duration::from_secs(2);
    let mut on_b = streamed(&b, &label).await;
    let b_chunks = origin.stream(0).await;
    let mut on_c = streamed(&c, &label).await;
    let c_chunks = origin.stream(1).await;
    b_chunks.release();
    c_chunks.release();
    carries(&mut on_b, "chunk 1\n", two).await;
    carries(&mut on_c, "chunk 1\n", two).await;

    let (_, listed) = lent(&world.a, None).await;
    let lines = &listed["borrowing"]["model"];
    assert_eq!(lines[0]["name"], "Film Club", "{listed:#}");
    assert_eq!(lines[0]["at_once"], serde_json::Value::Null, "{listed:#}");
    assert_eq!(
        (lines[0]["used"][0].as_u64(), lines[0]["used"][1].as_u64()),
        (Some(1), Some(1)),
        "{listed:#}"
    );
    assert_eq!(lines[1]["name"], "Waller Block", "{listed:#}");
    let text = lines.to_string();
    for (node, link) in [(&b, &links[0]), (&c, &links[1])] {
        let key = node.net().id().to_string();
        assert!(!text.contains(&key), "a computer's key on the row: {text}");
        assert!(
            !text.contains(&actor_of(&link.token.key())),
            "a link's key on the row: {text}"
        );
    }
    assert!(!text.contains("127.0.0.1"), "an address on the row: {text}");

    let limit = serde_json::json!({ "lend": "model", "to": { "at-once": ["Film Club", 2] } });
    let (status, _) = lent(&world.a, Some(&limit.to_string())).await;
    assert_eq!(status, 204);
    let kept = lend::read(dir, &model).unwrap().unwrap().terms.keys;
    assert_eq!(kept[0].at_once, std::num::NonZeroU16::new(2));
    // A whole sweep past the change, so a cut it made is seen.
    tokio::time::sleep(Duration::from_millis(1500)).await;
    b_chunks.release();
    carries(&mut on_b, "chunk 2\n", two).await;

    let (status, stopped) = lent(&world.a, Some(&ask("Film Club", None, true))).await;
    let began = std::time::Instant::now();
    assert_eq!(status, 200, "{stopped:#}");
    assert_eq!(
        stopped["stopped"], 1,
        "one answer open under Film Club's key: {stopped:#}"
    );
    assert_eq!(stopped["link"], serde_json::Value::Null, "{stopped:#}");
    b_chunks.release();
    cut(&mut on_b, began, "cut-link-stopped", two).await;
    c_chunks.release();
    carries(&mut on_c, "chunk 2\n", two).await;

    let (status, fresh) = lent(
        &world.a,
        Some(&ask("Waller Block", Some("Elm Street Library"), true)),
    )
    .await;
    assert_eq!(status, 200, "{fresh:#}");
    assert_eq!(fresh["stop"], true, "{fresh:#}");
    let fresh = Borrow::parse(fresh["link"].as_str().unwrap()).expect("a fresh link");
    assert_ne!(
        fresh.token.key(),
        links[1].token.key(),
        "New link made the same key"
    );
    let kept = lend::read(dir, &model).unwrap().unwrap().terms.keys;
    let names: Vec<_> = kept
        .iter()
        .map(|k| (k.name.as_str(), k.key.as_str().to_string()))
        .collect();
    assert_eq!(names, [("Waller Block", actor_of(&fresh.token.key()))]);
}

/// **The borrower's box, by the home page's own route (svrn-docs
/// LENDING_CLUB_BORROW.md, "What the borrower does" 2 and 4; B2, B7).**
/// B, in no group, has nothing kept: `GET /join` with no link lists none.
/// Film Club's link pasted, `POST /join` keeps it, nothing asked, and
/// answers its row: the lend's label, its name, the library's and the
/// group's, nothing stopped; `GET /join` lists it, and it opens at B's
/// origin. No row carries the link, its key or B's key. A link cut short
/// is refused as one, not as a join with no name, and never echoed. Once
/// the library takes the key away, B's next open marks it stopped, and the
/// row, listed or pasted again, says so in the link's names. Planted,
/// watched failing: the row's stopped words left out (`None` always).
#[tokio::test]
async fn the_home_page_keeps_a_pasted_link_and_lists_it() {
    let (world, _heads, film) = library(&[]).await;
    let (dir, model) = (world.dir.path(), LendName::parse("model").unwrap());
    let label = world.label("model");
    let (b, _b_dir) = member(&world, 70, |_| {}).await;
    let pasted = serde_json::json!({ "link": film.encode() }).to_string();

    assert_eq!(paged(&b, "/join", None).await, (200, serde_json::json!([])));
    let (status, row) = paged(&b, "/join", Some(&pasted)).await;
    assert_eq!(status, 200, "{row:#}");
    let says = serde_json::json!([
        label.as_str(),
        "model",
        "Elm Street Library",
        "Film Club",
        null
    ]);
    assert_eq!(row, says);
    assert_eq!(
        paged(&b, "/join", None).await,
        (200, serde_json::json!([says]))
    );
    let (head, body) = at_origin(&b, &label, "GET", "/x").await;
    assert!(
        head.starts_with("HTTP/1.1 200"),
        "the lend opens: {head}\n{body}"
    );
    let text = row.to_string();
    for never in [
        film.token.encode(),
        actor_of(&film.token.key()),
        b.net().id().to_string(),
    ] {
        assert!(!text.contains(&never), "on the row: {text}");
    }

    let cut = film.encode()[..40].to_string();
    let (status, refused) = paged(
        &b,
        "/join",
        Some(&serde_json::json!({ "link": cut }).to_string()),
    )
    .await;
    assert_eq!(status, 400, "{refused:#}");
    let said = refused["error"].as_str().unwrap_or_default();
    assert!(
        said.contains("not a whole link") && !said.contains(&cut[16..]),
        "{said}"
    );

    let taken = lend::mutate(dir, &model, svrngs_node::events::By::Test, |l| {
        l.terms.keys.retain(|k| k.name != "Film Club")
    });
    assert!(taken.unwrap());
    let (head, _) = at_origin(&b, &label, "GET", "/x").await;
    assert!(head.starts_with("HTTP/1.1 403"), "the next open: {head}");
    let stopped = serde_json::json!([
        label.as_str(),
        "model",
        "Elm Street Library",
        "Film Club",
        film.said_stopped()
    ]);
    assert_eq!(
        paged(&b, "/join", None).await,
        (200, serde_json::json!([stopped]))
    );
    assert_eq!(paged(&b, "/join", Some(&pasted)).await, (200, stopped));
}

/// Remove on the home page takes a kept link off this computer: the list
/// no longer carries it, the lend no longer opens from here, and the same
/// link pasted again is kept as before. A stopped link's mark goes with
/// it, so pasting it again is a fresh paste, judged by its library anew.
#[tokio::test]
async fn the_home_page_removes_a_kept_link_and_its_stopped_mark() {
    let (world, _heads, film) = library(&[]).await;
    let (dir, model) = (world.dir.path(), LendName::parse("model").unwrap());
    let label = world.label("model");
    let (b, b_dir) = member(&world, 71, |_| {}).await;
    let pasted = serde_json::json!({ "link": film.encode() }).to_string();
    let remove = serde_json::json!({ "remove": label.as_str() }).to_string();
    let kept = b_dir.path().join("borrowed");
    let files = || {
        let names = std::fs::read_dir(&kept)
            .unwrap()
            .map(|f| f.unwrap().file_name());
        names
            .map(|n| n.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
    };

    assert_eq!(paged(&b, "/join", Some(&pasted)).await.0, 200);
    let (head, _) = at_origin(&b, &label, "GET", "/x").await;
    assert!(head.starts_with("HTTP/1.1 200"), "the lend opens: {head}");
    let (status, left) = paged(&b, "/join", Some(&remove)).await;
    assert_eq!(
        (status, left),
        (200, serde_json::json!([])),
        "Remove answers those left"
    );
    assert_eq!(paged(&b, "/join", None).await, (200, serde_json::json!([])));
    assert_eq!(files(), Vec::<String>::new(), "nothing of the link is kept");
    let (head, body) = at_origin(&b, &label, "GET", "/x").await;
    assert!(
        head.starts_with("HTTP/1.1 404"),
        "no longer opens here: {head}\n{body}"
    );

    let (status, row) = paged(&b, "/join", Some(&pasted)).await;
    assert_eq!(
        (status, &row[4]),
        (200, &serde_json::Value::Null),
        "{row:#}"
    );
    let (head, _) = at_origin(&b, &label, "GET", "/x").await;
    assert!(
        head.starts_with("HTTP/1.1 200"),
        "pasted again, it opens: {head}"
    );

    let taken = lend::mutate(dir, &model, svrngs_node::events::By::Test, |l| {
        l.terms.keys.retain(|k| k.name != "Film Club")
    });
    assert!(taken.unwrap());
    let (head, _) = at_origin(&b, &label, "GET", "/x").await;
    assert!(head.starts_with("HTTP/1.1 403"), "stopped: {head}");
    let (_, row) = paged(&b, "/join", None).await;
    assert_eq!(row[0][4], serde_json::json!(film.said_stopped()), "{row:#}");
    assert_eq!(
        files().len(),
        2,
        "the link and its stopped mark: {:?}",
        files()
    );
    let (status, left) = paged(&b, "/join", Some(&remove)).await;
    assert_eq!((status, left), (200, serde_json::json!([])));
    assert_eq!(
        files(),
        Vec::<String>::new(),
        "the stopped mark went with it"
    );
    let (_, row) = paged(&b, "/join", Some(&pasted)).await;
    assert_eq!(row[4], serde_json::Value::Null, "a fresh paste: {row:#}");
}

/// **Film night: a borrow link waits out its library's hold, and the same
/// link plays after** (svrn-docs rings/current/LENDER_HOLD.md §3.8, §6).
/// The library's `model` stands in for a film, each segment a request of
/// its own as a player fetches it (`/videos/1/segN.ts`). B's club, on its
/// saved link, fetches two; the library's lender says I'm using it, and
/// the next is refused `using` in words saying the link still works, the
/// link not marked stopped; once they are done, the same link fetches the
/// next, nothing pasted again. Planted, watched failing: origin.rs marking
/// a link stopped on `using` as it does on `pass`.
#[tokio::test]
async fn a_film_night_pauses_and_the_same_link_plays_after() {
    let (world, _heads, made) = library(&[]).await;
    let (b, dir) = member(&world, 40, |_| {}).await;
    assert!(borrow::keep(dir.path(), &made).unwrap());
    let label = world.label("model");
    for n in 0..2 {
        let (head, _) = at_origin(&b, &label, "GET", &format!("/videos/1/seg{n}.ts")).await;
        assert!(head.starts_with("HTTP/1.1 200"), "segment {n}: {head}");
    }
    let model = LendName::parse("model").unwrap();
    let back = Some(lend::Back::At(unix_now() + 3600));
    assert!(lend::keep_mine(world.dir.path(), &model, back, unix_now()).unwrap());
    let (head, body) = at_origin(&b, &label, "GET", "/videos/1/seg2.ts").await;
    assert!(head.starts_with("HTTP/1.1 503"), "held: {head}\n{body}");
    assert!(
        head.to_lowercase().contains("x-svrngs-refused: using"),
        "{head}"
    );
    assert!(body.contains("Your link still works."), "{body}");
    assert!(!made.stopped(dir.path()), "the link is kept");

    assert!(lend::keep_mine(world.dir.path(), &model, None, unix_now()).unwrap());
    let (head, body) = at_origin(&b, &label, "GET", "/videos/1/seg3.ts").await;
    assert!(
        head.starts_with("HTTP/1.1 200"),
        "the same link, after: {head}\n{body}"
    );
}

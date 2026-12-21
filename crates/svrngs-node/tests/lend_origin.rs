//! Every lend at an origin of its own on a computer's loopback (DESIGN §3 call 1; u5-2): `http://<label>.localhost:<api
//! port>/`; on one wire, no socket.

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]
mod common;
#[path = "common/on_wire.rs"]
mod on_wire;
#[allow(dead_code)]
#[path = "door/origins.rs"]
mod origins;
#[path = "common/pair.rs"]
mod pair;
#[path = "common/timing.rs"]
mod timing;

use std::net::SocketAddr;
use std::time::Duration;
use svrngs_node::iroh::Net as _;

use common::{loopback_sockets, Browser};
use pair::{alex_lets_sam_in, signing, start, NS};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use svrngs_core::pass::Label;
use svrngs_node::lend::{self, LendName};
use svrngs_node::node::Node;
use svrngs_node::{actor_of, declared, Person, RailAct, Roster};

const SAMS: &str = r#"MediaBrowser Token="sams-secret""#;
const ALEXS: &str = "Bearer alexs-secret";

/// `dir`'s computer lends `name` on `port`, with `secret` as its
/// `authorization`.
fn lends(dir: &std::path::Path, name: &str, port: u16, secret: &str) {
    let at = lend::lends_dir(dir);
    std::fs::create_dir_all(&at).unwrap();
    let body = serde_json::json!({ "port": port, "kind": "app", "limit": 3, "groups": [NS] });
    std::fs::write(
        at.join(format!("{name}.json")),
        svrngs_node::node::approving(&body),
    )
    .unwrap();
    let secrets = lend::secret_dir(dir, &LendName::parse(name).unwrap());
    declared::write_declared_in(&secrets, "authorization", secret).unwrap();
}

/// No byte Alex receives holds either secret.
fn clean(bytes: &[u8]) {
    for needle in ["sams-secret", "alexs-secret"] {
        assert!(
            !bytes.windows(needle.len()).any(|w| w == needle.as_bytes()),
            "Alex received a lender's secret: {:?}",
            String::from_utf8_lossy(bytes)
        );
    }
}

fn header_values<'a>(head: &'a str, name: &str) -> Vec<&'a str> {
    head.lines()
        .filter_map(|l| l.split_once(':'))
        .filter(|(n, _)| n.trim().eq_ignore_ascii_case(name))
        .map(|(_, v)| v.trim())
        .collect()
}

fn last(heads: &std::sync::Mutex<Vec<String>>) -> String {
    heads
        .lock()
        .unwrap()
        .last()
        .cloned()
        .expect("the service was asked")
}

/// One raw request to `on`'s API naming `host`, asked as you at [`svrngs_node::node::AS_YOU`]: the reply's head, and
/// the socket after a 101.
async fn ask(on: &Browser<'_>, host: &str, rest: &str) -> (String, tokio::net::TcpStream) {
    let mut sock = tokio::net::TcpStream::connect(on.api()).await.unwrap();
    let asked = format!("{rest}Host: {host}\r\n\r\n");
    let asked = common::as_you_in(&mut sock, on.token(), &asked).await;
    sock.write_all(asked.as_bytes()).await.unwrap();
    let mut reply = Vec::new();
    let mut byte = [0u8; 1];
    while !reply.ends_with(b"\r\n\r\n") {
        let n = tokio::time::timeout(timing::HANG_GUARD, sock.read(&mut byte))
            .await
            .expect("an answer")
            .unwrap();
        assert_eq!(
            n,
            1,
            "closed before the head ended: {:?}",
            String::from_utf8_lossy(&reply)
        );
        reply.push(byte[0]);
    }
    clean(&reply);
    (String::from_utf8_lossy(&reply).into_owned(), sock)
}

/// [`ask`] from a caller on `on`'s computer: a page with the session svrngs
/// opened at `host`, a program with the token (give-session).
async fn asked(on: &Browser<'_>, host: &str, rest: &str) -> (String, tokio::net::TcpStream) {
    let (line, headers) = rest.split_once("\r\n").unwrap();
    let mut parts = line.split_whitespace();
    let (method, path) = (parts.next().unwrap(), parts.next().unwrap());
    let path = on.path(host, path, headers);
    let shown = on.shown(method, host, &path, headers, "").await;
    ask(
        on,
        host,
        &format!("{method} {path} HTTP/1.1\r\n{headers}{shown}"),
    )
    .await
}

/// A whole reply's body after its head, read to the close.
async fn body(mut sock: tokio::net::TcpStream) -> String {
    let mut rest = Vec::new();
    let _ = tokio::time::timeout(timing::HANG_GUARD, sock.read_to_end(&mut rest)).await;
    clean(&rest);
    String::from_utf8_lossy(&rest).into_owned()
}

/// **Each lend at an origin of its own** (u5-2): secrets injected, never seen by Alex. Planted: own lend sent through a
/// dial to itself, unanswered.
#[tokio::test]
async fn each_lend_opens_at_an_origin_of_its_own_on_this_computer() {
    let (alex_dir, sam_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (alex, sam) = alex_lets_sam_in(alex_dir.path(), sam_dir.path()).await;
    let (pad, pad_heads) = origins::head_origin().await;
    lends(sam_dir.path(), "pad", pad.port(), SAMS);
    let (live, live_heads) = origins::upgrade_origin().await;
    lends(sam_dir.path(), "live", live.port(), SAMS);
    let (telly, telly_heads) = origins::head_origin().await;
    lends(alex_dir.path(), "telly", telly.port(), ALEXS);

    let api = alex.api_addr();

    let on = &Browser::of(&alex);
    let port = api.port();
    let label = |node: &Node, name: &str| Label::of(node.endpoint().id().as_bytes(), name);
    let host = |l: &Label| format!("{l}.localhost:{port}");

    let (_, listed) = alex
        .ask_as_you(&format!("/v1/lends?namespace={NS}"), None)
        .await;
    let listed: serde_json::Value = serde_json::from_str(&listed).unwrap();
    let origin_of = |name: &str| {
        listed["lent"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["name"] == name)
            .unwrap_or_else(|| panic!("{name} is listed: {listed:#}"))["origin"]
            .clone()
    };
    for (node, name) in [(&sam, "pad"), (&sam, "live"), (&alex, "telly")] {
        assert_eq!(
            origin_of(name),
            format!("http://{}/", host(&label(node, name))),
            "{listed:#}"
        );
    }
    let bare = alex.lends().await;
    assert!(
        bare.lent
            .iter()
            .any(|l| l.address == format!("http://{}/", host(&label(&sam, "pad")))),
        "the bare command's addresses are the lends' origins: {bare:?}"
    );

    let (head, sock) = asked(
        on,
        &host(&label(&sam, "pad")),
        "GET /whoami?x=1 HTTP/1.1\r\nConnection: close\r\n",
    )
    .await;
    assert!(
        head.starts_with("HTTP/1.1 200"),
        "Sam's pad at its origin: {head}{}",
        body(sock).await
    );
    let seen = last(&pad_heads);
    assert!(seen.starts_with("GET /whoami?x=1 HTTP/1.1\r\n"), "{seen}");
    assert_eq!(
        header_values(&seen, "x-svrngs-key"),
        vec![actor_of(&signing(1))],
        "Sam's door names Alex's key: {seen}"
    );
    assert_eq!(
        header_values(&seen, "x-svrngs-person"),
        vec!["alex"],
        "{seen}"
    );
    assert_eq!(header_values(&seen, "authorization"), vec![SAMS], "{seen}");
    let contract = vec![svrngs_contract::CONTRACT];
    assert_eq!(
        header_values(&seen, "x-svrngs-contract"),
        contract,
        "{seen}"
    );
    // Alex's program asked as Alex: Sam's service sees neither its code nor the token.
    assert!(
        !seen.contains(alex.token().trim()) && !seen.contains("Svrngs "),
        "{seen}"
    );
    assert_eq!(
        header_values(&seen, "host"),
        vec![format!("localhost:{}", pad.port())],
        "{seen}"
    );

    let (head, sock) = asked(
        on,
        &host(&label(&alex, "telly")),
        "GET /mine HTTP/1.1\r\nConnection: close\r\n",
    )
    .await;
    assert!(
        head.starts_with("HTTP/1.1 200"),
        "Alex's own telly at its origin: {head}{}",
        body(sock).await
    );
    let seen = last(&telly_heads);
    assert!(seen.starts_with("GET /mine HTTP/1.1\r\n"), "{seen}");
    assert_eq!(
        header_values(&seen, "x-svrngs-key"),
        vec![actor_of(&signing(1))],
        "{seen}"
    );
    assert_eq!(header_values(&seen, "authorization"), vec![ALEXS], "{seen}");

    let (head, mut sock) = asked(
        on,
        &host(&label(&sam, "live")),
        "GET /socket HTTP/1.1\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\n",
    )
    .await;
    assert!(
        head.starts_with("HTTP/1.1 101"),
        "a WebSocket at Sam's origin: {head}"
    );
    for word in ["ping", "pong"] {
        sock.write_all(word.as_bytes()).await.unwrap();
        let mut echo = vec![0u8; 4];
        tokio::time::timeout(timing::HANG_GUARD, sock.read_exact(&mut echo))
            .await
            .expect("the echo comes back through both doors")
            .unwrap();
        assert_eq!(echo, word.as_bytes());
    }
    assert_eq!(
        header_values(&last(&live_heads), "x-svrngs-key"),
        vec![actor_of(&signing(1))]
    );

    let stranger = Label::of(&signing(9).verifying_key().to_bytes(), "pad");
    let (head, _) = asked(
        on,
        &host(&stranger),
        "GET / HTTP/1.1\r\nConnection: close\r\n",
    )
    .await;
    assert!(
        head.starts_with("HTTP/1.1 404"),
        "a label naming a key that stands nowhere: {head}"
    );
    let svrngs_s = header_values(&head, "x-svrngs-contract");
    assert_eq!(
        svrngs_s, contract,
        "svrngs's own answer at a lend's origin: {head}"
    );
    sam.endpoint().close().await;
    alex.endpoint().close().await;
}

/// **A lender's own computer is refused its own lend past its end**, its service unasked. Planted: the end left out of
/// door/mine.rs `facing`.
#[tokio::test]
async fn a_lender_s_own_computer_is_refused_its_own_lend_past_its_end() {
    let (alex_dir, sam_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (alex, _sam) = alex_lets_sam_in(alex_dir.path(), sam_dir.path()).await;
    let (gone, heads) = origins::head_origin().await;
    let at = lend::lends_dir(alex_dir.path());
    std::fs::create_dir_all(&at).unwrap();
    // Half an hour inside the "3 hours" it is said as: at 60 s ago, a second's delay made it "2 minutes" (run 50825639851).
    let ends = svrngs_node::door::unix_now().unwrap() - 9_000;
    let lent =
        serde_json::json!({ "port": gone.port(), "kind": "app", "groups": [NS], "ends": ends });
    std::fs::write(at.join("gone.json"), svrngs_node::node::approving(&lent)).unwrap();
    let label = Label::of(alex.endpoint().id().as_bytes(), "gone");
    let host = format!("{label}.localhost:{}", alex.api_addr().port());
    let rest = "GET /x HTTP/1.1\r\nConnection: close\r\n";
    let (head, sock) = asked(&Browser::of(&alex), &host, rest).await;
    let said = body(sock).await;
    assert!(head.starts_with("HTTP/1.1 403"), "{head}{said}");
    assert!(said.contains("lent gone until about 3 hours ago"), "{said}");
    assert_eq!(heads.lock().unwrap().len(), 0, "its service was asked");
}

/// **The record answers no lend's origin, and no page** (u5-2): 403 `from_a_page`. Planted: record routes before the
/// host (`to_a_lend` unlayered).
#[tokio::test]
async fn the_record_answers_no_lend_s_origin_and_refuses_a_page() {
    let dir = tempfile::tempdir().unwrap();
    let alex = on_wire::start(1, dir.path()).await;
    let seed = Roster::new(
        [(Person::parse("alex").unwrap(), vec![actor_of(&signing(1))])]
            .into_iter()
            .collect(),
    );
    alex.rail().set_seed(NS, &seed).unwrap();
    let heads = served(&alex, TELLY);
    lends(dir.path(), "telly", TELLY, ALEXS);
    let api = alex.api_addr();
    let on = &on_wire::Browser::of(&alex);
    let label = Label::of(alex.net().id().as_bytes(), "telly");
    let lend_host = format!("{label}.localhost:{}", api.port());

    let (head, answer) = asked_on(
        on,
        &lend_host,
        "GET /v1/groups HTTP/1.1\r\nConnection: close\r\n",
    )
    .await;
    assert!(head.starts_with("HTTP/1.1 200"), "{head}{answer}");
    assert!(
        !answer.contains("\"groups\""),
        "the record answered a lend's host: {answer}"
    );
    assert!(
        last(&heads).starts_with("GET /v1/groups HTTP/1.1\r\n"),
        "the lend was asked"
    );

    let append =
        serde_json::json!({ "namespace": NS, "body": { "kind": "note", "n": 1 } }).to_string();
    let post = |extra: &str| {
        format!(
            "POST /v1/rail/append HTTP/1.1\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n{extra}",
            append.len()
        )
    };
    for page in [
        format!("Origin: http://{lend_host}\r\n"),
        "Sec-Fetch-Site: same-site\r\n".to_string(),
    ] {
        let text = format!(
            "{}Host: 127.0.0.1:{}\r\n\r\n{append}",
            post(&page),
            api.port()
        );
        let (head, answer) = on_wire::raw(api, &text).await;
        let reply = format!("{head}{answer}");
        assert!(reply.starts_with("HTTP/1.1 403"), "{page}: {reply}");
        assert!(reply.contains("from_a_page"), "{page}: {reply}");
    }
    let text = format!("{}Host: 127.0.0.1:{}\r\n\r\n{append}", post(""), api.port());
    let (head, answer) = on_wire::raw(api, &text).await;
    let reply = format!("{head}{answer}");
    assert!(
        !reply.contains("from_a_page"),
        "an app's own client is answered: {reply}"
    );
    alex.net().close().await;
}

/// Alex's computer and Sam's on this test's wire (on_wire.rs), Alex
/// letting Sam in as pair.rs `alex_lets_sam_in` does.
async fn wire_pair(alex_dir: &std::path::Path, sam_dir: &std::path::Path) -> (Node, Node) {
    let alex = on_wire::start(1, alex_dir).await;
    let sam = on_wire::start(2, sam_dir).await;
    pair::let_sam_in(&alex, &sam);
    (alex, sam)
}

/// A port a wire's service answers at; none is bound.
const TELLY: u16 = 9001;

/// `node`'s [`origins::head_origin`] at `port` on the wire: the heads kept.
fn served(node: &Node, port: u16) -> std::sync::Arc<std::sync::Mutex<Vec<String>>> {
    let heads: std::sync::Arc<std::sync::Mutex<Vec<String>>> = Default::default();
    let kept = std::sync::Arc::clone(&heads);
    on_wire::serve(node, port, move |s| origins::answer_head(s, kept.clone()));
    heads
}

/// [`ask`] of the routes in this process (on_wire.rs `raw`): the head,
/// then the body, neither holding a secret.
async fn ask_on(api: SocketAddr, host: &str, rest: &str) -> (String, String) {
    let (head, body) = on_wire::raw(api, &format!("{rest}Host: {host}\r\n\r\n")).await;
    clean(head.as_bytes());
    clean(body.as_bytes());
    (head, body)
}

/// [`asked`] of the routes in this process.
async fn asked_on(on: &on_wire::Browser<'_>, host: &str, rest: &str) -> (String, String) {
    let (line, headers) = rest.split_once("\r\n").unwrap();
    let mut parts = line.split_whitespace();
    let (method, path) = (parts.next().unwrap(), parts.next().unwrap());
    let path = on.path(host, path, headers);
    let shown = on.shown(method, host, &path, headers, "").await;
    let rest = format!("{method} {path} HTTP/1.1\r\n{headers}{shown}");
    ask_on(on.api(), host, &rest).await
}

/// `dir`'s computer lends `name` on `port`, of `kind`, its pages reading
/// `reads`.
fn declare(dir: &std::path::Path, name: &str, port: u16, kind: &str, reads: &[&str]) {
    let at = lend::lends_dir(dir);
    std::fs::create_dir_all(&at).unwrap();
    let body = serde_json::json!({ "port": port, "kind": kind, "limit": 3, "reads": reads, "groups": [NS] });
    std::fs::write(
        at.join(format!("{name}.json")),
        svrngs_node::node::approving(&body),
    )
    .unwrap();
    let secrets = lend::secret_dir(dir, &LendName::parse(name).unwrap());
    declared::write_declared_in(&secrets, "authorization", ALEXS).unwrap();
}

/// `GET /x` at `host` with `extra` headers, in this process: the status, the refusal's kind, and the app the service
/// was told, `None` if not asked.
async fn judged_on(
    on: &on_wire::Browser<'_>,
    host: &str,
    extra: &str,
    heads: &std::sync::Mutex<Vec<String>>,
) -> (u16, Option<String>, Option<Vec<String>>) {
    let before = heads.lock().unwrap().len();
    let (head, _) = asked_on(
        on,
        host,
        &format!("GET /x HTTP/1.1\r\nConnection: close\r\n{extra}"),
    )
    .await;
    let status = head[9..12].parse().unwrap();
    let refused = header_values(&head, "x-svrngs-refused")
        .first()
        .map(|k| k.to_string());
    let after = heads.lock().unwrap();
    let told = (after.len() > before).then(|| {
        header_values(after.last().unwrap(), "x-svrngs-app")
            .into_iter()
            .map(str::to_string)
            .collect()
    });
    (status, refused, told)
}

/// **A computer's origin names the app asking, and keeps a page to its reads** (sup-1; DESIGN §3 call 6 and its table).
/// Five plants watched failing.
#[tokio::test]
async fn a_computer_s_origin_names_the_app_and_keeps_a_page_to_its_reads() {
    let (alex_dir, sam_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (alex, sam) = wire_pair(alex_dir.path(), sam_dir.path()).await;
    let mut heads = std::collections::BTreeMap::new();
    for (port, (node, dir, name, kind, reads)) in (TELLY..).zip([
        (&alex, alex_dir.path(), "night", "night", &["media"][..]),
        (&alex, alex_dir.path(), "telly", "media", &[]),
        (&alex, alex_dir.path(), "diary", "notes", &[]),
        (&sam, sam_dir.path(), "films", "media", &[]),
        (&sam, sam_dir.path(), "notes", "notes", &[]),
    ]) {
        heads.insert(name, served(node, port));
        declare(dir, name, port, kind, reads);
    }
    let api = alex.api_addr();
    let on = &on_wire::Browser::of(&alex);
    let port = api.port();
    let label = |seed: u8, name: &str| Label::of(&signing(seed).verifying_key().to_bytes(), name);
    let night = label(1, "night");
    let from = |l: &Label| format!("Origin: http://{l}.localhost:{port}\r\n");
    let fetch = "Sec-Fetch-Site: same-site\r\nSec-Fetch-Mode: cors\r\n";
    let tab =
        "Sec-Fetch-Site: same-site\r\nSec-Fetch-Mode: navigate\r\nSec-Fetch-Dest: document\r\n";
    let frame =
        "Sec-Fetch-Site: same-site\r\nSec-Fetch-Mode: navigate\r\nSec-Fetch-Dest: iframe\r\n";
    let told = |l: &Label| (200, None, Some(vec![l.to_string()]));
    let closed = (403, Some("closed".to_string()), None);
    let rows = [
        (
            "a program, with the token",
            1,
            "night",
            String::new(),
            told(&night),
        ),
        (
            "Node's fetch, a program saying a mode and no site, with the token",
            1,
            "night",
            "Sec-Fetch-Mode: cors\r\n".into(),
            told(&night),
        ),
        (
            "a typed address",
            1,
            "night",
            "Sec-Fetch-Site: none\r\nSec-Fetch-Mode: navigate\r\n".into(),
            told(&night),
        ),
        (
            "a link followed from another page",
            1,
            "telly",
            format!("{tab}Referer: http://{night}.localhost:{port}/\r\n"),
            told(&label(1, "telly")),
        ),
        (
            "a form night's page posted",
            1,
            "telly",
            format!("{tab}{}", from(&night)),
            told(&night),
        ),
        (
            "night's frame, by its Referer",
            1,
            "telly",
            format!("{frame}Referer: http://{night}.localhost:{port}/at\r\n"),
            told(&night),
        ),
        (
            "a form night's page posted at Alex's diary, unread",
            1,
            "diary",
            format!("{tab}{}", from(&night)),
            closed.clone(),
        ),
        (
            "night's frame at Alex's diary, unread",
            1,
            "diary",
            format!("{frame}Referer: http://{night}.localhost:{port}/\r\n"),
            closed.clone(),
        ),
        (
            "a frame with its Referer withheld",
            1,
            "telly",
            frame.into(),
            closed.clone(),
        ),
        (
            "its own origin",
            1,
            "night",
            "Sec-Fetch-Site: same-origin\r\nSec-Fetch-Mode: cors\r\n".into(),
            told(&night),
        ),
        (
            "night's fetch at Alex's telly",
            1,
            "telly",
            format!("{fetch}{}", from(&night)),
            told(&night),
        ),
        (
            "night's fetch at Sam's films",
            2,
            "films",
            format!("{fetch}{}", from(&night)),
            told(&night),
        ),
        (
            "Sam's page at its origin",
            2,
            "films",
            "Sec-Fetch-Site: same-origin\r\nSec-Fetch-Mode: cors\r\n".into(),
            told(&label(2, "films")),
        ),
        (
            "night's fetch at Alex's diary, unread",
            1,
            "diary",
            format!("{fetch}{}", from(&night)),
            closed.clone(),
        ),
        (
            "night's fetch at Sam's notes, unread",
            2,
            "notes",
            format!("{fetch}{}", from(&night)),
            closed.clone(),
        ),
        (
            "another page's <img>",
            1,
            "telly",
            "Sec-Fetch-Site: same-site\r\nSec-Fetch-Mode: no-cors\r\n".into(),
            closed.clone(),
        ),
        (
            "an Origin at another port",
            1,
            "telly",
            format!("{fetch}Origin: http://{night}.localhost:1\r\n"),
            closed.clone(),
        ),
        (
            "a site's",
            1,
            "telly",
            "Sec-Fetch-Site: cross-site\r\nSec-Fetch-Mode: cors\r\nOrigin: https://example.com\r\n"
                .into(),
            closed.clone(),
        ),
    ];
    for (row, seed, name, extra, want) in rows {
        let host = format!("{}.localhost:{port}", label(seed, name));
        let got = judged_on(on, &host, &extra, &heads[name]).await;
        eprintln!("{row}: {got:?}");
        assert_eq!(got, want, "{row}");
    }
    // A program with Play off is told to turn it on, and its lend's
    // service is never asked (give-session).
    let before = heads["night"].lock().unwrap().len();
    let host = format!("{night}.localhost:{port}");
    let (head, said) = ask_on(api, &host, "GET /x HTTP/1.1\r\nConnection: close\r\n").await;
    assert!(head.starts_with("HTTP/1.1 401"), "{head}{said}");
    assert!(
        said.contains(&format!("{} is on", svrngs_node::play::word())),
        "{said}"
    );
    assert_eq!(heads["night"].lock().unwrap().len(), before);
    sam.net().close().await;
    alex.net().close().await;
}

/// A loopback to `to` holding datagrams `delay` each way, to answer as late as the slowest measured dial (svrn-docs
/// rings/demo/runs/asleep/2026-10-14).
async fn slow_path(to: SocketAddr, delay: Duration) -> SocketAddr {
    use std::sync::{Arc, Mutex};
    use tokio::net::UdpSocket;
    let front = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
    let back = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
    let at = front.local_addr().unwrap();
    let dialler = Arc::new(Mutex::new(None::<SocketAddr>));
    let (f, b, d) = (front.clone(), back.clone(), dialler.clone());
    tokio::spawn(async move {
        let mut buf = vec![0u8; 65536];
        while let Ok((n, from)) = f.recv_from(&mut buf).await {
            *d.lock().unwrap() = Some(from);
            let (b, bytes) = (b.clone(), buf[..n].to_vec());
            tokio::spawn(async move {
                tokio::time::sleep(delay).await;
                let _ = b.send_to(&bytes, to).await;
            });
        }
    });
    tokio::spawn(async move {
        let mut buf = vec![0u8; 65536];
        while let Ok((n, _)) = back.recv_from(&mut buf).await {
            let Some(dialler) = *dialler.lock().unwrap() else {
                continue;
            };
            let (f, bytes) = (front.clone(), buf[..n].to_vec());
            tokio::spawn(async move {
                tokio::time::sleep(delay).await;
                let _ = f.send_to(&bytes, dialler).await;
            });
        }
    });
    at
}

/// **A lend's computer asleep is said away within the cap; one as slow as the slowest dial measured is not**
/// (events-asleep (b); `DIAL_WITHIN`).
#[tokio::test]
async fn a_lend_s_computer_asleep_is_said_away_within_the_cap() {
    let (alex_dir, sam_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let alex = start(1, alex_dir.path()).await;
    let sam = start(2, sam_dir.path()).await;
    let seed = Roster::new(
        [(Person::parse("alex").unwrap(), vec![actor_of(&signing(1))])]
            .into_iter()
            .collect(),
    );
    for node in [&alex, &sam] {
        node.rail().set_seed(NS, &seed).unwrap();
    }
    let delay = Duration::from_millis(750);
    let slow = slow_path(loopback_sockets(sam.endpoint())[0], delay).await;
    alex.transport()
        .add_known_peer(sam.endpoint().id(), vec![slow]);
    let (_asleep, at_cy) = common::never_answers();
    let cy =
        svrngs_node::iroh::PublicKey::from_bytes(signing(3).verifying_key().as_bytes()).unwrap();
    alex.transport().add_known_peer(cy, at_cy);
    for (person, seed) in [("sam", 2), ("cy", 3)] {
        svrngs_core::tests_support::let_in_by(NS, &signing(seed), person, |act| {
            let act = svrngs_core::tests_support::Fixture { act };
            alex.rail().commit(NS, &act).unwrap().unwrap().lines()[0]
                .id
                .clone()
        });
    }
    // Sam's computer holds its own admission, as a round would carry it.
    let theirs = sam.rail().digest(NS).unwrap();
    let (ops, _) = alex
        .rail()
        .ops_missing_from_within(NS, &theirs, usize::MAX)
        .unwrap();
    sam.rail().ingest_all(NS, &ops).unwrap();
    let (pad, _) = origins::head_origin().await;
    lends(sam_dir.path(), "pad", pad.port(), SAMS);
    let api = alex.api_addr();
    let on = &Browser::of(&alex);
    let host =
        |key: &[u8; 32], name: &str| format!("{}.localhost:{}", Label::of(key, name), api.port());
    let within = svrngs_node::dial::DIAL_WITHIN + Duration::from_secs(1);

    let since = std::time::Instant::now();
    let (head, sock) = asked(
        on,
        &host(sam.endpoint().id().as_bytes(), "pad"),
        "GET / HTTP/1.1\r\nConnection: close\r\n",
    )
    .await;
    let took = since.elapsed();
    eprintln!("Sam's pad, through the slow path, answered in {took:?}: {head}");
    assert!(
        head.starts_with("HTTP/1.1 200"),
        "a lend that answers is never said away: {head}{}",
        body(sock).await
    );
    assert!(
        took >= 2 * delay,
        "the dial went through the slow path, at least a round trip: {took:?}"
    );

    let since = std::time::Instant::now();
    let (head, sock) = tokio::time::timeout(
        timing::HANG_GUARD,
        asked(
            on,
            &host(&signing(3).verifying_key().to_bytes(), "pad"),
            "GET / HTTP/1.1\r\nConnection: close\r\n",
        ),
    )
    .await
    .expect("Cy's lend, its computer asleep, is answered: its dial is capped, never waited out");
    let took = since.elapsed();
    eprintln!("Cy's pad, Cy's computer asleep, answered in {took:?}: {head}");
    assert!(
        head.starts_with("HTTP/1.1 502"),
        "{head}{}",
        body(sock).await
    );
    assert_eq!(
        header_values(&head, "x-svrngs-refused"),
        vec!["away"],
        "{head}"
    );
    // How soon is a reading, the cap and a second its line: a loaded host
    // only makes it later (docs/CHECKS.md, "Times are readings").
    timing::timing("said-away", took, Some(within));
    sam.endpoint().close().await;
    alex.endpoint().close().await;
}

/// **A stopped lend said by its lender, as a page to a tab and JSON to a program** (v1ui-polish (a)); never a brace or
/// the port. Lender traced (#173).
#[tokio::test]
async fn a_stopped_lend_is_said_by_its_lender_as_a_page_to_a_tab_and_json_to_a_program() {
    let (said, _heard) = common::heard("door=debug");
    let (alex_dir, sam_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (alex, sam) = wire_pair(alex_dir.path(), sam_dir.path()).await;
    // Nothing answers at TELLY on either computer: no service is served.
    lends(alex_dir.path(), "telly", TELLY, ALEXS);
    lends(sam_dir.path(), "pad", TELLY, SAMS);
    let api = alex.api_addr();
    let on = &on_wire::Browser::of(&alex);
    for (node, name, lender) in [(&alex, "telly", "alex"), (&sam, "pad", "sam")] {
        let host = format!(
            "{}.localhost:{}",
            Label::of(node.net().id().as_bytes(), name),
            api.port()
        );
        let tab = "GET / HTTP/1.1\r\nAccept: text/html,*/*\r\nSec-Fetch-Mode: navigate\r\nConnection: close\r\n";
        let (head, answer) = asked_on(on, &host, tab).await;
        let page = format!("{head}{answer}");
        assert!(page.starts_with("HTTP/1.1 502"), "{page}");
        assert!(
            page.to_ascii_lowercase()
                .contains("content-type: text/html"),
            "{page}"
        );
        assert!(
            page.contains(&format!("{lender}’s {name} is not answering")),
            "{page}"
        );
        assert!(
            !page.contains("{\"") && !page.contains(&TELLY.to_string()),
            "{page}"
        );
        let (head, answer) = asked_on(on, &host, "GET / HTTP/1.1\r\nConnection: close\r\n").await;
        let program = format!("{head}{answer}");
        assert!(program.contains(r#""kind":"away""#), "{program}");
    }
    let log = String::from_utf8_lossy(&said.0.lock().unwrap()).into_owned();
    let traced = |lender: &str| {
        (log.lines()).any(|l| l.contains("door: the lend's lender") && l.contains(lender))
    };
    assert!(
        traced("lender=Some(\"alex\")") && traced("lender=Some(\"sam\")"),
        "{log}"
    );
}

/// **A lend's computer that did not answer is shown to a tab as its person's window, dark** (V1.1.3; operator
/// 2026-10-20): never that it sleeps.
#[tokio::test(start_paused = true)]
async fn a_lend_s_computer_that_did_not_answer_is_shown_to_a_tab_as_its_window_dark() {
    let (said, _heard) = common::heard("origin=debug,door=debug");
    let alex_dir = tempfile::tempdir().unwrap();
    let alex = on_wire::start(1, alex_dir.path()).await;
    let seed = Roster::new(
        [(Person::parse("alex").unwrap(), vec![actor_of(&signing(1))])]
            .into_iter()
            .collect(),
    );
    alex.rail().set_seed(NS, &seed).unwrap();
    let cy =
        svrngs_node::iroh::PublicKey::from_bytes(signing(3).verifying_key().as_bytes()).unwrap();
    on_wire::asleep(cy);
    svrngs_core::tests_support::let_in_by(NS, &signing(3), "cy", |act| {
        let act = svrngs_core::tests_support::Fixture { act };
        alex.rail().commit(NS, &act).unwrap().unwrap().lines()[0]
            .id
            .clone()
    });
    let api = alex.api_addr();
    let on = &on_wire::Browser::of(&alex);
    let host = format!(
        "{}.localhost:{}",
        Label::of(&signing(3).verifying_key().to_bytes(), "pad"),
        api.port()
    );

    let tab = "GET / HTTP/1.1\r\nAccept: text/html,*/*\r\nSec-Fetch-Mode: navigate\r\nConnection: close\r\n";
    let (head, answer) = asked_on(on, &host, tab).await;
    let page = format!("{head}{answer}");
    eprintln!("Cy's pad, Cy's computer not answering, to a tab: {page}");
    assert!(page.starts_with("HTTP/1.1 502"), "{page}");
    assert_eq!(
        header_values(&head, "x-svrngs-refused"),
        vec!["away"],
        "{head}"
    );
    assert!(
        page.to_ascii_lowercase()
            .contains("content-type: text/html"),
        "{page}"
    );
    for words in [
        "<title>cy’s window is dark</title>",
        "cy’s computer didn’t answer, so this can’t open right now.",
        "Goodnight from cy.",
    ] {
        assert!(page.contains(words), "the page lacks {words:?}: {page}");
    }
    assert!(
        !page.contains("{whose}") && !page.contains("{what}") && !page.contains("{\""),
        "{page}"
    );

    let (head, answer) = asked_on(on, &host, "GET / HTTP/1.1\r\nConnection: close\r\n").await;
    let program = format!("{head}{answer}");
    assert!(
        program.contains(
            r#"{"error":"the computer that lends this did not answer; try again later","kind":"away"}"#
        ),
        "{program}"
    );
    let log = String::from_utf8_lossy(&said.0.lock().unwrap()).into_owned();
    assert!(
        log.lines().any(
            |l| l.contains("origin: the lender's computer did not answer")
                && l.contains("whose=Some(\"cy\")")
        ),
        "{log}"
    );
    alex.net().close().await;
}

/// A service's answer on one connection: `303` to `/`, naming in `x-svrngs-append` the acts from `x-test-append` (as
/// `apps/events/server.mjs`).
async fn appending(mut sock: impl origins::Conn) {
    let Some(head) = origins::read_head(&mut sock).await else {
        return;
    };
    append_reply(sock, &head).await;
}

async fn append_reply(mut sock: impl origins::Conn, head: &str) {
    let acts = header_values(head, "x-test-append").concat();
    let answer = format!("HTTP/1.1 303 See Other\r\nLocation: /\r\nx-svrngs-append: {acts}\r\nx-svrngs-contract: 9.9\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    let _ = sock.write_all(answer.as_bytes()).await;
    let _ = sock.shutdown().await;
}

/// Each act of `node`'s copy of the group: its kind, whose it counts as and
/// the key that signed it.
fn written(node: &Node) -> Vec<(String, String, String)> {
    written_in(node, NS)
}

fn written_in(node: &Node, group: &str) -> Vec<(String, String, String)> {
    let read = node.rail().admission(group).unwrap();
    let ops = serde_json::to_value(read.wire()).unwrap();
    let ops = ops.as_array().unwrap().iter();
    ops.filter_map(|o| {
        let kind = o["payload"]["kind"]
            .as_str()
            .or(o["corrects"].as_str().map(|_| "a correction"))?;
        Some((
            kind.to_string(),
            o["person"].as_str()?.to_string(),
            o["actor"].as_str()?.to_string(),
        ))
    })
    .collect()
}

/// **A lent app writes as the person asking only by their own device** (capability-signed (a), F1; authorship DESIGN
/// §6; LENDING_SCOPE 5).
#[tokio::test]
async fn a_lent_app_writes_as_the_person_asking_only_by_their_own_device() {
    let (said, _heard) = common::heard("origin=debug");
    let (alex_dir, sam_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (alex, sam) = wire_pair(alex_dir.path(), sam_dir.path()).await;
    let both = [("alex", 1), ("sam", 2)]
        .map(|(p, k)| (Person::parse(p).unwrap(), vec![actor_of(&signing(k))]));
    for node in [&alex, &sam] {
        node.rail()
            .set_seed("trip", &Roster::new(both.clone().into_iter().collect()))
            .unwrap();
    }
    for (node, dir) in [(&alex, alex_dir.path()), (&sam, sam_dir.path())] {
        on_wire::serve(node, TELLY, appending);
        declare(dir, "events", TELLY, "events", &[]);
    }
    let api = alex.api_addr();
    let on = &on_wire::Browser::of(&alex);
    let host = |seed: u8| {
        let label = Label::of(&signing(seed).verifying_key().to_bytes(), "events");
        format!("{label}.localhost:{}", api.port())
    };
    let post = |acts: serde_json::Value| {
        format!("POST /e HTTP/1.1\r\nConnection: close\r\nContent-Length: 0\r\nx-svrngs-append: events\r\nx-test-append: {acts}\r\n")
    };
    let (alex_key, sam_key) = (actor_of(&signing(1)), actor_of(&signing(2)));
    let paid = alex.rail().commit(
        NS,
        &svrngs_core::tests_support::Fixture {
            act: RailAct::from_json(
                serde_json::json!({ "op": "record", "payload": { "kind": "money/paid" } }),
            )
            .unwrap(),
        },
    );
    let paid = paid.unwrap().unwrap().lines()[0].id.clone();

    let coming = serde_json::json!([{ "group": NS, "op": { "kind": "coming", "event": "e1" } }]);
    let (head, _) = asked_on(on, &host(2), &post(coming)).await;
    eprintln!("Alex at Sam's events, coming: {head}");
    assert!(head.starts_with("HTTP/1.1 303"), "{head}");
    assert!(
        header_values(&head, "x-svrngs-append").is_empty(),
        "the page is never shown the act: {head}"
    );
    let theirs = header_values(&head, "x-svrngs-contract");
    assert!(
        theirs.is_empty(),
        "the service's answer, its own version taken off: {head}"
    );
    let alex_s = (
        "events/coming".to_string(),
        "alex".to_string(),
        alex_key.clone(),
    );
    assert!(
        written(&sam).contains(&alex_s),
        "Sam's copy holds Alex's own: {:?}",
        written(&sam)
    );
    assert!(written(&alex).contains(&alex_s), "{:?}", written(&alex));

    let own = serde_json::json!([{ "group": NS, "op": { "kind": "came", "event": "e1" } }]);
    let (head, _) = asked_on(on, &host(1), &post(own)).await;
    assert!(
        head.starts_with("HTTP/1.1 303"),
        "Alex at his own events: {head}"
    );
    let came = (
        "events/came".to_string(),
        "alex".to_string(),
        alex_key.clone(),
    );
    assert!(written(&alex).contains(&came), "{:?}", written(&alex));

    for (row, acts, words) in [
        (
            "a correction outside the lend's kind",
            serde_json::json!([{ "group": NS, "corrects": paid, "op": null }]),
            "sam’s events writes only its own part of the group’s record, so it was not saved.",
        ),
        (
            "a group this computer does not hold",
            serde_json::json!([{ "group": "elsewhere", "op": { "kind": "coming", "event": "e1" } }]),
            "sam’s events wrote in a group you and its lender are not both in, so it was not saved.",
        ),
        (
            "a group both hold that the lend is not lent to",
            serde_json::json!([{ "group": "trip", "op": { "kind": "coming", "event": "e1" } }]),
            "sam’s events wrote in a group it is not lent to, so it was not saved.",
        ),
    ] {
        let (head, answer) = asked_on(on, &host(2), &post(acts)).await;
        let page = format!("{head}{answer}");
        eprintln!("{row}: {page}");
        assert!(page.starts_with("HTTP/1.1 403"), "{row}: {page}");
        assert!(page.contains(words), "{row}: {page}");
        let svrngs_s = header_values(&head, "x-svrngs-contract");
        assert_eq!(svrngs_s, [svrngs_contract::CONTRACT], "{row}: {head}");
        assert!(
            header_values(&head, "x-svrngs-append").is_empty(),
            "{row}: {head}"
        );
    }
    for node in [&alex, &sam] {
        let corrections = written(node)
            .into_iter()
            .filter(|(k, _, _)| k == "a correction");
        assert_eq!(corrections.count(), 0, "nothing refused is written");
        for group in ["elsewhere", "trip"] {
            let ops = node.rail().admission(group).ok();
            let ops = ops.map(|a| serde_json::to_value(a.wire()).unwrap());
            let app_s = |o: &serde_json::Value| o["payload"]["kind"] == "events/coming";
            assert!(
                ops.is_none_or(|ops| !ops.as_array().unwrap().iter().any(app_s)),
                "{group}"
            );
        }
    }
    assert!(
        !written(&sam).iter().any(|(_, _, k)| k == &sam_key),
        "Sam's computer writes nothing as Alex"
    );
    let log = String::from_utf8_lossy(&said.0.lock().unwrap()).into_owned();
    assert!(
        log.lines()
            .any(|l| l.contains("origin: refused — a lent app's act") && l.contains("why=")),
        "{log}"
    );
    sam.net().close().await;
    alex.net().close().await;
}

/// A case's `file` as JSON, none where the case has no such file.
fn case(dir: &std::path::Path, file: &str) -> Option<serde_json::Value> {
    let text = std::fs::read_to_string(dir.join(file)).ok()?;
    Some(serde_json::from_str(&text).unwrap())
}

/// **The app contract's cases of a service's answer replay on a computer** (INTERFACE §15.6 (a)); the phone's is
/// web/tests/contract-cases.test.mjs.
#[tokio::test]
async fn the_contract_s_cases_of_a_service_s_answer_replay_on_a_computer() {
    let (alex_dir, sam_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (alex, sam) = wire_pair(alex_dir.path(), sam_dir.path()).await;
    let (seen, mut incoming) = tokio::sync::mpsc::unbounded_channel();
    on_wire::serve(&sam, TELLY, move |mut sock| {
        let seen = seen.clone();
        async move {
            let Some(head) = origins::read_head(&mut sock).await else {
                return;
            };
            seen.send(head.clone()).unwrap();
            append_reply(sock, &head).await;
        }
    });
    declare(sam_dir.path(), "events", TELLY, "events", &[]);
    let on = &on_wire::Browser::of(&alex);
    let label = Label::of(&signing(2).verifying_key().to_bytes(), "events");
    let host = format!("{label}.localhost:{}", alex.api_addr().port());
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = root.join("../../contract/recordings/app/lentRequest");
    let mut cases: Vec<_> = (std::fs::read_dir(&root).unwrap())
        .map(|e| e.unwrap().path())
        .collect();
    cases.sort();
    assert!(!cases.is_empty(), "no case under {}", root.display());
    for dir in cases {
        let at = dir.file_name().unwrap().to_string_lossy().into_owned();
        let state = case(&dir, "state.json").unwrap();
        let held = (state["group"].as_str(), state["kind"].as_str());
        assert_eq!(held, (Some(NS), Some("events")), "{at}: the state replayed");
        let message = case(&dir, "message.json").unwrap();
        let answered = (&message["status"], message["headers"]["location"].as_str());
        assert_eq!(
            answered,
            (&serde_json::json!(303), Some("/")),
            "{at}: `appending`'s answer"
        );
        let acts = message["headers"]["x-svrngs-append"].as_str().unwrap();
        let before = written(&alex).len();
        let post = format!("POST /e HTTP/1.1\r\nConnection: close\r\nContent-Length: 0\r\nx-svrngs-append: events\r\nx-test-append: {acts}\r\n");
        let (head, body) = asked_on(on, &host, &post).await;
        let at_service = incoming
            .try_recv()
            .expect("the service handled the request");
        assert!(
            at_service.starts_with("POST /e HTTP/1.1\r\n"),
            "{at_service}"
        );
        assert_eq!(
            header_values(&at_service, "x-svrngs-key"),
            [actor_of(&signing(1))]
        );
        assert_eq!(
            header_values(&at_service, "x-svrngs-contract"),
            [svrngs_contract::CONTRACT]
        );
        let expected = case(&dir, "refusal.json").or_else(|| case(&dir, "answer.json"));
        let expected = expected.unwrap();
        let refused = header_values(&head, "x-svrngs-refused");
        crate::common::contract_case!(
            "lentRequest",
            assert_eq!(head[9..12], expected["status"].to_string(), "{at}: {head}")
        );
        assert_eq!(
            refused.first().copied(),
            expected["kind"].as_str(),
            "{at}: {head}"
        );
        if expected["status"] == 303 {
            assert_eq!(header_values(&head, "location"), ["/"]);
            assert!(body.is_empty(), "{at}: {body}");
        } else {
            let body: serde_json::Value = serde_json::from_str(&body).unwrap();
            assert_eq!(body["kind"], expected["kind"], "{at}: {body}");
            assert!(!body["error"].as_str().unwrap().is_empty(), "{at}: {body}");
        }
        let shown = header_values(&head, "x-svrngs-append");
        assert!(shown.is_empty(), "{at}: the page is never shown it: {head}");
        let wrote = written(&alex).split_off(before).into_iter();
        let wrote: Vec<_> = wrote
            .map(|(kind, ..)| serde_json::json!({ "written": { "group": NS, "kind": kind } }))
            .collect();
        assert_eq!(
            serde_json::json!(wrote),
            case(&dir, "effects.json").unwrap(),
            "{at}"
        );
    }
    sam.net().close().await;
    alex.net().close().await;
}

/// **A lent app's answer is written whole or not at all at its budget** (EXTENSION_POINT §7, G1). Planted: each act
/// counted alone (`left` always 1).
#[tokio::test]
async fn a_lent_app_s_answer_is_written_whole_or_not_at_all_at_its_budget() {
    let (alex_dir, sam_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (alex, sam) = wire_pair(alex_dir.path(), sam_dir.path()).await;
    on_wire::serve(&sam, TELLY, appending);
    declare(sam_dir.path(), "events", TELLY, "events", &[]);
    for n in 0..199 {
        let act =
            serde_json::json!({ "op": "record", "payload": { "kind": "events/old", "n": n } });
        let act = RailAct::from_json(act).unwrap();
        let fixture = svrngs_core::tests_support::Fixture { act };
        alex.rail().commit(NS, &fixture).unwrap().unwrap();
    }

    let (head, answer) = events_answer(&alex, serde_json::json!([coming(1), coming(2)])).await;
    let page = format!("{head}{answer}");
    eprintln!("two acts, room for one: {page}");
    assert!(page.starts_with("HTTP/1.1 429"), "{page}");
    assert!(
        page.contains("is writing faster than an app may here"),
        "{page}"
    );
    assert!(!header_values(&head, "retry-after").is_empty(), "{head}");
    assert_eq!(coming_here(&alex), 0, "neither of the two is written");

    let (head, _) = events_answer(&alex, serde_json::json!([coming(3)])).await;
    assert!(head.starts_with("HTTP/1.1 303"), "one act fits: {head}");
    assert_eq!(coming_here(&alex), 1, "and is written");
    sam.net().close().await;
    alex.net().close().await;
}

/// **A lent app writes no part that is a folder in its group** (CAPABILITY_CONNECTIONS_PLAN §3, §6 8); `Events` differs
/// from `events` by case.
#[tokio::test]
async fn a_lent_app_named_for_a_folder_writes_nothing_in_its_part() {
    use svrngs_core::tests_support::Fixture;
    use svrngs_core::{Change, ContentHash, SyncPath};

    let (alex_dir, sam_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (alex, sam) = wire_pair(alex_dir.path(), sam_dir.path()).await;
    for folder in ["Money", "Events"] {
        let path = SyncPath::parse(&format!("apps/{folder}/index.html")).unwrap();
        let hash = ContentHash::from_bytes(*blake3::hash(folder.as_bytes()).as_bytes());
        let placed = RailAct::Synced {
            folder: "Shared".into(),
            changes: vec![Change {
                path,
                now: Some((hash, 4)),
                base: None,
            }],
        };
        alex.rail()
            .commit(NS, &Fixture { act: placed })
            .unwrap()
            .unwrap();
    }
    let record = RailAct::from_json(
        serde_json::json!({ "op": "record", "payload": { "kind": "Money/paid" } }),
    )
    .unwrap();
    let paid = alex.rail().commit(NS, &Fixture { act: record });
    let paid = paid.unwrap().unwrap().lines()[0].id.clone();
    on_wire::serve(&sam, TELLY, appending);
    declare(sam_dir.path(), "ledger", TELLY, "Money", &[]);
    declare(sam_dir.path(), "events", TELLY, "events", &[]);
    let api = alex.api_addr();
    let on = &on_wire::Browser::of(&alex);
    let sam_s = |name: &str| {
        let label = Label::of(&signing(2).verifying_key().to_bytes(), name);
        format!("{label}.localhost:{}", api.port())
    };
    let post = |kind: &str, acts: serde_json::Value| {
        format!("POST /e HTTP/1.1\r\nConnection: close\r\nContent-Length: 0\r\nx-svrngs-append: {kind}\r\nx-test-append: {acts}\r\n")
    };
    let wrote = serde_json::json!([{ "group": NS, "op": { "kind": "paid", "by": "sam" } }]);
    let voided = serde_json::json!([{ "group": NS, "corrects": paid, "op": null }]);
    for (row, acts) in [
        ("a write in Money's part", wrote),
        ("a void of its entry", voided),
    ] {
        let (head, answer) = asked_on(on, &sam_s("ledger"), &post("Money", acts)).await;
        let page = format!("{head}{answer}");
        eprintln!("{row}: {page}");
        assert!(page.starts_with("HTTP/1.1 403"), "{row}: {page}");
        assert!(
            page.contains("sam’s ledger writes only its own part of the group’s record"),
            "{row}: {page}"
        );
    }
    let of_money = |k: &str| k == "Money/paid";
    let money = written(&alex);
    assert_eq!(
        money
            .iter()
            .filter(|(k, _, _)| k.starts_with("Money/"))
            .count(),
        1,
        "only Alex's own Money/paid stands: {money:?}"
    );
    assert!(money.iter().any(|(k, _, _)| of_money(k)));
    assert_eq!(
        money.iter().filter(|(k, _, _)| k == "a correction").count(),
        0,
        "nothing voided: {money:?}"
    );

    let coming = serde_json::json!([{ "group": NS, "op": { "kind": "coming", "event": "e1" } }]);
    let (head, _) = asked_on(on, &sam_s("events"), &post("events", coming)).await;
    assert!(
        head.starts_with("HTTP/1.1 303"),
        "a lend whose part is no folder writes as before, the shelf's Events no matter: {head}"
    );
    assert!(
        written(&alex).iter().any(|(k, _, _)| k == "events/coming"),
        "{:?}",
        written(&alex)
    );
    sam.net().close().await;
    alex.net().close().await;
}

/// Play turned `turn` (`on` or `off`) for Sam's `name` on `node`, as the
/// home page's Play and Stop ask it: what has Play on then.
async fn play(node: &Node, turn: &str, name: &str) -> String {
    let ask = serde_json::json!({ turn: { "key": actor_of(&signing(2)), "name": name } });
    let (api, ask) = (node.api_addr(), ask.to_string());
    let text = format!("POST /v1/play HTTP/1.1\r\nHost: {api}\r\n{}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{ask}", svrngs_node::node::AS_YOU, ask.len());
    let (head, body) = on_wire::raw(api, &text).await;
    assert!(
        head.starts_with("HTTP/1.1 200"),
        "Play {turn}: {head}{body}"
    );
    body
}

/// **Play lets a program of this account in at a lend's address, with no key** (DESIGN §3 "Play"); the svrngs token as
/// a key is always refused.
#[tokio::test]
async fn play_lets_a_program_of_this_account_in_at_a_lend_s_address() {
    use svrngs_node::uid::Owner;
    let (alex_dir, sam_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (alex, sam) = wire_pair(alex_dir.path(), sam_dir.path()).await;
    let heads = served(&sam, TELLY);
    let at = lend::lends_dir(sam_dir.path());
    std::fs::create_dir_all(&at).unwrap();
    // Its terms as `svrngs share --program llama-server` writes them, one kept back.
    let body = serde_json::json!({ "port": TELLY, "kind": "llama-server", "limit": 3, "groups": [NS], "refused": ["/slots"] });
    let lent = svrngs_node::node::approving(&body);
    std::fs::write(at.join("model.json"), lent).unwrap();
    let (api, label) = (
        alex.api_addr(),
        Label::of(&signing(2).verifying_key().to_bytes(), "model"),
    );
    let host = format!("{label}.localhost:{}", api.port());
    let asked = |path: &str, extra: &str| {
        let rest = format!("GET {path} HTTP/1.1\r\nConnection: close\r\nAuthorization: Bearer any-text-at-all\r\n{extra}");
        let host = host.clone();
        async move {
            let (head, body) = ask_on(api, &host, &rest).await;
            format!("{head}{body}")
        }
    };
    let reached = || heads.lock().unwrap().len();
    let mine = svrngs_node::uid::mine().unwrap();

    let off = asked("/v1/models", "").await;
    assert!(off.starts_with("HTTP/1.1 401"), "Play off: {off}");
    assert_eq!(reached(), 0, "Play off: the service was asked");
    // svrngs's own token, sent as a key in each way a program may (common::keyed), is refused, Play on or off, saying
    // to use Play, and reaches nothing.
    let token = alex.token().trim().to_string();
    let own = |at: &'static str| {
        let (host, token) = (host.clone(), token.clone());
        async move {
            let mut wrong = Vec::new();
            for shown in common::keyed(&token) {
                let rest = format!("GET /v1/models HTTP/1.1\r\nConnection: close\r\n{shown}\r\n");
                let (head, body) = ask_on(api, &host, &rest).await;
                if !(head.starts_with("HTTP/1.1 401")
                    && body.contains(&format!("press {} on it", svrngs_node::play::word())))
                {
                    let status = head.lines().next().unwrap_or_default().to_string();
                    let said: String = body.chars().take(70).collect();
                    wrong.push(format!(
                        "{:?}: {status} {said}",
                        shown.replace(&token, "<token>")
                    ));
                }
            }
            assert!(wrong.is_empty(), "{at}, not refused: {wrong:#?}");
        }
    };
    own("Play off").await;

    let on = play(&alex, "on", "model").await;
    let address = "Connect to http://127.0.0.1:".to_string();
    assert!(on.contains(&address), "{on}");
    own("Play on").await;
    assert_eq!(reached(), 0, "svrngs's token reached the service");
    let answered = asked("/v1/models", "").await;
    assert!(answered.starts_with("HTTP/1.1 200"), "Play on: {answered}");
    assert!(answered.ends_with("ok"), "{answered}");
    let sent = last(&heads).to_ascii_lowercase();
    assert!(
        !sent.contains("any-text-at-all") && !sent.contains("authorization"),
        "the key a program sent reached Sam's computer: {sent}"
    );

    let pages = [
        ("Origin: http://example.com\r\n", "an Origin"),
        (
            "Sec-Fetch-Site: cross-site\r\nSec-Fetch-Mode: cors\r\n",
            "a Sec-Fetch-Site and no Origin",
        ),
    ];
    for (extra, which) in pages {
        let page = asked("/v1/models", extra).await;
        assert!(
            page.starts_with("HTTP/1.1 401"),
            "a page, by {which}: {page}"
        );
    }
    // Node's `fetch` sends `Sec-Fetch-Mode` alone, and is a program.
    let node = asked("/v1/models", "Sec-Fetch-Mode: cors\r\n").await;
    assert!(node.starts_with("HTTP/1.1 200"), "Node's fetch: {node}");
    let theirs = &format!("{} lets in programs of your own account on this computer, and this came from another account’s", svrngs_node::play::word());
    let unread = &format!("{} lets in programs of your own account on this computer, and which account this came from can’t be read here", svrngs_node::play::word());
    let others = [
        (Owner::Uid(mine + 1), theirs),
        (Owner::NotMine, theirs),
        (
            Owner::Unjudged("no socket at that end on this computer"),
            unread,
        ),
        (Owner::NoReader, unread),
    ];
    for (owner, words) in others {
        // The port every on-wire ask comes from (common/on_wire.rs `sent`).
        on_wire::owns(&alex, 50_000, owner.clone());
        let refused = asked("/v1/models", "").await;
        assert!(refused.starts_with("HTTP/1.1 403"), "{owner:?}: {refused}");
        assert!(refused.contains(words), "{owner:?}: {refused}");
    }
    on_wire::owns(&alex, 50_000, Owner::Uid(mine));
    let kept = asked("/slots", "").await;
    assert!(kept.starts_with("HTTP/1.1 403"), "{kept}");
    assert!(kept.contains("model is lent without /slots"), "{kept}");
    assert_eq!(
        reached(),
        2,
        "only this account's programs' asks reached the service"
    );

    let stopped = play(&alex, "off", "model").await;
    assert!(!stopped.contains("model"), "{stopped}");
    let off = asked("/v1/models", "").await;
    assert!(off.starts_with("HTTP/1.1 401"), "Play stopped: {off}");
    assert_eq!(reached(), 2, "Play stopped: the service was asked");
}

/// **A held lend's refusal keeps its `Retry-After` across computers** (LENDER_HOLD §3.6; Mac-Fedora run 2026-11-30):
/// 503 `using`, as Sam's door said.
#[tokio::test]
async fn a_held_lends_refusal_keeps_its_retry_after_across_computers() {
    let (alex_dir, sam_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (alex, sam) = wire_pair(alex_dir.path(), sam_dir.path()).await;
    let heads = served(&sam, TELLY);
    let at = lend::lends_dir(sam_dir.path());
    std::fs::create_dir_all(&at).unwrap();
    let body = serde_json::json!({ "port": TELLY, "kind": "llama-server", "groups": [NS] });
    std::fs::write(at.join("held.json"), svrngs_node::node::approving(&body)).unwrap();
    let name = LendName::parse("held").unwrap();
    let now = svrngs_node::door::unix_now().unwrap();
    let back = Some(lend::Back::At(now + 600));
    assert!(lend::keep_mine(sam_dir.path(), &name, back, now).unwrap());
    // Its own name: Play binds a lend's port, which another test's `model` holds beside this one.
    let label = Label::of(&signing(2).verifying_key().to_bytes(), "held");
    let host = format!("{label}.localhost:{}", alex.api_addr().port());
    play(&alex, "on", "held").await;
    let rest = "GET /v1/models HTTP/1.1\r\nConnection: close\r\n";
    let (head, body) = ask_on(alex.api_addr(), &host, rest).await;
    assert!(head.starts_with("HTTP/1.1 503"), "{head}{body}");
    assert!(body.contains(r#""kind":"using""#), "{body}");
    let retry = header_values(&head, "retry-after");
    let secs: i64 = retry.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    assert!((1..=600).contains(&secs), "{head}");
    assert_eq!(heads.lock().unwrap().len(), 0, "the service was asked");
}

/// `node`'s activity feed from now, as a program asking as its person
/// hears it: the stream held.
async fn feed_of(node: &Node) -> axum::body::Body {
    let api = node.api_addr();
    let asked = format!(
        "GET /v1/activity HTTP/1.1\r\nHost: {api}\r\n{}\r\n",
        svrngs_node::node::AS_YOU
    );
    let (head, body) = on_wire::raw_held(api, &asked).await.unwrap();
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(
        head.contains("content-type: application/x-ndjson"),
        "{head}"
    );
    body
}

/// A feed's next line, as its text and as JSON, inside [`timing::HANG_GUARD`].
async fn said(feed: &mut axum::body::Body) -> (String, serde_json::Value) {
    use http_body_util::BodyExt as _;
    let frame = tokio::time::timeout(timing::HANG_GUARD, feed.frame()).await;
    let line = frame.expect("the feed says it").unwrap().unwrap();
    let line = String::from_utf8(line.into_data().unwrap().to_vec()).unwrap();
    let read = serde_json::from_str(&line).unwrap();
    (line, read)
}

/// **Each computer's feed (`GET /v1/activity`) says who asked which lend and how it ended, never what was asked; only
/// to its person's program.**
#[tokio::test(start_paused = true)]
async fn each_computer_s_feed_says_an_ask_through_the_door_and_never_what_was_asked() {
    let (alex_dir, sam_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (alex, sam) = wire_pair(alex_dir.path(), sam_dir.path()).await;
    let heads = served(&sam, TELLY);
    lends(sam_dir.path(), "telly", TELLY, SAMS);
    let (api, on) = (alex.api_addr(), &on_wire::Browser::of(&alex));
    let label = Label::of(sam.net().id().as_bytes(), "telly");
    let host = format!("{label}.localhost:{}", api.port());
    let (mut sams, mut alexs) = (feed_of(&sam).await, feed_of(&alex).await);
    let person =
        |name: &str, seed| serde_json::json!({ "name": name, "key": actor_of(&signing(seed)) });

    let marked = "GET /shelf/secret-film?token=marked-query HTTP/1.1\r\nX-Note: marked-header\r\nConnection: close\r\n";
    let (head, answer) = asked_on(on, &host, marked).await;
    assert!(head.starts_with("HTTP/1.1 200"), "{head}{answer}");
    let mut lines = Vec::new();
    for (feed, direction, who, lend, carried) in [
        (
            &mut sams,
            "asked-of-you",
            person("alex", 1),
            "telly",
            (0, 2),
        ),
        (
            &mut alexs,
            "you-asked",
            person("sam", 2),
            label.as_str(),
            (2, 0),
        ),
    ] {
        let ((first, began), (second, ended)) = (said(feed).await, said(feed).await);
        assert_eq!(
            began,
            serde_json::json!({ "id": began["id"], "at": began["at"], "direction": direction, "person": who,
                "group": NS, "lend": lend, "state": "began", "path": "unknown" })
        );
        assert_eq!(
            ended,
            serde_json::json!({ "id": began["id"], "at": began["at"], "direction": direction, "person": who,
                "group": NS, "lend": lend, "state": "ended", "outcome": "answered", "status": 200,
                "in": carried.0, "out": carried.1, "ms": ended["ms"], "path": "unknown" })
        );
        lines.extend([first, second]);
    }

    // Sam uses radio whole, a lend with no limit of people: refused at
    // Sam's door, before it carries the ask.
    let radio = serde_json::json!({ "port": TELLY, "kind": "app", "groups": [NS] });
    let at = lend::lends_dir(sam_dir.path()).join("radio.json");
    std::fs::write(at, svrngs_node::node::approving(&radio)).unwrap();
    let now = svrngs_node::door::unix_now().unwrap();
    let name = LendName::parse("radio").unwrap();
    let back = Some(lend::Back::At(now + 600));
    assert!(lend::keep_mine(sam_dir.path(), &name, back, now).unwrap());
    let radio = Label::of(sam.net().id().as_bytes(), "radio");
    let radio = format!("{radio}.localhost:{}", api.port());
    let (head, answer) = asked_on(on, &radio, marked).await;
    assert!(head.starts_with("HTTP/1.1 503"), "{head}{answer}");
    let (line, refused) = said(&mut sams).await;
    assert_eq!(
        refused,
        serde_json::json!({ "id": refused["id"], "at": refused["at"], "direction": "asked-of-you",
            "person": person("alex", 1), "group": NS, "lend": "radio", "state": "ended", "outcome": "refused",
            "refusal": "using", "in": 0, "out": 0, "ms": 0, "path": "unknown" })
    );
    lines.push(line);
    let ((first, began), (second, ended)) = (said(&mut alexs).await, said(&mut alexs).await);
    assert_eq!(
        (&began["state"], &ended["outcome"], &ended["refusal"]),
        (&"began".into(), &"refused".into(), &"using".into()),
        "{ended}"
    );
    assert!(
        ended.get("status").is_none(),
        "a refusal has a kind, and no status: {ended}"
    );
    lines.extend([first, second]);
    assert_eq!(
        heads.lock().unwrap().len(),
        1,
        "the refused ask never reached Sam's service"
    );

    // A refusal that ends an ask Sam's door had begun to carry is that
    // ask's end, said once: pad's port answers nothing.
    lends(sam_dir.path(), "pad", TELLY + 1, SAMS);
    let pad = format!(
        "{}.localhost:{}",
        Label::of(sam.net().id().as_bytes(), "pad"),
        api.port()
    );
    let (head, answer) = asked_on(on, &pad, "GET / HTTP/1.1\r\nConnection: close\r\n").await;
    assert!(head.starts_with("HTTP/1.1 502"), "{head}{answer}");
    let ((_, began), (_, ended)) = (said(&mut sams).await, said(&mut sams).await);
    assert_eq!(
        (&began["lend"], &began["state"], &ended["id"]),
        (&"pad".into(), &"began".into(), &began["id"])
    );
    assert_eq!(
        (&ended["outcome"], &ended["refusal"]),
        (&"refused".into(), &"away".into()),
        "{ended}"
    );
    let (_, (_, ended)) = (said(&mut alexs).await, said(&mut alexs).await);
    assert_eq!(
        (&ended["outcome"], &ended["refusal"]),
        (&"refused".into(), &"away".into()),
        "{ended}"
    );

    // Cy's computer asleep: Alex's ask of it is said unreached, and why.
    let cy = signing(3).verifying_key();
    on_wire::asleep(svrngs_node::iroh::PublicKey::from_bytes(cy.as_bytes()).unwrap());
    svrngs_core::tests_support::let_in_by(NS, &signing(3), "cy", |act| {
        let act = svrngs_core::tests_support::Fixture { act };
        alex.rail().commit(NS, &act).unwrap().unwrap().lines()[0]
            .id
            .clone()
    });
    let pad = format!(
        "{}.localhost:{}",
        Label::of(&cy.to_bytes(), "pad"),
        api.port()
    );
    let (head, answer) = asked_on(on, &pad, "GET / HTTP/1.1\r\nConnection: close\r\n").await;
    assert!(head.starts_with("HTTP/1.1 502"), "{head}{answer}");
    let ((_, began), (_, ended)) = (said(&mut alexs).await, said(&mut alexs).await);
    assert_eq!(
        (&began["person"]["name"], &began["state"]),
        (&"cy".into(), &"began".into()),
        "{began}"
    );
    assert_eq!(
        (&ended["outcome"], &ended["why"]),
        (&"unreached".into(), &"asleep".into()),
        "{ended}"
    );
    // Sam's feed is not behind: the next it says is the next ask of Sam.
    let (head, _) = asked_on(on, &radio, marked).await;
    assert!(head.starts_with("HTTP/1.1 503"), "{head}");
    let (line, next) = said(&mut sams).await;
    assert_eq!(
        (&next["lend"], &next["refusal"]),
        (&"radio".into(), &"using".into()),
        "{next}"
    );
    lines.push(line);

    for line in &lines {
        for what in [
            "shelf",
            "secret-film",
            "marked-query",
            "marked-header",
            "X-Note",
            "token",
        ] {
            assert!(
                !line.contains(what),
                "a line says what was asked ({what}): {line}"
            );
        }
    }

    let ask = |extra: &str| format!("GET /v1/activity HTTP/1.1\r\nHost: {api}\r\n{extra}\r\n");
    // Each head alone is read first: served, the feed's body never ends.
    let (head, _) = on_wire::raw_held(api, &ask("")).await.unwrap();
    assert!(head.starts_with("HTTP/1.1 401"), "no code: {head}");
    let page = format!("{}Origin: http://{host}\r\n", svrngs_node::node::AS_YOU);
    let (head, _) = on_wire::raw_held(api, &ask(&page)).await.unwrap();
    assert!(head.starts_with("HTTP/1.1 403"), "a page: {head}");
    let (_, why) = on_wire::raw(api, &ask(&page)).await;
    assert!(why.contains("from_a_page"), "a page: {why}");
    alex.net().close().await;
    sam.net().close().await;
}

/// The app's copied client streams the real node's feed while the answer stays open.
#[tokio::test]
async fn a_programs_client_streams_the_real_activity_feed() {
    use std::process::Stdio;
    use tokio::io::AsyncBufReadExt as _;

    let (alex_dir, sam_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let alex = on_wire::listening(1, alex_dir.path()).await;
    let sam = on_wire::listening(2, sam_dir.path()).await;
    pair::let_sam_in(&alex, &sam);
    let heads = served(&sam, TELLY);
    lends(sam_dir.path(), "telly", TELLY, SAMS);

    let script = r#"
        import { svrngs } from './apps/client/svrngs.mjs';
        const answer = await svrngs(process.argv[1]).fetch('/v1/activity');
        if (!answer.ok) throw new Error(`activity answered ${answer.status}`);
        console.log('ready');
        for await (const chunk of answer.body) process.stdout.write(Buffer.from(chunk));
    "#;
    let mut child = tokio::process::Command::new("node")
        .current_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args(["--input-type=module", "-e", script, "--"])
        .arg(alex_dir.path())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .expect("the app's Node client starts");
    let mut lines = tokio::io::BufReader::new(child.stdout.take().unwrap()).lines();
    let ready = tokio::time::timeout(timing::HANG_GUARD, lines.next_line())
        .await
        .expect("the app's client opens the stream")
        .unwrap();
    assert_eq!(
        ready.as_deref(),
        Some("ready"),
        "the stream opened: {ready:?}"
    );

    let label = Label::of(sam.net().id().as_bytes(), "telly");
    let host = format!("{label}.localhost:{}", alex.api_addr().port());
    let (head, answer) = asked_on(
        &on_wire::Browser::of(&alex),
        &host,
        "GET /film HTTP/1.1\r\nConnection: close\r\n",
    )
    .await;
    assert!(
        head.starts_with("HTTP/1.1 200") && answer == "ok",
        "{head}{answer}"
    );
    assert_eq!(heads.lock().unwrap().len(), 1, "Sam's service was asked");

    let mut events = Vec::new();
    for _ in 0..2 {
        let line = tokio::time::timeout(timing::HANG_GUARD, lines.next_line())
            .await
            .expect("the stream yields an event")
            .unwrap()
            .expect("the stream stays open");
        events.push(serde_json::from_str::<serde_json::Value>(&line).unwrap());
    }
    assert_eq!(events[0]["state"], "began", "{events:?}");
    assert_eq!(events[1]["state"], "ended", "{events:?}");
    assert_eq!(events[1]["outcome"], "answered", "{events:?}");
    assert_eq!(events[1]["status"], 200, "{events:?}");
    assert_eq!(events[1]["in"], 2, "{events:?}");
    assert_eq!(events[1]["out"], 0, "{events:?}");
    crate::common::contract_case!(
        "activity",
        assert_eq!(events[0]["id"], events[1]["id"], "{events:?}")
    );

    // A held lend is refused before Sam's service sees a second ask.
    let radio = serde_json::json!({ "port": TELLY, "kind": "app", "groups": [NS] });
    let at = lend::lends_dir(sam_dir.path()).join("radio.json");
    std::fs::write(at, svrngs_node::node::approving(&radio)).unwrap();
    let now = svrngs_node::door::unix_now().unwrap();
    let name = LendName::parse("radio").unwrap();
    assert!(lend::keep_mine(sam_dir.path(), &name, Some(lend::Back::At(now + 600)), now).unwrap());
    let radio = Label::of(sam.net().id().as_bytes(), "radio");
    let host = format!("{radio}.localhost:{}", alex.api_addr().port());
    let (head, _) = asked_on(
        &on_wire::Browser::of(&alex),
        &host,
        "GET /film HTTP/1.1\r\nConnection: close\r\n",
    )
    .await;
    assert!(head.starts_with("HTTP/1.1 503"), "{head}");
    let mut refusal = Vec::new();
    for _ in 0..2 {
        let line = tokio::time::timeout(timing::HANG_GUARD, lines.next_line())
            .await
            .expect("the stream yields the held lend's event")
            .unwrap()
            .expect("the stream stays open");
        refusal.push(serde_json::from_str::<serde_json::Value>(&line).unwrap());
    }
    assert_eq!(refusal[0]["state"], "began", "{refusal:?}");
    assert_eq!(refusal[1]["outcome"], "refused", "{refusal:?}");
    assert_eq!(refusal[1]["refusal"], "using", "{refusal:?}");
    assert_eq!(refusal[0]["id"], refusal[1]["id"], "{refusal:?}");
    assert_eq!(
        heads.lock().unwrap().len(),
        1,
        "the held lend did not reach Sam's service"
    );
    child.kill().await.expect("the client stops");
    let _ = child.wait().await;
    alex.net().close().await;
    sam.net().close().await;
}

/// What `dir`'s computer kept of its lends' story (events.rs), its starts
/// left out: each line's event, lend and state.
fn kept(dir: &std::path::Path) -> Vec<(String, String, serde_json::Value)> {
    let text = std::fs::read_to_string(dir.join(svrngs_node::events::FILE)).unwrap_or_default();
    let lines = text
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap());
    let said = |e: &serde_json::Value, k: &str| e[k].as_str().unwrap_or_default().to_string();
    (lines.filter(|e| e["event"] != "start"))
        .map(|e| (said(&e, "event"), said(&e, "lend"), e["state"].clone()))
        .collect()
}

/// **A friend's lend refused after it opened is kept once on each computer** (events.rs), by name, with the lender's
/// verdict. Three plants.
#[tokio::test]
async fn a_friend_s_lend_refused_after_it_opened_is_kept_once_on_each_computer() {
    let (alex_dir, sam_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (alex, sam) = wire_pair(alex_dir.path(), sam_dir.path()).await;
    let _heads = served(&sam, TELLY);
    // Declared after Sam's start judged what was there, so the list records what pad's approval follows, alone.
    lends(sam_dir.path(), "pad", TELLY, SAMS);
    let label = Label::of(&signing(2).verifying_key().to_bytes(), "pad");
    let host = format!("{label}.localhost:{}", alex.api_addr().port());
    let get = "GET /x HTTP/1.1\r\nConnection: close\r\n";
    let (api, at) = (alex.api_addr(), alex.api_addr().to_string());
    let as_you = |path: &str| format!("GET {path} HTTP/1.1\r\n{}", svrngs_node::node::AS_YOU);
    let listed = as_you(&format!("/v1/lends?namespace={NS}"));
    let (head, _) = ask_on(api, &at, &listed).await;
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    let on = &on_wire::Browser::of(&alex);
    for _ in 0..2 {
        let (head, _) = asked_on(on, &host, get).await;
        assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    }
    let pad = LendName::parse("pad").unwrap();
    let held = |l: &mut lend::Lend| l.terms.approved.as_mut().unwrap().held = true;
    lend::mutate(sam_dir.path(), &pad, held).unwrap();
    for _ in 0..2 {
        let (head, _) = asked_on(on, &host, get).await;
        assert!(head.starts_with("HTTP/1.1 502"), "{head}");
    }
    drop((alex, sam));
    let alexs = kept(alex_dir.path());
    let borrowed = |state| ("borrowed".to_string(), "pad".to_string(), state);
    let refused = serde_json::json!({ "refused": "away" });
    assert_eq!(alexs, [borrowed("opened".into()), borrowed(refused)]);
    // Read from the file once Alex's node is gone, its count's thread
    // joined: read while it runs, the thread may not have kept the
    // refusal yet.
    let text = std::fs::read_to_string(alex_dir.path().join(svrngs_node::events::FILE)).unwrap();
    let lines = text
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap());
    let found: Vec<_> = lines.filter(|e| e["event"] == "borrowed").collect();
    let whose = |e: &serde_json::Value| e["lender"] == "sam" && e["label"] == label.as_str();
    assert!(found.len() == 2 && found.iter().all(whose), "{found:#?}");
    let held = serde_json::json!({ "held": "another" });
    let verdict = |state| ("verdict".to_string(), "pad".to_string(), state);
    let (verdicts, written): (Vec<_>, Vec<_>) =
        (kept(sam_dir.path()).into_iter()).partition(|e| e.0 == "verdict");
    let changed = [verdict("open".into()), verdict(held)];
    assert!(verdicts.ends_with(&changed), "{verdicts:?}");
    assert_eq!(
        written.len(),
        2,
        "the door's write and the test's: {written:?}"
    );
}

fn coming(event: u8) -> serde_json::Value {
    serde_json::json!({ "group": NS, "op": { "kind": "coming", "event": event } })
}

fn coming_here(node: &Node) -> usize {
    written(node)
        .iter()
        .filter(|(kind, ..)| kind == "events/coming")
        .count()
}

async fn events_answer(alex: &Node, acts: serde_json::Value) -> (String, String) {
    let label = Label::of(&signing(2).verifying_key().to_bytes(), "events");
    let host = format!("{label}.localhost:{}", alex.api_addr().port());
    let post = format!("POST /e HTTP/1.1\r\nConnection: close\r\nContent-Length: 0\r\nSec-Fetch-Site: same-origin\r\nSec-Fetch-Mode: cors\r\nOrigin: http://{host}\r\nx-test-append: {acts}\r\n");
    asked_on(&on_wire::Browser::of(alex), &host, &post).await
}

#[tokio::test]
async fn a_bad_last_payload_leaves_no_prefix() {
    let (alex_dir, sam_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (alex, sam) = wire_pair(alex_dir.path(), sam_dir.path()).await;
    on_wire::serve(&sam, TELLY, appending);
    declare(sam_dir.path(), "events", TELLY, "events", &[]);

    let second = serde_json::json!({"group": NS, "op": {"kind":"coming","event":1.5}});
    let (head, answer) = events_answer(&alex, serde_json::json!([coming(1), second])).await;
    assert!(head.starts_with("HTTP/1.1 400"), "{head} {answer}");
    assert_eq!((coming_here(&alex), coming_here(&sam)), (0, 0));
    sam.net().close().await;
    alex.net().close().await;
}

#[tokio::test]
async fn a_full_group_refuses_the_whole_answer_in_either_order() {
    let (alex_dir, sam_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (alex, sam) = wire_pair(alex_dir.path(), sam_dir.path()).await;
    // Drive replication explicitly to distinguish immediate delivery from a later round.
    alex.stop_sync();
    sam.stop_sync();
    on_wire::serve(&sam, TELLY, appending);
    let replicate = |group| {
        let theirs = sam.rail().digest(group).unwrap();
        let (ops, _) = alex
            .rail()
            .ops_missing_from_within(group, &theirs, usize::MAX)
            .unwrap();
        sam.rail().ingest_all(group, &ops).unwrap();
        assert_eq!(
            alex.rail().digest(group).unwrap(),
            sam.rail().digest(group).unwrap()
        );
    };
    let both = [("alex", 1), ("sam", 2)]
        .map(|(p, k)| (Person::parse(p).unwrap(), vec![actor_of(&signing(k))]));
    for node in [&alex, &sam] {
        node.rail()
            .set_seed("trip", &Roster::new(both.clone().into_iter().collect()))
            .unwrap();
    }
    let at = lend::lends_dir(sam_dir.path());
    std::fs::create_dir_all(&at).unwrap();
    let body = serde_json::json!({ "port": TELLY, "kind": "events", "limit": 3, "reads": [], "groups": [NS,"trip"] });
    std::fs::write(at.join("events.json"), svrngs_node::node::approving(&body)).unwrap();
    let secrets = lend::secret_dir(sam_dir.path(), &LendName::parse("events").unwrap());
    declared::write_declared_in(&secrets, "authorization", ALEXS).unwrap();
    let full: Vec<_> = (0..svrngs_core::budget::WRITES_AN_HOUR)
        .map(|n| {
            RailAct::from_json(
                serde_json::json!({"op":"record","payload":{"kind":"events/old","n":n}}),
            )
            .unwrap()
        })
        .collect();
    alex.rail()
        .commit("trip", &svrngs_core::tests_support::Batch(full))
        .unwrap()
        .unwrap();
    replicate("trip");
    let trip = |node: &Node| {
        written_in(node, "trip")
            .iter()
            .filter(|(kind, ..)| kind == "events/coming")
            .count()
    };
    let second = serde_json::json!({"group":"trip","op":{"kind":"coming","event":2}});
    for (order, batch) in [
        ("full first", serde_json::json!([second, coming(1)])),
        ("full last", serde_json::json!([coming(1), second])),
    ] {
        let (head, answer) = events_answer(&alex, batch).await;
        assert!(head.starts_with("HTTP/1.1 429"), "{head} {answer}");
        assert_eq!((coming_here(&alex), coming_here(&sam)), (0, 0), "{order}");
        assert_eq!((trip(&alex), trip(&sam)), (0, 0), "{order}");
    }
    // The token exempts the program locally. The lender still paces a new /carry at its own copy.
    let label = Label::of(&signing(2).verifying_key().to_bytes(), "events");
    let host = format!("{label}.localhost:{}", alex.api_addr().port());
    let acts = serde_json::json!([coming(1), second, coming(3)]);
    let post = format!("POST /e HTTP/1.1\r\nConnection: close\r\nContent-Length: 0\r\nx-svrngs-append: events\r\nx-test-append: {acts}\r\n");
    let (head, answer) = asked_on(&on_wire::Browser::of(&alex), &host, &post).await;
    assert!(
        head.starts_with("HTTP/1.1 502") && answer.contains("Saved on this computer"),
        "{head} {answer}"
    );
    assert_eq!((coming_here(&alex), coming_here(&sam)), (2, 1));
    assert_eq!((trip(&alex), trip(&sam)), (1, 0));
    // Ordinary replication closes both gaps, without repeating the service request.
    replicate("trip");
    replicate(NS);
    assert_eq!((coming_here(&alex), coming_here(&sam)), (2, 2));
    assert_eq!((trip(&alex), trip(&sam)), (1, 1));
    sam.net().close().await;
    alex.net().close().await;
}

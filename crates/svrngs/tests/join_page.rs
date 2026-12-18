//! Joining from a phone (DESIGN §3; PLAN §4, U4): a headless browser opens Sam's https link and joins, all on this
//! computer; join.mjs never skips.

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]
#[path = "../../svrngs-node/tests/browser/harness.rs"]
#[macro_use]
#[allow(unused_macros, dead_code)]
mod harness;
mod common;

#[path = "common/made.rs"]
mod made;
// A build's `svrngs relay` as a person runs it, the last release's too.
#[path = "common/as_main.rs"]
mod as_main;
use common::timing;
use std::num::NonZeroU16;
use std::process::Stdio;

use serde_json::{json, Value};
use svrngs::cli;
use svrngs::group::Name;
use svrngs_node::lend::{self, Lend, LendName, Program};
use svrngs_node::link::Origin;
use svrngs_node::node::Node;
use svrngs_node::{actor_of, Device, RailAct, SigningKey};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

/// Sam's shelf as the phone's page offers it: a port lend writes as the person opening it, said beside its open
/// (home/question.js `named`, `agreed`).
const SHELF: &str = "Sam’s shelf Opening it lets it write its own part of house’s record, as you.";

/// A service on 127.0.0.1 answering every request `200 hi`.
async fn service() -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut head = [0u8; 4096];
                let _ = sock.read(&mut head).await;
                let _ = sock
                    .write_all(
                        b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\nhi",
                    )
                    .await;
            });
        }
    });
    port
}

/// A stalled relay over TLS that accepts and never answers, each connection held for the test's length; its https URL,
/// so every page policy tries it.
async fn stalled() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((sock, _)) = listener.accept().await {
            std::mem::forget(sock);
        }
    });
    format!("https://127.0.0.1:{port}/")
}

/// The phone's half: `web/tests/join.mjs` started with `args`, its printed origin and stdout reader kept for
/// [`finished`]. It never skips.
async fn phone(
    args: Value,
) -> (
    tokio::process::Child,
    tokio::io::Lines<BufReader<tokio::process::ChildStdout>>,
    String,
) {
    let mut phone = tokio::process::Command::new("node")
        .arg(harness::repo().join("web/tests/join.mjs"))
        .arg(args.to_string())
        .env("SVRNGS_BROWSERS", harness::browsers())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .expect("node runs: the browser tests need Node 24 or later");
    let mut out = BufReader::new(phone.stdout.take().unwrap()).lines();
    let first = out.next_line().await.unwrap().unwrap_or_else(|| {
        panic!(
            "the browser half printed no origin; it exited {:?}",
            phone.try_wait()
        )
    });
    let origin: Value = serde_json::from_str(&first).unwrap();
    (
        phone,
        out,
        origin["origin"]
            .as_str()
            .expect("the page's origin")
            .to_string(),
    )
}

/// `phone` answered `told`: stdin written once, output drained to the last line, stderr read to name a failure, and
/// that line parsed.
async fn finished(
    mut phone: tokio::process::Child,
    mut out: tokio::io::Lines<BufReader<tokio::process::ChildStdout>>,
    told: Value,
) -> Value {
    let mut stdin = phone.stdin.take().unwrap();
    stdin
        .write_all(format!("{told}\n").as_bytes())
        .await
        .unwrap();
    stdin.flush().await.unwrap();
    let mut last = None;
    while let Some(line) = out.next_line().await.unwrap() {
        last = Some(line);
    }
    let mut stderr = String::new();
    phone
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .await
        .unwrap();
    let status = phone.wait().await.unwrap();
    assert!(
        status.success(),
        "the browser half failed ({status}):\n{stderr}"
    );
    serde_json::from_str(&last.expect("the browser half printed")).unwrap()
}

/// Each `Admit` in Sam's record: its person, key and device, if it
/// redeems a link.
fn admits(sam: &Node, group: &str) -> Vec<(String, String, Option<Device>)> {
    let file = sam
        .rail()
        .group_dir(group)
        .unwrap()
        .join("ring_oplog.jsonl");
    std::fs::read_to_string(file)
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str::<svrngs_node::Op<svrngs_node::SignedOp>>(l).unwrap())
        .filter_map(|op| match op.kind.act {
            RailAct::Admit {
                person,
                key,
                invite,
            } => Some((person.as_str().to_string(), key, invite.map(|i| i.device))),
            _ => None,
        })
        .collect()
}

/// Whether the page says the phone is in Sam's house as `person`, the maker and join day shown above the group's people
/// (v1ui-door (d)).
fn in_house(seen: &Value, person: &str) -> bool {
    let whose = seen["whose"].as_str().unwrap_or_default();
    seen["status"] == format!("You’re in house, as {person}")
        && whose.starts_with("house (Sam’s, since ")
        && whose.ends_with(')')
}

in_webkit!(
    /// Planted: the key stored unsealed (store.js `keep`); a second `Admit` on reopening (app.js); a taken name said as
    /// the link refused (409 not re-asked).
    a_phone_joins_by_the_link_sam_printed_and_is_in_again_without_asking
);
async fn a_phone_joins_by_the_link_sam_printed_and_is_in_again_without_asking(
    engine: harness::Engine,
) {
    let site = harness::site();
    let (_relay, _, dir, sam) = common::sams_computer(1).await;
    let mut shelf = Lend {
        name: LendName::parse("shelf").unwrap(),
        source: svrngs_node::lend::Source::Port(NonZeroU16::new(service().await).unwrap()),
        kind: Program::parse("shelf").unwrap(),
        terms: svrngs_node::lend::Terms {
            // Lent once Sam has made house, below (LENDING_SCOPE).
            audience: svrngs_node::lend::Audience::Legacy,
            keys: Vec::new(),
            limit: NonZeroU16::new(3),
            refused: Vec::new(),
            upload: None,
            allowances: Vec::new(),
            declares: Default::default(),
            conditions: Vec::new(),
            ends: None,
            governed: None,
            reads: Vec::new(),
            sign_in_with_svrngs: None,
            asks: None,
            sends: Vec::new(),
            drops: Vec::new(),
            approved: None,
            follows: None,
            keep: None,
            since: None,
            for_programs: false,
            display: None,
            tells_origin: false,
            links: None,
            source: None,
            part_of: None,
            usual: None,
            revision: None,
        },
    };
    // What answers on its port approved, as `svrngs share` does: the door
    // holds a lend with no approval, and the shelf would open closed.
    svrngs_node::node::approve(&mut shelf);
    lend::declare(dir.path(), &shelf, None).unwrap();

    let (phone, out, origin) = phone(json!({ "engine": engine.as_str(), "site": site })).await;
    let origin = Origin::parse(&origin).unwrap();
    let port = origin
        .as_str()
        .trim_end_matches('/')
        .rsplit(':')
        .next()
        .unwrap()
        .to_string();

    let page = cli::checked_page(Some(origin.clone()))
        .await
        .expect("the page's server serves it at every name under localhost, so no other step");
    let (seed, printed) = made::new_group(
        &sam,
        Name::parse("house").unwrap(),
        Name::parse("Sam").unwrap(),
        page.as_ref(),
        &[],
    )
    .await
    .expect("Sam makes house, its links on the page's origin");
    lend::set_audience(dir.path(), &shelf.name, vec![seed.id()]).unwrap();
    let link = printed.https.clone().expect("an https link on the origin");
    eprintln!("the link printed: {link}");
    let seen = finished(
        phone,
        out,
        json!({ "link": link, "name": "Pia", "taken": "sam", "hint": true }),
    )
    .await;

    // In: asked the name once, and listed Sam's shelf as the command prints it.
    let first = &seen["first"];
    assert_eq!(
        first["asked"], true,
        "the page asks a newcomer's name:\n{seen:#}"
    );
    assert_eq!(
        first["why"], "Someone in house already goes by Sam. If that’s you, open your home page on your computer, press “Add your phone or another computer”, and open that link here. Else join under another name.",
        "a name someone goes by is refused, and another asked (bash-person):\n{seen:#}"
    );
    assert!(in_house(first, "Pia"), "{seen:#}");
    assert_eq!(first["lent"], json!([SHELF]), "{seen:#}");
    // No row says to keep a lend on a phone: a Home Screen web app has its own storage, so one added after joining
    // joins again as someone new (iOS 18.7).
    assert_eq!(first["kept"], json!([]), "{seen:#}");
    // Only in iPhone Safari (`navigator.standalone` false) does the page say to join from the Home Screen first. Red on
    // c31c666b.
    assert_eq!(
        seen["hint"],
        json!({
            "false": "To keep house on this phone, add this page to your Home Screen first, and join from there.",
            "true": null,
            "undefined": null,
        }),
        "{seen:#}"
    );
    // Joined, the page asks the browser to persist storage or says why not: an iPhone Home Screen app forgot its person
    // in ten hours (store.js `persist`).
    let storage = |o: &Value| {
        (o["lines"].as_array().into_iter().flatten())
            .filter_map(Value::as_str)
            .any(|l| l.starts_with("PAGE: ") && l.contains("the page's storage"))
    };
    assert!(storage(first), "{seen:#}");
    // Just joined, the page leads with the group's things before its people; the shelf folds as "Bring more to house",
    // "Security" under its heading (#25).
    assert_eq!(first["leads"], true, "{seen:#}");
    assert_eq!(
        first["folded"],
        json!(["Bring more to house", "Security"]),
        "{seen:#}"
    );
    // One look (Ana's twenty words, xenia's order) reaches the open's line (svrn-docs
    // rings/demo/xenia/findings/wordy-the-group-s-page.md). Plant: 5c6e3b0d.
    assert_eq!(
        first["look"],
        "Sam’s shelf Bring more to house Security You’re in house, as Pia Opening it lets it write its own part",
        "{seen:#}"
    );

    // The issuer's journal: one Admit naming a browser's key and that name,
    // and the key the one the page keeps sealed.
    let stored = &seen["stored"];
    let key: [u8; 32] = hex::decode(stored["key"].as_str().unwrap())
        .unwrap()
        .try_into()
        .expect("the page's key is 32 bytes");
    let pia = actor_of(&SigningKey::from_bytes(&key));
    let id = seed.id();
    let founder = actor_of(&SigningKey::from_bytes(&[1; 32]));
    let joined: Vec<_> = admits(&sam, &id)
        .into_iter()
        .filter(|(_, key, _)| *key != founder)
        .collect();
    assert_eq!(
        joined,
        vec![("Pia".to_string(), pia.clone(), Some(Device::Browser))],
        "one Admit, naming a browser's key and the name typed:\n{seen:#}"
    );

    // The key's 32 bytes, unsealed, in no storage; its seal not extractable.
    assert_eq!(
        stored["found"],
        json!([]),
        "the key appears unsealed in storage:\n{stored:#}"
    );
    assert_eq!(stored["extractable"], json!([false]), "{stored:#}");

    // Again, by the link and by the page alone: in, asking nothing.
    for again in ["again", "alone"] {
        let o = &seen[again];
        assert_eq!(o["asked"], false, "{again}: asked again:\n{seen:#}");
        assert!(in_house(o, "Pia"), "{again}:\n{seen:#}");
        assert_eq!(o["lent"], json!([SHELF]), "{again}:\n{seen:#}");
        // A group opened asks again, unless kept already.
        assert!(storage(o), "{again}:\n{seen:#}");
        // In already, the shelf is open as it always was.
        assert_eq!(o["folded"], json!(["Security"]), "{again}:\n{seen:#}");
    }

    // A lend opens at an origin of its own, `<label>.<page host>`, whose
    // worker serves it from Sam's computer, dialled by Sam's key (u5-2).
    let shelf = svrngs_core::pass::Label::of(
        SigningKey::from_bytes(&[1; 32]).verifying_key().as_bytes(),
        "shelf",
    );
    assert_eq!(
        seen["opened"],
        json!({ "origin": format!("https://{shelf}.{}:{port}", harness::PAGE_HOST), "text": "hi" }),
        "{seen:#}"
    );
    sam.endpoint().close().await;
}

/// [`phone`] and [`finished`] for `<origin>#<token>` as Pia: `args` names engine, site, `policy` (`None` the tests',
/// `"production"`) and maybe `fail`.
async fn phone_joining(args: Value, token: &str) -> (Value, String) {
    let (phone, out, origin) = phone(args.clone()).await;
    let told = json!({ "link": format!("{origin}#{token}"), "name": "Pia", "fail": args["fail"] });
    (finished(phone, out, told).await, origin)
}

/// Sam's computer, group `house` met at `own`, reached plainly via the build's fallback `build`, and a link carrying
/// `relays`; caller keeps the data dir.
async fn sam_meeting_at(
    seed: u8,
    own: svrngs_core::relay::Url,
    build: &str,
    relays: Vec<svrngs_core::relay::Url>,
) -> (tempfile::TempDir, Node, String) {
    let dir = tempfile::tempdir().unwrap();
    let key = SigningKey::from_bytes(&[seed; 32]);
    let sam = Node::start_every(
        (dir.path().to_path_buf(), Some(dir.path().join("svrngs"))),
        key.clone(),
        &svrngs_node::iroh::RelayConfig {
            relay_urls: vec![build.to_string()],
            n0_services: false,
            loopback_only: true,
        },
        &[own.clone()],
        svrngs::group::seed_text,
        "127.0.0.1:0".parse().unwrap(),
        (
            svrngs_node::ring_sync::DEFAULT_RING_SYNC_INTERVAL,
            Node::keeps_nothing(),
        ),
    )
    .await
    .expect("Sam's computer starts");
    let house = svrngs_node::group::draw(
        Name::parse("house").unwrap(),
        Name::parse("Sam").unwrap(),
        key.verifying_key(),
    );
    sam.host()
        .keep_group(&house, None, &[own])
        .expect("house kept");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let token = sam
        .host()
        .mint(&house.id(), relays, None, now)
        .expect("a link")
        .encode();
    (dir, sam, token)
}

/// A port on 127.0.0.1 nothing listens on: bound, read and let go.
fn free() -> u16 {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    l.local_addr().unwrap().port()
}

/// Plain in, TLS out to `to` trusting `cert`: how a computer reaches the stock relay, since svrngs's endpoint trusts
/// webpki roots alone (`guest.rs`).
async fn splice(to: std::net::SocketAddr, cert: Vec<u8>) -> String {
    let config = iroh_relay::tls::CaTlsConfig::custom_roots([cert.into()])
        .client_config(std::sync::Arc::new(rustls::crypto::ring::default_provider()))
        .unwrap();
    let connector = tokio_rustls::TlsConnector::from(std::sync::Arc::new(config));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut asked, _)) = listener.accept().await {
            let connector = connector.clone();
            tokio::spawn(async move {
                let stream = tokio::net::TcpStream::connect(to).await?;
                let name = rustls::pki_types::ServerName::IpAddress(to.ip().into());
                let mut tls = connector.connect(name, stream).await?;
                tokio::io::copy_bidirectional(&mut asked, &mut tls)
                    .await
                    .map(|_| ())
            });
        }
    });
    format!("http://{at}/")
}

/// The stock `iroh-relay` on 127.0.0.1 with a per-run cert, no svrngs code: the child (killed on drop), its https URL,
/// and its plain URL via [`splice`].
async fn stock_relay(access: &str) -> (tokio::process::Child, String, String) {
    let built = std::process::Command::new("cargo")
        .current_dir(harness::repo())
        .args(["build", "-p", "iroh-relay", "--bin", "iroh-relay"])
        .args(["--target-dir", "target/stock-relay"])
        .output()
        .expect("cargo runs");
    let why = String::from_utf8_lossy(&built.stderr);
    let ok = built.status.success();
    assert!(ok, "the stock relay did not build:\n{why}");
    let dir = tempfile::tempdir().unwrap();
    let made = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into()]).unwrap();
    std::fs::write(dir.path().join("default.crt"), made.cert.pem()).unwrap();
    let key = made.signing_key.serialize_pem();
    std::fs::write(dir.path().join("default.key"), key).unwrap();
    let (http, https) = (free(), free());
    let config = format!(
        "http_bind_addr = \"127.0.0.1:{http}\"\nenable_metrics = false\n{access}\n[tls]\nhttps_bind_addr = \"127.0.0.1:{https}\"\ncert_mode = \"Manual\"\ncert_dir = \"{}\"\n",
        dir.path().display()
    );
    std::fs::write(dir.path().join("relay.toml"), config).unwrap();
    let child =
        tokio::process::Command::new(harness::repo().join("target/stock-relay/debug/iroh-relay"))
            .arg("--config-path")
            .arg(dir.path().join("relay.toml"))
            .kill_on_drop(true)
            .spawn()
            .expect("the stock relay starts");
    let began = std::time::Instant::now();
    while std::net::TcpStream::connect(("127.0.0.1", https)).is_err() {
        assert!(
            began.elapsed() < timing::HANG_GUARD,
            "the stock relay never took a connection at 127.0.0.1:{https}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let https_url = format!("https://127.0.0.1:{https}/");
    let at = std::net::SocketAddr::from(([127, 0, 0, 1], https));
    let plain = splice(at, made.cert.der().to_vec()).await;
    (child, https_url, plain)
}

/// The browser half under the published policy: Sam met at `own` via `build`, a link with `relays`, a `shelf` lend;
/// what the page saw, origin, relay.
async fn phone_joins_through(
    engine: harness::Engine,
    own: svrngs_core::relay::Url,
    build: &str,
    relays: Vec<svrngs_core::relay::Url>,
) -> (Value, String, Option<String>) {
    let (dir, sam, token) = sam_meeting_at(1, own, build, relays).await;
    let mut shelf = Lend {
        name: LendName::parse("shelf").unwrap(),
        source: svrngs_node::lend::Source::Port(NonZeroU16::new(service().await).unwrap()),
        kind: Program::parse("shelf").unwrap(),
        terms: svrngs_node::lend::Terms {
            // Lent to the group Sam's computer keeps (LENDING_SCOPE).
            audience: svrngs_node::lend::Audience::Selected(sam.rail().namespaces().unwrap()),
            keys: Vec::new(),
            limit: NonZeroU16::new(3),
            refused: Vec::new(),
            upload: None,
            allowances: Vec::new(),
            declares: Default::default(),
            conditions: Vec::new(),
            ends: None,
            governed: None,
            reads: Vec::new(),
            sign_in_with_svrngs: None,
            asks: None,
            sends: Vec::new(),
            drops: Vec::new(),
            approved: None,
            follows: None,
            keep: None,
            since: None,
            for_programs: false,
            display: Some(svrngs_core::Name::kept("★ Field notes".into()).unwrap()),
            tells_origin: false,
            links: None,
            source: None,
            part_of: None,
            usual: None,
            revision: None,
        },
    };
    // Approved as the shelf above is.
    svrngs_node::node::approve(&mut shelf);
    lend::declare(dir.path(), &shelf, None).unwrap();
    let args =
        json!({ "engine": engine.as_str(), "site": harness::site(), "policy": "production" });
    let (seen, origin) = phone_joining(args, &token).await;
    let addr = sam.endpoint().addr();
    let home = addr.relay_urls().next().map(|r| r.to_string());
    sam.endpoint().close().await;
    (seen, origin, home)
}

in_webkit!(
    /// Under the published policy a browser joins via the public fallback, never the group's HTTP relay, which
    /// `connect-src` refuses (relay-fallback).
    a_browser_under_the_published_policy_joins_through_the_public_fallback
);
async fn a_browser_under_the_published_policy_joins_through_the_public_fallback(
    engine: harness::Engine,
) {
    use svrngs_core::relay::Url;
    let (own, public) = (harness::relay().await, harness::relay().await);
    let own_url: Url = harness::relay_url(&own).parse().unwrap();
    let public_https = format!("https://{}/", harness::relay_at(&public));
    let (seen, origin, _) = phone_joins_through(
        engine,
        own_url.clone(),
        &harness::relay_url(&public),
        vec![own_url.clone(), public_https.parse().unwrap()],
    )
    .await;
    let port = origin
        .trim_end_matches('/')
        .rsplit(':')
        .next()
        .unwrap()
        .to_string();
    eprintln!("published policy: {seen:#}");

    // In through B alone, and the lend opens at its own origin from A's side
    // of the group's record.
    let first = &seen["first"];
    assert!(in_house(first, "Pia"), "{seen:#}");
    assert_eq!(
        first["lent"],
        json!([format!("★ Field notes {SHELF}")]),
        "{seen:#}"
    );
    for again in ["again", "alone"] {
        assert!(in_house(&seen[again], "Pia"), "{again}:\n{seen:#}");
    }
    let shelf_label = svrngs_core::pass::Label::of(
        SigningKey::from_bytes(&[1; 32]).verifying_key().as_bytes(),
        "shelf",
    );
    assert_eq!(
        seen["opened"],
        json!({ "origin": format!("https://{shelf_label}.{}:{port}", harness::PAGE_HOST), "text": "hi" }),
        "{seen:#}"
    );

    // A was never tried: no request was blocked, and no line names it.
    let logs = seen["logs"].as_array().unwrap();
    let refused = |l: &Value| {
        let l = l.as_str().unwrap_or_default();
        [
            "Content Security Policy",
            "violates",
            "mixed content",
            "blocked",
        ]
        .iter()
        .any(|word| l.contains(word))
    };
    assert!(
        !logs.iter().any(refused),
        "a request was refused by the page's policy:\n{seen:#}"
    );
    let lines = seen["lines"].as_array().unwrap();
    let said: Vec<&str> = lines.iter().filter_map(Value::as_str).collect();
    assert!(
        !said.iter().any(|l| l.contains(&own_url.to_string())),
        "the HTTP relay was dialled:\n{seen:#}"
    );
    assert!(
        said.iter()
            .any(|l| l.contains("LAYER parse: ok — relay") && l.contains(&public_https)),
        "the fallback was bound:\n{seen:#}"
    );
}

in_webkit!(
    /// A relay that answers but can't reach the issuer does not win: the browser races both routes, in via B
    /// (relay-fallback). Plant: first route alone.
    a_route_that_answers_but_cannot_reach_the_issuer_does_not_win
);
async fn a_route_that_answers_but_cannot_reach_the_issuer_does_not_win(engine: harness::Engine) {
    use svrngs_core::relay::Url;
    let site = harness::site();
    let (dead, public) = (harness::relay().await, harness::relay().await);
    let dead_https = format!("https://{}/", harness::relay_at(&dead));
    let dead_own: Url = harness::relay_url(&dead).parse().unwrap();
    let public_https = format!("https://{}/", harness::relay_at(&public));
    let (_dir, sam, token) = sam_meeting_at(
        2,
        dead_own,
        &harness::relay_url(&public),
        vec![dead_https.parse().unwrap(), public_https.parse().unwrap()],
    )
    .await;
    let args = json!({ "engine": engine.as_str(), "site": site, "policy": "production" });
    let (seen, _) = phone_joining(args, &token).await;
    eprintln!("dead-end route: {seen:#}");
    assert!(in_house(&seen["first"], "Pia"), "{seen:#}");
    let said: Vec<&str> = seen["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(
        said.iter()
            .any(|l| l.contains("dialing") && l.contains(&dead_https)),
        "the dead-end route was not tried:\n{seen:#}"
    );
    assert!(
        said.iter()
            .any(|l| l.contains("QUIC connection established")),
        "{seen:#}"
    );
    sam.endpoint().close().await;
}

in_webkit!(
    /// A stalled eligible primary does not delay the fallback: both routes are dialled at once, B answers
    /// (relay-fallback). Plant: first route alone.
    a_stalled_eligible_primary_does_not_delay_the_fallback
);
async fn a_stalled_eligible_primary_does_not_delay_the_fallback(engine: harness::Engine) {
    use svrngs_core::relay::Url;
    let site = harness::site();
    let (own, public) = (harness::relay().await, harness::relay().await);
    let own_url: Url = harness::relay_url(&own).parse().unwrap();
    let stalled: Url = stalled().await.parse().unwrap();
    let public_https = format!("https://{}/", harness::relay_at(&public));
    let (_dir, sam, token) = sam_meeting_at(
        3,
        own_url,
        &harness::relay_url(&public),
        vec![stalled.clone(), public_https.parse().unwrap()],
    )
    .await;
    let args = json!({ "engine": engine.as_str(), "site": site, "policy": "production" });
    let (seen, _) = phone_joining(args, &token).await;
    eprintln!("stalled route: {seen:#}");
    assert!(in_house(&seen["first"], "Pia"), "{seen:#}");
    let lines = seen["lines"].as_array().unwrap();
    let said: Vec<&str> = lines.iter().filter_map(Value::as_str).collect();
    let at = |url: &str| {
        said.iter()
            .position(|l| l.contains("dialing") && l.contains(url))
    };
    let (stalled_at, public_at) = (at(stalled.as_str()), at(&public_https));
    let won_at = said
        .iter()
        .position(|l| l.contains("QUIC connection established"));
    assert!(
        matches!((stalled_at, public_at, won_at), (Some(s), Some(p), Some(w)) if s < w && p < w),
        "the fallback answered while the stalled route was still dialling:\n{seen:#}"
    );
    sam.endpoint().close().await;
}

in_webkit!(
    /// Every route down fails within `dial::LINK_WITHIN`, endpoint closed, in the page's accurate words
    /// (KEEP_GOING_AT_HOME 18). Plant: an unbounded wait.
    every_route_down_fails_bounded_and_closes_the_endpoint
);
async fn every_route_down_fails_bounded_and_closes_the_endpoint(engine: harness::Engine) {
    use svrngs_core::relay::Url;
    let site = harness::site();
    let (own, public) = (harness::relay().await, harness::relay().await);
    let own_url: Url = harness::relay_url(&own).parse().unwrap();
    let (down_a, down_b) = (stalled().await, stalled().await);
    let (_dir, sam, token) = sam_meeting_at(
        4,
        own_url,
        &harness::relay_url(&public),
        vec![down_a.parse().unwrap(), down_b.parse().unwrap()],
    )
    .await;
    let args =
        json!({ "engine": engine.as_str(), "site": site, "policy": "production", "fail": true });
    let (seen, _) = phone_joining(args, &token).await;
    eprintln!("all routes down: {seen:#}");
    assert_eq!(
        seen["first"]["status"],
        "Nothing on the way to your group answered, so no computer was asked. Check your connection and try again.",
        "the failure is the page's accurate words:\n{seen:#}"
    );
    let ms = seen["ms"]
        .as_u64()
        .expect("the browser half timed the failure");
    // Bounded is the page's words naming the bound; how soon is a reading only, since it includes page load and bind,
    // which the product doesn't bound.
    timing::timing(
        "all-routes-down-said",
        std::time::Duration::from_millis(ms),
        None,
    );
    let lines = seen["lines"].as_array().unwrap();
    assert!(
        lines
            .iter()
            .filter_map(Value::as_str)
            .any(|l| l.contains("LAYER relay-connect: REFUSED — no relay answered within")),
        "the refusal names the bound and the close:\n{seen:#}"
    );
    sam.endpoint().close().await;
}

in_webkit!(
    /// A group's own relay is the stock `iroh-relay` (operator, 2026-11-05): the computer homes there and a browser
    /// joins through it. Plant: empty allowlist.
    a_group_meets_at_a_stock_iroh_relay
);
async fn a_group_meets_at_a_stock_iroh_relay(engine: harness::Engine) {
    use svrngs_core::relay::Url;
    let (_stock, https, plain) = stock_relay("access = \"everyone\"").await;
    let dead = format!("http://127.0.0.1:{}/", free());
    let (plain, https) = (Url::parse(&plain).unwrap(), Url::parse(&https).unwrap());
    let (seen, _, home) = phone_joins_through(engine, plain.clone(), &dead, vec![https]).await;
    assert_eq!(home.as_deref(), Some(plain.as_str()), "{seen:#}");
    assert!(in_house(&seen["first"], "Pia"), "{seen:#}");
    assert_eq!(seen["opened"]["text"], "hi", "{seen:#}");
}

/// Whose `svrngs relay` a group meets at.
#[derive(Debug, Clone, Copy)]
enum Relayed {
    /// The last release's (iroh-relay 1.4.2), its test binary from scenes/last-release.sh.
    Last,
    /// This build's (iroh-relay 1.6.0), [`svrngs::relay::spawn`] in this test.
    This,
}

/// The last release's svrngs test binary, made once a checkout by scenes/last-release.sh as the upgrade gate makes it.
fn last_release() -> std::path::PathBuf {
    let made = std::process::Command::new("sh")
        .arg("crates/svrngs/tests/scenes/last-release.sh")
        .arg("last")
        .current_dir(harness::repo())
        .output()
        .expect("sh runs");
    let said = String::from_utf8_lossy(&made.stdout);
    let why = String::from_utf8_lossy(&made.stderr);
    assert!(
        made.status.success(),
        "the last release's svrngs was not made: {said}{why}"
    );
    said.lines()
        .last()
        .expect("last-release.sh prints the binary")
        .into()
}

/// A phone joins Sam's house at `relayed`'s `svrngs relay --open` alone: Sam plainly, the page by the harness's TLS front.
async fn a_phone_joins_at_a_svrngs_relay_of(engine: harness::Engine, relayed: Relayed) {
    use svrngs_core::relay::Url;
    let dir = tempfile::tempdir().unwrap();
    let (_last, _this, plain) = match relayed {
        Relayed::Last => {
            let (child, url) = as_main::relaying(&last_release(), dir.path(), "127.0.0.1:0").await;
            (Some(child), None, url)
        }
        Relayed::This => {
            let at = svrngs::relay::At::Here("127.0.0.1:0".parse().unwrap());
            let asked = svrngs::relay::Relay { at, open: true };
            let server = svrngs::relay::spawn(&asked, dir.path()).await.unwrap();
            let url = format!("http://{}/", server.http_addr().unwrap());
            (None, Some(server), url)
        }
    };
    let inner = plain.trim_start_matches("http://").trim_end_matches('/');
    let https = format!("https://{}/", harness::front(inner.parse().unwrap()).await);
    let dead = format!("http://127.0.0.1:{}/", free());
    let (plain, https) = (Url::parse(&plain).unwrap(), Url::parse(&https).unwrap());
    let (seen, _, home) = phone_joins_through(engine, plain.clone(), &dead, vec![https]).await;
    assert_eq!(
        home.as_deref(),
        Some(plain.as_str()),
        "{relayed:?}: {seen:#}"
    );
    assert!(in_house(&seen["first"], "Pia"), "{relayed:?}: {seen:#}");
    assert_eq!(seen["opened"]["text"], "hi", "{relayed:?}: {seen:#}");
}

in_webkit!(
    /// The page joins a this-build computer at the last release's `svrngs relay`, not yet updated. Plant: the link at
    /// a dead relay.
    a_phone_joins_at_the_last_release_s_relay
);
async fn a_phone_joins_at_the_last_release_s_relay(engine: harness::Engine) {
    a_phone_joins_at_a_svrngs_relay_of(engine, Relayed::Last).await;
}

in_webkit!(
    /// As `a_phone_joins_at_the_last_release_s_relay`, at this build's `svrngs relay`.
    a_phone_joins_at_this_build_s_relay
);
async fn a_phone_joins_at_this_build_s_relay(engine: harness::Engine) {
    a_phone_joins_at_a_svrngs_relay_of(engine, Relayed::This).await;
}

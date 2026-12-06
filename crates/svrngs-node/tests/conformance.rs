//! The conformance canary (DESIGN §5, "The canaries"; the u5-2 row): the
//! web carried whole to whoever opens a lend, every way a group opens one.
//! Sam's computer founds the group, and Bo's and Alex's are in it; Sam and
//! Bo each lend the canary (`apps/web-conformance`), each with a secret of
//! its own. Alex opens both: from Alex's computer, each at its origin on
//! Alex's loopback; and from a phone holding Alex's key in the group, each
//! at an address of its own under the page's host (the wildcard) —
//! Chromium, and WebKit as an iPhone (`web/tests/conformance.mjs`). Each
//! route's verdict is printed per way and kept in `target/conformance/` for
//! `scripts/check.sh`, and every route passes. The seeks back to back, the
//! one route that plays (the canary's audio), run apart, in the playback
//! step (`seeks_back_to_back`; scripts/check.sh `playback`; demo/runs/
//! flakes/2026-11-12): WebKit's are a rate, not a gate (`a_rate`), kept
//! beside the same seeks straight at a canary and counted by
//! scripts/check.sh; Chromium's fail when the last seek never played again
//! within the hang guard, how long it took a `TIMING` reading against
//! Demo A's 5 s (`verdict`). Neither lend's cookie reaches the
//! other's requests; Bo's door names Alex's key; no byte Alex receives
//! holds either secret; a lent page finds no group whose key it could
//! unseal; and on a computer a lent page's post to the record API writes
//! nothing. Everything runs on this computer: iroh's relay on 127.0.0.1,
//! three nodes on it, the canaries and the page.

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]
#[path = "browser/harness.rs"]
#[macro_use]
#[allow(unused_macros, dead_code)]
mod harness;
// The host's load, kept beside WebKit's seeks (`rate`), the browser tests' too.
#[path = "browser/load.rs"]
#[allow(dead_code)]
mod load;
#[path = "common/timing.rs"]
mod timing;
// A claim not judged: harness.rs's, which includes it.
use harness::unjudged;

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use svrngs_node::iroh::Net as _;

use harness::{browsers, relay, relay_url, repo, site, Engine};
use iroh_relay::server::Server;
use serde_json::{json, Value};
use svrngs_core::link::Token;
use svrngs_core::pass::Label;
use svrngs_node::iroh::RelayConfig;
use svrngs_node::lend::{self, LendName};
use svrngs_node::node::Node;
use svrngs_node::{actor_of, declared, Person, Roster, SigningKey};
use tokio::io::AsyncBufReadExt;

const NS: &str = "house";
const SAMS: &str = "Bearer sams-secret-41";
const BOS: &str = "Bearer bos-secret-42";
/// The keys: Sam's, Bo's and Alex's computers, and Alex's phone.
const SAM: u8 = 1;
const BO: u8 = 2;
const ALEX: u8 = 3;
const PHONE: u8 = 7;
const MARK: &str = "written-from-a-lent-page";

fn signing(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

fn no_seed(_: &Path) -> Result<Option<String>, String> {
    Ok(None)
}

async fn start(dir: &Path, relay: &Server, me: u8) -> Node {
    let node = Node::start(
        dir.to_path_buf(),
        signing(me),
        &RelayConfig {
            relay_urls: vec![relay_url(relay)],
            n0_services: false,
            loopback_only: true,
        },
        no_seed,
        "127.0.0.1:0".parse().unwrap(),
    )
    .await
    .expect("a node starts");
    let seed = Roster::new(
        [(Person::parse("sam").unwrap(), vec![actor_of(&signing(SAM))])]
            .into_iter()
            .collect(),
    );
    node.rail().set_seed(NS, &seed).unwrap();
    tokio::time::timeout(timing::HANG_GUARD, node.endpoint().online())
        .await
        .expect("the node reaches the relay on 127.0.0.1");
    node
}

/// A program of the canary's on this computer, and the port it listens on.
struct Canary {
    _child: tokio::process::Child,
    port: u16,
}

/// `apps/web-conformance/<program>` run with `args`, once it prints its port.
async fn canary(program: &str, args: &[&str]) -> Canary {
    let mut child = tokio::process::Command::new("node")
        .arg(repo().join("apps/web-conformance").join(program))
        .args(args)
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .expect("node runs the canary: Node 24 or later");
    let mut lines = tokio::io::BufReader::new(child.stdout.take().unwrap()).lines();
    let first = lines
        .next_line()
        .await
        .unwrap()
        .expect("it prints its port");
    let port = serde_json::from_str::<Value>(&first).unwrap()["port"]
        .as_u64()
        .unwrap() as u16;
    Canary {
        _child: child,
        port,
    }
}

/// What a canary was asked, read from it directly.
async fn seen(c: &Canary) -> Vec<Value> {
    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    http.get(format!("http://127.0.0.1:{}/seen", c.port))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap()
}

/// Sam's group: Bo's and Alex's computers and Alex's phone let in; each
/// computer holding Sam's record and knowing where the others listen; Sam
/// and Bo each lending the canary as `app`, each with its secret.
struct Group {
    sam: Node,
    bo: Node,
    alex: Node,
    canaries: (Canary, Canary),
    /// Held so the nodes' data dirs outlive the group, never read.
    _dirs: Vec<tempfile::TempDir>,
}

async fn group(relay: &Server) -> Group {
    let dirs: Vec<_> = (0..3).map(|_| tempfile::tempdir().unwrap()).collect();
    let sam = start(dirs[0].path(), relay, SAM).await;
    for (person, key) in [("bo", BO), ("alex", ALEX), ("alex", PHONE)] {
        svrngs_core::tests_support::let_in_by(NS, &signing(key), person, |act| {
            let act = svrngs_core::tests_support::Fixture { act };
            sam.rail().commit(NS, &act).unwrap().unwrap().lines()[0]
                .id
                .clone()
        });
    }
    let bo = start(dirs[1].path(), relay, BO).await;
    let alex = start(dirs[2].path(), relay, ALEX).await;
    let addrs = |n: &Node| n.endpoint().addr().ip_addrs().copied().collect::<Vec<_>>();
    for (node, name) in [(&bo, "bo"), (&alex, "alex")] {
        let synced = node.host().sync_with(NS, &sam.endpoint().addr()).await;
        assert!(
            synced.stop.is_none(),
            "{name} syncs Sam's record: {synced:?}"
        );
    }
    for (a, b) in [
        (&sam, &bo),
        (&sam, &alex),
        (&alex, &bo),
        (&bo, &alex),
        (&alex, &sam),
        (&bo, &sam),
    ] {
        a.transport().add_known_peer(b.endpoint().id(), addrs(b));
    }
    let canaries = (
        canary("serve.mjs", &["sam"]).await,
        canary("serve.mjs", &["bo"]).await,
    );
    for (dir, port, secret) in [
        (&dirs[0], canaries.0.port, SAMS),
        (&dirs[1], canaries.1.port, BOS),
    ] {
        let at = lend::lends_dir(dir.path());
        std::fs::create_dir_all(&at).unwrap();
        let body = json!({ "port": port, "kind": "app", "limit": 3, "groups": [NS] });
        std::fs::write(at.join("app.json"), svrngs_node::node::approving(&body)).unwrap();
        let secrets = lend::secret_dir(dir.path(), &LendName::parse("app").unwrap());
        declared::write_declared_in(&secrets, "authorization", secret).unwrap();
    }
    Group {
        sam,
        bo,
        alex,
        canaries,
        _dirs: dirs,
    }
}

/// How a group opens its lends (DESIGN §7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Computer,
    Wildcard,
}

impl Way {
    fn as_str(self) -> &'static str {
        match self {
            Way::Computer => "computer",
            Way::Wildcard => "wildcard",
        }
    }
}

/// The canary's routes, as the row names them, each with its check: all
/// but the one that plays, `SEEKS`, the playback step's. `realm`,
/// `restarted` and `cold` are the driver's, not the canary's: the policy
/// svrngs serves its own worker with, at the lend's origin, sent with a
/// worker that asks whether `eval` runs under it (web/tests/conformance.mjs
/// `realm`); the app's worker answering again once svrngs's worker was
/// stopped and started (`restarted`, Chromium's alone); and a navigation
/// with no page of the lend's open, which the lend answers, not the app's
/// worker, whose realm closed with its page.
const ROUTES: [(&str, &str); 15] = [
    ("/-absolute paths", "root"),
    ("WebSocket echo, OPEN read", "websocket"),
    ("64 MiB read by Range", "range"),
    ("64 MiB uploaded, its length told", "upload"),
    ("its own service worker", "worker"),
    ("its worker's answer, a piece at a time", "pieces"),
    ("its worker answers no page or worker", "documents"),
    ("its worker, after svrngs's restarts", "restarted"),
    ("svrngs's worker refuses eval", "realm"),
    ("a cold navigation, the lend's", "cold"),
    ("SharedArrayBuffer under COOP/COEP", "isolated"),
    ("Host check, absolute redirect", "host"),
    ("cookie sign-in, read unreloaded", "signin"),
    ("post, Origin checked", "guarded"),
    ("local storage", "storage"),
];

/// The canary's seeks back to back (u5-11): its audio played and sought 20
/// times, the last playing again (apps/web-conformance checks.js `seeks`),
/// how long it took a reading against [`SEEK_LINE`]. The one route that
/// needs the browser to decode, so the playback step's alone
/// (`seeks_back_to_back`).
const SEEKS: [(&str, &str); 1] = [("seeks back to back", "seeks")];

/// Demo A's seek bar, the line the last seek's time is read against: a
/// person scrubbing waits about this long for it to play again.
const SEEK_LINE: Duration = Duration::from_secs(5);

/// WebKit's seeks back to back are a rate, not a gate (u5-11; operator,
/// 2026-10-06): through a lend it takes a closed range's parts in serial
/// 64 KiB reads, a round trip each, and its last seek missed 5 s in 1 of 8
/// tries, where straight at the canary over the same link it missed in
/// none (demo/runs/u5/2026-10-06-seek-stall/README.md). Its verdict is
/// printed `, a rate` and never fails the test; `rate` keeps it.
fn a_rate(engine: Engine, check: &str) -> bool {
    matches!(engine, Engine::Webkit) && check == "seeks"
}

/// One route's verdict, from whether it held and the engine: `passed` or
/// `failed`, a rate's with `, a rate` after it. No load judges it: a
/// check's waits are hang guards, its times readings (checks.js).
fn verdict(engine: Engine, check: &str, ok: bool) -> String {
    // WebKit's service worker is not stopped on ask from here (DevTools is
    // Chromium's; ralph/REVIEW_FINDINGS.md #46), never a pass.
    if matches!(engine, Engine::Webkit) && check == "restarted" {
        return "could-not-judge, WebKit stops no worker on ask".to_string();
    }
    let held = if ok { "passed" } else { "failed" };
    if a_rate(engine, check) {
        return format!("{held}, a rate");
    }
    held.to_string()
}

/// One verdict's line in `target/conformance/`, in the columns
/// scripts/check.sh's `cut -c1-10,25-` reads: the way, then the route and
/// its verdict, the engine and person between them cut.
fn verdict_line(way: Way, engine: Engine, who: &str, route: &str, verdict: &str) -> String {
    format!(
        "{:<9} {:<8} {who:<4} {route:<34} {verdict}",
        way.as_str(),
        engine.as_str()
    )
}

/// Each of `routes`' verdict for one lend (`verdict`).
fn verdicts(
    routes: &[(&'static str, &'static str)],
    engine: Engine,
    lend: &Value,
    other: &Value,
) -> Vec<(&'static str, String, String)> {
    routes
        .iter()
        .map(|(route, check)| {
            let mut ok = lend[check]["ok"].as_bool() == Some(true);
            let mut saw = lend[check]["saw"].to_string();
            match *check {
                // The cookie sign-in: set and sent, then read by the page.
                "signin" => {
                    ok &= lend["cookie"]["ok"].as_bool() == Some(true);
                    saw = format!("{saw}; the page reads {}", lend["cookie"]["saw"]);
                }
                // Local storage reads back, and holds nothing of another lend's.
                "storage" => {
                    let before = lend["stored"]["saw"].as_str().unwrap_or("");
                    let theirs = other["stored"]["saw"].as_str().unwrap_or("");
                    ok &= before.is_empty() && theirs.is_empty();
                    saw = format!(
                        "{saw}; before it wrote, {before:?}; before the other wrote, {theirs:?}"
                    );
                }
                _ => {}
            }
            (*route, verdict(engine, check, ok), saw)
        })
        .collect()
}

/// The seeks' verdicts (chk-1, then the operator's ruling of 2026-11-30:
/// no test fails on a time load can move): a miss, the last seek never
/// playing again, fails in Chromium and is a rate's in WebKit; a seek that
/// played again passes in each, however long it took.
mod seeks_verdict {
    use super::*;

    #[test]
    fn a_miss_failed() {
        assert_eq!(verdict(Engine::Chromium, "seeks", false), "failed");
        assert_eq!(verdict(Engine::Chromium, "upload", false), "failed");
        assert_eq!(verdict(Engine::Webkit, "seeks", false), "failed, a rate");
    }

    #[test]
    fn a_pass_passed() {
        assert_eq!(verdict(Engine::Chromium, "seeks", true), "passed");
        assert_eq!(verdict(Engine::Webkit, "seeks", true), "passed, a rate");
    }
}

/// The relay as a phone away from home reaches it (u5-11): every byte each
/// way held `DELAY`, and what the lender sends the phone, which crosses the
/// lender's home uplink, paced to `RATE` bytes a second with at most
/// `QUEUE` bytes, a second's, held at once, as a home router's buffer
/// holds them: this host's uplink answered in 959 ms under load
/// (demo/runs/a/2026-10-05/data/upload.txt). Demo
/// A's phones met a 50 Mbit/s uplink shared by three streams, each told a
/// third, 16,666,666 bit/s, and a relayed round trip of 166 ms to 2 s
/// (demo/runs/a/2026-10-05/README.md, "Each stream's share"); here one
/// phone gets that third, with a 300 ms round trip. Answers the address to
/// give the phone.
const RATE: u64 = 16_666_666 / 8;
const DELAY: Duration = Duration::from_millis(150);
const QUEUE: u32 = RATE as u32;

async fn uplink(relay: &str) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let to: std::net::SocketAddr = relay
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .parse()
        .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = listener.local_addr().unwrap();
    // One direction: each read held DELAY, then written at `rate`.
    async fn paced(
        mut from: tokio::net::tcp::OwnedReadHalf,
        mut to: tokio::net::tcp::OwnedWriteHalf,
        rate: u64,
    ) {
        let held = std::sync::Arc::new(tokio::sync::Semaphore::new(QUEUE as usize));
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(async move {
            let mut buf = vec![0; 16 * 1024];
            while let Ok(n) = from.read(&mut buf).await {
                let Ok(room) = held.clone().acquire_many_owned(n as u32).await else {
                    break;
                };
                let due = tokio::time::Instant::now() + DELAY;
                if n == 0 || tx.send((due, buf[..n].to_vec(), room)).is_err() {
                    break;
                }
            }
        });
        while let Some((due, bytes, room)) = rx.recv().await {
            tokio::time::sleep_until(due).await;
            if to.write_all(&bytes).await.is_err() {
                break;
            }
            tokio::time::sleep(Duration::from_micros(bytes.len() as u64 * 1_000_000 / rate)).await;
            drop(room);
        }
        let _ = to.shutdown().await;
    }
    tokio::spawn(async move {
        while let Ok((phone, _)) = listener.accept().await {
            let Ok(relay) = tokio::net::TcpStream::connect(to).await else {
                continue;
            };
            let ((pr, pw), (rr, rw)) = (phone.into_split(), relay.into_split());
            // The phone's sending crosses the lender's downlink, unpaced here.
            tokio::spawn(paced(pr, rw, u64::MAX / 1_000_000));
            tokio::spawn(paced(rr, pw, RATE));
        }
    });
    format!("http://{at}/")
}

/// WebKit's seeks back to back (`a_rate`), beside the same seeks straight
/// at a canary over the same link (`web/tests/control.mjs`), a try for
/// each lend, with the host's load from `began` to now: printed, kept in
/// `target/playback/seeks-<way>.tsv` for this run and added to
/// `target/seeks-webkit.log`, every run's on this host, which
/// scripts/check.sh counts. The control must run; its seeks, and the
/// lend's, never fail the test.
async fn rate(way: Way, ran: &Value, began: &str) {
    let out = tokio::process::Command::new("node")
        .arg(repo().join("web/tests/control.mjs"))
        .args(["webkit", "2"])
        .env("SVRNGS_BROWSERS", browsers())
        .output()
        .await
        .expect("node runs the control");
    assert!(
        out.status.success(),
        "the seeks straight at the canary did not run ({}):\n{}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let straight: Value = serde_json::from_str(stdout.lines().last().expect("it printed")).unwrap();
    let judged = |s: &Value| {
        let again = s["again"]
            .as_u64()
            .map_or("none".to_string(), |ms| ms.to_string());
        let ok = if s["ok"] == json!(true) {
            "passed"
        } else {
            "failed"
        };
        format!("{again}\t{ok}")
    };
    let ended = load::load().await;
    let mut lines = String::new();
    for (i, who) in ["sam", "bo"].into_iter().enumerate() {
        lines.push_str(&format!(
            "{}\t{who}\tthrough its lend\t{}\tstraight at the canary\t{}\t{began}\t{ended}\n",
            way.as_str(),
            judged(&ran["lends"][who]["seeks"]),
            judged(&straight[i]),
        ));
    }
    print!("{lines}");
    let kept = repo().join("target");
    std::fs::write(
        kept.join(format!("playback/seeks-{}.tsv", way.as_str())),
        &lines,
    )
    .unwrap();
    use std::io::Write;
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(kept.join("seeks-webkit.log"))
        .and_then(|mut f| f.write_all(lines.as_bytes()))
        .unwrap();
}

fn label(n: &Node) -> String {
    Label::of(n.endpoint().id().as_bytes(), "app").to_string()
}

/// What the browser half (`web/tests/conformance.mjs`) takes to open `g`'s
/// lends `way` in `engine`, the phone's link through `relay`.
async fn browser_args(way: Way, engine: Engine, g: &Group, relay: &Server) -> Value {
    let api = g.alex.api_addr();
    let lends = json!([
        { "who": "sam", "button": "sam’s app", "label": label(&g.sam),
          "origin": format!("http://{}.localhost:{}/", label(&g.sam), api.port()) },
        { "who": "bo", "button": "bo’s app", "label": label(&g.bo),
          "origin": format!("http://{}.localhost:{}/", label(&g.bo), api.port()) },
    ]);
    let token = Token {
        issuer: signing(SAM).verifying_key(),
        secret: [0; 16],
        relays: vec![uplink(&relay_url(relay)).await.parse().unwrap()],
    }
    .encode();
    let append = json!({ "op": "record", "payload": { "mark": MARK } }).to_string();
    let mut args = json!({
        "engine": engine.as_str(), "mode": way.as_str(), "site": site(), "lends": lends,
        "key": hex::encode(signing(PHONE).to_bytes()), "token": token, "secrets": [SAMS, BOS],
    });
    if way == Way::Computer {
        args["api"] = json!(format!("http://{api}"));
        args["append"] = json!(append);
    }
    args
}

/// What svrngs opens in the browser half on a computer (web/tests/page.mjs
/// `opened`): Alex's home page and each lend's origin, as Alex's browser
/// holds them once svrngs opened them (give-session); a phone's, none.
fn opens(way: Way, g: &Group) -> Value {
    let names = json!(["svrngs", label(&g.sam), label(&g.bo)]);
    let (port, token) = (g.alex.api_addr().port(), g.alex.token());
    match way {
        Way::Computer => json!([{ "port": port, "token": token.trim(), "names": names }]),
        Way::Wildcard => json!([]),
    }
}

/// The browser half run with `args`, opened as `opens` says: what it saw,
/// its one JSON line.
async fn browse(args: &Value, opens: &Value) -> Value {
    browsed(args, opens)
        .await
        .unwrap_or_else(|why| panic!("the browser half failed {why}"))
}

/// [`browse`], or why the browser half failed: its exit and its stderr,
/// which names the request that failed (web/tests/conformance.mjs `sent`).
async fn browsed(args: &Value, opens: &Value) -> Result<Value, String> {
    let out = tokio::process::Command::new("node")
        .arg(repo().join("web/tests/conformance.mjs"))
        .arg(args.to_string())
        .env("SVRNGS_BROWSERS", browsers())
        .env("SVRNGS_OPENS", opens.to_string())
        .output()
        .await
        .expect("node runs: the browser tests need Node 24 or later");
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("({}):\n{stderr}", out.status));
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    Ok(serde_json::from_str(stdout.lines().last().expect("it printed")).unwrap())
}

/// One browser run at a time, of every engine, through all of this
/// binary's tests: each run moves 64 MiB bodies, and cargo runs its tests
/// side by side. With WebKit's runs alone held one at a time (a whole
/// check of 2026-11-30, when two at once put the Mac under memory pressure
/// and WebKit ended their workers), Chromium's two still ran beside a
/// WebKit run, and a whole check of 2026-12-05 had WebKit's uploads fail
/// inside a memory-pressure warning of its own log (17:56:03 to 17:57:11).
/// Taken before a WebKit run's log is started, so that log is its run's
/// alone.
static ONE_BROWSER: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// [`ONE_BROWSER`], held for as long as a run holds what this answers.
async fn alone() -> tokio::sync::MutexGuard<'static, ()> {
    ONE_BROWSER.lock().await
}

mod one_browser_run {
    use super::*;

    /// The run of any engine holds it, Chromium's as WebKit's.
    #[tokio::test]
    async fn a_chromium_run_holds_the_lock_a_webkit_run_waits_on() {
        let _held = alone().await;
        assert!(
            ONE_BROWSER.try_lock().is_err(),
            "a Chromium run holds no lock, so a WebKit run moves its 64 MiB beside it"
        );
    }
}

/// The line in `log`, WebKit's own (macOS `log stream` of its subsystem),
/// that says Playwright's WebKit ended a page or worker process for memory
/// pressure: `Suspended WebProcess is exiting due to memory pressure`, from
/// a `WebContent.Development` process, Playwright's build, never Safari's
/// or another app's on this Mac. A worker ended so ends the request it was
/// answering (`ServiceWorkerFetchTask::contextClosed`) and WebKit sends it
/// to the network: a run with this line could not judge the lend; one
/// without it failed.
fn ended_for_memory(log: &str) -> Option<&str> {
    log.lines().find(|l| {
        l.contains("com.apple.WebKit.WebContent.Development")
            && l.contains("exiting due to memory pressure")
    })
}

/// WebKit's lines in `log` that say what it did with its workers, its
/// loads and its memory, to print beside a failure, matched in any case:
/// WebKit spells one word two ways (`ServiceWorkerFetchTask::didNotHandle`,
/// `WebSWServerConnection::startFetch: DidNotHandle because …`, which
/// says why a navigation went past its worker). `didfail` is a load's
/// error domain and code (`ServiceWorkerFetchTask::didFail`,
/// `NetworkResourceLoader::didFailLoading`). Not every `startFetch:`: it
/// is said for each fetch a worker starts, and would push these out of
/// the last 40.
fn webkit_said(log: &str) -> String {
    let said = [
        "memory pressure",
        "contextclosed",
        "didnothandle",
        "cannothandle",
        "didfail",
        "timeouttimerfired",
    ];
    let lines: Vec<&str> = (log.lines())
        .filter(|l| said.iter().any(|s| l.to_lowercase().contains(s)))
        .collect();
    lines[lines.len().saturating_sub(40)..].join("\n")
}

/// A WebKit run's log of WebKit's own lines, `log stream` of its subsystem
/// into `at`, for as long as the stream is held, with the markers
/// [`caught_up`] asks for.
fn webkit_log(at: &Path) -> Option<tokio::process::Child> {
    tokio::process::Command::new("/usr/bin/log")
        .args(["stream", "--style", "compact", "--predicate"])
        .arg(format!(
            "subsystem == \"com.apple.WebKit\" OR eventMessage CONTAINS \"{CAUGHT_UP}\""
        ))
        .stdout(std::fs::File::create(at).unwrap())
        .kill_on_drop(true)
        .spawn()
        .ok()
}

/// Of a lend's requests (web/tests/conformance.mjs `sent`), those its
/// worker did not answer, and those that failed, with the browser's words
/// for why (Playwright's `failure().errorText`).
fn missed(requests: &Value) -> Vec<Value> {
    let requests = requests.as_array().into_iter().flatten();
    let missed = |r: &str| r.ends_with("not by the worker") || r.contains(" failed: ");
    requests
        .filter(|r| missed(r.as_str().unwrap_or("")))
        .cloned()
        .collect()
}

/// A failed run's evidence, kept where no later run writes: WebKit's log,
/// what the browser half saw and the nodes' traces so far, copied into
/// `target/conformance-failed/<unix seconds>-<way>-<engine>/`, which
/// scripts/check.sh never empties, as it empties `target/conformance/`
/// each check and the next run writes both over. Answers where.
fn kept_aside(way: Way, engine: Engine) -> std::path::PathBuf {
    let (way, engine) = (way.as_str(), engine.as_str());
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let secs = now.map_or(0, |d| d.as_secs());
    let aside = repo().join(format!("target/conformance-failed/{secs}-{way}-{engine}"));
    std::fs::create_dir_all(&aside).unwrap();
    let kept = repo().join("target/conformance");
    let trace = harness::trace_log();
    for from in [
        kept.join(format!("{way}-webkit.log")),
        kept.join(format!("{way}-{engine}.json")),
        trace.clone(),
    ] {
        // One not written this run (Chromium keeps no WebKit log) is absent.
        let _ = std::fs::copy(&from, aside.join(from.file_name().unwrap()));
    }
    aside
}

mod kept_beside_a_failure {
    use super::*;
    /// Lines as WebKit's `log stream` prints them, in the shape this
    /// Playwright WebKit (webkit-2272) logs each: what a failed load, a
    /// fetch its worker never answered, and a navigation sent past its
    /// worker say.
    const DID_FAIL: &str = "2026-12-05 17:56:12.101 E  com.apple.WebKit.Networking.Development[62940:5930a1] [com.apple.WebKit:ServiceWorker] 0x10b434150 - [fetchIdentifier=31] ServiceWorkerFetchTask::didFail: (error.domain=NSURLErrorDomain, error.code=-1005)";
    const LOAD_FAILED: &str = "2026-12-05 17:56:12.102 E  com.apple.WebKit.Networking.Development[62940:5930a1] [com.apple.WebKit:Network] 0x10b4c2000 - [pageProxyID=7, webPageID=8, frameID=9, resourceID=40, isMainResource=0, destination=0, isSynchronous=0] NetworkResourceLoader::didFailLoading: (wasServiceWorkerLoad=1, isTimeout=0, isCancellation=0, isAccessControl=0, errorCode=-1005)";
    const BYPASSED: &str = "2026-12-05 17:56:14.390 E  com.apple.WebKit.Networking.Development[62940:5930a1] [com.apple.WebKit:ServiceWorker] 0x10b4d0000 - WebSWServerConnection::startFetch: DidNotHandle because worker 7 has some timeouts";
    const TIMED_OUT: &str = "2026-12-05 17:56:14.391 E  com.apple.WebKit.Networking.Development[62940:5930a1] [com.apple.WebKit:ServiceWorker] 0x10b434150 - [fetchIdentifier=32] ServiceWorkerFetchTask::timeoutTimerFired: (hasServiceWorkerConnection=1)";

    #[test]
    fn webkit_s_word_on_a_failed_load_is_printed() {
        for line in [DID_FAIL, LOAD_FAILED, BYPASSED, TIMED_OUT] {
            assert!(webkit_said(line).contains(line), "dropped: {line}");
        }
    }

    #[test]
    fn a_request_that_failed_is_shown_beside_those_no_worker_answered() {
        let failed =
            "2026-12-06T01:56:11.900Z POST http://x.localhost:1/upload failed: Load failed";
        let unproved =
            "2026-12-06T01:56:14.401Z POST http://x.localhost:1/guarded 401 not by the worker";
        let answered =
            "2026-12-06T01:56:11.800Z GET http://x.localhost:1/big.bin 206 by the worker";
        let shown = missed(&json!([answered, failed, unproved]));
        assert_eq!(shown, vec![json!(failed), json!(unproved)]);
    }
}

/// What a run's WebKit log is asked to show once it has caught up
/// ([`caught_up`]): `log stream` takes it with WebKit's lines
/// ([`webkit_log`]).
const CAUGHT_UP: &str = "svrngs-conformance-caught-up";

/// WebKit's log at `at` once it holds every line logged before now: a
/// marker of its own is logged by `mark` (`/usr/bin/logger`), and the log
/// read until the marker is in it, as `log stream` writes each line in the
/// order it was logged. Not after a set time: a loaded host writes late,
/// and a WebKit line read too early turns a could-not-judge into a
/// failure. Bounded by the hang guard, past which why is answered.
fn caught_up(at: &Path, mark: impl FnOnce(&str)) -> Result<String, String> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let marker = format!("{CAUGHT_UP}-{}", now.map_or(0, |d| d.as_nanos()));
    mark(&marker);
    // `log stream`'s first line names its predicate, the marker's words in it.
    let marked = |log: &str| {
        log.lines()
            .any(|l| l.contains(&marker) && !l.starts_with("Filtering"))
    };
    let by = std::time::Instant::now() + timing::HANG_GUARD;
    loop {
        let log = std::fs::read_to_string(at).unwrap_or_default();
        if marked(&log) {
            return Ok(log);
        }
        if std::time::Instant::now() > by {
            return Err(format!(
                "WebKit's log at {} never showed its marker {marker} within the hang guard",
                at.display()
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// `marker` logged where `log stream` reads it.
fn logged_mark(marker: &str) {
    let said = std::process::Command::new("/usr/bin/logger")
        .arg(marker)
        .status();
    if !said.as_ref().is_ok_and(|s| s.success()) {
        eprintln!("logger did not log {marker}: {said:?}");
    }
}

mod caught_up {
    use super::*;

    /// A stream that writes WebKit's line late, as `log stream` does on a
    /// loaded host: 1.5 s after the run ends, then the marker it was asked
    /// for, if any was.
    #[test]
    fn a_line_written_late_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let at = dir.path().join("webkit.log");
        std::fs::write(&at, "Filtering the log data using ...\n").unwrap();
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        let file = at.clone();
        let late = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            let marked = rx.try_recv().map(|m| format!("{m}\n")).unwrap_or_default();
            let mut log = std::fs::read_to_string(&file).unwrap();
            log.push_str(&format!("{}\n{marked}", ended_for_memory::ENDED));
            std::fs::write(&file, log).unwrap();
        });
        let log = caught_up(&at, |mark| tx.send(mark.to_string()).unwrap()).unwrap();
        late.join().unwrap();
        assert_eq!(ended_for_memory(&log), Some(ended_for_memory::ENDED));
    }
}

mod ended_for_memory {
    use super::*;
    /// Lines of the run of 2026-11-30 01:15Z, as `log stream` printed them.
    pub(super) const ENDED: &str = "2026-11-30 17:15:31.562 Df com.apple.WebKit.WebContent.Development[40534:44f5e26] [com.apple.WebKit:Process] 0x10c058100 - [sessionID=9223372036854775811] WebProcess::initializeWebProcess: Suspended WebProcess is exiting due to memory pressure";
    const CLOSED: &str = "2026-11-30 17:15:31.562 Df com.apple.WebKit.Networking.Development[40506:44f5cd1] [com.apple.WebKit:ServiceWorker] 0x10b434150 - [fetchIdentifier=549] ServiceWorkerFetchTask::contextClosed: (m_isDone=0, m_wasHandled=0)";
    const WARNED: &str = "2026-11-30 17:15:33.081 Df Messages[1275:297b] [com.apple.WebKit:MemoryPressure] Received memory pressure event: 2, system vm pressure critical: 0";

    #[test]
    fn a_worker_ended_for_memory_is_the_line_that_says_so() {
        let log = [WARNED, ENDED, CLOSED].join("\n");
        assert_eq!(ended_for_memory(&log), Some(ENDED));
    }

    #[test]
    fn a_request_closed_with_no_process_ended_for_memory_is_no_evidence() {
        assert_eq!(ended_for_memory(&[WARNED, CLOSED].join("\n")), None);
        let safari = ENDED.replace("WebContent.Development", "WebContent");
        assert_eq!(ended_for_memory(&safari), None);
    }
}

async fn conformance(way: Way, engine: Engine) {
    // Every door's `carriage` lines (u5-11) are kept with the relay's, in
    // `target/traces/conformance-<step>.log`, by the harness's `relay()`:
    // one subscriber a binary, so this binary sets none of its own.
    let webkit = matches!(engine, Engine::Webkit);
    let _alone = alone().await;
    let kept = repo().join("target/conformance");
    std::fs::create_dir_all(&kept).unwrap();
    let logged = kept.join(format!("{}-webkit.log", way.as_str()));
    let _stream = webkit.then(|| webkit_log(&logged)).flatten();
    let began = load::load().await;
    let relay = relay().await;
    let g = group(&relay).await;
    let api = g.alex.api_addr();
    let ran = browsed(
        &browser_args(way, engine, &g, &relay).await,
        &opens(way, &g),
    )
    .await;
    // A failure is judged on evidence: WebKit's own line that it ended a
    // worker for memory pressure in this run says could-not-judge, quoted;
    // without it, the failure stands, WebKit's lines printed beside it.
    // Its evidence is kept aside (`kept_aside`) once WebKit's log is read.
    let judged = |why: String| {
        if !webkit {
            panic!(
                "{why}\nthis run's evidence, kept: {}",
                kept_aside(way, engine).display()
            );
        }
        let (log, late) = match caught_up(&logged, logged_mark) {
            Ok(log) => (log, String::new()),
            Err(why) => (std::fs::read_to_string(&logged).unwrap_or_default(), why),
        };
        let aside = kept_aside(way, engine);
        let why = format!("{why}\nthis run's evidence, kept: {}", aside.display());
        match ended_for_memory(&log) {
            Some(line) => unjudged::unjudged(&format!(
                "conformance {} webkit: WebKit ended a worker for memory pressure: {line} (kept: {})",
                way.as_str(),
                aside.display()
            )),
            // A log that never caught up says so: its evidence may be short.
            None => panic!(
                "{why}\n{late}\nWebKit's own lines ({}):\n{}",
                logged.display(),
                webkit_said(&log)
            ),
        }
    };
    let ran = match ran {
        Ok(ran) => ran,
        Err(why) => return judged(format!("the browser half failed {why}")),
    };
    std::fs::write(
        kept.join(format!("{}-{}.json", way.as_str(), engine.as_str())),
        format!("{ran:#}"),
    )
    .unwrap();
    let mut shown = ran.clone();
    shown["logs"] = json!(format!(
        "{} lines",
        ran["logs"].as_array().map_or(0, Vec::len)
    ));
    // Of each lend's requests, those its worker did not answer or that
    // failed; its memory's samples are in the kept JSON.
    for who in ["sam", "bo"] {
        let lend = &mut shown["lends"][who];
        lend["requests"] = json!(missed(&lend["requests"]));
        lend["memory"] = json!(format!(
            "{} samples",
            lend["memory"].as_array().map_or(0, Vec::len)
        ));
    }

    // Each route's verdict, printed and kept for scripts/check.sh.
    let mut table = String::new();
    let mut failed = Vec::new();
    for (who, other) in [("sam", "bo"), ("bo", "sam")] {
        let (lend, other) = (&ran["lends"][who], &ran["lends"][other]);
        for (route, verdict, saw) in verdicts(&ROUTES, engine, lend, other) {
            let line = verdict_line(way, engine, who, route, &verdict);
            table.push_str(&format!("{line}\n"));
            if verdict == "failed" {
                failed.push(format!("{line}: {saw}"));
            }
        }
    }
    print!("{table}");
    std::fs::write(
        kept.join(format!("{}-{}.txt", way.as_str(), engine.as_str())),
        &table,
    )
    .unwrap();
    if !failed.is_empty() {
        // Each lend's samples and what the page's host was asked, whole.
        let lends = ["sam", "bo"].map(|who| {
            let lend = &ran["lends"][who];
            json!({ "who": who, "memory": lend["memory"], "asked": lend["asked"] })
        });
        return judged(format!(
            "routes failed, the host at {began}:\n{}\n{shown:#}\n{lends:#?}",
            failed.join("\n")
        ));
    }

    // Neither lend's cookie reaches the other's requests; Bo's door names
    // Alex's key, the computer's or the phone's; the secret is the
    // service's and only its own.
    let alex = actor_of(&signing(if way == Way::Computer { ALEX } else { PHONE }));
    for (c, own, theirs) in [(&g.canaries.0, "sam", "bo"), (&g.canaries.1, "bo", "sam")] {
        let mut asked = seen(c).await;
        // The last is this test's own read of what it saw, not through any door.
        asked.retain(|s| s["path"] != "/seen");
        let cookies: Vec<&str> = asked
            .iter()
            .filter_map(|s| s["cookie"].as_str())
            .filter(|c| !c.is_empty())
            .collect();
        assert!(
            cookies
                .iter()
                .any(|c| c.contains(&format!("canary-{own}="))),
            "{own}'s canary saw its own cookie: {cookies:?}"
        );
        assert!(
            !cookies
                .iter()
                .any(|c| c.contains(&format!("canary-{theirs}"))),
            "{own}'s canary saw {theirs}'s cookie: {cookies:?}"
        );
        assert!(
            asked.iter().all(|s| s["key"] == json!(alex)),
            "{own}'s door names Alex's key {alex}: {asked:?}"
        );
        assert!(
            asked.iter().all(|s| s["secret"] == json!(true)),
            "{own}'s secret reached its service"
        );
    }
    assert_eq!(
        ran["leaked"],
        json!([]),
        "no byte Alex receives holds either secret:\n{shown:#}"
    );
    for (who, n) in [("sam", &g.sam), ("bo", &g.bo)] {
        let lend = &ran["lends"][who];
        let at = lend["at"].as_str().unwrap_or_default();
        let own = match way {
            Way::Computer => format!("http://{}.localhost:{}/", label(n), api.port()),
            Way::Wildcard => format!("https://{}.{}:", label(n), harness::PAGE_HOST),
        };
        if way != Way::Computer {
            assert_eq!(
                lend["unsealable"]["groups"],
                json!(0),
                "a lent page finds a group to unseal:\n{shown:#}"
            );
        } else {
            assert!(lend["recordPost"].is_string(), "{shown:#}");
        }
        assert!(
            at.starts_with(&own),
            "{who}'s lend opened at {at}, not its own address {own}…:\n{shown:#}"
        );
    }
    if way == Way::Computer {
        let (_, log) = g
            .alex
            .ask_as_you(&format!("/v1/rail/log?namespace={NS}"), None)
            .await;
        assert!(
            !log.contains(MARK),
            "a lent page's post reached the record: {log}"
        );
    }
    for n in [g.sam, g.bo, g.alex] {
        n.endpoint().close().await;
    }
}

in_both_engines!(
    /// From Alex's computer: each lend at its origin on Alex's loopback.
    on_a_computer
);
async fn on_a_computer(engine: Engine) {
    conformance(Way::Computer, engine).await
}

in_both_engines!(
    /// From a phone, each lend at an address of its own under the page's host.
    on_a_phone_with_the_wildcard
);
async fn on_a_phone_with_the_wildcard(engine: Engine) {
    conformance(Way::Wildcard, engine).await
}

/// The canary's seeks back to back alone (`SEEKS`), lent by Sam and Bo and
/// opened `way` in `engine`, as `conformance` opens them: the playback
/// step's (scripts/check.sh `playback`), where each lend's verdict is kept
/// in `target/playback/conformance-<way>-<engine>.txt`, Chromium's failing
/// when the last seek never played again, WebKit's a rate (`a_rate`,
/// `rate`); how long each took a `TIMING` reading against [`SEEK_LINE`].
async fn seeks(way: Way, engine: Engine) {
    let _alone = alone().await;
    let began = load::load().await;
    let relay = relay().await;
    let g = group(&relay).await;
    let mut args = browser_args(way, engine, &g, &relay).await;
    args["routes"] = json!(["seeks"]);
    let ran = browse(&args, &opens(way, &g)).await;
    let kept = repo().join("target/playback");
    std::fs::create_dir_all(&kept).unwrap();
    let name = format!("conformance-{}-{}", way.as_str(), engine.as_str());
    std::fs::write(kept.join(format!("{name}.json")), format!("{ran:#}")).unwrap();
    let mut table = String::new();
    let mut failed = Vec::new();
    for who in ["sam", "bo"] {
        let lend = &ran["lends"][who];
        if let Some(ms) = lend["seeks"]["again"].as_u64() {
            // `again` is counted from the twentieth seek sent, 250 ms after
            // the last was set (checks.js `seeks`).
            let took = Duration::from_millis(ms + 250);
            timing::timing(&format!("seeks-again-{who}"), took, Some(SEEK_LINE));
        }
        for (route, verdict, saw) in verdicts(&SEEKS, engine, lend, &Value::Null) {
            let line = verdict_line(way, engine, who, route, &verdict);
            table.push_str(&format!("{line}\n"));
            if verdict == "failed" {
                failed.push(format!("{line}: {saw}"));
            }
        }
    }
    print!("{table}");
    std::fs::write(kept.join(format!("{name}.txt")), &table).unwrap();
    assert!(
        failed.is_empty(),
        "the seeks back to back failed, the last never playing again within the hang guard, \
         the host at {began}:\n{}",
        failed.join("\n")
    );
    if matches!(engine, Engine::Webkit) {
        rate(way, &ran, &began).await;
    }
    for n in [g.sam, g.bo, g.alex] {
        n.endpoint().close().await;
    }
}

/// The playback step's half of this binary (scripts/check.sh `playback`,
/// which runs `seeks_back_to_back::` alone, and the canary's step skips it).
mod seeks_back_to_back {
    use super::{seeks, Engine, Way};

    in_both_engines!(
        /// From Alex's computer, each lend at its origin on Alex's loopback.
        on_a_computer
    );
    async fn on_a_computer(engine: Engine) {
        seeks(Way::Computer, engine).await
    }

    in_both_engines!(
        /// From a phone, each lend at an address of its own under the page's host.
        on_a_phone_with_the_wildcard
    );
    async fn on_a_phone_with_the_wildcard(engine: Engine) {
        seeks(Way::Wildcard, engine).await
    }
}

/// The most, in MB, a WebKit content process may hold through the tries
/// (u5-12): the line WebKit ends a worker's process past. The process that
/// held both floor lends' workers exited at a footprint of 1,065 MB and
/// 1,393 MB resident ('Memory usage policy changed: Unrestricted ->
/// Conservative', 'Suspended WebProcess is exiting due to memory
/// pressure'); the same tries left it at 1,332 MB in runs WebKit did not end
/// it, and at 511 MB (fixed-1) and 670 MB (fixed-2) once a body went a
/// slice at a time (demo/runs/u5/2026-10-06-worker-gone/).
const HELD: u64 = 1024;

/// #65 (u5-12; `ralph/REVIEW_FINDINGS.md`): WebKit as an iPhone, the
/// canary's 64 MiB upload after its seeks, through each lend in turn,
/// `TRIES` times in all (10 if unset), with the wildcard (the floor's
/// runs went with it, u6-00).
/// Each try's verdict, what the page's own host was asked meanwhile that is
/// not its files — a request no lend's worker answered — and the host's
/// load at its start and end are printed and added to
/// `target/upload-after-seeks.log`; the run's whole JSON, each try's
/// requests and worker trace in it, is kept in `target/upload-after-seeks/`
/// beside WebKit's own log of the run (macOS `log stream`, its subsystem's
/// lines), which names what WebKit did with its workers. It fails if the
/// page's host answered any try's upload, or if any of the browser's
/// content processes, sampled each second, held `HELD` or more — or none
/// was sampled, which judges nothing. `ROUTES` (`seeks,upload` if
/// unset) names the canary's checks each try runs. Not in scripts/check.sh:
/// run by name, `cargo test -p svrngs-node --test conformance
/// upload_after_seeks -- --ignored`.
mod upload_after_seeks {
    use super::*;

    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "an instrument: u5-12's rate, its tries run by name"]
    async fn with_the_wildcard() {
        tries(Way::Wildcard).await
    }
}

async fn tries(way: Way) {
    let _alone = alone().await;
    let kept = repo().join("target/upload-after-seeks");
    std::fs::create_dir_all(&kept).unwrap();
    let webkit_log =
        std::fs::File::create(kept.join(format!("webkit-{}.log", way.as_str()))).unwrap();
    let _webkit = tokio::process::Command::new("/usr/bin/log")
        .args([
            "stream",
            "--style",
            "compact",
            "--predicate",
            "subsystem == \"com.apple.WebKit\"",
        ])
        .stdout(webkit_log)
        .kill_on_drop(true)
        .spawn()
        .ok();
    let n: usize = std::env::var("TRIES").map_or(10, |t| t.parse().expect("TRIES is a number"));
    let routes: Vec<String> = std::env::var("ROUTES")
        .unwrap_or("seeks,upload".into())
        .split(',')
        .map(String::from)
        .collect();
    let relay = relay().await;
    let g = group(&relay).await;
    let mut args = browser_args(way, Engine::Webkit, &g, &relay).await;
    let lends = args["lends"].as_array().unwrap().clone();
    args["lends"] = (0..n)
        .map(|i| {
            let mut lend = lends[i % 2].clone();
            lend["who"] = json!(format!("{} {}", lend["who"].as_str().unwrap(), i + 1));
            lend
        })
        .collect();
    args["routes"] = json!(routes);
    let ran = browse(&args, &opens(way, &g)).await;
    std::fs::write(
        kept.join(format!("{}.json", way.as_str())),
        format!("{ran:#}"),
    )
    .unwrap();
    let mut lines = String::new();
    let mut lost = Vec::new();
    let mut most = None;
    for i in 0..n {
        let who = args["lends"][i]["who"].as_str().unwrap();
        let seen = &ran["lends"][who];
        let host: Vec<&str> = seen["asked"]
            .as_array()
            .map(|h| h.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let checks: Vec<String> = routes
            .iter()
            .map(|r| format!("{r} {} {}", seen[r]["ok"], seen[r]["saw"]))
            .collect();
        // `<time> <pid>:<MB> …` each second: the most any process held.
        let held = seen["memory"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .flat_map(|l| l.split(' ').skip(1))
            .filter_map(|p| p.split_once(':')?.1.parse::<u64>().ok())
            .max();
        most = most.max(held);
        let line = format!(
            "{}\t{who}\t{}\tthe page's host was asked {:?}\tthe most a content process held {} MB\t{}\t{}\n",
            way.as_str(),
            checks.join("\t"),
            host,
            held.map_or("never sampled".into(), |m| m.to_string()),
            seen["load"][0].as_str().unwrap_or("?"),
            seen["load"][1].as_str().unwrap_or("?"),
        );
        if host.iter().any(|l| l.contains(" POST ")) || held.is_some_and(|m| m >= HELD) {
            lost.push(line.clone());
        }
        lines.push_str(&line);
    }
    print!("{lines}");
    use std::io::Write;
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(repo().join("target/upload-after-seeks.log"))
        .and_then(|mut f| f.write_all(lines.as_bytes()))
        .unwrap();
    assert!(
        lost.is_empty(),
        "the page's host answered an upload, or a process held {HELD} MB or more:\n{}",
        lost.join("")
    );
    assert!(
        most.is_some(),
        "no content process was sampled, so what they held is not judged"
    );
    for n in [g.sam, g.bo, g.alex] {
        n.endpoint().close().await;
    }
}

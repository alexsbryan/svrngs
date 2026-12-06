//! What the browser tests share — this binary's and the command's joining
//! test (crates/svrngs/tests/join_page.rs), which includes this file by
//! path: the page built once per run, and iroh's relay on 127.0.0.1.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use iroh_relay::server::{RelayConfig as RelayServer, Server, ServerConfig};

// A claim not judged, said as scripts/check.sh `step` reads it: here for
// [`unable`], so every binary that includes this file has it, and takes it
// from here.
#[path = "../common/unjudged.rs"]
pub mod unjudged;

/// The browsers every test drives (u4-7): Chromium as a desktop opens the
/// page, and WebKit as an iPhone does, the engine of iOS Safari
/// (web/tests/page.mjs).
#[derive(Clone, Copy, Debug)]
pub enum Engine {
    Chromium,
    Webkit,
}

/// `in_both_engines!(test)`: the async fn `test(engine)` run as two tests,
/// `test::chromium` and `test::webkit`, so a failure names its engine; the
/// doc comments before it are the pair's.
macro_rules! in_both_engines {
    ($(#[$doc:meta])* $test:ident) => {
        $(#[$doc])*
        mod $test {
            #[tokio::test(flavor = "multi_thread")]
            async fn chromium() {
                if $crate::harness::unable($crate::harness::Engine::Chromium) {
                    return;
                }
                super::$test($crate::harness::Engine::Chromium).await
            }
            #[tokio::test(flavor = "multi_thread")]
            async fn webkit() {
                if $crate::harness::unable($crate::harness::Engine::Webkit) {
                    return;
                }
                super::$test($crate::harness::Engine::Webkit).await
            }
        }
    };
}

/// `in_chromium!(test)`: a test of a computer's page — the home page, a
/// lend's or carried app's page opened on a computer — run once, as
/// `test::chromium`, in the engine a desktop opens it in. Both engines are
/// for a test whose subject differs between them, `in_both_engines!`; a
/// phone's page is `in_webkit!`'s (the operator, 2026-10-25: each page in
/// the engine it stands for, "we can't be so maximalist here").
macro_rules! in_chromium {
    ($(#[$doc:meta])* $test:ident) => {
        $(#[$doc])*
        mod $test {
            #[tokio::test(flavor = "multi_thread")]
            async fn chromium() {
                if $crate::harness::unable($crate::harness::Engine::Chromium) {
                    return;
                }
                super::$test($crate::harness::Engine::Chromium).await
            }
        }
    };
}

/// `in_webkit!(test)`: a test of a phone's page — the group's page, a
/// lend opened from it, its worker — run once, as `test::webkit`, in
/// WebKit as an iPhone opens it, the engine of iOS Safari.
macro_rules! in_webkit {
    ($(#[$doc:meta])* $test:ident) => {
        $(#[$doc])*
        mod $test {
            #[tokio::test(flavor = "multi_thread")]
            async fn webkit() {
                if $crate::harness::unable($crate::harness::Engine::Webkit) {
                    return;
                }
                super::$test($crate::harness::Engine::Webkit).await
            }
        }
    };
}

/// What `engine` lacks of what the page needs, as the run's browsers
/// asked it of a blank page (web/tests/browsers.mjs `lacking`):
/// `Ed25519`, `RTCPeerConnection`.
pub fn lacks(engine: Engine) -> Vec<String> {
    let said: serde_json::Value = serde_json::from_str(browsers()).unwrap_or_default();
    let named = said["lacks"][engine.as_str()].as_array().cloned();
    named
        .unwrap_or_default()
        .iter()
        .filter_map(|n| n.as_str().map(String::from))
        .collect()
}

/// Whether a test of the page in `engine` cannot be judged there: it has no
/// Ed25519 in WebCrypto, which the page signs with, so the page refuses
/// every signature (Playwright's WebKit on Windows, run 46579519201). Said
/// could-not-judge, with what it lacks, for the test to return.
pub fn unable(engine: Engine) -> bool {
    let lacks = lacks(engine);
    let unable = lacks.iter().any(|n| n == "Ed25519");
    if unable {
        unjudged::unjudged(&format!(
            "{} here lacks {lacks:?}: the page signs with Ed25519",
            engine.as_str()
        ));
    }
    unable
}

impl Engine {
    /// The name the browser halves take in their args' `engine`.
    pub fn as_str(self) -> &'static str {
        match self {
            Engine::Chromium => "chromium",
            Engine::Webkit => "webkit",
        }
    }
}

/// The run's one Chromium and one WebKit, which every driver connects to
/// for a context of its own (web/tests/browsers.mjs; page.mjs `launch`):
/// their addresses, as each driver is given them in `SVRNGS_BROWSERS`,
/// started at the first ask and closed as this binary exits, its pipe to
/// them closing. A browser a test, some 250 a gate, crashed macOS's
/// pasteboard daemon, which each browser joins as it starts and leaves as
/// it quits (`-[_CFPasteboardStore dealloc]`, ~/Library/Logs/
/// DiagnosticReports/pboard-*.ips, 27 from 2026-10-21 to 25), and with it
/// every program on the Mac that touched the clipboard. One that crashes
/// starts again at the same address (browsers.mjs `serve`), so a crash
/// fails the tests driving it then, not every test after.
pub fn browsers() -> &'static str {
    static SHARED: OnceLock<(std::process::Child, String)> = OnceLock::new();
    let (_, said) = SHARED.get_or_init(|| {
        let mut run = std::process::Command::new("node")
            .arg(repo().join("web/tests/browsers.mjs"))
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("node runs web/tests/browsers.mjs");
        let mut line = String::new();
        let out = std::io::BufReader::new(run.stdout.take().unwrap());
        std::io::BufRead::read_line(&mut { out }, &mut line).expect("browsers.mjs answers");
        assert!(
            line.starts_with('{'),
            "web/tests/browsers.mjs did not start Chromium and WebKit, so no page can be tested: {line:?}; install them with: npm ci --prefix web && npx --prefix web playwright install chromium webkit"
        );
        (run, line.trim().to_string())
    });
    said
}

pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The page, built once into this test process's own directory. Another
/// scene's build must not delete assets while this process serves them.
/// Where `SVRNGS_TEST_SITE` names a build of it, that one, said: a Windows
/// runner, which runs no bash build, is handed the one Linux built
/// (windows-probe.yml `site`), the bytes every computer loads from the
/// page's host, whose own system serves no part of it.
pub fn site() -> &'static Path {
    static SITE: OnceLock<PathBuf> = OnceLock::new();
    SITE.get_or_init(|| {
        if let Some(given) = std::env::var_os("SVRNGS_TEST_SITE") {
            eprintln!(
                "the page: the build SVRNGS_TEST_SITE names, {}",
                given.display()
            );
            return given.into();
        }
        let out = repo().join(format!("target/web/site-{}", std::process::id()));
        let built = std::process::Command::new(repo().join("scripts/build-web.sh"))
            .arg("--out")
            .arg(&out)
            .output()
            .expect("scripts/build-web.sh runs");
        assert!(
            built.status.success(),
            "scripts/build-web.sh failed, so the page cannot be tested:\n{}",
            String::from_utf8_lossy(&built.stderr)
        );
        out
    })
}

/// The name the tests serve the group's page at, each app at a name under
/// it (web/tests/page.mjs `PAGE_HOST`, which reaches it through a proxy).
pub const PAGE_HOST: &str = "group.svrnme.example.com";

/// The relay's address, `http://127.0.0.1:<port>/`: its front's ([`relay`]).
pub fn relay_url(relay: &Server) -> String {
    format!("http://{}/", relay_at(relay))
}

/// Where the relay is reached: its front ([`relay`]).
pub fn relay_at(relay: &Server) -> SocketAddr {
    let at = relay.http_addr().expect("the relay serves HTTP");
    *FRONTS.lock().unwrap().get(&at).unwrap_or(&at)
}

/// Each relay's front, by the relay's own address.
static FRONTS: std::sync::Mutex<std::collections::BTreeMap<SocketAddr, SocketAddr>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

/// The relay's, the doors' and the nodes' debug lines, every test's that
/// this binary runs, kept in `target/traces/<binary>[-<step>].log`, so a miss in a
/// full check can be read after (bash-film-load): which ranges reached a
/// door, and whether the relay dropped a browser's socket; and the
/// borrower's (`origin`), which says whether a lender answered a carried
/// request; and the record's, the folders' and the round's, so a line carried to one
/// computer can be followed to the next (js-webkit: a round held 4 s by a
/// dial nobody answers, demo/runs/webkit-wall/2026-11-03/README.md).
fn traced() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let kept = repo().join("target/traces");
        std::fs::create_dir_all(&kept).unwrap();
        let log = std::fs::File::create(trace_log()).unwrap();
        tracing_subscriber::fmt()
            .with_env_filter(tracing_subscriber::EnvFilter::new(
                "door=debug,origin=debug,uid=debug,carriage=debug,lend=debug,transport=debug,iroh_relay=debug,rails=debug,folder=debug,svrngs_node::ring_sync=debug,webrtc=debug,iroh::_events::path::abandoned=debug,iroh::_events::path::selected=debug",
            ))
            .with_writer(std::sync::Mutex::new(log))
            .with_ansi(false)
            .init();
    });
}

/// `target/traces/<binary>[-<step>].log`: one a step, so a binary two
/// steps run (conformance: its canary, then playback) keeps both.
pub fn trace_log() -> PathBuf {
    let step =
        std::env::var("SVRNGS_STEP").map_or(String::new(), |s| format!("-{}", s.replace(' ', "-")));
    repo().join(format!(
        "target/traces/{}{step}.log",
        env!("CARGO_CRATE_NAME")
    ))
}

/// iroh's relay server on 127.0.0.1, plain HTTP: no TLS, no QUIC, behind a
/// front at the address [`relay_url`] gives. The front passes each
/// connection on as it comes, but ends TLS for one that opens with it
/// (0x16, a TLS handshake): a group's page over TLS asks the relay over TLS,
/// since the tests' page upgrades its insecure requests
/// (`upgrade-insecure-requests`, web/tests/page.mjs), and WebKit refuses a
/// TLS page any plain request to 127.0.0.1, as mixed content
/// (demo/runs/security/2026-11-02-webkit-partition/README.md). Nodes ask it
/// in the clear, as before.
pub async fn relay() -> Server {
    fronted(None).await
}

/// [`relay`], one that never lets in the key `but`, 64 hex, so nothing sent
/// through it reaches that computer. iroh's relay passes a packet on to
/// any key connected to it, and a node connects to each relay it dials a
/// member through (crates/svrngs-node/src/iroh.rs `endpoint_addr_for`), so
/// a computer whose own relay is another one is reached through this one
/// too, unless it is kept out.
pub async fn relay_without(but: &str) -> Server {
    fronted(Some(but.into())).await
}

/// A relay started behind its front ([`relay`]), `but` kept out of it.
async fn fronted(but: Option<String>) -> Server {
    traced();
    let server = spawned(but).await;
    let inner = server.http_addr().expect("the relay serves HTTP");
    let front = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = front.local_addr().unwrap();
    FRONTS.lock().unwrap().insert(inner, at);
    ROUTES.lock().unwrap().insert(at, inner);
    let ended = tokio_rustls::TlsAcceptor::from(tls());
    tokio::spawn(async move {
        while let Ok((mut asked, _)) = front.accept().await {
            let ended = ended.clone();
            let inner = ROUTES.lock().unwrap()[&at];
            tokio::spawn(async move {
                let (mut first, mut relay) =
                    ([0u8; 1], tokio::net::TcpStream::connect(inner).await?);
                if asked.peek(&mut first).await? == 1 && first[0] == 0x16 {
                    let mut asked = ended.accept(asked).await?;
                    tokio::io::copy_bidirectional(&mut asked, &mut relay).await?;
                } else {
                    tokio::io::copy_bidirectional(&mut asked, &mut relay).await?;
                }
                Ok::<_, std::io::Error>(())
            });
        }
    });
    server
}

/// A relay [`relay`] started, stopped, started again at the address
/// [`relay_url`] gave it: a new server behind the same front. Not at its old
/// port: Windows held it for longer than a minute after the shutdown
/// ("Only one usage of each socket address", os error 10048, run
/// 46596187921), where Linux and the Mac take it again at once.
pub async fn relay_again(gone: std::net::SocketAddr) -> Server {
    let at = *FRONTS
        .lock()
        .unwrap()
        .get(&gone)
        .expect("a relay this file started");
    let server = spawned(None).await;
    let inner = server.http_addr().expect("the relay serves HTTP");
    FRONTS.lock().unwrap().insert(inner, at);
    ROUTES.lock().unwrap().insert(at, inner);
    server
}

/// The relay server [`relay`] runs: on 127.0.0.1, letting [`Presented`] in,
/// every key but `but`.
async fn spawned(but: Option<String>) -> Server {
    let mut config = ServerConfig::default();
    let mut relay = RelayServer::new(([127, 0, 0, 1], 0));
    relay.access = std::sync::Arc::new(Presented { but });
    config.relay = Some(relay);
    Server::spawn(config)
        .await
        .expect("a relay starts on 127.0.0.1")
}

/// The relay each front passes a new connection to, by the front's address.
static ROUTES: std::sync::Mutex<std::collections::BTreeMap<SocketAddr, SocketAddr>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

/// Who [`relay`] lets through: everyone, as iroh's relay does by default,
/// each connection's token kept by the key that presented it ([`TOKENS`]);
/// but never the key `but`, 64 hex, when one is named ([`relay_without`]).
#[derive(Debug)]
struct Presented {
    but: Option<String>,
}

/// Every token a relay [`relay`] started was presented, by the key that
/// presented it, in 64 hex, each connection's in turn: none for a
/// connection that presented none.
static TOKENS: std::sync::Mutex<std::collections::BTreeMap<String, Vec<Option<String>>>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

impl iroh_relay::server::AccessControl for Presented {
    async fn on_connect(
        &self,
        request: &iroh_relay::server::ClientRequest,
    ) -> iroh_relay::server::Access {
        let key = hex::encode(request.endpoint_id().as_bytes());
        if self.but.as_deref() == Some(key.as_str()) {
            return iroh_relay::server::Access::Deny {
                reason: Some("the test keeps this key out of this relay".into()),
            };
        }
        let mut tokens = TOKENS.lock().unwrap();
        tokens.entry(key).or_default().push(request.auth_token());
        iroh_relay::server::Access::Allow
    }
}

/// The tokens the key `key`, 64 hex, presented at the relays [`relay`]
/// started, each connection's: what a group's own relay would judge it by
/// (crates/svrngs/src/relay.rs `pass_holds`).
pub fn presented_by(key: &str) -> Vec<Option<String>> {
    TOKENS.lock().unwrap().get(key).cloned().unwrap_or_default()
}

/// The front's TLS: a certificate for 127.0.0.1 made once a run, which the
/// tests' browsers are told to take (page.mjs `launch`).
fn tls() -> std::sync::Arc<rustls::ServerConfig> {
    static TLS: OnceLock<std::sync::Arc<rustls::ServerConfig>> = OnceLock::new();
    TLS.get_or_init(|| {
        let made = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into(), "localhost".into()])
            .unwrap();
        let key = rustls::pki_types::PrivatePkcs8KeyDer::from(made.signing_key.serialize_der());
        let provider = std::sync::Arc::new(rustls::crypto::ring::default_provider());
        let config = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![made.cert.der().clone()], key.into())
            .unwrap();
        std::sync::Arc::new(config)
    })
    .clone()
}

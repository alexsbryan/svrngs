//! What the browser tests share, with crates/svrngs/tests/join_page.rs (by path): the page built once per run, and
//! iroh's relay on 127.0.0.1.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use iroh_relay::server::{RelayConfig as RelayServer, Server, ServerConfig};

// A claim not judged, as scripts/check.sh `step` reads it; here for [`unable`], so every binary including this file has
// it.
#[path = "../common/unjudged.rs"]
pub mod unjudged;

/// The browsers every test drives (u4-7): Chromium as a desktop opens the page, and WebKit as an iPhone does
/// (web/tests/page.mjs).
#[derive(Clone, Copy, Debug)]
pub enum Engine {
    Chromium,
    Webkit,
}

/// `in_both_engines!(test)`: runs async `test(engine)` as `test::chromium` and `test::webkit`, so a failure names its
/// engine; the docs apply to both.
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

/// `in_chromium!(test)`: a computer's page tested once, as `test::chromium`, the engine a desktop uses (operator,
/// 2026-10-25: each page in its engine).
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

/// `in_webkit!(test)`: a phone's page (group page, a lend from it, its worker) tested once, as `test::webkit`, as iOS
/// Safari's engine opens it.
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

/// What `engine` lacks of what the page needs, as the run's browsers reported (web/tests/browsers.mjs `lacking`):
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

/// Whether the page can't be judged in `engine`: lacking WebCrypto Ed25519 it refuses every signature (WebKit on
/// Windows, run 46579519201). Said so.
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

/// The run's one shared Chromium and WebKit (`SVRNGS_BROWSERS`): one per test crashed macOS's pasteboard daemon. A
/// crashed one restarts at its address.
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

/// The page, built once into this process's own dir, as another scene's build must not delete served assets.
/// `SVRNGS_TEST_SITE` names a prebuilt one.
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

/// Relay, door, node, borrower, record, folder and round debug lines, kept in `target/traces/<binary>[-<step>].log` so
/// a check's miss can be read after.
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

/// iroh's relay on 127.0.0.1, plain HTTP, behind a front that ends TLS for a TLS client, since WebKit refuses a TLS
/// page plain requests to 127.0.0.1.
pub async fn relay() -> Server {
    fronted(None).await
}

/// [`relay`] that never lets in key `but` (64 hex): iroh's relay forwards to any connected key, so a computer is
/// reached through it unless kept out.
pub async fn relay_without(but: &str) -> Server {
    fronted(Some(but.into())).await
}

/// A relay started behind its front ([`relay`]), `but` kept out of it.
async fn fronted(but: Option<String>) -> Server {
    traced();
    let server = spawned(but).await;
    front(server.http_addr().expect("the relay serves HTTP")).await;
    server
}

/// A front on 127.0.0.1 to the relay at `inner`, any build's, ending TLS for a TLS client ([`relay`]); its address.
pub async fn front(inner: SocketAddr) -> SocketAddr {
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
    at
}

/// Restarts [`relay`] behind the same front at [`relay_url`]'s address, not its old port: Windows held that over a
/// minute (error 10048, run 46596187921).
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

/// Who [`relay`] lets through: everyone, as iroh's relay does, each token kept by its key ([`TOKENS`]); never key `but`
/// when named ([`relay_without`]).
#[derive(Debug)]
struct Presented {
    but: Option<String>,
}

/// Every token presented to a [`relay`]-started relay, by presenting key in 64 hex, one per connection; none for a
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

/// Tokens key `key` showed at [`relay`]-started relays, per connection: what a group's own relay judges by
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

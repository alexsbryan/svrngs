//! Browser authority is port-scoped and proved per request. These are integration
//! specifications; the security pass runs only the pure session/core tests.
//! Alex's and Sam's computers meet on one wire (common/on_wire.rs), each
//! request asked of the routes by a raw request's text, each lend's service
//! answered in this process (docs/CHECKS.md, harness 2): no socket.
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]
mod common;
#[path = "common/on_wire.rs"]
mod on_wire;
#[allow(dead_code)]
#[path = "door/origins.rs"]
mod origins;
#[allow(
    dead_code,
    reason = "its computers meet on a wire; pair.rs lets Sam in alone"
)]
#[path = "common/pair.rs"]
mod pair;

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use pair::signing;
use std::net::SocketAddr;
use svrngs_core::pass::Label;

struct Got {
    status: u16,
    head: String,
    body: String,
}
impl Got {
    fn header(&self, name: &str) -> Option<&str> {
        self.head
            .lines()
            .filter_map(|l| l.split_once(':'))
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.trim())
    }
}
fn path_of(url: &str) -> String {
    format!(
        "/{}",
        url.strip_prefix("http://")
            .unwrap()
            .split_once('/')
            .unwrap()
            .1
    )
}
const TYPED: &str =
    "Sec-Fetch-Site: none\r\nSec-Fetch-Mode: navigate\r\nSec-Fetch-Dest: document\r\n";

#[tokio::test]
async fn enrollment_is_one_use_and_proofs_are_bound_to_requests_not_cookies() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (alex, _sam) = wire_pair(a.path(), b.path()).await;
    let api = alex.api_addr();
    let host = format!("svrngs.localhost:{}", api.port());
    let cookie = ask(
        api,
        "GET",
        &host,
        "/v1/groups",
        &format!("{TYPED}Cookie: svrngs=stolen\r\n"),
        "",
    )
    .await;
    assert_eq!(cookie.status, 401);
    let key = enroll(api, "svrngs").await;
    let headers = proved(api, &key, &host, "GET", "/v1/groups", "").await;
    assert_eq!(
        ask(api, "GET", &host, "/lent", &headers, "").await.status,
        401
    );
    assert_eq!(
        ask(api, "GET", &host, "/v1/groups", &headers, "")
            .await
            .status,
        200
    );
    assert_eq!(
        ask(api, "GET", &host, "/v1/groups", &headers, "")
            .await
            .status,
        401
    );
    let headers = proved(api, &key, &host, "POST", "/lent", "{}").await;
    let altered = ask(
        api,
        "POST",
        &host,
        "/lent",
        &headers,
        "{\"lend\":\"changed\"}",
    )
    .await;
    assert_eq!(
        altered.status, 403,
        "an authenticated header cannot authorize a different body"
    );
}

#[tokio::test]
async fn a_lend_has_its_own_key_and_no_proof_reaches_the_service() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (alex, _sam) = wire_pair(a.path(), b.path()).await;
    let heads: std::sync::Arc<std::sync::Mutex<Vec<String>>> = Default::default();
    let kept = heads.clone();
    on_wire::serve(&alex, PORT, move |s| origins::answer_head(s, kept.clone()));
    let dir = svrngs_node::lend::lends_dir(a.path());
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("night.json"),
        svrngs_node::node::approving(
            &serde_json::json!({"port":PORT,"kind":"night","limit":3,"groups":["house"]}),
        ),
    )
    .unwrap();
    let name = Label::of(&signing(1).verifying_key().to_bytes(), "night").to_string();
    let api = alex.api_addr();
    let host = format!("{name}.localhost:{}", api.port());
    let key = enroll(api, &name).await;
    let headers = proved(api, &key, &host, "GET", "/films?x=1", "").await;
    let got = ask(api, "GET", &host, "/films?x=1", &headers, "").await;
    assert_eq!(got.status, 200);
    let sent = heads.lock().unwrap();
    assert!(sent.iter().any(|h| h.starts_with("GET /films?x=1")));
    assert!(!sent
        .iter()
        .any(|h| h.to_ascii_lowercase().contains("x-svrngs-browser")));
}

#[tokio::test]
async fn a_forged_read_capability_is_not_a_browser_session() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (alex, _sam) = wire_pair(a.path(), b.path()).await;
    let name = Label::of(&signing(1).verifying_key().to_bytes(), "night");
    let page = Label::of(&signing(1).verifying_key().to_bytes(), "page");
    let host = format!("{name}.localhost:{}", alex.api_addr().port());
    let extra = format!("Sec-Fetch-Site: same-site\r\nSec-Fetch-Mode: cors\r\nOrigin: http://{page}.localhost:{}\r\n", alex.api_addr().port());
    assert_eq!(
        ask(
            alex.api_addr(),
            "GET",
            &host,
            "/svrngs-as/forged/films",
            &extra,
            ""
        )
        .await
        .status,
        401
    );
}

/// **A same-origin redirect's onward request is proved by the proof that asked
/// it, once, and only at the address the answer named.** A browser's fetch
/// follows a redirect itself, sending the same headers on (the session
/// worker cannot read an opaque redirect's `Location`), so the proof bound
/// to `/redirect` arrives again at `/landed?x=1`. The node, which saw its
/// own answer name that address, takes it there once (`session.rs`
/// `Onwards`), through as many redirects as a browser follows; the same proof
/// at another path, or past those, is refused. The service is the conformance canary's Host check, which
/// redirects every path it is asked to `/landed?x=1`. Red before `Onwards`:
/// the onward answered 401, as the canary's `fetch('redirect')` did in both
/// engines.
#[tokio::test]
async fn a_same_origin_redirect_is_followed_once_by_the_proof_that_asked_it() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (alex, _sam) = wire_pair(a.path(), b.path()).await;
    let own = format!("localhost:{PORT}");
    on_wire::serve(&alex, PORT, move |s| origins::answer_host(s, own.clone()));
    let dir = svrngs_node::lend::lends_dir(a.path());
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("canary.json"),
        svrngs_node::node::approving(
            &serde_json::json!({"port":PORT,"kind":"canary","limit":3,"groups":["house"]}),
        ),
    )
    .unwrap();
    let name = Label::of(&signing(1).verifying_key().to_bytes(), "canary").to_string();
    let api = alex.api_addr();
    let host = format!("{name}.localhost:{}", api.port());
    let key = enroll(api, &name).await;
    let (said, _guards) = common::heard("session=debug,origin=debug");

    let headers = proved(api, &key, &host, "GET", "/redirect", "").await;
    let first = ask(api, "GET", &host, "/redirect", &headers, "").await;
    assert_eq!(first.status, 302, "{}", first.head);
    assert_eq!(
        first.header("location"),
        Some("/landed?x=1"),
        "made a path by the door"
    );
    let onward = ask(api, "GET", &host, "/landed?x=1", &headers, "").await;
    let heard = || String::from_utf8_lossy(&said.0.lock().unwrap()).into_owned();
    assert_eq!(
        onward.status,
        302,
        "the onward reaches the service:\n{}\n{}",
        onward.head,
        heard()
    );
    // The service redirects `/landed?x=1` to itself, so each onward names the
    // next: followed through 20 redirects in all, the fetch standard's
    // limit, and the 21st refused.
    let mut taken = 1;
    while ask(api, "GET", &host, "/landed?x=1", &headers, "")
        .await
        .status
        == 302
    {
        taken += 1;
        assert!(taken <= 20, "a proof followed past 20 redirects");
    }
    assert_eq!(
        taken, 20,
        "a proof follows as many redirects as a browser does"
    );

    let headers = proved(api, &key, &host, "GET", "/redirect", "").await;
    assert_eq!(
        ask(api, "GET", &host, "/redirect", &headers, "")
            .await
            .status,
        302
    );
    let elsewhere = ask(api, "GET", &host, "/elsewhere", &headers, "").await;
    assert_eq!(
        elsewhere.status, 401,
        "an onward request only where the answer pointed"
    );
}

/// A port a wire's service answers at; none is bound.
const PORT: u16 = 9001;

/// Alex's computer and Sam's on this test's wire (common/on_wire.rs), Alex
/// letting Sam in as pair.rs `alex_lets_sam_in` does.
async fn wire_pair(
    alex_dir: &std::path::Path,
    sam_dir: &std::path::Path,
) -> (svrngs_node::node::Node, svrngs_node::node::Node) {
    let alex = on_wire::start(1, alex_dir).await;
    let sam = on_wire::start(2, sam_dir).await;
    pair::let_sam_in(&alex, &sam);
    (alex, sam)
}

/// A raw request asked of the routes in this process (on_wire.rs `raw`).
async fn ask(
    api: SocketAddr,
    method: &str,
    host: &str,
    path: &str,
    headers: &str,
    body: &str,
) -> Got {
    let text = format!("{method} {path} HTTP/1.1\r\nHost: {host}\r\n{headers}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    let (head, body) = on_wire::raw(api, &text).await;
    let head = head.trim_end_matches("\r\n").to_string();
    Got {
        status: head[9..12].parse().unwrap(),
        head,
        body,
    }
}

/// `name`'s origin enrolled: an open, its page read, its code redeemed once.
async fn enroll(api: SocketAddr, name: &str) -> Vec<u8> {
    let body = if name == "svrngs" {
        "{}".into()
    } else {
        serde_json::json!({ "lend": name }).to_string()
    };
    let opened = ask(
        api,
        "POST",
        &api.to_string(),
        "/v1/open",
        svrngs_node::node::AS_YOU,
        &body,
    )
    .await;
    assert_eq!(opened.status, 200);
    let json: serde_json::Value = serde_json::from_str(&opened.body).unwrap();
    let path = path_of(json["open"].as_str().unwrap());
    let host = format!("{name}.localhost:{}", api.port());
    let shell = ask(api, "GET", &host, &path, TYPED, "").await;
    assert!(shell.header("set-cookie").is_none());
    assert!(shell.body.contains("svrngs-session.js"));
    let headers = format!("Origin: http://{host}\r\nSec-Fetch-Site: same-origin\r\n");
    let reply = ask(api, "POST", &host, &path, &headers, "").await;
    assert_eq!(reply.status, 200);
    assert!(reply.header("set-cookie").is_none());
    let replay = ask(api, "POST", &host, &path, &headers, "").await;
    assert_eq!(replay.status, 401);
    // Said in the person's words, why it stopped (session.rs `redeem`).
    assert!(
        replay
            .body
            .contains("<p>This open was spent or expired.</p>"),
        "{}",
        replay.body
    );
    let json: serde_json::Value = serde_json::from_str(&reply.body).unwrap();
    URL_SAFE_NO_PAD
        .decode(json["key"].as_str().unwrap())
        .unwrap()
}

/// The lines a session worker signs for `method` at `path` with `key`.
async fn proved(
    api: SocketAddr,
    key: &[u8],
    host: &str,
    method: &str,
    path: &str,
    body: &str,
) -> String {
    let epoch = ask(api, "GET", host, "/svrngs-session-epoch", TYPED, "").await;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let mut nonce = [0; 16];
    getrandom::fill(&mut nonce).unwrap();
    let stamp = format!("{now}.{}", hex::encode(nonce));
    let digest = hex::encode(ring::digest::digest(&ring::digest::SHA256, body.as_bytes()).as_ref());
    let message = format!(
        "{host}\n{method}\n{path}\n{stamp}\n{digest}\nyes\n{}",
        epoch.body
    );
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, key);
    let tag = URL_SAFE_NO_PAD.encode(ring::hmac::sign(&key, message.as_bytes()));
    format!("Origin: http://{host}\r\nSec-Fetch-Site: same-origin\r\nSec-Fetch-Mode: cors\r\nX-Svrngs-Browser: {stamp}.{tag}\r\nX-Svrngs-Body: {digest}\r\nX-Svrngs-Intent: yes\r\n")
}

/// **An open lets in only a browser this account runs** (LEND_OWNER §3,
/// opens): the browser's socket read as another account's, the open's page
/// posting its code is refused in words that say who may use it, and the
/// code is not spent; read as this account's, the same code lets it in, at
/// the home page and at a lend's origin alike. Planted, watched failing:
/// `Sessions::ours` not asked (the other account's browser let in).
#[tokio::test]
async fn an_open_lets_in_only_a_browser_this_account_runs() {
    use svrngs_node::uid::Owner;
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (alex, _sam) = wire_pair(a.path(), b.path()).await;
    let (api, mine) = (alex.api_addr(), svrngs_node::uid::mine().unwrap());
    let night = Label::of(&signing(1).verifying_key().to_bytes(), "night").to_string();
    let lent = serde_json::json!({ "lend": night }).to_string();
    for (name, body) in [("svrngs", "{}"), (night.as_str(), lent.as_str())] {
        let auth = svrngs_node::node::AS_YOU;
        let opened = ask(api, "POST", &api.to_string(), "/v1/open", auth, body).await;
        let json: serde_json::Value = serde_json::from_str(&opened.body).unwrap();
        let path = path_of(json["open"].as_str().unwrap());
        let host = format!("{name}.localhost:{}", api.port());
        let headers = format!("Origin: http://{host}\r\nSec-Fetch-Site: same-origin\r\n");
        // The port every on-wire ask comes from (common/on_wire.rs `sent`).
        on_wire::owns(&alex, 50_000, Owner::Uid(mine + 1));
        let theirs = ask(api, "POST", &host, &path, &headers, "").await;
        assert_eq!(theirs.status, 401, "{name}: {}", theirs.body);
        assert!(
            theirs
                .body
                .contains("This open can be used only by a browser you run on this computer."),
            "{}",
            theirs.body
        );
        on_wire::owns(&alex, 50_000, Owner::Uid(mine));
        let ours = ask(api, "POST", &host, &path, &headers, "").await;
        assert_eq!(ours.status, 200, "{name}: the code unspent: {}", ours.body);
    }
}

//! `svrngs open` on the wire: what its opener is handed, who can use it, and how a second browser comes in (cli.rs
//! `Here`; docs/seams.tsv).

use std::cell::RefCell;
use std::ffi::{OsStr, OsString};
use std::path::Path;

use axum::body::Body;
use axum::http::Request;
use svrngs::cli::{self, Verb};
use svrngs_node::node::Wire;
use tower::ServiceExt;

use crate::{computer, no_relay, Running};

/// svrngs running here, as [`Running`] answers it, with an opener that keeps what it is handed, as `open` or `xdg-open`
/// would; no browser starts.
struct Opener<'a>(Running<'a>, RefCell<Vec<OsString>>);

impl cli::Here for Opener<'_> {
    fn root(&self) -> &Path {
        self.0.root()
    }
    async fn asked(&self, route: &str, body: Option<String>) -> cli::Answered {
        self.0.asked(route, body).await
    }
    fn answering(
        &self,
        raw: svrngs_node::lend::Raw,
        port: std::num::NonZeroU16,
        pid: Option<u32>,
    ) -> crate::Answered {
        self.0.answering(raw, port, pid)
    }
    async fn bound(&self, lend: &svrngs_node::lend::Lend) -> crate::Checked {
        self.0.bound(lend).await
    }
    async fn says_itself(&self, port: std::num::NonZeroU16) -> cli::Itself {
        self.0.says_itself(port).await
    }
    fn prompt(&self, n: &svrngs_node::lend::LendName, a: &str, s: bool) -> cli::Prompted {
        self.0.prompt(n, a, s)
    }
    fn browse(&self, what: &OsStr) -> bool {
        self.1.borrow_mut().push(what.to_owned());
        true
    }
    /// A person at this terminal, as one typing `svrngs` is.
    fn terminal(&self) -> bool {
        true
    }
}

impl Opener<'_> {
    /// `svrngs open`, its words, and the one argument its opener was handed.
    async fn open(&self) -> (Result<String, cli::Refusal>, Option<String>) {
        let said = cli::answer(Verb::Open(None, false), self, &no_relay()).await;
        let handed = self.1.borrow_mut().drain(..).collect::<Vec<_>>();
        assert!(handed.len() <= 1, "handed more than once: {handed:?}");
        let handed = handed.first().map(|h| h.to_string_lossy().into_owned());
        (said, handed)
    }
}

/// The opener is handed the open, usable only by this account's browser (LEND_OWNER §3); another account's socket lets
/// nothing in. Failed on ffe54450.
#[tokio::test]
async fn the_opener_is_handed_the_open_and_only_this_account_s_browser_can_use_it() {
    use svrngs_node::uid::Owner;
    let wire = Wire::default();
    let alex = computer(&wire, 2).await;
    let opener = Opener(Running(&alex), RefCell::default());
    let (said, handed) = opener.open().await;
    assert_eq!(said.unwrap(), "Your home page is open in your browser.\n");
    let handed = handed.expect("the opener was handed the open");
    let at = format!("svrngs.localhost:{}", alex.node.api_addr().port());
    let path = handed
        .strip_prefix(&format!("http://{at}"))
        .filter(|p| p.starts_with("/svrngs-open?code="))
        .unwrap_or_else(|| panic!("not the open: {handed}"));
    let origin = format!("http://{at}");
    let mine = svrngs_node::uid::mine().unwrap();
    // `browsed` asks from 127.0.0.1:50000, which the wire says is whose.
    wire.owns(alex.node.net().id(), 50_000, Owner::Uid(mine + 1));
    let (status, keyed, _) = browsed(&alex.node, ("POST", &at, path), Some(&origin)).await;
    assert_eq!((status, keyed), (401, false), "another account's program");
    wire.owns(alex.node.net().id(), 50_000, Owner::Uid(mine));
    let (status, keyed, body) = browsed(&alex.node, ("POST", &at, path), Some(&origin)).await;
    assert_eq!(
        (status, keyed),
        (200, true),
        "this account's browser: {body}"
    );
}

/// Bare `svrngs` at a terminal opens the home page in one line, as `svrngs open` does. Watched failing: 0ba18ef9's
/// two-line reminder, no browser.
#[tokio::test]
async fn bare_svrngs_at_a_terminal_opens_the_home_page() {
    let wire = Wire::default();
    let alex = computer(&wire, 2).await;
    let _held = cli::claim(alex.dir.path()).expect("svrngs running holds its data dir");
    let opener = Opener(Running(&alex), RefCell::default());
    let said = cli::answer(Verb::Run, &opener, &no_relay()).await;
    assert_eq!(said.unwrap(), "Your home page is open in your browser.\n");
    let handed = opener.1.borrow_mut().drain(..).collect::<Vec<_>>();
    assert_eq!(handed.len(), 1, "{handed:?}");
    let handed = handed[0].to_string_lossy();
    assert!(handed.contains("/svrngs-open?code="), "{handed}");
}

/// `method` of `path` at `host` asked of `node`'s routes as a local browser asks, `origin` its page's: status, whether
/// it got a key (`redeem`), body.
async fn browsed(
    node: &svrngs_node::node::Node,
    (method, host, path): (&str, &str, &str),
    origin: Option<&str>,
) -> (u16, bool, String) {
    let mut req = Request::builder()
        .method(method)
        .uri(path)
        .header("host", host);
    if let Some(origin) = origin {
        req = req.header("origin", origin);
    }
    let mut req = req.body(Body::empty()).unwrap();
    let caller = std::net::SocketAddr::from(([127, 0, 0, 1], 50_000));
    req.extensions_mut()
        .insert(axum::extract::ConnectInfo(caller));
    let answer = node.api_routes().oneshot(req).await.unwrap();
    let status = answer.status().as_u16();
    let body = axum::body::to_bytes(answer.into_body(), usize::MAX).await;
    let body = String::from_utf8_lossy(&body.unwrap()).into_owned();
    (status, body.contains("\"key\":"), body)
}

/// A second browser is told to run `svrngs open --print`; redeeming that open lets it in (give-session). Planted: the
/// open unread; the refusal line gone.
#[tokio::test]
async fn another_browser_is_told_how_to_come_in_and_can() {
    let wire = Wire::default();
    let alex = computer(&wire, 2).await;
    let host = format!("svrngs.localhost:{}", alex.node.api_addr().port());
    let (_, _, refused) = browsed(&alex.node, ("GET", &host, "/"), None).await;
    assert!(refused.contains("svrngs open --print"), "{refused}");
    assert!(
        refused.contains(&format!("while {} is on for it", svrngs_node::play::word())),
        "{refused}"
    );

    let verb = cli::parse(["svrngs", "open", "--print"].map(String::from)).unwrap();
    assert!(matches!(verb, Verb::Open(None, true)), "{verb:?}");
    let said = cli::answer(verb, &Running(&alex), &no_relay()).await;
    let said = said.expect("an open, shown");
    assert!(
        !said.contains("is open in your browser"),
        "nothing launched: {said}"
    );
    let open = said
        .split_once("within a minute: ")
        .map(|(_, at)| at.trim())
        .unwrap_or_else(|| panic!("no open shown: {said}"));
    let (at, path) = open
        .strip_prefix("http://")
        .unwrap()
        .split_once('/')
        .unwrap();
    let origin = format!("http://{at}");
    let path = format!("/{path}");
    let (status, keyed, body) = browsed(&alex.node, ("POST", at, &path), Some(&origin)).await;
    assert_eq!((status, keyed), (200, true), "the open lets it in: {body}");
}

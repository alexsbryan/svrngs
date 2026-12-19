// SPDX-License-Identifier: AGPL-3.0-or-later
//! Lend a service, U3's bar (PLAN §4): a member reaches a lent service as themselves, the lender's password added, and
//! it never leaves its 0600 store.
// What only the Unix-only tests here use is unused on Windows (issue #6).
#![cfg_attr(
    windows,
    allow(dead_code, unused_imports, unused_variables, unused_mut)
)]
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]
#[path = "common/made.rs"]
mod made;
use std::io::{Read, Write};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use svrngs_node::described::Rel;

use svrngs::cli::{self, Refusal, Refused, Said, Verb};
use svrngs::group::{self, Name};
use svrngs::share::{self, Share};
use svrngs_node::iroh::{EndpointAddr, MemoryLookup, RelayConfig};
use svrngs_node::lend::{LendName, Program as LentProgram};
use svrngs_node::link::{Link, KEPT_WORDS};
use svrngs_node::node::Node;
use svrngs_node::SigningKey;

/// Sam's password for Sam's own service: Jellyfin 12's form.
const SECRET: &str = r#"MediaBrowser Token="sams-own-1234""#;

fn no_relay() -> RelayConfig {
    RelayConfig {
        relay_urls: Vec::new(),
        n0_services: false,
        loopback_only: false,
    }
}

/// What `svrngs share <port> --kind <kind>` asks of the service at
/// `origin`, nothing else said.
fn share_of(origin: SocketAddr, kind: &str) -> Share {
    Share {
        port: std::num::NonZeroU16::new(origin.port()).unwrap(),
        name: None,
        kind: Some(LentProgram::parse(kind).unwrap()),
        limit: None,
        refused: Vec::new(),
        upload: None,
        reads: Vec::new(),
        declares: Default::default(),
        asks: None,
        sign_in: false,
        readers: false,
        raw: None,
        audience: svrngs_node::lend::Audience::Legacy,
        pid: None,
        replace: false,
        tells_origin: false,
    }
}

fn name(s: &str) -> Name {
    Name::parse(s).unwrap()
}

struct Computer {
    node: Node,
    dir: tempfile::TempDir,
}

async fn computer(seed: u8) -> Computer {
    let dir = tempfile::tempdir().unwrap();
    let key = SigningKey::from_bytes(&[seed; 32]);
    let node = Node::start(
        dir.path().to_path_buf(),
        key,
        &no_relay(),
        group::seed_text,
        "127.0.0.1:0".parse().unwrap(),
    )
    .await
    .expect("a node starts");
    Computer { node, dir }
}

/// Tell `who` the loopback addresses Sam's key resolves to, as address
/// lookup or a relay would outside one process.
fn knows(who: &Computer, sam: &Node) {
    let mut addr = EndpointAddr::new(sam.endpoint().id());
    for mut a in sam.endpoint().bound_sockets() {
        if a.ip().is_unspecified() {
            a.set_ip(if a.is_ipv4() {
                "127.0.0.1".parse().unwrap()
            } else {
                "::1".parse().unwrap()
            });
        }
        addr = addr.with_ip_addr(a);
    }
    let book = MemoryLookup::new();
    book.add_endpoint_info(addr);
    who.node.endpoint().address_lookup().unwrap().add(book);
}

/// A service keeping every request head it is sent, answering 200 `ok` with a description linked and any
/// `authorization` echoed.
async fn service() -> (SocketAddr, Arc<Mutex<Vec<String>>>) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let heads = Arc::new(Mutex::new(Vec::new()));
    let kept = heads.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                return;
            };
            let kept = kept.clone();
            tokio::spawn(async move {
                let mut head = Vec::new();
                while !head.ends_with(b"\r\n\r\n") {
                    let mut b = [0u8; 1];
                    if sock.read_exact(&mut b).await.is_err() {
                        return;
                    }
                    head.push(b[0]);
                }
                let head = String::from_utf8_lossy(&head).into_owned();
                let echo = header(&head, "authorization").unwrap_or_default();
                kept.lock().unwrap().push(head);
                let reply = format!(
                    "HTTP/1.1 200 OK\r\nX-Seen: {echo}\r\nLink: </openapi.json>; rel=\"service-desc\"\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok"
                );
                let _ = sock.write_all(reply.as_bytes()).await;
            });
        }
    });
    (addr, heads)
}

fn header(head: &str, name: &str) -> Option<String> {
    head.lines()
        .filter_map(|l| l.split_once(':'))
        .find(|(n, _)| n.trim().eq_ignore_ascii_case(name))
        .map(|(_, v)| v.trim().to_string())
}

/// The http address a printed line names, if any.
fn address_in(line: &str) -> Option<String> {
    line.split_whitespace()
        .find(|w| w.starts_with("http://"))
        .map(str::to_string)
}

/// Nothing a person reads uses a word DESIGN §1 keeps from them; a path a line reports is the person's own, so it is
/// not judged.
fn plain(said: &[String]) {
    for line in said {
        let words = line.split_whitespace().filter(|w| !w.starts_with('/'));
        let lower = words.collect::<Vec<_>>().join(" ").to_lowercase();
        for word in KEPT_WORDS {
            assert!(!lower.contains(word), "{line:?} says {word}");
        }
    }
}

#[test]
fn plain_judges_svrngs_s_words_and_not_a_path_it_reports() {
    plain(&["Lent pad: share-1 in /Users/sam/dev/relay-link/crates/svrngs.".into()]);
    let said = ["The relay closed.".to_string()];
    assert!(
        std::panic::catch_unwind(|| plain(&said)).is_err(),
        "a kept word in svrngs's words is caught"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn sam_shares_and_alex_reaches_it_as_alex_until_sam_stops() {
    let sam = computer(1).await;
    let (seed, printed) = made::new_group(&sam.node, name("house"), name("Sam"), None, &[])
        .await
        .expect("Sam makes house");
    let alex = computer(2).await;
    knows(&alex, &sam.node);
    let link = Link::parse(&printed.client).unwrap();
    made::join_group(&alex.node, &link, &name("Alex"))
        .await
        .expect("Alex is let in");

    // ── Sam shares the service on its port, as `svrngs share <port> --kind pad`.
    let (origin, heads) = service().await;
    let lent_to = svrngs_node::lend::Audience::Selected(vec![seed.id()]);
    let asked = Share {
        audience: lent_to,
        pid: None,
        replace: false,
        tells_origin: false,
        ..share_of(origin, "pad")
    };
    let mut lend = share::lend_of(&asked, share::well_known_kind(asked.port), "")
        .expect("something listens there, and its kind is given");
    svrngs_node::node::approve(&mut lend);
    svrngs_node::lend::declare(
        sam.dir.path(),
        &lend,
        Some((svrngs_node::lend::SECRET_HEADER, SECRET)),
    )
    .unwrap();
    // Sam's yes reads the links its service gives on `/`, kept in the lend's file, dated.
    let links = svrngs_node::described::keep(sam.dir.path(), &lend).await;
    let desc = |l: &svrngs_node::described::Links| {
        l.paths
            .get(&Rel::ServiceDesc)
            .map(|p| p.as_str().to_string())
    };
    assert_eq!(
        links.as_ref().and_then(desc).as_deref(),
        Some("/openapi.json")
    );
    let mut said = vec![Said::Shared {
        open: "House".into(),
        lend: Box::new(lend.clone()),
        answers: Vec::new(),
        secret: true,
        accounts: None,
        client: None,
        issuer: None,
        terms: Some(Default::default()),
    }
    .to_string()];

    // ── Alex's bare command: "Sam's pad", at an address on Alex's computer.
    let running = cli::running(alex.dir.path(), &alex.node).await.to_string();
    said.push(running.clone());
    let line = running
        .lines()
        .find(|l| l.starts_with("Sam's pad"))
        .unwrap_or_else(|| panic!("Alex is not told of Sam's pad: {running:?}"));
    let address = address_in(line).expect("an address to open");
    // Alex's list carries the links Sam's computer read at its yes, never asking the service.
    let listed = alex.node.lends().await.lent;
    let row = listed
        .iter()
        .find(|l| l.offered.name == lend.name)
        .expect("Sam's pad is listed");
    assert_eq!(
        row.offered.links.as_ref().and_then(desc).as_deref(),
        Some("/openapi.json"),
        "{row:?}"
    );
    // The lend's origin on Alex's computer (u5-2): `<label>.localhost`, on
    // the port Alex's apps reach the groups at.
    let host = address
        .strip_prefix("http://")
        .and_then(|a| a.strip_suffix(&format!(":{}/", alex.node.api_addr().port())))
        .unwrap_or_else(|| panic!("an origin on Alex's computer: {address}"));
    assert!(host.ends_with(".localhost"), "{address}");

    // A program Alex runs, asking as Alex (give-session).
    let notes = axum::http::Request::get("/notes?x=1")
        .header("host", format!("{host}:{}", alex.node.api_addr().port()))
        .header("x-svrngs-person", "Sam");
    let notes = notes.body(String::new()).unwrap();
    let answer =
        svrngs_node::node::as_you_at(alex.node.api_addr(), &alex.node.token(), notes).await;
    assert_eq!(answer.status(), 200);
    for (n, v) in answer.headers() {
        assert!(
            !v.as_bytes()
                .windows(SECRET.len())
                .any(|w| w == SECRET.as_bytes()),
            "Alex received Sam's password in {n}"
        );
    }
    assert_eq!(answer.body(), "ok");
    let head = heads
        .lock()
        .unwrap()
        .last()
        .cloned()
        .expect("Sam's service was asked");
    assert!(head.starts_with("GET /notes?x=1 HTTP/1.1"), "{head}");
    assert_eq!(
        header(&head, "x-svrngs-person").as_deref(),
        Some("Alex"),
        "{head}"
    );
    assert_eq!(
        header(&head, "authorization").as_deref(),
        Some(SECRET),
        "{head}"
    );

    // ── Sam stops; Alex's next ask lists nothing of Sam's.
    let sams = sam.dir.path().to_path_buf();
    let stopped = (cli::unshare(&sams, &lend.name, &[]).await).expect("Sam lent pad");
    assert_eq!(stopped, Said::Unshared(lend.name.clone()));
    said.push(stopped.to_string());
    let again = cli::running(alex.dir.path(), &alex.node).await.to_string();
    assert!(
        !again.contains("Sam's"),
        "a stopped share is still listed: {again:?}"
    );
    said.push(again);
    let refused = cli::unshare(&sams, &lend.name, &[]).await.unwrap_err();
    assert_eq!(refused.exit_code(), 1);
    said.push(refused.to_string());
    for r in [
        Refusal::Refused(Refused::Share(share::ShareRefusal::NothingListens(
            asked.port,
        ))),
        Refusal::Refused(Refused::Share(share::ShareRefusal::NoKind(asked.port))),
    ] {
        said.push(r.to_string());
    }
    plain(&said);
    let _ = seed;
    sam.node.endpoint().close().await;
    alex.node.endpoint().close().await;
}

/// llama-server lent by kind refuses routes showing others' chats or changing it for all
/// (svrn-docs rings/demo/runs/start/2026-10-13/README.md §3-4).
#[tokio::test(flavor = "multi_thread")]
async fn llama_server_lent_by_its_kind_keeps_back_what_shows_one_person_s_chats() {
    let sam = computer(3).await;
    let (lab, printed) = made::new_group(&sam.node, name("Lab"), name("Sam"), None, &[])
        .await
        .expect("Sam makes Lab");
    let alex = computer(4).await;
    knows(&alex, &sam.node);
    let link = Link::parse(&printed.client).unwrap();
    made::join_group(&alex.node, &link, &name("Alex"))
        .await
        .expect("Alex is let in");

    let (origin, heads) = service().await;
    let lent_to = svrngs_node::lend::Audience::Selected(vec![lab.id()]);
    let asked = Share {
        audience: lent_to,
        pid: None,
        replace: false,
        tells_origin: false,
        ..share_of(origin, "llama-server")
    };
    let mut lend = share::lend_of(&asked, share::well_known_kind(asked.port), "")
        .expect("something listens there, and its kind is given");
    svrngs_node::node::approve(&mut lend);
    svrngs_node::lend::declare(sam.dir.path(), &lend, None).unwrap();
    let shared = Said::Shared {
        open: "House".into(),
        lend: Box::new(lend.clone()),
        answers: Vec::new(),
        secret: false,
        accounts: None,
        client: None,
        issuer: None,
        terms: Some(Default::default()),
    }
    .to_string();

    let running = cli::running(alex.dir.path(), &alex.node).await.to_string();
    let address = running
        .lines()
        .find(|l| l.starts_with("Sam's llama-server"))
        .and_then(address_in)
        .unwrap_or_else(|| panic!("Alex is not told of Sam's llama-server: {running:?}"));
    let host = address
        .strip_prefix("http://")
        .and_then(|a| a.split_once(':'))
        .map(|(h, _)| h.to_string())
        .unwrap();
    let (api, token) = (alex.node.api_addr(), alex.node.token());
    let at = format!("{host}:{}", api.port());
    let ask = |method: &str, path: &str| {
        let asked = axum::http::Request::builder().method(method).uri(path);
        let asked = asked.header("host", &at).body(String::new()).unwrap();
        svrngs_node::node::as_you_at(api, &token, asked)
    };

    let kept = [
        ("GET", "/slots", "/slots"),
        ("POST", "/slots/0?action=save", "/slots"),
        ("GET", "/v1/stream?conv_id=cy-conv-1", "/v1/stream"),
        ("DELETE", "/v1/stream?conv_id=cy-conv-2", "/v1/stream"),
        ("POST", "/v1/streams/lookup", "/v1/streams"),
        (
            "POST",
            "/v1/chat/completions/control",
            "/v1/chat/completions/control",
        ),
        ("GET", "/lora-adapters", "/lora-adapters"),
        ("POST", "/lora-adapters", "/lora-adapters"),
        ("GET", "/metrics", "/metrics"),
        ("GET", "/tools", "/tools"),
        ("POST", "/tools", "/tools"),
        ("GET", "/cors-proxy?url=http://example.com/", "/cors-proxy"),
        ("POST", "/models/load", "/models"),
        ("POST", "/models/unload", "/models"),
        ("GET", "/models/sse", "/models"),
    ];
    for (method, path, under) in kept {
        let answer = ask(method, path).await;
        let (status, why) = (
            answer.status(),
            answer.headers().get("x-svrngs-refused").cloned(),
        );
        let body = String::from_utf8_lossy(answer.body()).into_owned();
        assert_eq!(
            (status.as_u16(), why.as_ref().and_then(|v| v.to_str().ok())),
            (403, Some("kept")),
            "{method} {path} was not kept back: {body}"
        );
        assert!(
            body.contains(&format!("llama-server is lent without {under}")),
            "{method} {path}: {body}"
        );
    }
    assert!(
        heads.lock().unwrap().is_empty(),
        "a route kept back reached llama-server"
    );

    let answered = [
        ("GET", "/"),
        ("GET", "/props"),
        ("GET", "/health"),
        ("GET", "/v1/models"),
        ("POST", "/v1/chat/completions"),
        ("POST", "/chat/completions"),
        ("POST", "/completion"),
        ("POST", "/v1/completions"),
        ("POST", "/v1/chat/completions/input_tokens"),
        ("POST", "/v1/responses"),
        ("POST", "/v1/embeddings"),
        ("POST", "/tokenize"),
        ("POST", "/apply-template"),
    ];
    for (method, path) in answered {
        let answer = ask(method, path).await;
        assert_eq!(answer.status(), 200, "{method} {path} was refused");
        assert_eq!(answer.body(), "ok", "{method} {path}");
    }
    assert_eq!(heads.lock().unwrap().len(), answered.len());
    assert!(
        shared.contains("They cannot open /slots, "),
        "Sam is not told what is kept back: {shared}"
    );
    plain(&[shared, running]);
    sam.node.endpoint().close().await;
    alex.node.endpoint().close().await;
}

/// The password has no flag: `share` refuses one, whatever it is called.
#[test]
fn share_takes_no_password_on_the_command_line() {
    let argv = |rest: &[&str]| {
        std::iter::once("svrngs".to_string())
            .chain(rest.iter().map(|s| s.to_string()))
            .collect::<Vec<_>>()
    };
    for flag in ["--secret", "--password", "--token", "--authorization"] {
        assert!(
            cli::parse(argv(&["share", "8096", flag, "x"])).is_err(),
            "{flag} is taken"
        );
    }
    let Ok(Verb::Share(asked, _, _, _, _, _)) = cli::parse(argv(&[
        "share", "8096", "--name", "box", "--limit", "2", "--refuse", "/admin",
    ])) else {
        panic!("share parses");
    };
    assert_eq!(asked.name, Some(LendName::parse("box").unwrap()));
    assert_eq!(asked.limit.map(|l| l.get()), Some(2));
    assert_eq!(asked.refused.len(), 1);
    assert_eq!(asked.upload, None, "no upload stated, none declared");
    assert!(cli::parse(argv(&["new", "x", "--limit", "2"])).is_err());
    let Ok(Verb::Share(asked, _, _, _, _, _)) =
        cli::parse(argv(&["share", "8096", "--upload", "30"]))
    else {
        panic!("share parses an upload");
    };
    assert_eq!(asked.upload.map(|u| u.bps()), Some(30_000_000));
    for bad in ["0", "-3", "fast", "2.5"] {
        assert!(
            cli::parse(argv(&["share", "8096", "--upload", bad])).is_err(),
            "--upload {bad} is not an upload"
        );
    }
    assert!(cli::parse(argv(&["link", "x", "--upload", "30"])).is_err());
    // The kinds a lend reads (u5-2), each said again for more.
    let Ok(Verb::Share(asked, _, _, _, _, _)) = cli::parse(argv(&[
        "share", "8096", "--reads", "films", "--reads", "music",
    ])) else {
        panic!("share parses what it reads");
    };
    let reads: Vec<&str> = asked.reads.iter().map(|k| k.as_str()).collect();
    assert_eq!(reads, ["films", "music"]);
    assert!(cli::parse(argv(&["share", "8096", "--reads", "a/b"])).is_err());
    assert!(cli::parse(argv(&["new", "x", "--reads", "films"])).is_err());
    // The hook's `--sign-in` is gone; `share_refuses_a_sign_in_the_lender_ran_itself` holds it.
    assert!(cli::parse(argv(&["room", "x", "--sign-in", "9000"])).is_err());
}

/// `share --sign-in <port>` is refused in a person's words (oidc-hook-cut); the flag still reads its value. Planted:
/// the arm removed.
#[test]
fn share_refuses_a_sign_in_the_lender_ran_itself() {
    let argv = |rest: &[&str]| {
        std::iter::once("svrngs".to_string())
            .chain(rest.iter().map(|s| s.to_string()))
            .collect::<Vec<_>>()
    };
    let gone = "--sign-in is gone: svrngs no longer runs a program of yours to sign people in; sign-in with svrngs is the door's own";
    assert_eq!(
        cli::parse(argv(&["share", "8096", "--sign-in", "9000"])).err(),
        Some(gone.to_string())
    );
    assert_eq!(
        cli::parse(argv(&["share", "8096", "--sign-in"])).err(),
        Some("--sign-in wants a value".to_string()),
        "the retired flag still reads its value"
    );
    assert_eq!(
        cli::parse(argv(&["share", "8096", "--sign-in", "0"])).err(),
        Some(gone.to_string()),
        "the value is never read as a port"
    );
}

/// `share --ask "<words>"` keeps the lender's words whole in the declaration (sup-2 (a)); empty or control-character
/// words are refused.
#[tokio::test]
async fn a_lend_that_asks_keeps_its_lender_s_words() {
    let argv = |rest: &[&str]| {
        std::iter::once("svrngs".to_string())
            .chain(rest.iter().map(|s| s.to_string()))
            .collect::<Vec<_>>()
    };
    let words = "the app receives ranked suggestions; your history stays where it is";
    let Ok(Verb::Share(asked, _, _, _, _, _)) =
        cli::parse(argv(&["share", "8096", "--ask", words]))
    else {
        panic!("share parses what it asks");
    };
    assert_eq!(asked.asks.as_deref(), Some(words));
    for bad in ["", "  ", "a\nb"] {
        assert!(
            cli::parse(argv(&["share", "8096", "--ask", bad])).is_err(),
            "{bad:?}"
        );
    }
    assert!(cli::parse(argv(&["link", "x", "--ask", words])).is_err());
    let dir = tempfile::tempdir().unwrap();
    let mut lend = share::lend_of(&asked, Some(LentProgram::parse("taste").unwrap()), "").unwrap();
    svrngs_node::node::approve(&mut lend);
    svrngs_node::lend::declare(dir.path(), &lend, None).unwrap();
    let name = LendName::parse("taste").unwrap();
    let read = svrngs_node::lend::read(dir.path(), &name).unwrap().unwrap();
    assert_eq!(
        read.terms.asks.as_deref(),
        Some(words),
        "the words come back whole"
    );
    let said = Said::Shared {
        open: "House".into(),
        lend: Box::new(read),
        answers: Vec::new(),
        secret: false,
        accounts: None,
        client: None,
        issuer: None,
        terms: Some(Default::default()),
    };
    assert!(said.to_string().contains(words), "{said}");
    cli::unshare(&dir.path().to_path_buf(), &name, &[])
        .await
        .unwrap();
    assert!(svrngs_node::lend::read(dir.path(), &name)
        .unwrap()
        .is_none());
}

#[path = "common/program.rs"]
mod program;
#[path = "../../svrngs-node/tests/common/timing.rs"]
mod timing;
use program::Program;
#[path = "common/as_main.rs"]
mod as_main;

/// svrngs itself, as [`Program`] runs it (common/as_main.rs).
#[test]
#[ignore = "a process of its own: Program runs it as svrngs"]
fn svrngs_here() {
    as_main::main()
}

/// Every file under `dir` but `except`, by path, holding `needle`.
fn holding(dir: &Path, needle: &[u8], except: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path != except {
                let mut bytes = Vec::new();
                if std::fs::File::open(&path)
                    .and_then(|mut f| f.read_to_end(&mut bytes))
                    .is_ok()
                    && bytes.windows(needle.len()).any(|w| w == needle)
                {
                    found.push(path.display().to_string());
                }
            }
        }
    }
    found
}

#[cfg(unix)]
fn mode(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

/// A typo matching no `keeps:` row loses every protection (CAPABILITY_CONNECTIONS §3): share names the likely row or
/// says check the spelling.
#[test]
fn a_misspelled_program_is_told_at_share_time() {
    let told = |name: &str| share::unrecognized(&LentProgram::parse(name).unwrap());
    assert_eq!(
        told("jellyfin"),
        None,
        "a name the table knows needs no word"
    );
    for (name, ends) in [
        ("llama-sever", " Did you mean llama-server?"),
        ("Jellyfin", " Did you mean jellyfin?"),
        ("jellyfim", " Did you mean jellyfin?"),
        ("wiki", ""),
    ] {
        let said = format!("svrngs doesn't know {name}, so your friends can reach every part of it that its own sign-in allows.{ends}");
        assert_eq!(told(name), Some(said), "{name}");
    }
}

/// A lender's answer (can-73253e18435e): Enter keeps what is offered, `-` none, paths replace it; a saved file keeps
/// its other rows.
#[test]
fn a_lender_s_answer_replaces_the_paths_and_a_saved_file_keeps_its_other_rows() {
    use svrngs_node::lend::RefusedPath;
    let path = |p: &str| RefusedPath::parse(p).unwrap();
    let offered = vec![path("/api/delete")];
    assert_eq!(share::kept_answer("", offered.clone()).unwrap(), offered);
    assert!(share::kept_answer(" - ", offered.clone())
        .unwrap()
        .is_empty());
    let typed = share::kept_answer("/a, /b", offered.clone()).unwrap();
    assert_eq!(typed, [path("/a"), path("/b")]);
    assert!(
        share::kept_answer("api", offered).is_err(),
        "a path starts with /"
    );
    let ollama = LentProgram::parse("ollama").unwrap();
    let file = "# Lab's\n- ollama keeps: /old\n- ollama sends: POST /api/chat\n";
    assert_eq!(
        share::with_kept(&ollama, file, &[path("/api/delete")]),
        "# Lab's\n- ollama sends: POST /api/chat\n- ollama keeps: /api/delete\n"
    );
    let last = [path("/api/delete"), path("/admin")];
    let (kept, reopened) = share::stronger(&[path("/api")], &last);
    assert_eq!(kept, [path("/api"), path("/admin")]);
    assert_eq!(reopened, [path("/admin")], "/api covers /api/delete");
    assert!(share::asks_paths(&ollama, None));
    let llama = LentProgram::parse("llama-server").unwrap();
    assert!(!share::asks_paths(&llama, None), "svrngs ships its terms");
}

/// A 127.0.0.1 listener that accepts and holds each connection: on a Mac share reads a program's owner from a socket it
/// accepted (svrngs-node uid.rs).
fn accepting() -> std::net::TcpListener {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let taking = listener.try_clone().unwrap();
    std::thread::spawn(move || {
        let held: Vec<_> = taking.incoming().map_while(Result::ok).collect();
        drop(held);
    });
    listener
}

/// `svrngs share` with no terminal declares to the svrngs running here; with none it exits 3, starting none (§15.7
/// row 14). Plant: it runs svrngs.
#[cfg(unix)]
#[test]
fn share_with_no_terminal_asks_the_svrngs_running_here_and_starts_none() {
    let dir = tempfile::tempdir().unwrap();
    let logs = tempfile::tempdir().unwrap();
    let (first, second) = (accepting(), accepting());
    let (p1, p2) = (
        first.local_addr().unwrap().port().to_string(),
        second.local_addr().unwrap().port().to_string(),
    );

    holds_lab(dir.path(), logs.path());
    let argv1 = ["share", p1.as_str(), "--kind", "pad", "--group", "Lab"];
    assert!(!argv1.iter().any(|a| a.contains("sams-own")));
    let mut alone = Program::start(
        dir.path(),
        &logs.path().join("alone"),
        &argv1,
        &format!("{SECRET}\n"),
    );
    // Waited on, never forever: a share that runs svrngs itself is killed and read as such.
    let ended = (0..100).find_map(|_| {
        std::thread::sleep(Duration::from_millis(100));
        alone.child.try_wait().unwrap()
    });
    if ended.is_none() {
        let _ = alone.child.kill();
    }
    let (code, said) = alone.ends();
    let log = std::fs::read_to_string(logs.path().join("alone")).unwrap();
    assert_eq!(code, 3, "{said:?} {log}");
    assert!(
        log.contains("svrngs is not running on this computer"),
        "{log}"
    );
    assert!(
        !dir.path().join("lends/pad.json").exists(),
        "nothing was shared"
    );

    let mut running = runs(dir.path(), &logs.path().join("running"));
    let (code, said) = Program::start(
        dir.path(),
        &logs.path().join("first"),
        &argv1,
        &format!("{SECRET}\n"),
    )
    .ends();
    assert_eq!(code, 0, "{said:?}");
    assert!(
        said.iter().any(|l| l.starts_with("You lend pad (port")
            && l.contains("to Lab, as many")
            && l.contains("as many at once as want it")),
        "{said:?}"
    );
    let first_said = said;

    let argv2 = [
        "share",
        p2.as_str(),
        "--program",
        "box",
        "--limit",
        "2",
        "--group",
        "Lab",
    ];
    let (code, said) = Program::start(
        dir.path(),
        &logs.path().join("second"),
        &argv2,
        "the-boxs-own\n",
    )
    .ends();
    assert_eq!(code, 0, "{said:?}");
    assert!(
        said.iter()
            .any(|l| l.contains("svrngs is running here already")),
        "{said:?}"
    );
    assert!(
        said.iter()
            .any(|l| l.starts_with("You lend box (port") && l.ends_with("up to 2 people at once.")),
        "{said:?}"
    );
    assert!(
        said.iter()
            .any(|l| l == "svrngs doesn't know box, so your friends can reach every part of it that its own sign-in allows."),
        "a name the table does not know is told at share time: {said:?}"
    );
    assert!(
        !said.iter().any(|l| l.contains("Leave this running")),
        "{said:?}"
    );
    let said: Vec<String> = said.into_iter().chain(first_said).collect();

    let _ = running.child.kill();
    let (_, seen) = running.ends();

    for (lend, secret) in [("pad", SECRET), ("box", "the-boxs-own")] {
        let store = dir.path().join("secrets/lends").join(lend);
        let file = store.join("authorization");
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            secret,
            "{lend}'s password, as typed at the prompt"
        );
        assert_eq!(mode(&file), 0o600, "{lend}");
        assert_eq!(mode(&store), 0o700, "{lend}");
        assert!(
            dir.path()
                .join("lends")
                .join(format!("{lend}.json"))
                .exists(),
            "{lend} is declared"
        );
        assert_eq!(
            holding(dir.path(), secret.as_bytes(), &file),
            Vec::<String>::new(),
            "{lend}'s password is in a file outside its store"
        );
        assert_eq!(
            holding(logs.path(), secret.as_bytes(), Path::new("")),
            Vec::<String>::new(),
            "{lend}'s password is in a log line"
        );
        for line in seen.iter().chain(&said) {
            assert!(
                !line.contains(secret),
                "{lend}'s password was printed: {line}"
            );
        }
    }
    let log = std::fs::read_to_string(logs.path().join("first")).unwrap();
    assert!(
        log.contains("share: the lend decided"),
        "the log is traced at all, or the scan above proves nothing"
    );
    plain(&seen);
    drop((first, second));
}

/// svrngs over `dir` with no terminal, as a login runs it, running until it is killed.
fn runs(dir: &Path, log: &Path) -> Program {
    let mut running = Program::start(dir, log, &[], "");
    running.until("Leave this running");
    running
}

/// Sam's computer at `dir` holds Lab, made as `svrngs new Lab --as Sam`
/// makes it: `share` lends only to a group it names (LENDING_SCOPE).
fn holds_lab(dir: &Path, logs: &Path) {
    let mut made = Program::start(dir, &logs.join("new"), &["new", "Lab", "--as", "Sam"], "");
    made.until("Leave this running");
    let _ = made.child.kill();
    let _ = made.ends();
}

/// What svrngs running over `dir` answers `GET /v1/room`, at the API it
/// wrote, asked as you, as the home page reads it.
fn room_of(dir: &Path) -> serde_json::Value {
    let api = std::fs::read_to_string(dir.join("api")).unwrap();
    let token = std::fs::read_to_string(dir.join("token")).unwrap();
    let mut sock = std::net::TcpStream::connect(api.trim().trim_start_matches("http://")).unwrap();
    let code = svrngs_node::node::as_you_on_std(&mut sock, &token);
    let ask =
        format!("GET /v1/room HTTP/1.1\r\nHost: 127.0.0.1\r\n{code}Connection: close\r\n\r\n");
    sock.write_all(ask.as_bytes()).unwrap();
    let mut answer = String::new();
    sock.read_to_string(&mut answer).unwrap();
    let body = answer.split("\r\n\r\n").nth(1).unwrap_or_default();
    serde_json::from_str(body).unwrap_or_else(|_| panic!("the room said {answer:?}"))
}

/// `svrngs room` asks the running svrngs and leaves; the room stays on across a restart. Planted, watched failing:
/// cli.rs at e01c070a.
#[cfg(unix)]
#[test]
fn room_asks_svrngs_running_here_and_keeps_it_across_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let logs = tempfile::tempdir().unwrap();
    let pad = accepting();
    let port = pad.local_addr().unwrap().port().to_string();
    holds_lab(dir.path(), logs.path());
    let argv = ["share", port.as_str(), "--kind", "pad", "--group", "Lab"];
    let mut running = runs(dir.path(), &logs.path().join("running"));
    let (code, said) =
        Program::start(dir.path(), &logs.path().join("share"), &argv, "pads\n").ends();
    assert_eq!(code, 0, "{said:?}");
    let told = "Whenever svrngs runs here, these are exposed to this computer's WiFi: anyone on it can open them as you; nobody off it can. Each stays on the WiFi where you exposed it, until you close it on your home page.";

    let (code, said) =
        Program::start(dir.path(), &logs.path().join("room"), &["room", "pad"], "").ends();
    eprintln!("svrngs room pad, svrngs running: {said:#?}");
    assert_eq!(code, 0, "{said:?}");
    assert!(said.iter().any(|l| l.starts_with(told)), "{said:?}");
    let line = said
        .iter()
        .find(|l| l.starts_with("Sam's pad: "))
        .expect("pad said");
    assert!(
        !said.iter().any(|l| l.contains("Leave this running")),
        "{said:?}"
    );
    let room = room_of(dir.path());
    assert_eq!(room[0]["name"], "pad", "{room}");
    assert_eq!(&room[0]["said"], &line["Sam's pad: ".len()..], "{room}");
    let _ = running.child.kill();
    running.ends();

    let mut again = Program::start(dir.path(), &logs.path().join("again"), &[], "");
    again.until("Leave this running");
    // Its owner reads the network as it starts, the moment after.
    let (mut kept, began) = (room_of(dir.path()), std::time::Instant::now());
    while kept[0]["served"] != room[0]["served"] && began.elapsed() < timing::HANG_GUARD {
        std::thread::sleep(Duration::from_millis(100));
        kept = room_of(dir.path());
    }
    assert_eq!(kept[0]["served"], room[0]["served"], "{kept}");
    if let Some(at) = room[0]["served"]["at"].as_str() {
        let at: std::net::SocketAddr = at.parse().unwrap();
        assert!(
            std::net::TcpStream::connect_timeout(&at, timing::HANG_GUARD).is_ok(),
            "not served again at {at}"
        );
    }
    let _ = again.child.kill();
    again.ends();

    let mut alone = Program::start(dir.path(), &logs.path().join("alone"), &["room", "pad"], "");
    alone.until("Leave this running");
    assert!(
        alone.seen.iter().any(|l| l.starts_with(told)),
        "{:?}",
        alone.seen
    );
    assert!(alone.seen.iter().any(|l| l == line), "{:?}", alone.seen);
    let _ = alone.child.kill();
    alone.ends();
    drop(pad);
}

/// A stand-in sign-in on `listener`: each request's head and body kept,
/// answered `AccessToken` `tok-1` when its body holds `pw-1`, else 401.
fn sign_in_stand_in(listener: std::net::TcpListener) -> Arc<Mutex<Vec<(String, String)>>> {
    use std::io::Write;
    let asked = Arc::new(Mutex::new(Vec::new()));
    let kept = asked.clone();
    std::thread::spawn(move || {
        for sock in listener.incoming().flatten() {
            let kept = kept.clone();
            // Each connection its own thread, as a real server: a quiet one never stalls the next accept.
            std::thread::spawn(move || {
                let mut sock = std::io::BufReader::new(sock);
                let mut head = String::new();
                while !head.ends_with("\r\n\r\n") {
                    if std::io::BufRead::read_line(&mut sock, &mut head).unwrap_or(0) == 0 {
                        break;
                    }
                }
                let length = header(&head, "content-length").and_then(|l| l.parse().ok());
                let mut body = vec![0; length.unwrap_or(0)];
                let _ = sock.read_exact(&mut body);
                let body = String::from_utf8_lossy(&body).into_owned();
                let (status, answer) = match body.contains("pw-1") {
                    true => ("200 OK", r#"{"AccessToken":"tok-1"}"#),
                    false => ("401 Unauthorized", ""),
                };
                let n = answer.len();
                let reply = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {n}\r\nConnection: close\r\n\r\n{answer}"
                );
                let _ = sock.get_mut().write_all(reply.as_bytes());
                if !head.is_empty() {
                    kept.lock().unwrap().push((head, body));
                }
            });
        }
    });
    asked
}

/// `share --kind jellyfin --readers` signs in once (MOVIE_NIGHT_FOR_TEN): the readers' token kept owner-only, the
/// password nowhere.
#[cfg(unix)]
#[test]
fn share_readers_signs_in_once_and_keeps_what_readers_are_let_in_with() {
    let dir = tempfile::tempdir().unwrap();
    let logs = tempfile::tempdir().unwrap();
    let stand_in = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = stand_in.local_addr().unwrap().port().to_string();
    let asked = sign_in_stand_in(stand_in);
    holds_lab(dir.path(), logs.path());
    let args = [
        "share",
        &port,
        "--kind",
        "jellyfin",
        "--group",
        "Lab",
        "--readers",
    ];
    let readers = dir
        .path()
        .join("secrets/lends/jellyfin/readers/authorization");

    let mut running = runs(dir.path(), &logs.path().join("running"));
    let wrong = Program::start(
        dir.path(),
        &logs.path().join("wrong"),
        &args,
        "group\nnot-it\n",
    );
    let (code, seen) = wrong.ends();
    assert_eq!(code, 1, "{seen:?}");
    let said = std::fs::read_to_string(logs.path().join("wrong")).unwrap();
    let words = "jellyfin's readers were not let in: it did not take that name and password";
    assert!(said.contains(words), "{said}");
    assert!(
        !readers.exists(),
        "a wrong password kept something for readers"
    );

    let log = logs.path().join("right");
    let (code, seen) = Program::start(dir.path(), &log, &args, "group\npw-1\n").ends();
    assert_eq!(code, 0, "{seen:?}");
    let _ = running.child.kill();
    running.ends();
    let said = std::fs::read_to_string(&log).unwrap();
    let words = "Apps that read jellyfin are let in as that account";
    assert!(said.contains(words), "{said}");
    assert_eq!(
        std::fs::read_to_string(&readers).unwrap(),
        r#"MediaBrowser Token="tok-1""#
    );
    assert_eq!(mode(&readers), 0o600);
    let (head, body) = asked
        .lock()
        .unwrap()
        .last()
        .cloned()
        .expect("the sign-in was asked");
    assert!(
        head.starts_with("POST /Users/AuthenticateByName HTTP/1.1\r\n"),
        "{head}"
    );
    assert!(
        header(&head, "authorization")
            .is_some_and(|a| a.starts_with(r#"MediaBrowser Client="svrngs""#)),
        "{head}"
    );
    let body: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(
        body,
        serde_json::json!({ "Username": "group", "Pw": "pw-1" })
    );
    assert_eq!(
        holding(dir.path(), b"pw-1", Path::new("")),
        Vec::<String>::new()
    );
    assert!(
        !std::fs::read_to_string(&log).unwrap().contains("pw-1"),
        "the password was logged"
    );
    assert!(
        !seen.iter().any(|l| l.contains("pw-1")),
        "the password was said"
    );
}

/// A `sends:` is kept only on its lender's yes (CONTRACTS.md §2): share with no terminal to answer y keeps apps
/// read-only and says how to say yes.
#[cfg(unix)]
#[test]
fn a_send_is_kept_only_on_its_lender_s_yes() {
    let dir = tempfile::tempdir().unwrap();
    let logs = tempfile::tempdir().unwrap();
    let stand_in = accepting();
    let port = stand_in.local_addr().unwrap().port().to_string();
    let log = logs.path().join("share");
    holds_lab(dir.path(), logs.path());
    let mut running = runs(dir.path(), &logs.path().join("running"));
    let shared = Program::start(
        dir.path(),
        &log,
        &[
            "share",
            port.as_str(),
            "--program",
            "llama-server",
            "--group",
            "Lab",
        ],
        "\n",
    );
    assert_eq!(shared.ends().0, 0);
    let _ = running.child.kill();
    let _ = running.ends();
    let declared = std::fs::read_to_string(dir.path().join("lends/llama-server.json")).unwrap();
    assert!(!declared.contains("sends"), "{declared}");
    let log = std::fs::read_to_string(&log).unwrap();
    assert!(
        log.contains("Apps your friends open on their computers can only read llama-server, not send to it at /v1/embeddings and /v1/chat/completions; people in your group still use all of it that isn't kept back. To let apps send, run this again in a terminal and type y."),
        "its lender is told: {log}"
    );
    assert!(
        log.contains("cli: share — its lender's yes to apps sending to it, or none"),
        "the branch is traced: {log}"
    );
    drop(stand_in);
}

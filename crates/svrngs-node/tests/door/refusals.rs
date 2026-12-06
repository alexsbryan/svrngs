// SPDX-License-Identifier: AGPL-3.0-or-later
//! Each family of the door's refusals, decided before the lend's service
//! is asked: one crossing, A's door on one wire (common/on_wire.rs), its
//! services answered there (harness 2), holding that `lend_for`,
//! `holder_of`, `choices::check`, the acceptor and the listing routes ask
//! the decisions `src/door/tests.rs`, `src/door/choices/tests.rs`,
//! `src/door/limit/tests.rs`, `src/lend/tests.rs` and `src/node/tests.rs`
//! judge on their own, and answer by them. Each step names the test it came
//! from, retired at its move (docs/seams.tsv).

use super::*;
use svrngs_core::alpn::Alpn;
use svrngs_node::door::limit::WINDOW;
use svrngs_node::door::SHARE_HEADER;

const WORDS: &str = "the app receives ranked suggestions; your history stays where it is";
/// A third of 30 Mbit/s, in bits a second.
const A_THIRD: &str = "10000000";

/// `path` posted through `at` with a JSON `body`, `headers` added.
async fn post(at: SocketAddr, path: &str, headers: &str, body: &str) -> Reply {
    raw_to(
        at,
        format!(
            "POST {path} HTTP/1.1\r\nHost: local\r\n{headers}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        ),
    )
    .await
}

/// That `reply` is svrngs's refusal `want`, `status`, saying `words`.
fn refused(reply: &Reply, status: u16, want: &str, words: &str) {
    assert_eq!(reply.status, status, "{want}: {}", reply.text);
    assert_eq!(kind(reply).as_deref(), Some(want), "{}", reply.text);
    assert!(reply.text.contains(words), "{words}: {}", reply.text);
}

/// What A lends, as the dialer at `at` asks with `marker`.
async fn listed(at: SocketAddr, marker: &str) -> (u16, serde_json::Value) {
    let reply = ask(at, "GET", "/lends", marker).await;
    let body = reply.text.split_once("\r\n\r\n").map_or("", |(_, b)| b);
    (reply.status, serde_json::from_str(body).unwrap_or_default())
}

/// What `at` answers `request` on its connection, every byte: none when it
/// closes the connection unserved.
async fn served(at: SocketAddr, request: &str) -> String {
    if on_wire::bridged(at) {
        let Ok((head, body)) = on_wire::raw_held(at, request).await else {
            return String::new();
        };
        let body = axum::body::to_bytes(body, usize::MAX)
            .await
            .unwrap_or_default();
        return format!("{head}{}", String::from_utf8_lossy(&body));
    }
    let mut sock = tokio::net::TcpStream::connect(at).await.unwrap();
    sock.write_all(request.as_bytes()).await.unwrap();
    let mut reply = Vec::new();
    let read = tokio::time::timeout(super::timing::HANG_GUARD, sock.read_to_end(&mut reply)).await;
    assert!(read.is_ok(), "neither answered nor closed: {request}");
    String::from_utf8_lossy(&reply).into_owned()
}

/// Whether A closes a connection Sam's visit key dials on `alpn`, having
/// served it nothing, inside the hang guard.
async fn closes_to_sam(a: &Node, alpn: Alpn) -> bool {
    use svrngs_node::guest::crypto_provider;
    if origins::answering() {
        // On a wire (its stubs answered there), the acceptor's refusal of
        // Sam's key is the closed connection (`Wire::ask_as`).
        let at = on_wire::bridge_as(&signing(SAM), a, alpn)
            .await
            .local_addr();
        let asked = "GET / HTTP/1.1\r\nHost: local\r\n\r\n";
        return on_wire::raw_held(at, asked).await.is_err();
    }
    use svrngs_node::iroh::{EndpointAddr, SecretKey};
    let sam = iroh::endpoint::Builder::empty()
        .crypto_provider(crypto_provider())
        .secret_key(SecretKey::from_bytes(&signing(SAM).to_bytes()))
        .bind()
        .await
        .unwrap();
    let mut target = EndpointAddr::new(a.endpoint().id());
    for sock in common::loopback_sockets(a.endpoint()) {
        target = target.with_ip_addr(sock);
    }
    match sam.connect(target, alpn.bytes()).await {
        Err(_) => true,
        Ok(c) => tokio::time::timeout(super::timing::HANG_GUARD, c.closed())
            .await
            .is_ok(),
    }
}

/// `who` streams `path` through `at`: the answer's head and first chunk
/// read, the rest left to come for as long as the socket is held.
async fn streaming(at: SocketAddr, path: &str) -> (Held, String) {
    if on_wire::bridged(at) {
        use http_body_util::BodyExt;
        let asked = format!("GET {path} HTTP/1.1\r\nHost: local\r\n\r\n");
        let (head, mut body) = on_wire::raw_held(at, &asked).await.expect("let in");
        let mut got = head.into_bytes();
        while !got.windows(5).any(|w| w == b"hello") {
            let frame = body.frame().await.expect("the stream ended early");
            got.extend_from_slice(frame.unwrap().data_ref().expect("a chunk"));
        }
        clean(&got);
        return (Held::Body(body), String::from_utf8_lossy(&got).into_owned());
    }
    let mut sock = tokio::net::TcpStream::connect(at).await.unwrap();
    sock.write_all(format!("GET {path} HTTP/1.1\r\nHost: local\r\n\r\n").as_bytes())
        .await
        .unwrap();
    let mut got = Vec::new();
    while !got.windows(5).any(|w| w == b"hello") {
        let mut buf = [0u8; 1024];
        let n = tokio::time::timeout(super::timing::HANG_GUARD, sock.read(&mut buf))
            .await
            .expect("the stream starts")
            .unwrap();
        assert!(n > 0, "the stream ended early: {got:?}");
        got.extend_from_slice(&buf[..n]);
    }
    clean(&got);
    (
        Held::Socket(sock),
        String::from_utf8_lossy(&got).into_owned(),
    )
}

/// A stream held open by whoever holds this, its socket or its body.
#[allow(dead_code, reason = "held only to be dropped")]
enum Held {
    Socket(tokio::net::TcpStream),
    Body(axum::body::Body),
}

fn share_in(reply: &str) -> Vec<&str> {
    header_values(reply.split("\r\n\r\n").next().unwrap(), SHARE_HEADER)
}

/// Planted, each watched failing when its test was its own: the service
/// asked a refused path; the refusal header off; the door taking a pass for
/// any lend, reading no link, taking any link that reads; an upgrade let
/// through as a read; the method left unchecked (another app's POST let in
/// as readers); a member's pass read whoever signed it; `admit`'s sends
/// true for any app; the dialer resolved through any group held here; the
/// lender answering an unmarked list; the audience asked alone, never
/// whether the lender stands there; `stamp` writing `null`; a lend reaching
/// every group its lender stands in; the guest's key put in `Standing`; a
/// stop not kept and a pass's yes accepted; choices kept per key; the share
/// divided by requests; the door counting each device's key; unreadable
/// declarations answered as lending nothing; the pass's removed check out
/// and a removed dialer closed like a stranger.
#[tokio::test]
async fn each_refusal_is_decided_before_the_service_is_asked() {
    let (said, _heard) = common::heard("node=debug");
    answer_at_a();
    let (legacy, legacy_heads) = origins::head_origin().await;
    let world = World::on_wire(|dir| {
        // a_lend_from_before_groups_opens_as_it_did_and_can_then_be_pared_down
        // (scope.rs:404-449): declarations from before groups, found at start.
        let lends = lend::lends_dir(dir);
        std::fs::create_dir_all(&lends).unwrap();
        let port = legacy.port();
        for (name, tail) in [
            ("old", ""),
            ("stamped", r#","groups":null"#),
            ("paused", r#","groups":[]"#),
            ("chosen", r#","groups":["trip"]"#),
        ] {
            let approved = svrngs_node::node::approved();
            let body =
                format!(r#"{{"port":{port},"kind":"k","refused":[],"approved":{approved}{tail}}}"#);
            std::fs::write(lends.join(format!("{name}.json")), body).unwrap();
        }
    })
    .await;
    let audience = |name: &str| {
        let name = LendName::parse(name).unwrap();
        lend::read(world.dir.path(), &name)
            .unwrap()
            .unwrap()
            .terms
            .audience
    };
    let held = vec![NS.to_string(), "trip".to_string(), "yard".to_string()];
    for name in ["old", "stamped"] {
        assert_eq!(
            audience(name),
            lend::Audience::Selected(held.clone()),
            "{name}"
        );
    }
    assert_eq!(audience("paused"), lend::Audience::Selected(Vec::new()));
    assert_eq!(
        audience("chosen"),
        lend::Audience::Selected(vec!["trip".into()])
    );
    let bo = world.as_key(2, Alpn::Member).await;
    for name in ["old", "stamped"] {
        let reply = ask(bo, "GET", &format!("/lend/{name}/whoami"), "").await;
        assert_eq!(reply.status, 200, "{name}: {}", reply.text);
        assert_eq!(
            header_values(&last(&legacy_heads), "x-svrngs-person"),
            vec!["bo"]
        );
    }
    assert_eq!(ask(bo, "GET", "/lend/paused/whoami", "").await.status, 403);
    world
        .a
        .rail()
        .set_seed(
            "later",
            &Roster::new(
                [(Person::parse("ada").unwrap(), vec![actor_of(&signing(1))])]
                    .into_iter()
                    .collect(),
            ),
        )
        .unwrap();
    let old = audience("old");
    assert!(
        !old.ids().unwrap().contains(&"later".to_string()),
        "{old:?}"
    );

    let (origin, heads) = origins::head_origin().await;
    let lent = |port: u16, groups: &[&str]| serde_json::json!({ "port": port, "kind": "k", "limit": 3, "refused": ["/Auth/Keys"], "groups": groups });
    let shelf_json = lent(origin.port(), &[NS]);
    world.lend("shelf", shelf_json.clone());
    world.secret("shelf", "authorization", SECRET);
    let shelf = world.label("shelf");
    let asked = || heads.lock().unwrap().len();

    // a_refused_path_is_refused (main.rs:471-494).
    for (path, status) in [
        ("/lend/shelf/Auth/Keys", 403),
        ("/lend/shelf/auth/keys/1", 403),
        ("/lend/shelf/%41uth/Keys", 403),
        ("/lend/shelf//Auth/Keys", 403),
        ("/lend/shelf/../x", 400),
        ("/lend/shelf/a%2fb", 400),
        ("/lend/shelf/%2e%2e/x", 400),
        ("/lend/nothing/x", 404),
        ("/lend/no..name/x", 404),
    ] {
        let reply = ask(bo, "GET", path, "").await;
        assert_eq!(reply.status, status, "{path}: {}", reply.text);
    }
    assert_eq!(asked(), 0, "the service was asked a refused path");
    let reply = ask(bo, "GET", "/lend/shelf/Auth/Keyshelf", "").await;
    assert_eq!(
        reply.status, 200,
        "control: a path beside the refused one is lent"
    );

    // svrngs_s_refusals_are_marked_its_own_and_a_lend_s_are_not (main.rs:510-535).
    world.lend(
        "strict",
        lent(origins::refusing_origin().await.port(), &[NS]),
    );
    let gone = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    world.lend("gone", lent(gone.local_addr().unwrap().port(), &[NS]));
    drop(gone);
    for (path, status, mark) in [
        ("/lend/nothing/x", 404, Some("unlent")),
        ("/lend/shelf/Auth/Keys", 403, Some("path")),
        ("/lend/shelf/../x", 400, Some("path")),
        ("/lend/gone/x", 502, Some("away")),
        ("/lend/strict/x", 403, None),
        ("/lend/shelf/x", 200, None),
    ] {
        let reply = ask(bo, "GET", path, "").await;
        assert_eq!(reply.status, status, "{path}: {}", reply.text);
        assert_eq!(kind(&reply).as_deref(), mark, "{path}: {}", reply.text);
        if let Some(kind) = mark {
            let body = reply.text.split_once("\r\n\r\n").unwrap().1;
            assert!(
                body.contains(&format!(r#""kind":"{kind}""#)),
                "{path}: {body}"
            );
        }
    }
    let strict = ask(bo, "GET", "/lend/strict/x", "").await;
    assert!(strict.text.contains("the app's own no"), "{}", strict.text);

    // a_pass_opens_only_the_lend_it_names_to_the_key_holding_it (main.rs:1192-1231).
    let (other, other_heads) = origins::head_origin().await;
    world.lend("other", lent(other.port(), &[NS]));
    let elsewhere = world.label("other");
    let holder = world.as_key(19, Alpn::Lend).await;
    let until = unix_now() + 3600;
    let bos = pass(2, 19, &shelf, &[], until);
    let before = asked();
    for (why, path, pass) in [
        (
            "another lend, by its label",
            format!("/lend/{elsewhere}/x"),
            bos.clone(),
        ),
        (
            "another lend, by its name",
            "/lend/other/x".into(),
            bos.clone(),
        ),
        ("no pass", format!("/lend/{shelf}/x"), String::new()),
        (
            "a lapsed pass",
            format!("/lend/{shelf}/x"),
            pass(2, 19, &shelf, &[], unix_now() - 1),
        ),
        (
            "signed by a key standing nowhere",
            format!("/lend/{shelf}/x"),
            pass(5, 19, &shelf, &[], until),
        ),
        (
            "held by another key",
            format!("/lend/{shelf}/x"),
            pass(2, 8, &shelf, &[], until),
        ),
    ] {
        let reply = ask(holder, "GET", &path, &pass).await;
        assert_eq!(reply.status, 403, "{why}: {}", reply.text);
        assert_eq!(kind(&reply).as_deref(), Some("pass"), "{why}");
    }
    assert!(
        other_heads.lock().unwrap().is_empty(),
        "nothing reached other"
    );

    // a_link_carries_a_pass_to_the_key_dialling_and_no_further (main.rs:1289-1315).
    let endpoint = world.as_key(10, Alpn::Lend).await;
    let carried = svrngs_core::pass::Pass::sign(
        &signing(2),
        &actor_of(&signing(19)),
        (shelf.clone(), vec![]),
        until,
    );
    let signed = |by: u8, mut link: svrngs_core::pass::Pass| {
        link.sig = svrngs_core::sign_message(&signing(by), &link.message());
        Some(link.encode())
    };
    let link = carried.link(&actor_of(&signing(10)));
    let mut wider = link.clone();
    wider.reads.push(elsewhere.clone());
    for (why, link) in [
        ("the pass alone, its holder not the dialer", None),
        ("a link naming a lend the pass does not", signed(19, wider)),
        (
            "a link signed by another key than the holder",
            signed(8, link),
        ),
        ("a link that does not read", Some("not-a-link".to_string())),
    ] {
        let link = link.map_or(String::new(), |l| format!("x-svrngs-link: {l}\r\n"));
        let headers = format!("x-svrngs-pass: {}\r\n{link}", carried.encode());
        let reply = ask(endpoint, "GET", &format!("/lend/{shelf}/whoami"), &headers).await;
        assert_eq!(reply.status, 403, "{why}: {}", reply.text);
        assert_eq!(kind(&reply).as_deref(), Some("pass"), "{why}");
    }
    assert_eq!(asked(), before, "no refused pass or link reached shelf");

    // an_app_reads_a_lend_bare_and_never_writes_or_upgrades_it (main.rs:1377-1395).
    let picks = world.label("picks");
    for (how, at, pass) in [
        (
            "a phone's pass",
            holder,
            pass(2, 19, &picks, &[&shelf], until),
        ),
        (
            "a computer's own pass",
            bo,
            pass(2, 2, &picks, &[&shelf], until),
        ),
    ] {
        let path = format!("/lend/{shelf}/whoami");
        let upgrade = format!("{pass}Connection: Upgrade, close\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\n");
        for (what, reply) in [
            ("POST /Sessions/Logout", ask(at, "POST", &path, &pass).await),
            (
                "a WebSocket upgrade",
                raw_to(
                    at,
                    format!("GET {path} HTTP/1.1\r\nHost: local\r\n{upgrade}\r\n"),
                )
                .await,
            ),
        ] {
            assert_eq!(reply.status, 403, "{how}: {what}: {}", reply.text);
            assert_eq!(kind(&reply).as_deref(), Some("closed"), "{how}: {what}");
        }
    }
    assert_eq!(asked(), before, "an app's write reached the service");

    // the_readers_secret_goes_only_to_another_app_s_get (main.rs:1491-1509).
    let reply = ask(
        holder,
        "POST",
        &format!("/lend/{shelf}/whoami"),
        &pass(2, 19, &picks, &[&shelf], until),
    )
    .await;
    refused(&reply, 403, "closed", "Apps can only read ada’s");

    // a_pass_s_app_is_told_and_a_client_s_own_stripped (main.rs:1572-1631): a
    // pass from before the app had a field of its own; a member's own pass
    // naming another lend, or signed by another key.
    let mut old_pass = serde_json::to_value(svrngs_core::pass::Pass::sign(
        &signing(2),
        &actor_of(&signing(19)),
        (picks.clone(), vec![shelf.clone()]),
        until,
    ))
    .unwrap();
    let fields = old_pass.as_object_mut().unwrap();
    fields.remove("app");
    let reads = fields.remove("reads").unwrap();
    fields.insert(
        "lends".into(),
        serde_json::json!([picks.as_str(), reads[0]]),
    );
    use base64::Engine as _;
    let old_pass = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .encode(serde_json::to_vec(&old_pass).unwrap());
    let reply = ask(
        holder,
        "GET",
        &format!("/lend/{shelf}/whoami"),
        &format!("x-svrngs-pass: {old_pass}\r\n"),
    )
    .await;
    assert_eq!(
        (reply.status, kind(&reply).as_deref()),
        (403, Some("pass")),
        "{}",
        reply.text
    );
    for (row, pass) in [
        (
            "naming another lend",
            pass(2, 2, &picks, &[], unix_now() + 300),
        ),
        (
            "signed by another key",
            pass(5, 2, &picks, &[&shelf], unix_now() + 300),
        ),
    ] {
        let reply = ask(bo, "GET", "/lend/shelf/whoami", &pass).await;
        assert_eq!(
            (reply.status, kind(&reply).as_deref()),
            (403, Some("pass")),
            "{row}: {}",
            reply.text
        );
    }

    // a_send_is_a_carried_app_s_from_its_person_s_own_computer (main.rs:1854-1885).
    let mut sends = shelf_json.clone();
    sends["sends"] = serde_json::json!(["POST /whoami"]);
    world.lend("shelf", sends);
    let taste = svrngs_core::pass::Label::carried("Taste", NS);
    let posted = |at: SocketAddr, pass: String, path: &'static str| {
        let shelf = shelf.clone();
        async move { post(at, &format!("/lend/{shelf}{path}"), &pass, "{}").await }
    };
    for (why, reply) in [
        (
            "a lent page's send",
            posted(bo, pass(2, 2, &picks, &[&shelf], until), "/whoami").await,
        ),
        (
            "a pass and link's send",
            posted(holder, pass(2, 19, &taste, &[&shelf], until), "/whoami").await,
        ),
        (
            "a send with a query",
            posted(
                bo,
                pass(2, 2, &taste, &[&shelf], until),
                "/whoami?_method=DELETE",
            )
            .await,
        ),
    ] {
        refused(&reply, 403, "closed", "only as POST /whoami, exactly");
        let _ = why;
    }
    world.lend("shelf", shelf_json.clone());
    assert_eq!(asked(), before, "a refused write or pass reached shelf");

    // Scope (docs/LENDING_SCOPE.md): a_member_of_no_group_it_is_lent_to_neither_lists_nor_reaches_it
    // (scope.rs:60-70), a_pass_signed_by_a_member_of_no_group_it_is_lent_to_opens_nothing
    // (scope.rs:141-148), a_group_the_lender_no_longer_stands_in_reaches_nothing
    // (scope.rs:346-348), a_list_asked_without_this_builds_scope_marker_is_refused
    // (scope.rs:157-163), joining_a_third_group_leaves_the_declaration_and_reaches_nothing
    // (scope.rs:367-378).
    let (scoped, scoped_heads) = origins::head_origin().await;
    world.lend("yardonly", lent(scoped.port(), &["yard"]));
    world.lend("bosonly", lent(scoped.port(), &["bos"]));
    world.lend("stale", lent(scoped.port(), &[NS]));
    let (status, lends) = listed(bo, "x-svrngs-version: 5\r\n").await;
    assert_eq!(status, 200);
    let names: Vec<&str> = lends["lends"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["name"].as_str().unwrap())
        .collect();
    assert!(!names.contains(&"yardonly"), "{names:?}");
    // Nor does it list one lent only to a group A no longer stands in, which
    // it would refuse to open (door.rs `reached`): bo stands in "bos", A not.
    assert!(!names.contains(&"bosonly"), "{names:?}");
    let forged = "x-svrngs-group: yard\r\nx-svrngs-person: cy\r\n";
    let reply = ask(bo, "GET", "/lend/yardonly/whoami", forged).await;
    assert_eq!(
        (reply.status, kind(&reply).as_deref()),
        (403, Some("closed")),
        "{}",
        reply.text
    );
    assert_eq!(ask(bo, "GET", "/lend/bosonly/whoami", "").await.status, 403);
    let stale = world.label("stale");
    let bos_stale = pass(2, 19, &stale, &[], until);
    assert_eq!(
        ask(holder, "GET", &format!("/lend/{stale}/whoami"), &bos_stale)
            .await
            .status,
        200
    );
    let name = LendName::parse("stale").unwrap();
    assert!(lend::set_audience(world.dir.path(), &name, vec!["yard".into()]).unwrap());
    let scoped_asked = scoped_heads.lock().unwrap().len();
    assert_eq!(
        ask(holder, "GET", &format!("/lend/{stale}/whoami"), &bos_stale)
            .await
            .status,
        403
    );
    for marker in ["", "x-svrngs-version: 4\r\n"] {
        for route in ["/lends", svrngs_node::node::PEOPLE_LENDS_ROUTE] {
            let reply = ask(bo, "GET", route, marker).await;
            assert_eq!(reply.status, 403, "{route} {marker:?}: {}", reply.text);
        }
    }
    let file = lend::lends_dir(world.dir.path()).join("yardonly.json");
    let declared_bytes = std::fs::read(&file).unwrap();
    let club = [("ada", 1), ("bo", 2)]
        .map(|(p, k)| (Person::parse(p).unwrap(), vec![actor_of(&signing(k))]));
    world
        .a
        .rail()
        .set_seed("club", &Roster::new(club.into_iter().collect()))
        .unwrap();
    let (_, lends) = listed(bo, "x-svrngs-version: 5\r\n").await;
    assert!(!lends.to_string().contains("yardonly"), "{lends}");
    assert_eq!(
        ask(bo, "GET", "/lend/yardonly/whoami", "").await.status,
        403
    );
    assert_eq!(
        std::fs::read(&file).unwrap(),
        declared_bytes,
        "the declaration is unchanged"
    );
    assert_eq!(
        scoped_heads.lock().unwrap().len(),
        scoped_asked,
        "the service was asked"
    );

    // A guest: sam_opens_no_lend_of_bos_nor_one_kim_did_not_open (guests.rs:197-205),
    // and sams_visit_key_syncs_nothing_and_reads_no_person_presence_or_record
    // (guests.rs:330-354).
    let (films, films_heads) = origins::head_origin().await;
    world.lend("films", lent(films.port(), &[NS]));
    world.visit(&["shelf"]);
    let sams_holder = world.as_key(11, Alpn::Lend).await;
    let films_label = world.label("films");
    let sams = pass(SAM, 11, &films_label, &[], until);
    let reply = ask(
        sams_holder,
        "GET",
        &format!("/lend/{films_label}/whoami"),
        &sams,
    )
    .await;
    refused(&reply, 403, "closed", "ada did not open films to you");
    assert!(
        films_heads.lock().unwrap().is_empty(),
        "ada's films was asked"
    );
    let sync = serde_json::to_string(&svrngs_node::peer_wire::RingSyncRequest {
        namespace: NS.into(),
        digest: Default::default(),
        ops: Vec::new(),
    })
    .unwrap();
    let posted_sync = |route: &str| {
        format!("POST {route} HTTP/1.1\r\nHost: local\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{sync}", sync.len())
    };
    let gets =
        |route: &str| format!("GET {route} HTTP/1.1\r\nHost: local\r\nConnection: close\r\n\r\n");
    let (sam_member, sam_holders) = (
        world.as_key(SAM, Alpn::Member).await,
        world.as_key(SAM, Alpn::Lend).await,
    );
    let mut was_served = Vec::new();
    for request in [
        posted_sync("/internal/ring/sync"),
        posted_sync("/internal/ring/same"),
        posted_sync("/internal/ring/live"),
        gets("/people/lends"),
        gets("/lends"),
        gets("/v1/rail/people"),
    ] {
        let line = request.lines().next().unwrap().to_string();
        let member = served(sam_member, &request).await;
        if !member.is_empty() {
            was_served.push(format!("members' protocol, {line}: {member}"));
        }
        let holders = served(sam_holders, &request).await;
        if !holders.starts_with("HTTP/1.1 404") && !holders.starts_with("HTTP/1.1 405") {
            was_served.push(format!("holders' protocol, {line}: {holders}"));
        }
    }
    if !closes_to_sam(&world.a, Alpn::Blobs).await {
        was_served.push("the blobs protocol kept Sam's connection".into());
    }
    assert!(
        was_served.is_empty(),
        "Sam's visit key was served: {was_served:#?}"
    );

    // a_lend_that_asks_lets_in_only_the_app_its_person_said_yes_to (choices.rs:62-200)
    // and a_persons_yes_on_one_device_holds_on_another (choices.rs:224).
    let (at, taste_heads) = origins::head_origin().await;
    let declare = || {
        world.lend("taste", serde_json::json!({ "port": at.port(), "kind": "taste", "limit": 3, "asks": WORDS, "groups": [NS] }))
    };
    declare();
    let (taste, night) = (world.label("taste"), world.label("night"));
    let own = |app: &svrngs_core::pass::Label| pass(2, 2, app, &[&taste], unix_now() + 300);
    let shelf_reply = ask(bo, "GET", "/lend/shelf/x", "").await;
    assert_eq!(
        (shelf_reply.status, kind(&shelf_reply)),
        (200, None),
        "a lend that asks nobody"
    );
    assert!(header_values(&last(&heads), "x-svrngs-app").is_empty());
    let none = ask(bo, "GET", "/lend/taste/x", "").await;
    assert_eq!(
        (none.status, kind(&none).as_deref()),
        (403, Some("unasked")),
        "no app named"
    );
    let unasked = ask(bo, "GET", "/lend/taste/x", &own(&night)).await;
    assert_eq!(
        (unasked.status, kind(&unasked).as_deref()),
        (403, Some("unasked")),
        "nothing said"
    );
    assert!(
        taste_heads.lock().unwrap().is_empty(),
        "no refused request reached taste"
    );
    let yes = format!(r#"{{"app":"{night}","said":"yes"}}"#);
    assert_eq!(
        post(bo, "/choices/taste", "", &yes).await.status,
        200,
        "bo's yes"
    );
    let carried = ask(bo, "GET", "/lend/taste/x", &own(&night)).await;
    assert_eq!(
        (carried.status, kind(&carried)),
        (200, None),
        "after the yes: {}",
        carried.text
    );
    assert_eq!(
        header_values(&last(&taste_heads), "x-svrngs-app"),
        vec![night.as_str()]
    );
    let bo6 = world.as_key(6, Alpn::Member).await;
    let sixes = pass(6, 6, &night, &[&taste], unix_now() + 300);
    let other_device = ask(bo6, "GET", "/lend/taste/x", &sixes).await;
    assert_eq!(
        (other_device.status, kind(&other_device)),
        (200, None),
        "bo's other device"
    );
    let phones = pass(2, 19, &night, &[&taste], unix_now() + 300);
    for (route, at, pass) in [
        ("members'", bo, own(&night)),
        ("holders'", holder, phones.clone()),
    ] {
        let reply = post(at, &format!("/choices/{taste}"), &pass, r#"{"said":"yes"}"#).await;
        assert_eq!(
            (reply.status, kind(&reply).as_deref()),
            (403, Some("closed")),
            "{route} pass's yes"
        );
        let reply = post(at, &format!("/choices/{taste}"), &pass, &yes).await;
        assert_eq!(
            reply.status, 403,
            "{route} pass's yes, naming an app: {}",
            reply.text
        );
    }
    assert_eq!(
        ask(bo, "GET", "/lend/taste/x", &own(&night)).await.status,
        200,
        "no pass's yes kept"
    );
    for (route, at, pass) in [("members'", bo, own(&night)), ("holders'", holder, phones)] {
        assert_eq!(
            post(bo, "/choices/taste", "", &yes).await.status,
            200,
            "bo's yes again"
        );
        let stopped = post(
            at,
            &format!("/choices/{taste}"),
            &pass,
            r#"{"said":"stop"}"#,
        )
        .await;
        assert_eq!(stopped.status, 200, "{route} pass's stop: {}", stopped.text);
        let after = ask(bo, "GET", "/lend/taste/x", &own(&night)).await;
        assert_eq!(
            (after.status, kind(&after).as_deref()),
            (403, Some("stopped")),
            "{route}"
        );
    }
    let mine = ask(bo, "GET", "/choices/taste", "").await;
    assert_eq!(mine.status, 200, "{}", mine.text);
    let mine: serde_json::Value =
        serde_json::from_str(mine.text.split_once("\r\n\r\n").unwrap().1).unwrap();
    assert_eq!(mine["choices"][night.as_str()]["said"], "stop", "{mine}");
    let pages = ask(bo, "GET", "/lend/taste/x", &own(&taste)).await;
    assert_eq!(
        (pages.status, kind(&pages)),
        (200, None),
        "taste's own pages"
    );
    let (_, lends) = listed(bo, "x-svrngs-version: 5\r\n").await;
    assert!(lends.to_string().contains(WORDS), "{lends}");
    lend::withdraw(world.dir.path(), &LendName::parse("taste").unwrap()).unwrap();
    assert!(!lend::choices_path(world.dir.path(), &LendName::parse("taste").unwrap()).exists());
    declare();
    let again = ask(bo, "GET", "/lend/taste/x", &own(&night)).await;
    assert_eq!(
        (again.status, kind(&again).as_deref()),
        (403, Some("unasked")),
        "shared again"
    );

    // one_person_on_two_devices_is_counted_once (limit.rs:225-227).
    let (one, _) = origins::head_origin().await;
    world.lend(
        "one",
        serde_json::json!({ "port": one.port(), "kind": "k", "limit": 1, "groups": [NS] }),
    );
    assert_eq!(ask(bo, "GET", "/lend/one/x", "").await.status, 200);
    assert_eq!(
        ask(bo6, "GET", "/lend/one/x", "").await.status,
        200,
        "bo's other device"
    );

    // a_removed_person_is_refused_as_removed_by_pass_and_by_dial (main.rs:1765-1797):
    // ron, of the house alone, removed.
    world.let_in(NS, 14, "ron");
    let rons_pass = pass(14, 19, &shelf, &[], until);
    let removal = svrngs_node::Removal {
        person: Person::parse("ron").unwrap(),
        joined: None,
    };
    world.a.rail().commit(NS, &removal).unwrap().unwrap();
    let before = asked();
    let by_pass = ask(holder, "GET", &format!("/lend/{shelf}/x"), &rons_pass).await;
    let by_dial = ask(
        world.as_key(14, Alpn::Member).await,
        "GET",
        "/lend/shelf/x",
        "",
    )
    .await;
    for (how, reply) in [("by pass", by_pass), ("by dial", by_dial)] {
        refused(&reply, 403, "removed", "You are no longer in this group");
        let _ = how;
    }
    assert_eq!(asked(), before, "the service was never asked");
    let trace = String::from_utf8(said.0.lock().unwrap().clone()).unwrap();
    let told = "node: the dialer was cut here, so it is told its cut";
    assert!(trace.contains(told), "{told}: {trace}");

    // three_streaming_are_told_a_third_and_a_fourth_waits_for_one_to_stop
    // (limit.rs:160-210): bo, cy (of yard), dee and eve.
    world.let_in(NS, 12, "dee");
    world.let_in(NS, 13, "eve");
    let (stream, stream_heads) = origins::streaming_origin().await;
    world.lend("stream", serde_json::json!({ "port": stream.port(), "kind": "k", "limit": 3, "upload_bps": 30_000_000, "groups": [NS, "yard"] }));
    let mut crowd = std::collections::BTreeMap::new();
    for (who, key) in [("bo", 2), ("cy", 3), ("dee", 12), ("eve", 13)] {
        crowd.insert(who, world.as_key(key, Alpn::Member).await);
    }
    let mut streams = Vec::new();
    for who in ["bo", "cy", "dee"] {
        streams.push(streaming(crowd[who], "/lend/stream/stream").await);
    }
    assert_eq!(
        share_in(&streams[2].1),
        vec![A_THIRD],
        "dee, the third, is told a third"
    );
    let told_the_service = || {
        let heads = stream_heads.lock().unwrap();
        header_values(heads.last().unwrap(), SHARE_HEADER).join(",")
    };
    for who in ["bo", "cy", "dee"] {
        let reply = ask(crowd[who], "GET", "/lend/stream/seek", "").await;
        assert_eq!(reply.status, 200, "{}", reply.text);
        assert_eq!(
            share_in(&reply.text),
            vec![A_THIRD],
            "{who}: {}",
            reply.text
        );
        assert_eq!(told_the_service(), A_THIRD, "{who}");
    }
    let full = ask(crowd["eve"], "GET", "/lend/stream/seek", "").await;
    refused(
        &full,
        503,
        "full",
        "stream is lent to 3 people at once, and 3 are using it now",
    );
    assert!(full
        .text
        .contains("That number is the choice of the person who lends it, and they can change it."));
    assert!(share_in(&full.text).is_empty(), "{}", full.text);
    drop(streams.remove(1));
    // The door's clock is the runtime's (door.rs `now`): paused, the
    // window passes at once, whatever the load (seam C).
    tokio::time::pause();
    tokio::time::sleep(WINDOW + Duration::from_secs(2)).await;
    tokio::time::resume();
    for who in ["eve", "bo", "dee"] {
        let reply = ask(crowd[who], "GET", "/lend/stream/seek", "").await;
        assert_eq!(reply.status, 200, "{who}: {}", reply.text);
        assert_eq!(
            share_in(&reply.text),
            vec![A_THIRD],
            "{who}: {}",
            reply.text
        );
    }
    drop(streams);

    // declarations_that_cannot_be_read_are_refused_on_both_routes_never_lent_as_none
    // (main.rs:1025-1036), last: the lends directory set aside.
    let lends = lend::lends_dir(world.dir.path());
    std::fs::rename(&lends, world.dir.path().join("lends-aside")).unwrap();
    std::fs::write(&lends, "not a directory").unwrap();
    for route in ["/lends", svrngs_node::node::PEOPLE_LENDS_ROUTE] {
        let reply = ask(bo, "GET", route, "x-svrngs-version: 5\r\n").await;
        assert_eq!(reply.status, 500, "{route}: {}", reply.text);
        assert!(
            reply
                .text
                .contains("the computer you reached cannot read what it lends"),
            "{route}: {}",
            reply.text
        );
    }
    world.a.net().close().await;
}

/// **A lend's port is carried only to what its lender approved**
/// (SHARE_BINDING §5.2, §5.5; SHARE_BINDING_REVIEWS §7 #1): ada approved
/// shelf's socket. A read that fails, bo's request is answered 502, `away`,
/// in words that say so, and the next read carries; another socket read on
/// its port, answered 502 in words that say so and what to wait for, and
/// the service never hears a byte; her approved socket back alone, carried,
/// since each TCP connection is judged alone, and carried again once she
/// approves again. A lend from V1.12.2, its program kept as then, while
/// what answers is not what she could approve (another account's, on a
/// Mac), is held, in words that say so, and nothing is recorded; once what
/// answers is, svrngs approves it itself at the next request, which is
/// carried, and its events.jsonl keeps that write as door/bound.rs's, its
/// approval added. A member's listing says why a lend is held, when ada's
/// door first judged it so, and ada's release (`closed`, `release`), and nothing only its lender reads:
/// what answers, its token, keys, holds. Planted, each watched failing: the
/// held connection carried anyway (200, the service asked); the old
/// `Record` arm put back (the V1.12.2 lend carried, and its approval
/// recorded); a TCP share held in its file (the approved socket back alone
/// refused); `held` sent to a member (`held.filter(|_| lender)` dropped);
/// `closed` given no `first_judged` (the kept verdict's time not read back);
/// `adopted` writing nothing (the V1.12.2 lend held unapproved, 502).
#[tokio::test]
async fn a_lend_s_port_is_carried_only_to_what_its_lender_approved() {
    answer_at_a();
    let (origin, heads) = origins::head_origin().await;
    // What answers can't be approved as ada's svrngs starts (door.rs `judge_at_start`).
    let mut theirs = svrngs_node::uid::Answering::default();
    theirs.read.unlisted = true;
    on_wire::runs_before(1, origin.port(), None, Ok(theirs.clone()));
    let declare = |dir: &std::path::Path, name: &str, more: &str| {
        let lends = lend::lends_dir(dir);
        std::fs::create_dir_all(&lends).unwrap();
        let port = origin.port();
        let body = format!(r#"{{"port":{port},"kind":"k","groups":["{NS}"]{more}}}"#);
        std::fs::write(lends.join(format!("{name}.json")), body).unwrap();
    };
    let world = World::on_wire(|dir| {
        declare(
            dir,
            "shelf",
            &format!(r#","approved":{}"#, svrngs_node::node::approved()),
        );
        let then = r#","owner":501,"sandbox":"no","command":{"name":"serve","digest":"5f1c"}"#;
        declare(dir, "old", then);
    })
    .await;
    world.a.settled().await;
    let bo = world.as_key(2, Alpn::Member).await;
    assert_eq!(ask(bo, "GET", "/lend/shelf/whoami", "").await.status, 200);
    let heard = heads.lock().unwrap().len();
    let failed = svrngs_node::uid::Unread::Failed("this computer's sockets can't be listed");
    on_wire::reads(&world.a, origin.port(), Err(failed));
    let reply = ask(bo, "GET", "/lend/shelf/whoami", "").await;
    let words = "ada’s computer can’t tell which program is answering for it";
    refused(&reply, 502, "away", words);
    assert_eq!(
        heads.lock().unwrap().len(),
        heard,
        "the service heard nothing"
    );
    on_wire::reads(&world.a, origin.port(), on_wire::socket(1));
    assert_eq!(
        ask(bo, "GET", "/lend/shelf/whoami", "").await.status,
        200,
        "not kept"
    );
    let heard = heads.lock().unwrap().len();
    on_wire::reads(&world.a, origin.port(), on_wire::socket(2));
    let reply = ask(bo, "GET", "/lend/shelf/whoami", "").await;
    let words = "ada’s shelf is closed for now: a program ada didn’t choose was on its port on ada’s computer. Try again once ada chooses what it shares.";
    refused(&reply, 502, "away", words);
    assert_eq!(
        heads.lock().unwrap().len(),
        heard,
        "the service heard nothing"
    );
    on_wire::reads(&world.a, origin.port(), on_wire::socket(1));
    let back = ask(bo, "GET", "/lend/shelf/whoami", "").await;
    assert_eq!(back.status, 200, "the approved socket back alone");
    let shelf = LendName::parse("shelf").unwrap();
    let approval = svrngs_node::node::approval();
    svrngs_node::share::reapproved(world.dir.path(), &shelf, (approval, None), None).unwrap();
    assert_eq!(ask(bo, "GET", "/lend/shelf/whoami", "").await.status, 200);
    on_wire::answers(&world.a, origin.port(), Ok(theirs));
    let reply = ask(bo, "GET", "/lend/old/whoami", "").await;
    let words = "ada’s old is closed for now: svrngs on ada’s computer has no record of which program it shares. ada can open it again from their home page.";
    refused(&reply, 502, "away", words);
    let old = lend::read(world.dir.path(), &LendName::parse("old").unwrap());
    assert_eq!(
        old.unwrap().unwrap().terms.approved,
        None,
        "nothing recorded from traffic"
    );
    let (_, lends) = listed(bo, "x-svrngs-version: 5\r\n").await;
    let told: Vec<_> = (lends["lends"].as_array().unwrap().iter())
        .map(|l| {
            (
                l["name"].as_str().unwrap(),
                l["held"].clone(),
                l["answers"].clone(),
            )
        })
        .collect();
    let none = serde_json::Value::Null;
    assert!(
        told.contains(&("old", none.clone(), none.clone())),
        "{lends:#}"
    );
    // Its health, a member's to read: why it is held, when the door first
    // judged it so, and the release ada's computer runs.
    let each = lends["lends"].as_array().unwrap();
    let named = |n: &str| each.iter().find(|l| l["name"] == n).unwrap().clone();
    let (old, shelf) = (named("old"), named("shelf"));
    assert_eq!(old["closed"]["held"], "unapproved", "{old:#}");
    assert!(
        old["closed"]["first_judged"]
            .as_i64()
            .is_some_and(|s| s > 0),
        "{old:#}"
    );
    assert_eq!(old["release"], svrngs_node::api::build());
    assert_eq!(
        (shelf.get("closed"), &shelf["release"]),
        (None, &old["release"])
    );
    for lenders in [
        "held", "answers", "unread", "token", "trusts", "mine", "holds",
    ] {
        assert!(
            each.iter().all(|l| l.get(lenders).is_none()),
            "{lenders}: {lends:#}"
        );
    }
    // A friend's computer reads it, and passes it on whole.
    let read: Vec<svrngs_node::lend::Offered> =
        serde_json::from_value(lends["lends"].clone()).unwrap();
    assert_eq!(serde_json::json!(read), lends["lends"]);
    on_wire::answers(&world.a, origin.port(), Ok(svrngs_node::node::answering()));
    let carried = ask(bo, "GET", "/lend/old/whoami", "").await;
    assert_eq!(carried.status, 200, "approved by svrngs itself");
    let old = lend::read(world.dir.path(), &LendName::parse("old").unwrap());
    assert!(old.unwrap().unwrap().terms.approved.is_some());
    let kept = std::fs::read_to_string(world.dir.path().join(svrngs_node::events::FILE)).unwrap();
    let written = (kept.lines())
        .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap())
        .find(|e| e["event"] == "lend-written" && e["lend"] == "old")
        .unwrap_or_else(|| panic!("{kept}"));
    let code = written["code"].as_str().unwrap();
    assert!(code.contains("door/bound.rs"), "{written}");
    assert_eq!(written["approved"], "added", "{written}");
}

/// **A UDP lend with nothing on its port is listed as its requests judge
/// it, away, never open**: ada's radio, approved, nothing bound on its
/// port; bo lists ada's lends, and ada's events.jsonl keeps its verdict
/// `away`, as `bound::judged` says, not `open` because no connection was
/// tried. Planted, watched failing: `answering` taking every judgment but
/// a hold as open (the kept verdict `open`).
#[tokio::test]
async fn a_udp_lend_with_nothing_on_its_port_is_listed_away() {
    let world = World::on_wire(|dir| {
        let lends = lend::lends_dir(dir);
        std::fs::create_dir_all(&lends).unwrap();
        let approved = svrngs_node::node::approved();
        let body = format!(
            r#"{{"port":9001,"raw":"udp","kind":"k","groups":["{NS}"],"approved":{approved}}}"#
        );
        std::fs::write(lends.join("radio.json"), body).unwrap();
    })
    .await;
    let (mut nothing, _) = on_wire::socket(1).unwrap();
    nothing.sockets.clear();
    on_wire::reads(
        &world.a,
        9001,
        Ok((nothing, svrngs_node::binding::Took::Datagram)),
    );
    let bo = world.as_key(2, Alpn::Member).await;
    let (status, lends) = listed(bo, "x-svrngs-version: 5\r\n").await;
    assert_eq!(status, 200, "{lends:#}");
    // Read once ada's node is gone, its count's thread, which keeps it, joined.
    let World { a, dir, .. } = world;
    drop(a);
    let kept = std::fs::read_to_string(dir.path().join(svrngs_node::events::FILE)).unwrap();
    let verdicts: Vec<serde_json::Value> = (kept.lines())
        .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap())
        .filter(|e| e["event"] == "verdict" && e["lend"] == "radio")
        .map(|e| e["state"].clone())
        .collect();
    assert_eq!(verdicts, ["away"], "{kept}");
}

/// **A lend whose approval follows its program is carried after that
/// program starts again, and another program gets nothing** (the
/// operator, 2026-12-05): ada approved serve in cgroup 4, following
/// `/usr/bin/serve` run by account 1000. Started again (cgroup 5): bo's
/// request is carried, the service heard it, the approval the new socket.
/// Another executable on the port (cgroup 9), then the same one run by
/// another account, then the same one and account with another command line
/// (`other.js`): each 502 in the words of a program ada didn't choose,
/// the service hearing nothing. Planted, watched failing: `bound::judged`
/// passing a followed lend's hold by (the restart's request answered 502).
#[tokio::test]
async fn a_followed_lend_is_carried_after_its_program_restarts_and_another_gets_nothing() {
    answer_at_a();
    let (origin, heads) = origins::head_origin().await;
    let port = origin.port();
    let world = World::on_wire(|dir| {
        let lends = lend::lends_dir(dir);
        std::fs::create_dir_all(&lends).unwrap();
        let approved = r#""approved":{"sockets":[1],"cgroups":[4],"at":"127.0.0.1"}"#;
        let follows = r#""follows":{"program":{"account":1000,"path":"/usr/bin/serve","command":"server.js"}}"#;
        let body =
            format!(r#"{{"port":{port},"kind":"k","groups":["{NS}"],{approved},{follows}}}"#);
        std::fs::write(lends.join("serve.json"), body).unwrap();
    })
    .await;
    let bo = world.as_key(2, Alpn::Member).await;
    let runs = |id: u64, cgroup: u64, (account, path, command): (u32, &str, &str)| {
        let read = in_unit(id, cgroup);
        let (sockets, _) = read.clone().unwrap();
        let program = "serve".into();
        let shown = svrngs_node::lend::Answer::Program {
            pid: 7,
            start: 7,
            program,
            folder: None,
        };
        let follows = svrngs_node::lend::Follows::Program {
            account,
            path: path.into(),
            command: command.into(),
        };
        let answering = svrngs_node::uid::Answering {
            read: sockets,
            shown: vec![(id, shown)],
            follows: Some(follows),
            ..Default::default()
        };
        on_wire::reads(&world.a, port, read);
        on_wire::answers(&world.a, port, Ok(answering));
    };
    let serve = (1000, "/usr/bin/serve", "server.js");
    runs(1, 4, serve);
    assert_eq!(ask(bo, "GET", "/lend/serve/whoami", "").await.status, 200);
    runs(2, 5, serve);
    let heard = heads.lock().unwrap().len();
    let again = ask(bo, "GET", "/lend/serve/whoami", "").await;
    assert_eq!(again.status, 200, "started again, followed");
    assert_eq!(
        heads.lock().unwrap().len(),
        heard + 1,
        "the service heard it"
    );
    let serve = lend::read(world.dir.path(), &LendName::parse("serve").unwrap());
    let approved = serve.unwrap().unwrap().terms.approved.unwrap();
    assert_eq!(
        (approved.sockets, approved.cgroups),
        ([2].into(), [5].into())
    );
    let heard = heads.lock().unwrap().len();
    let others = [
        (1000, "/usr/bin/other", "server.js"),
        (1001, "/usr/bin/serve", "server.js"),
        (1000, "/usr/bin/serve", "other.js"),
    ];
    for other in others {
        runs(3, 9, other);
        let reply = ask(bo, "GET", "/lend/serve/whoami", "").await;
        refused(
            &reply,
            502,
            "away",
            "a program ada didn’t choose was on its port",
        );
    }
    assert_eq!(
        heads.lock().unwrap().len(),
        heard,
        "the service heard nothing"
    );
    world.a.net().close().await;
}

/// **An approval made before svrngs recorded what it follows follows its
/// program once a request it carried has recorded it** (the operator,
/// 2026-12-05): ada approved serve in cgroup 4, with nothing recorded of
/// what it follows. Started again before any request was carried
/// (cgroup 5): 502, held, as before. Back as approved (cgroup 4), bo's
/// request is carried and `/usr/bin/serve` recorded, kept as door/bound.rs's
/// write. Started again (cgroup 5): bo's request is carried, the service
/// heard it. Planted, watched failing: `judged` without its arm for a
/// carried approval (nothing recorded).
#[tokio::test]
async fn an_approval_from_before_follows_is_carried_through_a_restart_after_one_request() {
    answer_at_a();
    let (origin, heads) = origins::head_origin().await;
    let port = origin.port();
    let world = World::on_wire(|dir| {
        let lends = lend::lends_dir(dir);
        std::fs::create_dir_all(&lends).unwrap();
        let approved = r#""approved":{"sockets":[1],"cgroups":[4],"at":"127.0.0.1"}"#;
        let body = format!(r#"{{"port":{port},"kind":"k","groups":["{NS}"],{approved}}}"#);
        std::fs::write(lends.join("serve.json"), body).unwrap();
    })
    .await;
    let bo = world.as_key(2, Alpn::Member).await;
    let runs = |id: u64, cgroup: u64| {
        let read = in_unit(id, cgroup);
        let (sockets, _) = read.clone().unwrap();
        let shown = svrngs_node::lend::Answer::Program {
            pid: 7,
            start: 7,
            program: "serve".into(),
            folder: None,
        };
        let follows = svrngs_node::lend::Follows::Program {
            account: 1000,
            path: "/usr/bin/serve".into(),
            command: "server.js".into(),
        };
        let answering = svrngs_node::uid::Answering {
            read: sockets,
            shown: vec![(id, shown)],
            follows: Some(follows),
            ..Default::default()
        };
        on_wire::reads(&world.a, port, read);
        on_wire::answers(&world.a, port, Ok(answering));
    };
    runs(2, 5);
    let reply = ask(bo, "GET", "/lend/serve/whoami", "").await;
    refused(
        &reply,
        502,
        "away",
        "a program ada didn’t choose was on its port",
    );
    runs(1, 4);
    assert_eq!(ask(bo, "GET", "/lend/serve/whoami", "").await.status, 200);
    let serve = lend::read(world.dir.path(), &LendName::parse("serve").unwrap());
    let follows = serve.unwrap().unwrap().terms.follows;
    assert!(follows.is_some(), "recorded");
    runs(2, 5);
    let heard = heads.lock().unwrap().len();
    let again = ask(bo, "GET", "/lend/serve/whoami", "").await;
    assert_eq!(again.status, 200, "started again, followed");
    assert_eq!(
        heads.lock().unwrap().len(),
        heard + 1,
        "the service heard it"
    );
    let kept = std::fs::read_to_string(world.dir.path().join(svrngs_node::events::FILE)).unwrap();
    let written = (kept.lines())
        .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap())
        .find(|e| e["event"] == "lend-written" && e["lend"] == "serve")
        .unwrap_or_else(|| panic!("{kept}"));
    let code = written["code"].as_str().unwrap();
    assert!(code.contains("door/bound.rs"), "{written}");
    world.a.net().close().await;
}

/// **An approval from before svrngs recorded what it follows has it
/// recorded as svrngs starts** (the operator, 2026-12-05): ada approved serve
/// in cgroup 4, nothing recorded of what it follows, and it answers as her
/// svrngs starts. Once its start's judgment is done, serve follows
/// `/usr/bin/serve`; started again (cgroup 5) before any request, bo's first
/// request is carried. Planted, watched failing: `judge_at_start` passing over an
/// approval with nothing recorded of what it follows (nothing recorded).
#[tokio::test]
async fn an_approval_from_before_follows_is_given_it_as_svrngs_starts() {
    answer_at_a();
    let (origin, heads) = origins::head_origin().await;
    let port = origin.port();
    let (read, answering) = serving(1, 4);
    on_wire::runs_before(1, port, Some(read), answering);
    let world = World::on_wire(|dir| {
        let lends = lend::lends_dir(dir);
        std::fs::create_dir_all(&lends).unwrap();
        let approved = r#""approved":{"sockets":[1],"cgroups":[4],"at":"127.0.0.1"}"#;
        let body = format!(r#"{{"port":{port},"kind":"k","groups":["{NS}"],{approved}}}"#);
        std::fs::write(lends.join("serve.json"), body).unwrap();
    })
    .await;
    world.a.settled().await;
    let serve = lend::read(world.dir.path(), &LendName::parse("serve").unwrap());
    assert!(serve.unwrap().unwrap().terms.follows.is_some(), "recorded");
    let (read, answering) = serving(2, 5);
    on_wire::reads(&world.a, port, read);
    on_wire::answers(&world.a, port, answering);
    let bo = world.as_key(2, Alpn::Member).await;
    let reply = ask(bo, "GET", "/lend/serve/whoami", "").await;
    assert_eq!(
        reply.status, 200,
        "started again before any request, followed"
    );
    assert_eq!(heads.lock().unwrap().len(), 1, "the service heard it");
    world.a.net().close().await;
}

/// `/usr/bin/serve`, run by account 1000, alone on a share's port in
/// `cgroup` ([`in_unit`]): as the door reads it, and as an approval does.
fn serving(id: u64, cgroup: u64) -> (svrngs_node::iroh::PortRead, svrngs_node::iroh::PortAnswer) {
    let read = in_unit(id, cgroup);
    let shown = svrngs_node::lend::Answer::Program {
        pid: 7,
        start: 7,
        program: "serve".into(),
        folder: None,
    };
    let follows = svrngs_node::lend::Follows::Program {
        account: 1000,
        path: "/usr/bin/serve".into(),
        command: "server.js".into(),
    };
    let answering = svrngs_node::uid::Answering {
        read: read.clone().unwrap().0,
        shown: vec![(id, shown)],
        follows: Some(follows),
        ..Default::default()
    };
    (read, Ok(answering))
}

/// The socket `id` alone on a share's port, made in `cgroup`, which took
/// the door's connection: a unit's program, as a test says it.
fn in_unit(id: u64, cgroup: u64) -> svrngs_node::iroh::PortRead {
    let (mut read, _) = on_wire::socket(id).unwrap();
    read.sockets[0].cgroup = Some(cgroup);
    Ok((read, svrngs_node::binding::Took::Cgroup(cgroup)))
}

/// **A lend kept to a unit is carried after the unit restarts, and another
/// program gets nothing** (svrn-docs KEEP_SHARING_ON_RESTART §2, §4): ada
/// kept coder to its unit, approved in cgroup 4, and plain to nothing.
/// Coder's unit crashed (cgroup 5): bo's request is renewed and carried, the
/// service heard it, and the unit read once, for the cgroup that took it.
/// Another unit on the port (cgroup 9): 502 in the words of a program ada
/// didn't choose, the service hears nothing. Its unit back with its files
/// changed (cgroup 10): 502, what runs it changed, nothing heard. Plain, on
/// the same port: held, and no unit read for it. Planted, watched
/// failing: the renewal skipped in `bound::judged` (the crash's request
/// answered 502).
#[tokio::test]
async fn a_kept_lend_is_carried_after_its_unit_restarts_and_another_gets_nothing() {
    use svrngs_node::job::{Keep, Now};
    answer_at_a();
    let (origin, heads) = origins::head_origin().await;
    let (port, unit) = (origin.port(), "svrngs-keeper-coder.service");
    let world = World::on_wire(|dir| {
        let lends = lend::lends_dir(dir);
        std::fs::create_dir_all(&lends).unwrap();
        let approved = r#""approved":{"sockets":[1],"cgroups":[4],"at":"127.0.0.1"}"#;
        let keep = format!(r#","keep":{{"unit":"{unit}","files":"f1"}}"#);
        for (name, more) in [("coder", keep.as_str()), ("plain", "")] {
            let body =
                format!(r#"{{"port":{port},"kind":"k","groups":["{NS}"],{approved}{more}}}"#);
            std::fs::write(lends.join(format!("{name}.json")), body).unwrap();
        }
    })
    .await;
    let bo = world.as_key(2, Alpn::Member).await;
    let job = |files: &str, cgroups: &[u64]| {
        let keep = Keep {
            unit: unit.into(),
            files: files.into(),
        };
        on_wire::jobs(
            &world.a,
            unit,
            Ok(Now {
                keep,
                whole: files.into(),
                scope: svrngs_node::job::Scope::Cgroups(cgroups.iter().copied().collect()),
            }),
        );
    };
    on_wire::reads(&world.a, port, in_unit(1, 4));
    assert_eq!(ask(bo, "GET", "/lend/coder/whoami", "").await.status, 200);
    assert!(
        on_wire::asked_jobs(&world.a).is_empty(),
        "no unit read while it is what ada approved"
    );
    on_wire::reads(&world.a, port, in_unit(2, 5));
    job("f1", &[3, 5]);
    let heard = heads.lock().unwrap().len();
    assert_eq!(
        ask(bo, "GET", "/lend/coder/whoami", "").await.status,
        200,
        "renewed"
    );
    assert_eq!(
        heads.lock().unwrap().len(),
        heard + 1,
        "the service heard it"
    );
    assert_eq!(on_wire::asked_jobs(&world.a), [(unit.to_string(), Some(5))]);
    let coder = lend::read(world.dir.path(), &LendName::parse("coder").unwrap());
    let approved = coder.unwrap().unwrap().terms.approved.unwrap();
    assert_eq!(
        (approved.sockets, approved.cgroups),
        ([2].into(), [5].into())
    );
    let heard = heads.lock().unwrap().len();
    on_wire::reads(&world.a, port, in_unit(3, 9));
    let reply = ask(bo, "GET", "/lend/coder/whoami", "").await;
    let words = "ada’s coder is closed for now: a program ada didn’t choose was on its port";
    refused(&reply, 502, "away", words);
    on_wire::reads(&world.a, port, in_unit(4, 10));
    job("f2", &[10]);
    let reply = ask(bo, "GET", "/lend/coder/whoami", "").await;
    let words = "ada’s coder is closed for now: what runs it changed since ada chose it.";
    refused(&reply, 502, "away", words);
    assert_eq!(
        heads.lock().unwrap().len(),
        heard,
        "the service heard nothing"
    );
    let asked = on_wire::asked_jobs(&world.a).len();
    let reply = ask(bo, "GET", "/lend/plain/whoami", "").await;
    refused(&reply, 502, "away", "a program ada didn’t choose");
    assert_eq!(
        on_wire::asked_jobs(&world.a).len(),
        asked,
        "no unit read for plain"
    );
    world.a.net().close().await;
}

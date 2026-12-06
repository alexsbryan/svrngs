//! A phone keeps going when the internet goes out at home (KEEP_GOING_AT_HOME.md): what it saved while everything
//! answered is what it reopens on.

use super::*;

/// The relay `node` is homed at now, if any.
fn home(node: &Node) -> Option<String> {
    node.endpoint()
        .addr()
        .relay_urls()
        .next()
        .map(ToString::to_string)
}

/// The browser half run on `args`, with what `cut` does done between its
/// browser's close and its reopening.
async fn reopened<F: std::future::Future<Output = ()> + Send + 'static>(
    engine: Engine,
    mut args: Value,
    script: &str,
    cut: F,
) -> Value {
    let dir = tempfile::tempdir().unwrap();
    let ready = dir.path().join("ready");
    args["ready"] = json!(ready);
    let (go, wait) = tokio::sync::oneshot::channel();
    tokio::spawn(async move {
        while !ready.exists() {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        cut.await;
        let _ = go.send(());
    });
    drive(engine, script, args, Some(wait)).await
}

in_webkit!(
    /// A phone learns the group's relay with no new invitation (KEEP_GOING_AT_HOME 4). Planted: `/people/lends` naming
    /// no `meets`; the reopen reaches none.
    a_phone_learns_the_group_s_relay_with_no_new_invitation
);
async fn a_phone_learns_the_group_s_relay_with_no_new_invitation(engine: Engine) {
    let (public, house_relay) = (relay().await, relay().await);
    let dir = tempfile::tempdir().unwrap();
    let bo = signing(7);
    let (ada, id) = house(dir.path(), &public, &bo).await;
    let at_home = relay_url(&house_relay);
    let named: svrngs_node::iroh::RelayUrl = at_home.parse().unwrap();
    ada.host().meet(&id, &[named]).expect("ada keeps the group");

    let args = json!({
        "site": site(),
        "key": hex::encode(bo.to_bytes()),
        "token": token(&signing(1), &public),
        "id": id,
    });
    let ada = std::sync::Arc::new(ada);
    let (moved, moves) = (ada.clone(), at_home.clone());
    let seen = reopened(engine, args, "reopen.mjs", async move {
        public.shutdown().await.unwrap();
        let start = std::time::Instant::now();
        while home(&moved).as_deref() != Some(moves.as_str()) {
            assert!(
                start.elapsed() < Duration::from_secs(90),
                "ada did not move"
            );
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    })
    .await;
    eprintln!("{seen:#}");
    // What it keeps of `meets` is enter.test.mjs's; here, that the learned relay is one its endpoint reaches the group
    // through.
    assert!(
        seen["again"]["kind"].as_str().unwrap().contains("good"),
        "the reopened phone reached the group through the relay it learned: {seen:#}"
    );
}

/// The file at a lend's origin that says what it saved, by each cache.
fn pieces(saved: &Value) -> Vec<String> {
    let caches = saved.as_object().expect("the page's caches");
    assert_eq!(caches.len(), 1, "one build's cache: {saved:#}");
    let (name, files) = caches.iter().next().unwrap();
    assert!(name.starts_with("svrngs-web-"), "{saved:#}");
    let files = files.as_array().unwrap().iter();
    files.map(|f| f.as_str().unwrap().to_string()).collect()
}

// Chromium here: Playwright 1.59's WebKit with a profile on macOS keeps nothing in the Cache API (probed 2026-11-06),
// so reopen tests can't run there.
in_chromium!(
    /// A phone reopens the group and its app with the public site gone (KEEP_GOING_AT_HOME 10, 13); each saved piece
    /// removed stops it. Planted: shell unsaved
    a_phone_reopens_the_group_and_its_app_with_the_public_site_gone
);
async fn a_phone_reopens_the_group_and_its_app_with_the_public_site_gone(engine: Engine) {
    let (public, house_relay) = (relay().await, relay().await);
    let dir = tempfile::tempdir().unwrap();
    let bo = signing(7);
    let (ada, id) = house(dir.path(), &public, &bo).await;
    let at_home = relay_url(&house_relay);
    let named: svrngs_node::iroh::RelayUrl = at_home.parse().unwrap();
    ada.host().meet(&id, &[named]).expect("ada keeps the group");
    let shelf = page_origin("<!doctype html><title>shelf</title><p>hi</p>").await;
    let lends = svrngs_node::lend::lends_dir(dir.path());
    std::fs::create_dir_all(&lends).unwrap();
    let body = json!({ "groups": [id], "port": shelf.port(), "kind": "k", "refused": [] });
    std::fs::write(
        lends.join("shelf.json"),
        svrngs_node::node::approving(&body),
    )
    .unwrap();

    let args = json!({
        "site": site(),
        "key": hex::encode(bo.to_bytes()),
        "token": token(&signing(1), &public),
        "id": id,
        "open": "shelf",
        "siteDown": true,
    });
    let ada = std::sync::Arc::new(ada);
    let (moved, moves) = (ada.clone(), at_home.clone());
    let seen = reopened(engine, args, "reopen.mjs", async move {
        public.shutdown().await.unwrap();
        let start = std::time::Instant::now();
        while home(&moved).as_deref() != Some(moves.as_str()) {
            assert!(
                start.elapsed() < Duration::from_secs(90),
                "ada did not move"
            );
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    })
    .await;
    eprintln!("{seen:#}");
    let lines = |of: &str| seen["first"]["ready"][of].to_string();
    assert!(
        !lines("kept").contains("not saved"),
        "the app opened once while online is saved: {seen:#}"
    );
    assert!(
        seen["again"]["kind"].as_str().unwrap().contains("good"),
        "the group reopened with the site gone: {seen:#}"
    );
    assert_eq!(seen["reopened"]["fresh"], true, "{seen:#}");
    let whole = seen["reopened"]["whole"].as_object().unwrap();
    assert!(!whole.is_empty(), "{seen:#}");
    for (piece, answered) in whole {
        assert_eq!(
            answered, 200,
            "{piece} answers with the site gone: {seen:#}"
        );
    }
    for (piece, answered) in seen["reopened"]["lost"].as_object().unwrap() {
        assert_ne!(answered, 200, "{piece}, missing, fails the check: {seen:#}");
    }
}

in_chromium!(
    /// A new release replaces a lend's saved pages (KEEP_GOING_AT_HOME 10; web/sw.js). Planted: `activate` keeping
    /// every cache; an old worker answering.
    a_new_release_replaces_a_lend_s_saved_pages
);
async fn a_new_release_replaces_a_lend_s_saved_pages(engine: Engine) {
    let public = relay().await;
    let dir = tempfile::tempdir().unwrap();
    let bo = signing(7);
    let (_ada, id) = house(dir.path(), &public, &bo).await;
    let shelf = page_origin("<!doctype html><title>shelf</title><p>hi</p>").await;
    let lends = svrngs_node::lend::lends_dir(dir.path());
    std::fs::create_dir_all(&lends).unwrap();
    let body = json!({ "groups": [id], "port": shelf.port(), "kind": "k", "refused": [] });
    std::fs::write(
        lends.join("shelf.json"),
        svrngs_node::node::approving(&body),
    )
    .unwrap();
    let args = json!({
        "site": site(),
        "key": hex::encode(bo.to_bytes()),
        "token": token(&signing(1), &public),
        "id": id,
        "open": "shelf",
        "rebuilt": true,
    });
    let seen = reopened(engine, args, "reopen.mjs", async {}).await;
    eprintln!("{seen:#}");
    assert_eq!(pieces(&seen["saved"]).len(), 10, "{seen:#}");
    let name = format!("svrngs-web-{}", seen["reopened"]["built"].as_str().unwrap());
    assert!(
        seen["reopened"]["saved"].get(&name).is_some(),
        "the new build's cache: {seen:#}"
    );
    assert_eq!(pieces(&seen["reopened"]["saved"]).len(), 10, "{seen:#}");
}

/// Whether `node`'s copy of `group` holds `words`.
fn holds(node: &Node, group: &str, words: &str) -> bool {
    let dir = node.rail().group_dir(group).unwrap();
    std::fs::read_to_string(dir.join("ring_oplog.jsonl"))
        .unwrap_or_default()
        .contains(words)
}

/// Rounds on `nodes` until `done`, within 120 s, saying `what` if not.
async fn until(nodes: &[&Node], what: &str, done: impl Fn() -> bool) {
    let start = std::time::Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(120), "never: {what}");
        for node in nodes {
            let _ = tokio::time::timeout(Duration::from_secs(10), node.round()).await;
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
}

/// `node`'s home `want`, within 90 s.
async fn moved_to(node: &Node, want: &str) {
    let start = std::time::Instant::now();
    while home(node).as_deref() != Some(want) {
        let at = home(node);
        assert!(
            start.elapsed() < Duration::from_secs(90),
            "not at {want}: at {at:?}"
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

/// `file` in `dir` written, by polling for it: the browser half's step.
async fn told(dir: &Path, file: &str) -> String {
    let path = dir.join(file);
    tokio::time::timeout(Duration::from_secs(180), async {
        while !path.exists() {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("the phone never reached {file}"));
    std::fs::read_to_string(path).unwrap()
}

in_chromium!(
    /// The phone keeps going through the home relay and back (KEEP_GOING_AT_HOME 11, 14): writes in Money offline, then
    /// again, unreloaded, once it's back.
    the_house_keeps_going_through_the_home_relay_and_comes_back
);
async fn the_house_keeps_going_through_the_home_relay_and_comes_back(engine: Engine) {
    let (public, house_relay) = (relay().await, relay().await);
    let (inner, public_at) = (public.http_addr().unwrap(), relay_url(&public));
    let (home_at, bo) = (relay_url(&house_relay), signing(7));
    let dir = tempfile::tempdir().unwrap();
    let (ada, id) = house(dir.path(), &public, &bo).await;
    let named: svrngs_node::iroh::RelayUrl = home_at.parse().unwrap();
    ada.host().meet(&id, &[named]).expect("ada keeps the group");
    let folder = dir.path().join("house");
    std::fs::create_dir(&folder).unwrap();
    keep_folder_in(&ada, &folder, &id).await;
    let script = "window.title = document.title = 'Money';";
    let page = "<!doctype html><title>Money</title><script type=module src=money.js></script>";
    super::carried::carry(
        &folder,
        "Money",
        &[("index.html", page.into()), ("money.js", script.into())],
    );
    super::carried::carried_in(&ada, "Money", &id).await;

    // The phone opens Money once and its browser closes.
    let phone = tempfile::tempdir().unwrap();
    let (outage, after) = ("bins in the outage", "bins after the outage");
    let args = json!({
        "site": site(),
        "key": hex::encode(bo.to_bytes()),
        "token": token(&signing(1), &public),
        "id": id,
        "open": "Money",
        "dir": phone.path(),
        "outage": outage,
        "after": after,
    });
    let driven = tokio::spawn(drive(engine, "keeps-going.mjs", args, None));
    told(phone.path(), "closed").await;

    // The internet goes: the public relay, and the page's site with it.
    public.shutdown().await.unwrap();
    moved_to(&ada, &home_at).await;

    // The phone, reopened on what it saved, writes; Ada's record holds it.
    std::fs::write(phone.path().join("gone"), "").unwrap();
    let during = told(phone.path(), "wrote").await;
    until(&[&ada], "the phone's line on ada's record", || {
        holds(&ada, &id, outage)
    })
    .await;

    // The internet comes back at its address (harness.rs `relay_again`).
    let _back = crate::harness::relay_again(inner).await;
    moved_to(&ada, &public_at).await;
    std::fs::write(phone.path().join("back"), "").unwrap();
    let seen = driven.await.unwrap();
    eprintln!("{during}\n{seen:#}");
    assert!(during.contains("\"status\":200"), "{during}");
    assert_eq!(seen["after"]["status"], 200, "{seen:#}");
    let stayed = &seen["stayed"];
    assert_eq!(stayed["stayed"], "the same page", "{seen:#}");
    assert_eq!(stayed["loads"], 1, "{seen:#}");
    assert_eq!(seen["same"], true, "{seen:#}");
    until(&[&ada], "the page's second line on ada's record", || {
        holds(&ada, &id, after)
    })
    .await;
}

in_chromium!(
    /// A phone with the page saved joins at home with the internet out (KEEP_GOING_AT_HOME 3, 1); control: a link
    /// naming only the public relay lets none in.
    a_phone_with_the_page_saved_joins_at_home_with_the_internet_out
);
async fn a_phone_with_the_page_saved_joins_at_home_with_the_internet_out(engine: Engine) {
    let (public, house_relay) = (relay().await, relay().await);
    let dir = tempfile::tempdir().unwrap();
    let (ada, id) = house(dir.path(), &public, &signing(7)).await;
    let at_home = relay_url(&house_relay);
    let named: svrngs_node::iroh::RelayUrl = at_home.parse().unwrap();
    ada.host().meet(&id, &[named]).expect("ada keeps the group");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let (own, out): (svrngs_core::relay::Url, svrngs_core::relay::Url) = (
        at_home.parse().unwrap(),
        relay_url(&public).parse().unwrap(),
    );
    let link = (ada.host().mint(&id, vec![own, out.clone()], None, now)).unwrap();
    let old = Token {
        relays: vec![out],
        ..link.clone()
    };
    let args = json!({ "site": site(), "link": link.encode(), "old": old.encode() });
    let ada = std::sync::Arc::new(ada);
    let (moved, moves) = (ada.clone(), at_home.clone());
    let seen = reopened(engine, args, "join-saved.mjs", async move {
        public.shutdown().await.unwrap();
        moved_to(&moved, &moves).await;
    })
    .await;
    eprintln!("{seen:#}");
    assert!(
        seen["old"]["kind"]
            .as_str()
            .unwrap_or_default()
            .contains("bad"),
        "the old link reaches nobody: {seen:#}"
    );
    assert!(
        seen["joined"]["said"]
            .as_str()
            .unwrap_or_default()
            .contains("in house"),
        "{seen:#}"
    );
    assert!(holds(&ada, &id, "Pia"), "ada's record holds her: {seen:#}");
}

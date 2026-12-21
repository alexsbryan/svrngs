//! An app the group carries (v1ui-shelf (a); V1_UI_BUILD §3.4, §7; COMMUNITY_APPS §6-§7): served from the store at its
//! own origin by each holder.
// What only the Unix-only tests here use is unused on Windows (issue #6).
#![cfg_attr(
    windows,
    allow(dead_code, unused_imports, unused_variables, unused_mut)
)]
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]
mod common;
use common::heard;
#[path = "common/computers.rs"]
mod computers;
use computers::{found, round, signing, until_on};
#[path = "common/on_wire.rs"]
mod on_wire;
use on_wire::{bridge_as, http, start, Answer};
// A lent service keeping what it is sent.
#[path = "common/keeping.rs"]
mod keeping;
#[path = "common/timing.rs"]
mod timing;
// Where llama-server and the model are, for the one test that runs them.
#[path = "common/model.rs"]
mod model;
#[path = "common/unjudged.rs"]
mod unjudged;

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{json, Value};
use svrngs_node::node::Node;
use svrngs_node::{actor_of, RailAct};

/// Ana's, Ben's and Cy's computers, on this test's wire.
async fn computers() -> (Vec<Node>, Vec<tempfile::TempDir>) {
    let dirs: Vec<_> = (0..3).map(|_| tempfile::tempdir().unwrap()).collect();
    let mut nodes = Vec::new();
    for (i, dir) in dirs.iter().enumerate() {
        nodes.push(start(i as u8 + 1, dir.path()).await);
    }
    (nodes, dirs)
}

/// `who` syncs a directory of its own under `root` in `group`, as
/// `share --folder` asks it: the directory.
async fn synced_in(who: &Node, root: &Path, group: &str) -> PathBuf {
    synced_at(who, root.join("Shared"), group).await
}

/// `who` syncs `dir` in `group`, as `share --folder` asks it: the directory.
async fn synced_at(who: &Node, dir: PathBuf, group: &str) -> PathBuf {
    std::fs::create_dir_all(&dir).unwrap();
    let said = http()
        .post(format!("http://{}/v1/folders", who.api_addr()))
        .asked_as_you()
        .json(&json!({ "dir": dir, "group": group }))
        .send()
        .await
        .unwrap();
    assert!(said.status().is_success(), "{:?}", said.text().await);
    dir
}

/// The app `name` written into `dir`, the group's synced folder, as the
/// shelf brings one: its page, which loads its script, and the script.
fn carry(dir: &Path, name: &str) {
    let app = dir.join("apps").join(name);
    std::fs::create_dir_all(&app).unwrap();
    let page =
        format!("<!doctype html><title>{name}</title><script type=module src=app.js></script>");
    std::fs::write(app.join("index.html"), page).unwrap();
    std::fs::write(app.join("app.js"), format!("// {name}'s script\n")).unwrap();
}

/// What `node` lends its browser in `group` now (`GET /v1/lends`).
async fn lends(node: &Node, group: &str) -> Value {
    let url = format!("http://{}/v1/lends?namespace={group}", node.api_addr());
    let answer = http().get(url).asked_as_you().send().await.unwrap();
    assert!(answer.status().is_success(), "{:?}", answer.text().await);
    answer.json().await.unwrap()
}

/// The lends of `kind` listed in `lends`.
fn of_kind<'a>(lends: &'a Value, kind: &str) -> Vec<&'a Value> {
    let lent = lends["lent"].as_array().unwrap();
    lent.iter().filter(|l| l["kind"] == kind).collect()
}

/// What `node` lends in `group` once it lists each of `kinds`, inside the hang guard (timing.rs `until`).
async fn listed(node: &Node, group: &str, kinds: &[&str]) -> Value {
    let what = format!("{} listed", kinds.join(" and "));
    timing::until(&what, || async {
        let seen = lends(node, group).await;
        match kinds.iter().all(|k| !of_kind(&seen, k).is_empty()) {
            true => Ok(seen),
            false => Err(format!("{seen:#}")),
        }
    })
    .await
}

/// What `node` lends in `group` once its `kind` is listed reading another lend, inside the hang guard.
async fn reads_listed(node: &Node, group: &str, kind: &str) -> Value {
    timing::until(&format!("{kind} listed reading"), || async {
        let seen = lends(node, group).await;
        let reading = of_kind(&seen, kind).first().map(|s| s["reading"].clone());
        match reading.is_some_and(|r| r.as_array().is_some_and(|r| !r.is_empty())) {
            true => Ok(seen),
            false => Err(format!("{seen:#}")),
        }
    })
    .await
}

/// The origin of the first lend of `kind` in `seen`.
fn origin_of(seen: &Value, kind: &str) -> String {
    let lend = of_kind(seen, kind)[0];
    lend["origin"].as_str().unwrap().to_string()
}

/// `path` asked at the origin `origin` on `node`'s listener, as a
/// program on that computer asks it, with its token: the answer.
async fn at(node: &Node, origin: &str, method: &str, path: &str, body: Option<Value>) -> Answer {
    let host = origin.trim_start_matches("http://").trim_end_matches('/');
    let url = format!("http://{}{path}", node.api_addr());
    let ask = http()
        .request(method.parse().unwrap(), url)
        .header("host", host)
        .asked_as_you();
    let ask = match body {
        Some(b) => ask.json(&b),
        None => ask,
    };
    ask.send().await.unwrap()
}

/// The ops of a route's answer that a fold counts, each `[by, op]`; `by` is `on_behalf_of` when named, else `person`
/// (apps/expenses/expenses.js).
fn live(read: &Value) -> Vec<Value> {
    let ops = read["ops"].as_array().expect("the route answers its ops");
    let counted = ops
        .iter()
        .filter(|o| o["voided"] == false && !o["payload"].is_null());
    counted
        .map(|o| {
            let by = Some(&o["on_behalf_of"]).filter(|b| !b.is_null());
            json!([by.unwrap_or(&o["person"]), o["payload"]])
        })
        .collect()
}

/// The containment floor's headers (COMMUNITY_APPS §6.2) on `answer`, or
/// what of them is missing.
fn floor(answer: &Answer) -> Result<(), String> {
    let h = answer.headers();
    let policy = h
        .get("content-security-policy")
        .and_then(|v| v.to_str().ok());
    let policy = policy.ok_or("no content-security-policy")?;
    for directive in [
        "default-src 'self'",
        "script-src 'self'",
        "connect-src 'self'",
        "object-src 'none'",
        "base-uri 'none'",
    ] {
        if !policy.contains(directive) {
            return Err(format!("the policy lacks {directive}: {policy}"));
        }
    }
    if h.get("x-dns-prefetch-control")
        .and_then(|v| v.to_str().ok())
        != Some("off")
    {
        return Err("no x-dns-prefetch-control: off".into());
    }
    Ok(())
}

/// **An app Ana's computer carried opens and writes on Cy's with Ana's stopped** (V1_UI_BUILD §7, 3.4). Planted: served
/// only by who brought it.
#[tokio::test]
async fn an_app_one_computer_carried_opens_and_writes_on_another_with_it_stopped() {
    let (nodes, _dirs) = computers().await;
    let (ana, ben, cy) = (&nodes[0], &nodes[1], &nodes[2]);
    let group = found("house", 9, ana, &[(ben, 2), (cy, 3)]);
    for node in [cy, ben, ana] {
        round(node).await;
    }
    let roots: Vec<_> = (0..2).map(|_| tempfile::tempdir().unwrap()).collect();
    let at_ana = synced_in(ana, roots[0].path(), &group).await;
    let at_cy = synced_in(cy, roots[1].path(), &group).await;
    carry(&at_ana, "Money");
    let page = at_cy.join("apps/Money/index.html");
    let script = at_cy.join("apps/Money/app.js");
    until_on("Money reaches Cy's folder", &[ana, cy], || {
        page.exists() && script.exists()
    })
    .await;
    ana.net().close().await;

    let listed = lends(cy, &group).await;
    let money = of_kind(&listed, "Money");
    assert_eq!(
        money.len(),
        1,
        "Cy's copy, Ana's computer not answering:\n{listed:#}"
    );
    let money = money[0];
    assert_eq!(
        money["key"],
        actor_of(&signing(3)),
        "Cy's own copy:\n{listed:#}"
    );
    assert_eq!(money["group"], group.as_str(), "{listed:#}");
    let origin = money["origin"].as_str().unwrap();

    let opened = at(cy, origin, "GET", "/", None).await;
    assert_eq!(opened.status(), 200);
    assert_eq!(floor(&opened), Ok(()));
    // Every answer at its origin says the contract, svrngs-reads too, which is answered here, never by a door.
    for answer in [&opened, &at(cy, origin, "GET", "/svrngs-reads", None).await] {
        let told = answer.headers().get(svrngs_contract::header::CONTRACT);
        assert_eq!(
            told.unwrap(),
            svrngs_contract::CONTRACT,
            "{}",
            answer.status()
        );
    }
    let html = opened.text().await.unwrap();
    assert!(html.contains("<title>Money</title>"), "{html}");
    let js = at(cy, origin, "GET", "/app.js", None).await;
    assert_eq!(
        js.headers()["content-type"],
        "text/javascript; charset=utf-8"
    );
    assert_eq!(js.text().await.unwrap(), "// Money's script\n");

    let op = json!({ "kind": "expense", "amount_cents": 4200, "description": "the gas bill" });
    let wrote = at(
        cy,
        origin,
        "POST",
        "/svrngs/acts",
        Some(json!({ "op": op })),
    )
    .await;
    assert!(wrote.status().is_success(), "{:?}", wrote.text().await);
    assert_eq!(floor(&wrote), Ok(()));
    let read: Value = at(cy, origin, "GET", "/svrngs/acts", None)
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(read["you"], "cy", "{read:#}");
    assert_eq!(
        live(&read),
        [json!(["cy", op])],
        "the app reads its act as it wrote it, Cy's:\n{read:#}"
    );
    for node in [ben, cy] {
        node.net().close().await;
    }
}

/// **A carried app opens one lend of its group and no more** (APP_ACCESS_AND_STOP A4, §5). Planted: the lend found by
/// name alone; a code in the address.
#[tokio::test]
async fn a_carried_app_opens_one_lend_of_its_group_and_no_more() {
    let (nodes, dirs) = computers().await;
    let (ana, ben, cy) = (&nodes[0], &nodes[1], &nodes[2]);
    let group = found("house", 9, ana, &[(ben, 2), (cy, 3)]);
    for node in [cy, ben, ana] {
        round(node).await;
    }
    for (dir, name, groups) in [
        (dirs[1].path(), "notes", json!([group])),
        (dirs[1].path(), "hidden", json!(["elsewhere"])),
        (dirs[2].path(), "notes", json!([group])),
    ] {
        let at = svrngs_node::lend::lends_dir(dir);
        std::fs::create_dir_all(&at).unwrap();
        let body = json!({ "groups": groups, "port": 8600, "kind": "notes", "limit": 3, "refused": [], "reads": ["films"] });
        std::fs::write(
            at.join(format!("{name}.json")),
            svrngs_node::node::approving(&body),
        )
        .unwrap();
    }
    let removed: Value = http()
        .post(format!(
            "http://{}{}",
            ana.api_addr(),
            svrngs_node::removal::REMOVALS_ROUTE
        ))
        .asked_as_you()
        .json(&json!({ "group": group, "person": "cy" }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(removed, json!({ "outcome": "out" }), "Ana removes Cy");
    let root = tempfile::tempdir().unwrap();
    let folder = synced_in(ana, root.path(), &group).await;
    carry(&folder, "Probe");
    // Carried once Ana's folder has been read again, a round's work.
    let origin = timing::until("Probe is carried on Ana's computer", || async {
        round(ana).await;
        let seen = lends(ana, &group).await;
        match of_kind(&seen, "Probe").first() {
            Some(p) => Ok(p["origin"].as_str().unwrap().to_string()),
            None => Err(format!("{seen:#}")),
        }
    })
    .await;
    let to = |lender: u8, lend: &str, whether: bool| {
        let lender = actor_of(&signing(lender));
        let whether = if whether { "&whether=true" } else { "" };
        let path = format!("/svrngs-to?lender={lender}&lend={lend}{whether}");
        let origin = origin.clone();
        async move { at(ana, &origin, "GET", &path, None).await }
    };
    let said = [
        to(2, "notes", true).await.status().as_u16(),
        to(2, "hidden", true).await.status().as_u16(),
        to(3, "notes", true).await.status().as_u16(),
    ];
    assert_eq!(
        said,
        [204, 404, 404],
        "told only whether one lend of its group opens"
    );
    let followed = to(2, "notes", false).await;
    let label = svrngs_core::pass::Label::of(signing(2).verifying_key().as_bytes(), "notes");
    let plain = format!("http://{label}.localhost:{}/", ana.api_addr().port());
    crate::common::contract_case!(
        "openLend",
        assert_eq!(
            (followed.status().as_u16(), &followed.headers()["location"]),
            (303, &plain.parse::<axum::http::HeaderValue>().unwrap()),
            "sent on to the lend's plain origin, no code, capability or proof in it"
        )
    );
    for node in [cy, ben, ana] {
        node.net().close().await;
    }
}

/// **An app reads only its own acts and writes only as the person** (V1_UI_BUILD §7; COMMUNITY_APPS §6.2). Planted: the
/// stamp read from the body; #165.
#[tokio::test]
async fn an_app_reads_only_its_own_acts_and_writes_only_as_the_person() {
    let (nodes, _dirs) = computers().await;
    let (ana, ben, cy) = (&nodes[0], &nodes[1], &nodes[2]);
    let group = found("house", 9, ana, &[(ben, 2), (cy, 3)]);
    for node in [cy, ben, ana] {
        round(node).await;
    }
    let root = tempfile::tempdir().unwrap();
    let at_cy = synced_in(cy, root.path(), &group).await;
    carry(&at_cy, "Money");
    carry(&at_cy, "Events");
    let seen = listed(cy, &group, &["Money", "Events"]).await;
    let (money, events) = (origin_of(&seen, "Money"), origin_of(&seen, "Events"));
    assert_ne!(money, events);

    let wrote: Value = at(
        cy,
        &money,
        "POST",
        "/svrngs/acts",
        Some(json!({ "op": { "kind": "expense", "amount_cents": 100 } })),
    )
    .await
    .json()
    .await
    .unwrap();
    let theirs = wrote["id"]
        .as_str()
        .expect("Money's act has an id")
        .to_string();

    let read: Value = at(cy, &events, "GET", "/svrngs/acts", None)
        .await
        .json()
        .await
        .unwrap();
    crate::common::contract_case!(
        "readActs",
        assert_eq!(
            read["ops"],
            json!([]),
            "Events reads none of Money's acts:\n{read:#}"
        )
    );

    let as_ben = json!({ "op": { "kind": "Money/expense", "amount_cents": 1 }, "on_behalf_of": "ben", "by": "ben" });
    let posted = at(cy, &events, "POST", "/svrngs/acts", Some(as_ben)).await;
    crate::common::contract_case!(
        "writeAct",
        assert!(posted.status().is_success(), "{:?}", posted.text().await)
    );
    let read: Value = at(cy, &events, "GET", "/svrngs/acts", None)
        .await
        .json()
        .await
        .unwrap();
    let acts = live(&read);
    assert_eq!(acts.len(), 1, "{read:#}");
    assert_eq!(
        acts[0][0], "cy",
        "the stamp is the person's, never the body's:\n{read:#}"
    );
    let money_read: Value = at(cy, &money, "GET", "/svrngs/acts", None)
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(
        live(&money_read).len(),
        1,
        "an act Events wrote is never Money's, whatever its kind says:\n{money_read:#}"
    );

    let bare = json!({ "corrects": theirs });
    let refused = at(cy, &money, "POST", "/svrngs/acts", Some(bare)).await;
    assert_eq!(
        refused.status(),
        400,
        "{{corrects}} alone is no act: `path`"
    );
    let read: Value = at(cy, &money, "GET", "/svrngs/acts", None)
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(live(&read).len(), 1, "and voids nothing:\n{read:#}");
    let big = json!({ "op": { "kind": "note", "text": "x".repeat(70 * 1024) } });
    let refused = at(cy, &money, "POST", "/svrngs/acts", Some(big)).await;
    assert_eq!(refused.status(), 400, "`path`, its one status");
    let said = refused.text().await.unwrap();
    assert!(
        said.contains("too large") && !said.contains("{op}"),
        "{said}"
    );

    let void = json!({ "corrects": theirs, "op": null });
    let refused = at(cy, &events, "POST", "/svrngs/acts", Some(void.clone())).await;
    assert_eq!(refused.status(), 403, "Events may not void Money's act");
    assert_eq!(floor(&refused), Ok(()));
    let own = at(cy, &money, "POST", "/svrngs/acts", Some(void)).await;
    assert!(own.status().is_success(), "{:?}", own.text().await);
    let money_read: Value = at(cy, &money, "GET", "/svrngs/acts", None)
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(
        live(&money_read),
        Vec::<Value>::new(),
        "Money voided its own act:\n{money_read:#}"
    );
    let ops = money_read["ops"].as_array().unwrap();
    assert!(
        ops.iter().any(|o| o["corrects"] == theirs.as_str()),
        "and reads the correction, as a fold that decides voids needs:\n{money_read:#}"
    );
    for node in [ana, ben, cy] {
        node.net().close().await;
    }
}

/// **A carried app is its own group's alone, and its name carries the group** (COMMUNITY_APPS §7, found 2 and 3).
#[tokio::test]
async fn a_carried_app_is_its_own_group_s_alone() {
    let (nodes, _dirs) = computers().await;
    let (ana, ben, cy) = (&nodes[0], &nodes[1], &nodes[2]);
    let films = found("films", 9, ana, &[(ben, 2)]);
    let house = found("house", 7, ana, &[(cy, 3)]);
    for node in [cy, ben, ana] {
        round(node).await;
    }
    let roots: Vec<_> = (0..2).map(|_| tempfile::tempdir().unwrap()).collect();
    for (root, group) in roots.iter().zip([&films, &house]) {
        carry(&synced_in(ana, root.path(), group).await, "Money");
    }
    let mut origins = Vec::new();
    for group in [&films, &house] {
        let seen = listed(ana, group, &["Money"]).await;
        let money = of_kind(&seen, "Money");
        assert_eq!(money.len(), 1, "one Money in each group:\n{seen:#}");
        origins.push(money[0]["origin"].as_str().unwrap().to_string());
    }
    assert_ne!(origins[0], origins[1], "two groups' Money, two origins");

    let at_ben = lends(ben, &films).await;
    let money = of_kind(&at_ben, "Money");
    assert_eq!(money.len(), 1, "Ben is told his group's Money:\n{at_ben:#}");
    assert_eq!(money[0]["group"], films.as_str(), "{at_ben:#}");
    let label = |o: &str| {
        o.trim_start_matches("http://")
            .split('.')
            .next()
            .unwrap()
            .to_string()
    };
    let bridge = bridge_as(&signing(2), ana, svrngs_core::alpn::Alpn::Member).await;
    let ask = |l: String| {
        http()
            .get(format!("http://{}/lend/{l}/", bridge.local_addr()))
            .send()
    };
    let his = ask(label(&origins[0])).await.unwrap();
    assert_eq!(his.status(), 200, "Ben opens his group's Money");
    let not_his = ask(label(&origins[1])).await.unwrap();
    assert_eq!(
        not_his.status(),
        403,
        "Ben is let into no other group's Money"
    );
    assert_eq!(not_his.headers()["x-svrngs-refused"], "closed");
    for node in [ana, ben, cy] {
        node.net().close().await;
    }
}

/// **A group's app serves only what its own sync placed**: films' file, named at house's Money, never reaches Cy
/// through it.
#[tokio::test]
async fn a_group_s_app_serves_only_what_its_own_sync_placed() {
    use svrngs_core::{Change, ContentHash, SyncFolder, SyncPath};
    let (nodes, _dirs) = computers().await;
    let (ana, ben, cy) = (&nodes[0], &nodes[1], &nodes[2]);
    let films = found("films", 9, ana, &[(ben, 2)]);
    let house = found("house", 7, ana, &[(cy, 3)]);
    for node in [cy, ben, ana] {
        round(node).await;
    }
    let roots: Vec<_> = (0..2).map(|_| tempfile::tempdir().unwrap()).collect();
    let secret = common::noise(40_000, b"films alone");
    std::fs::write(
        synced_in(ana, roots[0].path(), &films).await.join("f.bin"),
        &secret,
    )
    .unwrap();
    carry(&synced_in(ana, roots[1].path(), &house).await, "Money");
    let origin = origin_of(&listed(ana, &house, &["Money"]).await, "Money");
    let hash = ContentHash::from_bytes(*blake3::hash(&secret).as_bytes());
    let placed = |g: &str, path: &str| {
        let layout = ana.rail().admission(g).unwrap().layout();
        layout
            .iter()
            .any(|p| p.path.as_str() == path && p.hash == hash)
    };
    until_on("Ana's films file placed", &[ana, ben], || {
        placed(&films, "f.bin")
    })
    .await;
    let named = Change {
        path: SyncPath::parse("apps/Money/leak.bin").unwrap(),
        now: Some((hash, secret.len() as u64)),
        base: None,
    };
    let act = SyncFolder {
        folder: "Shared".into(),
        changes: vec![named],
    };
    cy.rail().commit(&house, &act).unwrap().unwrap();
    let reached = || placed(&house, "apps/Money/leak.bin");
    until_on("Cy's act reaches Ana", &[ana, cy], reached).await;

    let label = origin
        .trim_start_matches("http://")
        .split('.')
        .next()
        .unwrap();
    let bridge = bridge_as(&signing(3), ana, svrngs_core::alpn::Alpn::Member).await;
    let url = format!("http://{}/lend/{label}/leak.bin", bridge.local_addr());
    let answer = http().get(url).send().await.unwrap();
    let status = answer.status();
    let body = answer.bytes().await.unwrap();
    for node in [ana, ben, cy] {
        node.net().close().await;
    }
    assert_ne!(status, 200, "Ana's house Money refuses Cy her films file");
    assert_ne!(&body[..], &secret[..], "no byte of it reaches Cy");
}

/// **A file the store holds but cannot read is said so, not as not held yet** (#163): 500 `fault`, never 503. Planted:
/// HEAD before #163's fix.
#[tokio::test]
async fn a_file_the_store_cannot_read_is_said_so_never_as_not_held_yet() {
    let (nodes, dirs) = computers().await;
    let ana = &nodes[0];
    let group = found("house", 9, ana, &[]);
    round(ana).await;
    let root = tempfile::tempdir().unwrap();
    let folder = synced_in(ana, root.path(), &group).await;
    carry(&folder, "Money");
    let big = "x".repeat(100 * 1024);
    std::fs::write(folder.join("apps/Money/big.js"), &big).unwrap();
    let origin = timing::until("Money listed, its big.js served", || async {
        let origin = origin_of(&listed(ana, &group, &["Money"]).await, "Money");
        match at(ana, &origin, "GET", "/big.js", None)
            .await
            .status()
            .as_u16()
        {
            200 => Ok(origin),
            status => Err(format!("{origin}/big.js: {status}")),
        }
    })
    .await;
    assert_eq!(at(ana, &origin, "GET", "/big.js", None).await.status(), 200);
    let data = dirs[0].path().join("blobs/data");
    let held = std::fs::read_dir(&data).unwrap().map(|e| e.unwrap().path());
    let held: Vec<_> = held
        .filter(|p| std::fs::metadata(p).unwrap().len() == big.len() as u64)
        .collect();
    assert_eq!(held.len(), 1, "the file's data in {}", data.display());
    std::fs::OpenOptions::new()
        .write(true)
        .open(&held[0])
        .unwrap()
        .set_len(0)
        .unwrap();
    let answer = at(ana, &origin, "GET", "/big.js", None).await;
    let status = answer.status();
    let said = answer.text().await.unwrap();
    assert_eq!(status, 500, "{said}");
    assert!(
        said.contains(r#""kind":"fault""#) && !said.contains("does not hold it yet"),
        "{said}"
    );
    ana.net().close().await;
}

/// **Bringing from the shelf traces why it could not write** (#164): the trace names the write's error. Planted: HEAD
/// before #164's fix.
#[cfg(unix)]
#[tokio::test]
async fn bringing_from_the_shelf_traces_why_it_could_not_write() {
    use std::os::unix::fs::PermissionsExt;
    let (said, _heard) = heard("folder=debug");
    let (nodes, _dirs) = computers().await;
    let ana = &nodes[0];
    let group = found("house", 9, ana, &[]);
    round(ana).await;
    let root = tempfile::tempdir().unwrap();
    let folder = synced_at(ana, root.path().join("house"), &group).await;
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555)).unwrap();
    let home = format!("svrngs.localhost:{}", ana.api_addr().port());
    let body = json!([group, ["Money"]]).to_string();
    let answer = http()
        .post(format!("http://{}/shelf", ana.api_addr()))
        .header("host", &home)
        .headers(on_wire::proved(ana, None, "POST", "/shelf", &body).await)
        .header("sec-fetch-site", "same-origin")
        .header("sec-fetch-mode", "cors")
        .header("origin", format!("http://{home}"))
        .header("content-type", "application/json")
        .body(body)
        .send()
        .await
        .unwrap();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    let status = answer.status();
    let words = answer.text().await.unwrap();
    assert_eq!(status, 500, "{words}");
    assert!(
        words.contains("can’t be written") && !words.contains("denied"),
        "{words}"
    );
    let traced = String::from_utf8_lossy(&said.0.lock().unwrap()).into_owned();
    let why = |l: &str| l.contains("Permission denied") && l.contains("can’t be written");
    assert!(
        traced.lines().any(why),
        "the write's error traced:\n{traced}"
    );
    ana.net().close().await;
}

/// **An app brought from the shelf lands in the group's own folder** (docs/guide/folders.md). Planted: written into the
/// group's first folder by name.
#[tokio::test]
async fn an_app_brought_lands_in_the_group_s_own_folder() {
    let (nodes, _dirs) = computers().await;
    let ana = &nodes[0];
    let group = found("house", 9, ana, &[]);
    round(ana).await;
    let root = tempfile::tempdir().unwrap();
    let own = synced_at(ana, root.path().join("house"), &group).await;
    let drop = synced_at(ana, root.path().join("drop"), &group).await;
    let home = format!("svrngs.localhost:{}", ana.api_addr().port());
    let body = json!([group, ["Money"]]).to_string();
    let answer = http()
        .post(format!("http://{}/shelf", ana.api_addr()))
        .header("host", &home)
        .headers(on_wire::proved(ana, None, "POST", "/shelf", &body).await)
        .header("sec-fetch-site", "same-origin")
        .header("sec-fetch-mode", "cors")
        .header("origin", format!("http://{home}"))
        .header("content-type", "application/json")
        .body(body)
        .send()
        .await
        .unwrap();
    let status = answer.status();
    assert_eq!(status, 200, "{}", answer.text().await.unwrap());
    let money = |dir: &Path| dir.join("apps/Money/index.html").is_file();
    assert!(money(&own), "Money in house's own folder");
    assert!(!money(&drop), "Money not in the folder shared beside it");
    ana.net().close().await;
}

/// **A group's own folder placed apart takes what is brought** (group.rs `apart`). Planted: the folder matched by its
/// directory name, refused 409.
#[tokio::test]
async fn an_app_brought_lands_in_the_group_s_own_folder_placed_apart() {
    let (nodes, _dirs) = computers().await;
    let ana = &nodes[0];
    let group = found("house", 9, ana, &[]);
    round(ana).await;
    let root = tempfile::tempdir().unwrap();
    let placed = root.path().join(format!("house-{}", &group[..8]));
    let own = synced_at(ana, placed, &group).await;
    let home = format!("svrngs.localhost:{}", ana.api_addr().port());
    let body = json!([group, ["Money"]]).to_string();
    let answer = http()
        .post(format!("http://{}/shelf", ana.api_addr()))
        .header("host", &home)
        .headers(on_wire::proved(ana, None, "POST", "/shelf", &body).await)
        .header("sec-fetch-site", "same-origin")
        .header("sec-fetch-mode", "cors")
        .header("origin", format!("http://{home}"))
        .header("content-type", "application/json")
        .body(body)
        .send()
        .await
        .unwrap();
    let status = answer.status();
    assert_eq!(status, 200, "{}", answer.text().await.unwrap());
    assert!(own.join("apps/Money/index.html").is_file());
    let look =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/home/look.css")).unwrap();
    let brought = std::fs::read_to_string(own.join("apps/Money/look.css")).unwrap();
    assert_eq!(brought, look, "the home page's look.css beside it");
    ana.net().close().await;
}

/// **A folder under apps/ no lend can be named by is traced as left out** (#167). Planted: HEAD before #167's fix,
/// which dropped it untraced.
#[tokio::test]
async fn a_folder_under_apps_no_lend_can_be_named_by_is_traced_as_left_out() {
    let (said, _heard) = heard("folder=debug");
    let (nodes, _dirs) = computers().await;
    let ana = &nodes[0];
    let group = found("house", 9, ana, &[]);
    round(ana).await;
    let root = tempfile::tempdir().unwrap();
    let folder = synced_in(ana, root.path(), &group).await;
    carry(&folder, "Money");
    carry(&folder, "no kind!");
    let seen = listed(ana, &group, &["Money"]).await;
    assert_eq!(of_kind(&seen, "Money").len(), 1, "{seen:#}");
    let traced = String::from_utf8_lossy(&said.0.lock().unwrap()).into_owned();
    let left = |l: &str| l.contains("no kind!") && l.contains("left out");
    assert!(
        traced.lines().any(left),
        "the folder left out is named:\n{traced}"
    );
    ana.net().close().await;
}

/// **A carried app runs as it was brought after a member changes its files** (canon-pin; WHAT_RUNS_AS_YOU §2, §3): else
/// everyone runs the change as them.
#[tokio::test]
async fn a_carried_app_runs_as_it_was_brought_after_a_member_changes_it() {
    let (nodes, _dirs) = computers().await;
    let (ana, ben, cy) = (&nodes[0], &nodes[1], &nodes[2]);
    let group = found("house", 9, ana, &[(ben, 2), (cy, 3)]);
    for node in [cy, ben, ana] {
        round(node).await;
    }
    let roots: Vec<_> = (0..3).map(|_| tempfile::tempdir().unwrap()).collect();
    let mut folders = Vec::new();
    for (node, root) in [ana, ben, cy].into_iter().zip(&roots) {
        folders.push(synced_in(node, root.path(), &group).await);
    }
    carry(&folders[0], "Money");
    let script = |i: usize| std::fs::read_to_string(folders[i].join("apps/Money/app.js"));
    let brought = "// Money's script\n";
    until_on("Money reaches every folder", &[ana, ben, cy], || {
        (0..3).all(|i| script(i).is_ok_and(|s| s == brought))
    })
    .await;
    let changed = "// Ben's script, run as whoever opens Money\n";
    std::fs::write(folders[1].join("apps/Money/app.js"), changed).unwrap();
    until_on(
        "Ben's change reaches Ana's and Cy's folders",
        &[ben, ana, cy],
        || {
            [0, 2]
                .iter()
                .all(|&i| script(i).is_ok_and(|s| s == changed))
        },
    )
    .await;
    for (who, node, seed) in [("Ana", ana, 1), ("Cy", cy, 3)] {
        let listed = lends(node, &group).await;
        let own = of_kind(&listed, "Money")
            .into_iter()
            .find(|l| l["key"] == actor_of(&signing(seed)));
        let origin = own.expect("its own copy")["origin"]
            .as_str()
            .unwrap()
            .to_string();
        let js = at(node, &origin, "GET", "/app.js", None).await;
        assert_eq!(js.status(), 200);
        assert_eq!(
            js.text().await.unwrap(),
            brought,
            "Money runs as it was brought on {who}'s computer, not as Ben changed it"
        );
    }
    for node in [ana, ben, cy] {
        node.net().close().await;
    }
}

/// **Give's cards wait for a lending person's own yes** (custody/cards.rs). Planted: carried.rs `unsaid` reading Ben's
/// own placing alone.
#[cfg(unix)]
#[tokio::test]
async fn give_s_cards_wait_for_a_lending_person_s_own_yes() {
    let (nodes, dirs) = computers().await;
    let (ana, ben, cy) = (&nodes[0], &nodes[1], &nodes[2]);
    let group = found("house", 9, ana, &[(ben, 2), (cy, 3)]);
    for node in [cy, ben, ana] {
        round(node).await;
    }
    let roots: Vec<_> = (0..3).map(|_| tempfile::tempdir().unwrap()).collect();
    let mut folders = Vec::new();
    for (node, root) in [ana, ben, cy].into_iter().zip(&roots) {
        folders.push(synced_in(node, root.path(), &group).await);
    }
    let give = folders[0].join("apps/give");
    std::fs::create_dir_all(&give).unwrap();
    std::fs::write(
        give.join("index.html"),
        "<!doctype html><title>Give</title>",
    )
    .unwrap();
    std::fs::write(give.join("cards.json"), "[]\n").unwrap();
    let there = |i: usize| folders[i].join("apps/give/cards.json").is_file();
    until_on("Give's cards reach Ben's folder", &[ana, ben], || there(1)).await;
    let asked = async |node: &Node| {
        let listed = lends(node, &group).await;
        (listed["changed"].as_array().into_iter().flatten()).any(|c| c["app"] == "give")
    };
    assert!(!asked(ben).await, "Ben, not lending, is asked nothing");
    for dir in &dirs[..2] {
        svrngs_node::custody::run::lend_from_here(dir.path(), true).unwrap();
    }
    assert!(asked(ben).await, "Ben, lending, is asked for his yes");
    assert!(!asked(ana).await, "Ana placed them, her yes");
    let said = on_home(ben, "/runs", &json!([group, "give"])).await;
    assert!(said.status().is_success(), "{:?}", said.text().await);
    assert!(!asked(ben).await, "Ben said yes");
    for node in [ana, ben, cy] {
        node.net().close().await;
    }
}

/// What `node`, of the seed `seed`, serves its own person as Money's
/// script in `group`, and whether it lists Money as changed for them.
async fn served(node: &Node, group: &str, seed: u8) -> (String, bool) {
    let listed = lends(node, group).await;
    let own = of_kind(&listed, "Money")
        .into_iter()
        .find(|l| l["key"] == actor_of(&signing(seed)));
    let origin = own.expect("its own copy")["origin"]
        .as_str()
        .unwrap()
        .to_string();
    let js = at(node, &origin, "GET", "/app.js", None)
        .await
        .text()
        .await
        .unwrap();
    let changed = listed["changed"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["app"] == "Money");
    (js, changed)
}

/// **An author's own change runs for them at once, anyone else's waits on their yes** (EXTENSION_POINT §7, G5).
/// Planted: `runs_as` as `Runs::of` alone.
#[tokio::test]
async fn an_author_s_own_change_runs_for_them_and_anyone_else_s_waits_on_their_yes() {
    let (nodes, _dirs) = computers().await;
    let (ana, ben, cy) = (&nodes[0], &nodes[1], &nodes[2]);
    let group = found("house", 9, ana, &[(ben, 2), (cy, 3)]);
    for node in [cy, ben, ana] {
        round(node).await;
    }
    let roots: Vec<_> = (0..3).map(|_| tempfile::tempdir().unwrap()).collect();
    let mut folders = Vec::new();
    for (node, root) in [ana, ben, cy].into_iter().zip(&roots) {
        folders.push(synced_in(node, root.path(), &group).await);
    }
    carry(&folders[0], "Money");
    let read = |i: usize, f: &str| std::fs::read_to_string(folders[i].join("apps/Money").join(f));
    let brought = "// Money's script\n";
    let all = [ana, ben, cy];
    until_on("Money reaches every folder", &all, || {
        (0..3).all(|i| read(i, "app.js").is_ok_and(|s| s == brought))
    })
    .await;
    let bens = "// Ben's script, his own change\n";
    std::fs::write(folders[1].join("apps/Money/app.js"), bens).unwrap();
    until_on("Ben's change reaches Ana's and Cy's folders", &all, || {
        [0, 2]
            .iter()
            .all(|&i| read(i, "app.js").is_ok_and(|s| s == bens))
    })
    .await;
    assert_eq!(
        served(ben, &group, 2).await,
        (bens.to_string(), false),
        "Ben runs his own change"
    );
    assert_eq!(
        served(ana, &group, 1).await,
        (brought.to_string(), true),
        "Ana runs Money as brought"
    );
    let cys = "<!doctype html><title>Cy's Money</title><script type=module src=app.js></script>";
    std::fs::write(folders[2].join("apps/Money/index.html"), cys).unwrap();
    until_on("Cy's page reaches Ben's folder", &all, || {
        read(1, "index.html").is_ok_and(|s| s == cys)
    })
    .await;
    assert_eq!(
        served(ben, &group, 2).await,
        (brought.to_string(), true),
        "Cy's change waits on Ben's yes"
    );
    for node in [ana, ben, cy] {
        node.net().close().await;
    }
}

/// **A computer that never held an app as it was brought fetches it** (canon-pin (b)). Planted: no fetch, 503 "does not
/// hold it yet" for good.
#[tokio::test]
async fn a_computer_that_never_held_an_app_as_brought_fetches_it() {
    let (nodes, _dirs) = computers().await;
    let (ana, ben, cy) = (&nodes[0], &nodes[1], &nodes[2]);
    let group = found("house", 9, ana, &[(ben, 2), (cy, 3)]);
    for node in [cy, ben, ana] {
        round(node).await;
    }
    let roots: Vec<_> = (0..3).map(|_| tempfile::tempdir().unwrap()).collect();
    let at_ana = synced_in(ana, roots[0].path(), &group).await;
    let at_ben = synced_in(ben, roots[1].path(), &group).await;
    carry(&at_ana, "Money");
    let script = |dir: &Path| std::fs::read_to_string(dir.join("apps/Money/app.js"));
    let (brought, changed) = ("// Money's script\n", "// Ben's script\n");
    until_on("Money reaches Ben's folder", &[ana, ben], || {
        script(&at_ben).is_ok_and(|s| s == brought)
    })
    .await;
    std::fs::write(at_ben.join("apps/Money/app.js"), changed).unwrap();
    until_on("Ben's change reaches Ana's folder", &[ben, ana], || {
        script(&at_ana).is_ok_and(|s| s == changed)
    })
    .await;
    // Cy's record takes Ben's change first, so Cy's folder never fetches
    // Money as it was brought.
    round(cy).await;
    let at_cy = synced_in(cy, roots[2].path(), &group).await;
    until_on("Ben's change reaches Cy's folder", &[cy, ana, ben], || {
        script(&at_cy).is_ok_and(|s| s == changed)
    })
    .await;
    let listed = lends(cy, &group).await;
    let own = of_kind(&listed, "Money")
        .into_iter()
        .find(|l| l["key"] == actor_of(&signing(3)));
    let origin = own.expect("Cy's own copy")["origin"]
        .as_str()
        .unwrap()
        .to_string();
    let js = at(cy, &origin, "GET", "/app.js", None).await;
    assert_eq!(js.status(), 200);
    assert_eq!(
        js.text().await.unwrap(),
        brought,
        "fetched as Ana brought it"
    );
    for node in [ana, ben, cy] {
        node.net().close().await;
    }
}

/// **A house's history, asked** (canon-spans): each person's time in the group, read against the register, never the
/// host's clock; keyed by `person_key`.
#[tokio::test]
async fn an_app_is_told_each_person_s_time_in_the_group() {
    use svrngs_node::removal::{LeaveAsk, Outcome, LEAVES_ROUTE};
    let (nodes, _dirs) = computers().await;
    let (ana, ben, cy) = (&nodes[0], &nodes[1], &nodes[2]);
    let group = found("house", 9, ana, &[(ben, 2), (cy, 3)]);
    for node in [cy, ben, ana] {
        round(node).await;
    }
    let root = tempfile::tempdir().unwrap();
    carry(&synced_in(ana, root.path(), &group).await, "Money");
    let leave = http()
        .post(format!("http://{}{LEAVES_ROUTE}", cy.api_addr()))
        .asked_as_you();
    let ask = leave
        .json(&LeaveAsk {
            group: group.clone(),
        })
        .send();
    assert_eq!(
        ask.await.unwrap().json::<Outcome>().await.unwrap(),
        Outcome::Left
    );
    let cy_key = actor_of(&signing(3));
    until_on("Cy's leave reaches Ana's computer", &[ana], || {
        ana.rail().standing_anywhere(&cy_key).is_none()
    })
    .await;
    let seen = listed(ana, &group, &["Money"]).await;
    let origin = origin_of(&seen, "Money");
    let read: Value = (at(ana, &origin, "GET", "/svrngs/acts", None)
        .await
        .json()
        .await)
        .unwrap();
    assert_eq!(
        read["people"],
        json!(["ana", "ben"]),
        "today's names, as before:\n{read:#}"
    );
    assert_eq!(
        read["group"],
        json!(group),
        "the group, which House rules names its house by:\n{read:#}"
    );
    let spans = read["spans"]
        .as_array()
        .expect("each person's time in the group");
    let span = |who: &str| -> Vec<(Value, Value)> {
        let theirs = spans.iter().filter(|s| s["person"] == who);
        theirs
            .map(|s| (s["joined"].clone(), s["left"].clone()))
            .collect()
    };
    let register = ana.rail().register(&group).unwrap();
    let ben_joined = register.members[&actor_of(&signing(2))].joined;
    let cy_left = (register.removals.iter())
        .find(|r| r.key == cy_key)
        .map(|r| r.at)
        .expect("Ana's register holds Cy's leave");
    assert_eq!(
        span("ana"),
        [(Value::Null, Value::Null)],
        "Ana founded it and stands:\n{read:#}"
    );
    let ben_s = span("ben");
    assert!(
        matches!(&ben_s[..], [(j, Value::Null)] if svrngs_core::Joined::At(j.as_i64().unwrap()) == ben_joined),
        "Ben joined when Ana admitted him, {ben_joined:?}, and stands:\n{read:#}"
    );
    let cy_s = span("cy");
    let (cy_joined, ben_joined) = (cy_s.first().and_then(|s| s.0.as_i64()), ben_s[0].0.as_i64());
    assert!(cy_joined > ben_joined, "Cy joined after Ben:\n{read:#}");
    assert_eq!(
        cy_s.iter().map(|s| s.1.as_i64()).collect::<Vec<_>>(),
        [Some(cy_left)],
        "Cy's one stretch ends when Cy's leave is timed:\n{read:#}"
    );
    assert_eq!(spans.len(), 3, "{read:#}");
    // keys-names: a page tells two of one name apart by the first key each
    // stretch names (apps/expenses/expenses.js `called`).
    for (who, seed) in [("ana", 1), ("ben", 2), ("cy", 3)] {
        let keys: Vec<_> = (spans.iter().filter(|s| s["person"] == who))
            .map(|s| s["person_key"].clone())
            .collect();
        let first = json!(actor_of(&signing(seed)));
        assert_eq!(
            keys,
            [first],
            "{who}'s stretch names their first key:\n{read:#}"
        );
    }
    for node in [ana, ben, cy] {
        node.net().close().await;
    }
}

/// **A line a device signed is carried unchanged, and only one its signer stands to sign** (capability-signed).
/// Planted: the signature check left out.
#[tokio::test]
async fn a_line_is_carried_only_signed_by_someone_in_the_group() {
    let (nodes, _dirs) = computers().await;
    let (ana, ben) = (&nodes[0], &nodes[1]);
    let group = found("house", 11, ana, &[(ben, 2)]);
    let bridge = bridge_as(&signing(2), ana, svrngs_core::alpn::Alpn::Member).await;
    let carry = |line: &svrngs_core::Op<svrngs_core::SignedOp>| {
        let at = format!("http://{}/carry", bridge.local_addr());
        http().post(at).json(&json!([group, line])).send()
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
        + 1;
    let act = |n: u32| {
        RailAct::from_json(
            json!({ "op": "record", "payload": { "kind": "Money/expense", "n": n } }),
        )
        .unwrap()
    };
    let line = |k: u8, n: u32| {
        svrngs_core::sign_act(&signing(k), &group, now, 0, None, act(n), None, None, None)
    };
    let mut tampered = line(2, 1);
    tampered.kind.act = act(2);
    for refused in [line(99, 1), tampered] {
        let answer = carry(&refused).await.unwrap();
        assert_eq!(answer.status(), 403, "{}", refused.actor);
        let said: Value = answer.json().await.unwrap();
        assert_eq!(said["refused"], "not_signed", "{said}");
        assert!(
            said["error"]
                .as_str()
                .unwrap()
                .starts_with("This entry was not signed by anyone in"),
            "{said}"
        );
    }
    let held = || {
        let a = ana.rail().admission(&group).unwrap();
        let ops = svrngs_core::tests_support::wire_ops(&a);
        ops.into_iter()
            .filter(|o| o.payload.is_some())
            .collect::<Vec<_>>()
    };
    // Every line but where the group meets, which ana's computer, keeping
    // the group, writes once on a round of its own (relay fallbacks).
    let all = || {
        let (mut ops, _) = ana
            .rail()
            .ops_missing_from_within(&group, &Default::default(), usize::MAX)
            .unwrap();
        ops.retain(|o| !matches!(o.kind.act, svrngs_core::RailAct::Meets { .. }));
        ops
    };
    let anas = || {
        all()
            .iter()
            .filter(|o| o.actor == actor_of(&signing(1)))
            .count()
    };
    assert!(held().is_empty(), "neither is held");
    let before = (all().len(), anas());

    let own = line(2, 1);
    let answer = carry(&own).await.unwrap();
    assert_eq!(answer.status(), 200);
    let said: Value = answer.json().await.unwrap();
    assert_eq!(
        (said["id"].as_str(), said["counted"].as_bool()),
        (Some(own.id.to_string().as_str()), Some(true)),
        "{said}"
    );
    let ops = held();
    assert_eq!(
        (all().len(), anas()),
        (before.0 + 1, before.1),
        "ana's computer wrote no line of its own"
    );
    assert_eq!(
        (ops.len(), ops[0].actor.as_str(), ops[0].person.as_str()),
        (1, own.actor.as_str(), "ben")
    );
    let stored = all().into_iter().find(|o| o.id == own.id).unwrap();
    assert_eq!(
        serde_json::to_string(&stored).unwrap(),
        serde_json::to_string(&own).unwrap(),
        "carried unchanged"
    );
}

/// **A phone's act in an app is signed on the phone; any computer carries it as its person's** (capability-signed;
/// HOLDER_APPROVAL §3.D).
#[tokio::test]
async fn a_phone_s_line_is_carried_and_counts_as_its_person() {
    use svrngs_core::pass::{Label, Pass};
    let (nodes, _dirs) = computers().await;
    let (ana, ben) = (&nodes[0], &nodes[1]);
    let group = found("house", 11, ana, &[(ben, 2)]);
    let holder = signing(9);
    let bridge = bridge_as(&holder, ana, svrngs_core::alpn::Alpn::Lend).await;
    let carry = |line: &svrngs_core::Op<svrngs_core::SignedOp>| {
        let at = format!("http://{}/carry", bridge.local_addr());
        http().post(at).json(&json!([group, line])).send()
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
        + 1;
    let app = Label::carried("Money", &group);
    let approver = signing(8);
    let pass = |by: u8| {
        let lends = (app.clone(), vec![]);
        Pass::approvable(
            &signing(by),
            &actor_of(&holder),
            lends,
            now + 600,
            Some(actor_of(&approver)),
        )
    };
    let act = json!({ "op": "record", "payload": { "kind": "Money/expense", "n": 1 } });
    let line = |pass: Pass| {
        let act = RailAct::from_json(act.clone()).unwrap();
        svrngs_core::sign_act(&holder, &group, now, 0, None, act, None, None, Some(pass))
    };
    let mut renamed = pass(2);
    renamed.person = actor_of(&signing(1));
    for refused in [line(pass(99)), line(renamed)] {
        let answer = carry(&refused).await.unwrap();
        assert_eq!(answer.status(), 403);
        let said: Value = answer.json().await.unwrap();
        assert_eq!(said["refused"], "not_signed", "{said}");
    }
    let unapproved = carry(&line(pass(2))).await.unwrap();
    assert_eq!(unapproved.status(), 403);
    let said: Value = unapproved.json().await.unwrap();
    assert_eq!(said["refused"], "not_approved", "{said}");
    let approved = pass(2)
        .approve(&approver, &line(pass(2)), &group, now)
        .unwrap();
    let own = line(approved);
    let said: Value = carry(&own).await.unwrap().json().await.unwrap();
    assert_eq!(said["counted"], true, "{said}");
    // Its answer lost, the phone carries the same bytes again (web/lend.js `carried`); the fold counts a line once.
    // Planted: `ingest_all` taking every line.
    let said: Value = carry(&own).await.unwrap().json().await.unwrap();
    assert_eq!(said["counted"], true, "{said}");
    let journal = ana
        .rail()
        .group_dir(&group)
        .unwrap()
        .join("ring_oplog.jsonl");
    let file = std::fs::read_to_string(journal).unwrap();
    let sig = &own.kind.sig;
    let held = file.lines().filter(|l| l.contains(sig.as_str())).count();
    assert_eq!(held, 1, "one line on the record");
    let a = ana.rail().admission(&group).unwrap();
    let ops: Vec<_> = (svrngs_core::tests_support::wire_ops(&a).into_iter())
        .filter(|o| o.payload.is_some())
        .collect();
    assert_eq!(ops.len(), 1, "only Ben's phone's own line is held: {ops:?}");
    assert_eq!(
        (ops[0].actor.as_str(), ops[0].person.as_str()),
        (own.actor.as_str(), "ben")
    );
}

/// **A member's home page opens this computer's own copy, and another computer never writes as them**
/// (capability-signed, c7452b2c; origin.rs `serving`).
#[tokio::test]
async fn a_member_writes_on_their_own_computer_s_copy_alone() {
    let (nodes, _dirs) = computers().await;
    let (ana, ben, cy) = (&nodes[0], &nodes[1], &nodes[2]);
    let group = found("house", 12, ana, &[(ben, 2), (cy, 3)]);
    for node in [cy, ben, ana] {
        round(node).await;
    }
    let roots: Vec<_> = (0..2).map(|_| tempfile::tempdir().unwrap()).collect();
    let at_ana = synced_in(ana, roots[0].path(), &group).await;
    let at_cy = synced_in(cy, roots[1].path(), &group).await;
    carry(&at_ana, "Money");
    let script = at_cy.join("apps/Money/app.js");
    until_on("Money reaches Cy's folder", &[ana, cy], || script.exists()).await;
    let mut listed = lends(cy, &group).await;
    for _ in 0..30 {
        if of_kind(&listed, "Money").len() == 2 {
            break;
        }
        round(cy).await;
        listed = lends(cy, &group).await;
    }
    let money = of_kind(&listed, "Money");
    let keys: Vec<_> = money.iter().map(|m| m["key"].as_str().unwrap()).collect();
    let (anas, cys) = (actor_of(&signing(1)), actor_of(&signing(3)));
    assert_eq!(
        keys,
        [cys.as_str(), anas.as_str()],
        "Cy's own copy first:\n{listed:#}"
    );

    let origin = money[0]["origin"].as_str().unwrap();
    assert_eq!(
        money[1]["origin"], origin,
        "one Money, whichever computer carries it"
    );

    // Cy's write reaching Ana's door, as Cy's computer would carry it there.
    let expense = json!({ "op": { "kind": "expense", "amount_cents": 1 } });
    let label = origin
        .trim_start_matches("http://")
        .split('.')
        .next()
        .unwrap();
    let bridge = bridge_as(&signing(3), ana, svrngs_core::alpn::Alpn::Member).await;
    let route = format!("http://{}/lend/{label}/svrngs/acts", bridge.local_addr());
    let wrote = http().post(&route).json(&expense).send().await.unwrap();
    assert_eq!(wrote.status(), 403, "Ana's computer writes nothing as Cy");
    let said: Value = wrote.json().await.unwrap();
    assert_eq!(
        said["error"],
        "Open Money from your home page to write in it."
    );
    let old = svrngs_core::pass::Label::of(
        &signing(1).verifying_key().to_bytes(),
        &svrngs_core::pass::carried_name("Money", &group),
    );
    let kept = format!("http://{}/lend/{old}/", bridge.local_addr());
    let kept = http().get(kept).send().await.unwrap();
    assert_eq!(
        kept.status(),
        404,
        "a page kept at Ana's copy's label from before: `unlent`, its one status"
    );
    let said: Value = kept.json().await.unwrap();
    assert_eq!(
        said["error"],
        "Money has one address for the whole group now: open it again from your group’s page."
    );
    let read = http().get(&route).send().await.unwrap();
    assert_eq!(read.status(), 200, "Ana's copy still answers Cy's reads");
    let ops = read.json::<Value>().await.unwrap()["ops"]
        .as_array()
        .unwrap()
        .len();
    assert_eq!(ops, 0, "nothing written");

    let wrote = at(cy, origin, "POST", "/svrngs/acts", Some(expense)).await;
    assert!(wrote.status().is_success(), "Cy writes on Cy's own copy");
    let op: Value = wrote.json().await.unwrap();
    assert_eq!(op["actor"], cys.as_str(), "{op:#}");
}

/// **A phone's write in an app is the phone's own: the computer it reaches writes nothing as its person**
/// (capability-signed): 403; the phone signs.
#[tokio::test]
async fn a_computer_writes_nothing_as_a_phone_s_person() {
    use svrngs_core::pass::{Label, Pass};
    use svrngs_node::{Device, Person, Redemption};
    let (nodes, _dirs) = computers().await;
    let ana = &nodes[0];
    let group = found("house", 13, ana, &[]);
    let append = |act| {
        let fixture = svrngs_core::tests_support::Fixture { act };
        ana.rail()
            .commit(&group, &fixture)
            .unwrap()
            .unwrap()
            .lines()[0]
            .clone()
    };
    let link = signing(8);
    let invite = append(RailAct::Invite {
        key: actor_of(&link),
        until: i64::MAX,
        device_of: None,
    });
    let bo = Person::parse("bo").unwrap();
    let redeemed = Redemption::sign(&signing(7), &group, &invite.id, &bo, Device::Browser);
    append(RailAct::Admit {
        invite: Some(redeemed),
        person: bo,
        key: actor_of(&signing(7)),
    });
    let root = tempfile::tempdir().unwrap();
    let folder = synced_in(ana, root.path(), &group).await;
    carry(&folder, "Money");
    let origin = origin_of(&listed(ana, &group, &["Money"]).await, "Money");
    let label = origin.trim_start_matches("http://");
    let label = label.split('.').next().unwrap();
    let holder = signing(9);
    let until = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
        + 600;
    let app = (Label::parse(label).unwrap(), vec![]);
    let pass = Pass::sign(&signing(7), &actor_of(&holder), app, until).encode();
    let bridge = bridge_as(&holder, ana, svrngs_core::alpn::Alpn::Lend).await;
    let route = format!("http://{}/lend/{label}/svrngs/acts", bridge.local_addr());
    let expense = json!({ "op": { "kind": "expense", "amount_cents": 1 } });
    let wrote = (http().post(&route).header("x-svrngs-pass", &pass))
        .json(&expense)
        .send()
        .await
        .unwrap();
    assert_eq!(wrote.status(), 403, "{:?}", wrote.text().await);
    let read = http()
        .get(&route)
        .header("x-svrngs-pass", &pass)
        .send()
        .await;
    let read = read.unwrap();
    assert_eq!(read.status(), 200, "Bo's phone still reads Money");
    let read: Value = read.json().await.unwrap();
    assert_eq!(live(&read), Vec::<Value>::new(), "nothing written as bo");
}

/// **An app is told the link a member opens it by** (MAGNETS_BUILD S7): `<page>#open=<label>`. Planted: built on the
/// page's own loopback origin.
#[tokio::test]
async fn an_app_is_told_the_link_a_member_opens_it_by() {
    let (nodes, _dirs) = computers().await;
    let ana = &nodes[0];
    let group = found("house", 10, ana, &[]);
    round(ana).await;
    let root = tempfile::tempdir().unwrap();
    carry(&synced_in(ana, root.path(), &group).await, "Money");
    let seen = listed(ana, &group, &["Money"]).await;
    let money = &of_kind(&seen, "Money")[0];
    let origin = money["origin"].as_str().unwrap().to_string();
    let link = || async {
        let read: Value = at(ana, &origin, "GET", "/svrngs/acts", None)
            .await
            .json()
            .await
            .unwrap();
        read["link"].clone()
    };
    assert_eq!(link().await, Value::Null, "no page kept, no link");
    std::fs::write(
        ana.rail().root().join("origin"),
        "https://computers.example.org/",
    )
    .unwrap();
    let label = svrngs_core::pass::Label::carried("Money", &group);
    let said = format!("https://computers.example.org/#open={}", label.as_str());
    assert_eq!(link().await, said.as_str());
    let at_label = format!("http://{}.", label.as_str());
    assert!(
        origin.starts_with(&at_label),
        "{origin}: the label it opens at here"
    );
    for node in &nodes {
        node.net().close().await;
    }
}

/// **An app is told the page its group's https links print on** (give-page-host (a)): the group's own, else this
/// computer's. Planted: computer's alone.
#[tokio::test]
async fn an_app_is_told_the_page_its_group_s_links_print_on() {
    use svrngs_core::link::Origin;
    let (nodes, _dirs) = computers().await;
    let ana = &nodes[0];
    let group = found("house", 9, ana, &[]);
    round(ana).await;
    let root = tempfile::tempdir().unwrap();
    carry(&synced_in(ana, root.path(), &group).await, "Money");
    let seen = listed(ana, &group, &["Money"]).await;
    let origin = origin_of(&seen, "Money");
    let page = || async {
        let read: Value = at(ana, &origin, "GET", "/svrngs/acts", None)
            .await
            .json()
            .await
            .unwrap();
        read.get("page")
            .cloned()
            .unwrap_or_else(|| panic!("no page beside the group:\n{read:#}"))
    };
    let printed = |given: Option<&Origin>| {
        let made = ana.host().link(&group, false, given, None).expect("a link");
        made.page.map(|p| p.as_str().to_string())
    };
    assert_eq!(page().await, Value::Null, "neither keeps a page");
    assert_eq!(printed(None), None);

    let ours = "https://computers.example.org/";
    std::fs::write(ana.rail().root().join("origin"), ours).unwrap();
    assert_eq!(page().await, ours, "the page this computer came from");
    assert_eq!(printed(None).as_deref(), Some(ours));

    let theirs = Origin::parse("https://links.example.org/our/house/").unwrap();
    assert_eq!(printed(Some(&theirs)).as_deref(), Some(theirs.as_str()));
    assert_eq!(
        page().await,
        theirs.as_str(),
        "the group's own, once a link names it"
    );
    for node in &nodes {
        node.net().close().await;
    }
}

/// The budget's number (`budget.rs` `WRITES_AN_HOUR`), said here apart so a change to it is a change a test sees.
const WRITES_AN_HOUR: usize = 200;

/// A folder app's writes for up to `secs` s from eight loops at once, each stopping at its first refusal when `stops`:
/// written, refused, last refusal.
async fn writing_loop(
    node: &Node,
    origin: &str,
    secs: u64,
    stops: bool,
) -> (usize, usize, Option<(u16, String, String)>) {
    // The runtime's clock, the door's too: paused, it moves only when every
    // task waits, so no refill comes while the loops run.
    let until_at = tokio::time::Instant::now() + Duration::from_secs(secs);
    let one = |w: usize| async move {
        let (mut wrote, mut refused, mut last) = (0, 0, None);
        let mut n = 0u64;
        while tokio::time::Instant::now() < until_at {
            n += 1;
            let op = json!({ "op": { "kind": "tick", "w": w, "n": n } });
            let answer = at(node, origin, "POST", "/svrngs/acts", Some(op)).await;
            if answer.status().is_success() {
                wrote += 1;
                continue;
            }
            refused += 1;
            let status = answer.status().as_u16();
            let word = answer
                .headers()
                .get("x-svrngs-refused")
                .map(|v| v.to_str().unwrap().to_string())
                .unwrap_or_default();
            last = Some((status, word, answer.text().await.unwrap_or_default()));
            if stops {
                break;
            }
        }
        (wrote, refused, last)
    };
    let all = tokio::join!(
        one(0),
        one(1),
        one(2),
        one(3),
        one(4),
        one(5),
        one(6),
        one(7)
    );
    let all = [all.0, all.1, all.2, all.3, all.4, all.5, all.6, all.7];
    (all.into_iter()).fold((0, 0, None), |(w, r, l), (w2, r2, l2)| {
        (w + w2, r + r2, l.or(l2))
    })
}

/// The entries of `prefix` the record on `node` holds.
async fn holds(node: &Node, group: &str, prefix: &str) -> usize {
    let url = format!("http://{}/v1/rail/log?namespace={group}", node.api_addr());
    let log: Value = http()
        .get(url)
        .asked_as_you()
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let ops = log["ops"].as_array().expect("the log answers its ops");
    ops.iter()
        .filter(|o| {
            o["payload"]["kind"]
                .as_str()
                .is_some_and(|k| k.starts_with(prefix))
        })
        .count()
}

/// Ana's computer carrying the apps `Loop` and `Other` in `house`, its
/// nodes' rounds run, and `Loop`'s and `Other`'s origins on Ana's.
async fn looping(salt: u8) -> (Vec<Node>, Vec<tempfile::TempDir>, String, String, String) {
    let (nodes, dirs) = computers().await;
    let (ana, ben, cy) = (&nodes[0], &nodes[1], &nodes[2]);
    let group = found("house", salt, ana, &[(ben, 2), (cy, 3)]);
    for node in [cy, ben, ana] {
        round(node).await;
    }
    let root = tempfile::tempdir().unwrap();
    let at_ana = synced_in(ana, root.path(), &group).await;
    carry(&at_ana, "Loop");
    carry(&at_ana, "Other");
    std::mem::forget(root);
    let seen = listed(ana, &group, &["Loop", "Other"]).await;
    let (looped, other) = (origin_of(&seen, "Loop"), origin_of(&seen, "Other"));
    (nodes, dirs, group, looped, other)
}

/// The most a run of `elapsed` may have written: the budget at once, and
/// one for every 18 seconds it took (`budget.rs` `writes_wait`, 3600 / 200).
fn at_most(elapsed: Duration) -> usize {
    WRITES_AN_HOUR + elapsed.as_secs() as usize / 18 + 1
}

/// **A folder app writing as fast as it can stops at its budget** (EXTENSION_POINT §6.1): 429 `limit`, per app.
/// Planted: `Budgeted::decide`'s check off.
#[tokio::test]
async fn a_folder_app_writing_as_fast_as_it_can_stops_at_its_budget() {
    let (nodes, _dirs, group, looped, other) = looping(41).await;
    let (ana, ben, cy) = (&nodes[0], &nodes[1], &nodes[2]);
    let started = std::time::Instant::now();
    let (wrote, refused, last) = writing_loop(ana, &looped, 120, true).await;
    let (status, word, said) = last.expect("the loop was told no");
    assert!(
        wrote >= WRITES_AN_HOUR
            && wrote <= at_most(started.elapsed())
            && (status, word.as_str()) == (429, "limit"),
        "a loop of 8 stops at the budget, refused limit: wrote {wrote}, {status} {word}: {said}"
    );
    assert!(refused >= 1, "{refused}");
    let error: Value = serde_json::from_str(&said).unwrap();
    assert_eq!(error["kind"], "limit", "{said}");
    let words = error["error"].as_str().unwrap();
    assert!(
        words.contains(&format!("{WRITES_AN_HOUR} entries")) && words.contains("Loop"),
        "the words name the limit: {words}"
    );
    let mut held = 0;
    for _ in 0..60 {
        for node in [ana, ben, cy, ben] {
            round(node).await;
        }
        held = holds(ben, &group, "Loop/").await;
        if held >= wrote {
            break;
        }
    }
    assert_eq!(
        held, wrote,
        "Ben's copy holds exactly what the budget let through"
    );
    let read = at(ana, &looped, "GET", "/svrngs/acts", None).await;
    assert!(read.status().is_success(), "reading still works");
    let write = json!({ "op": { "kind": "note" } });
    let elsewhere = at(ana, &other, "POST", "/svrngs/acts", Some(write)).await;
    assert!(
        elsewhere.status().is_success(),
        "a budget is one app's; another app of the same person's writes"
    );
    for node in [ana, ben, cy] {
        node.net().close().await;
    }
}

/// **A phone's line is held to its app's budget** (EXTENSION_POINT §6.1, `/carry`), voids too. Planted: `line_spent`'s
/// check off; `of_corrected` off.
#[tokio::test]
async fn a_phone_s_line_past_the_app_s_budget_is_refused() {
    let (nodes, _dirs) = computers().await;
    let (ana, ben) = (&nodes[0], &nodes[1]);
    let group = found("house", 42, ana, &[(ben, 2)]);
    let bridge = bridge_as(&signing(2), ana, svrngs_core::alpn::Alpn::Member).await;
    let carry = |line: &svrngs_core::Op<svrngs_core::SignedOp>| {
        let at = format!("http://{}/carry", bridge.local_addr());
        http().post(at).json(&json!([group, line])).send()
    };
    let (now, lines) = at_last_slot(ana, &group);
    assert_eq!(
        carry(&lines[WRITES_AN_HOUR - 1]).await.unwrap().status(),
        200
    );
    let past = carry(&lines[WRITES_AN_HOUR]).await.unwrap();
    assert_eq!(past.status(), 429);
    assert_eq!(past.headers()["x-svrngs-refused"], "limit");
    let retry: u64 = past.headers()["retry-after"]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!(
        (1..=18).contains(&retry),
        "the wait, at most one refill: {retry}"
    );
    let said = past.text().await.unwrap();
    assert!(
        said.contains("200 entries") && said.contains("Money"),
        "{said}"
    );
    let held = holds(ana, &group, "Money/").await;
    assert_eq!(held, WRITES_AN_HOUR, "the extra line is not held");
    let void = RailAct::from_json(
        json!({ "op": "correct", "corrects": lines[0].id, "replacement": null }),
    )
    .unwrap();
    let last = lines[WRITES_AN_HOUR - 1].clone();
    let voided = svrngs_core::sign_act(
        &signing(2),
        &group,
        now,
        WRITES_AN_HOUR as u64,
        Some(last.id),
        void,
        None,
        None,
        None,
    );
    let past = carry(&voided).await.unwrap();
    assert_eq!(past.status(), 429, "a void is an entry of the app it voids");
    assert_eq!(past.headers()["x-svrngs-refused"], "limit");
    let again = carry(&lines[0]).await.unwrap();
    assert_eq!(again.status(), 200, "a line already held is taken again");
    for node in [ana, ben] {
        node.net().close().await;
    }
}

/// **A loop voiding one of its own entries stops at the budget as well** (EXTENSION_POINT §7, G1): each void is kept by
/// every member. Planted: `spent`.
#[tokio::test]
async fn a_loop_voiding_its_own_entry_stops_at_the_budget() {
    let (nodes, _dirs, _group, looped, _) = looping(44).await;
    let ana = &nodes[0];
    let first = json!({ "op": { "kind": "tick" } });
    let started = std::time::Instant::now();
    let wrote = at(ana, &looped, "POST", "/svrngs/acts", Some(first)).await;
    assert!(wrote.status().is_success(), "the record is written");
    let id: Value = wrote.json().await.unwrap();
    let void = json!({ "corrects": id["id"], "op": null });
    let mut voided = 0;
    let mut told = None;
    for _ in 0..WRITES_AN_HOUR + 5 {
        let answer = at(ana, &looped, "POST", "/svrngs/acts", Some(void.clone())).await;
        if !answer.status().is_success() {
            let word = answer.headers()["x-svrngs-refused"]
                .to_str()
                .unwrap()
                .to_string();
            told = Some((answer.status().as_u16(), word));
            break;
        }
        voided += 1;
    }
    let in_all = voided + 1;
    assert!(
        in_all >= WRITES_AN_HOUR
            && in_all <= at_most(started.elapsed())
            && told == Some((429, "limit".to_string())),
        "the record and then voids of it reach the budget: {in_all}, {told:?}"
    );
    for node in &nodes {
        node.net().close().await;
    }
}

/// **A burst to the limit is told its wait, and a write after it is taken;** a far-future stamp is clamped. Planted:
/// `max(ts)` out; `ts.min(now)` out.
#[tokio::test]
async fn a_burst_is_told_its_wait_and_a_write_after_it_is_taken() {
    let (nodes, _dirs) = computers().await;
    let (ana, ben) = (&nodes[0], &nodes[1]);
    let group = found("house", 45, ana, &[(ben, 2)]);
    let bridge = bridge_as(&signing(2), ana, svrngs_core::alpn::Alpn::Member).await;
    let carry = |line: &svrngs_core::Op<svrngs_core::SignedOp>| {
        let at = format!("http://{}/carry", bridge.local_addr());
        http().post(at).json(&json!([group, line])).send()
    };
    let clock = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64
    };
    let sign = |kind: &str, seq: u64, ts: i64, prev: Option<_>| {
        let body = json!({ "op": "record", "payload": { "kind": kind, "n": seq } });
        let act = RailAct::from_json(body).unwrap();
        svrngs_core::sign_act(&signing(2), &group, ts, seq, prev, act, None, None, None)
    };
    // After the stamp ben joined at, or the record does not count his lines.
    let now = clock() + 1;
    let (mut seq, mut prev) = (0u64, None);
    let mut burst = Vec::new();
    for _ in 0..WRITES_AN_HOUR - 1 {
        let line = sign("Money/expense", seq, now, prev.clone());
        prev = Some(line.id.clone());
        burst.push(line);
        seq += 1;
    }
    assert_eq!(ana.rail().ingest_all(&group, &burst).unwrap(), burst.len());
    let last = sign("Money/expense", seq, now, prev.clone());
    assert_eq!(
        carry(&last).await.unwrap().status(),
        200,
        "last allowed line"
    );
    prev = Some(last.id.clone());
    seq += 1;
    let past = carry(&sign("Money/expense", seq, now, prev.clone()))
        .await
        .unwrap();
    assert_eq!(past.status(), 429);
    assert_eq!(past.headers()["x-svrngs-refused"], "limit");
    let wait: u64 = past.headers()["retry-after"]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!((1..=18).contains(&wait), "the stated wait: {wait}");
    let said = past.text().await.unwrap();
    assert!(said.contains(&format!("in {wait} seconds")), "{said}");
    tokio::time::sleep(Duration::from_secs(wait + 1)).await;
    let after = sign("Money/expense", seq, clock(), prev.clone());
    assert_eq!(
        carry(&after).await.unwrap().status(),
        200,
        "the wait refilled one"
    );
    prev = Some(after.id.clone());
    seq += 1;
    let next = sign("Money/expense", seq, clock(), prev.clone());
    assert_eq!(
        carry(&next).await.unwrap().status(),
        429,
        "one refilled, so the next waits"
    );
    let far = sign("Far/note", seq, clock() + 100_000, prev.clone());
    assert_eq!(
        carry(&far).await.unwrap().status(),
        200,
        "the far stamp is taken"
    );
    prev = Some(far.id.clone());
    seq += 1;
    let then = sign("Far/note", seq, clock(), prev.clone());
    assert_eq!(
        carry(&then).await.unwrap().status(),
        200,
        "a far stamp locks no one out"
    );
    for node in [ana, ben] {
        node.net().close().await;
    }
}

/// EXTENSION_POINT §6.1 by hand (`SVRNGS_WRITE_LOOP_SECS`, default 60): Ben's copy holds no more than the budget.
/// Before it, 624 of 624 (this commit).
#[tokio::test]
#[ignore = "beside `a_folder_app_writing_as_fast_as_it_can_stops_at_its_budget`, which the gate runs: the 60-second run of §6.1"]
async fn a_folder_app_for_sixty_seconds() {
    let (nodes, _dirs, group, looped, _) = looping(43).await;
    let (ana, ben, cy) = (&nodes[0], &nodes[1], &nodes[2]);
    let secs = std::env::var("SVRNGS_WRITE_LOOP_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(60);
    let (wrote, refused, last) = writing_loop(ana, &looped, secs, false).await;
    let mut held = 0;
    for _ in 0..120 {
        for node in [ana, ben, cy, ben] {
            round(node).await;
        }
        held = holds(ben, &group, "Loop/").await;
        if held >= wrote {
            break;
        }
    }
    eprintln!(
        "RESULT: {secs} s, wrote {wrote}, refused {refused}, last {last:?}, ben holds {held}"
    );
    assert_eq!(held, wrote);
    let at_most = WRITES_AN_HOUR + secs as usize / 18 + 1;
    assert!(wrote >= WRITES_AN_HOUR && wrote <= at_most, "{wrote}");
    for node in [ana, ben, cy] {
        node.net().close().await;
    }
}

/// A port a service answers at on the wire; none is bound.
const PORT: u16 = 9001;

/// A lent service on `ben`'s computer at [`PORT`], answered in this process (on_wire.rs `serve`, harness 2), counting
/// requests, answering port and count.
fn counting(ben: &Node) -> (u16, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    use std::sync::atomic::Ordering::Relaxed;
    let asked = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = asked.clone();
    on_wire::serve(ben, PORT, move |mut sock| {
        let count = count.clone();
        async move {
            let mut head = [0u8; 8192];
            let n = tokio::io::AsyncReadExt::read(&mut sock, &mut head).await;
            if n.is_ok_and(|n| n > 0) {
                count.fetch_add(1, Relaxed);
            }
            let body = r#"{"films":[]}"#;
            let answer = format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
            let _ = tokio::io::AsyncWriteExt::write_all(&mut sock, answer.as_bytes()).await;
        }
    });
    (PORT, asked)
}

/// A [`keeping::keep_one`] service on `ben`'s computer at [`PORT`], answered in this
/// process (on_wire.rs `serve`, harness 2).
fn keeping_at(ben: &Node) -> (u16, keeping::Kept) {
    let asked = keeping::Kept::default();
    let kept = asked.clone();
    on_wire::serve(ben, PORT, move |s| {
        keeping::keep_one(s, kept.clone(), keeping::embedding)
    });
    (PORT, asked)
}

/// Ben lends `films` to a [`counting`] service; Ana carries `Reader`, whose yes names them: the nodes, Reader's origin,
/// films' label and the count.
async fn reading(
    salt: u8,
) -> (
    Vec<Node>,
    Vec<tempfile::TempDir>,
    String,
    String,
    std::sync::Arc<std::sync::atomic::AtomicUsize>,
) {
    let (nodes, dirs) = computers().await;
    let (ana, ben, cy) = (&nodes[0], &nodes[1], &nodes[2]);
    let group = found("house", salt, ana, &[(ben, 2), (cy, 3)]);
    for node in [cy, ben, ana] {
        round(node).await;
    }
    let (port, asked) = counting(ben);
    let declared = svrngs_node::lend::lends_dir(dirs[1].path());
    std::fs::create_dir_all(&declared).unwrap();
    let films = json!({ "groups": [group], "port": port, "kind": "films", "refused": [] });
    std::fs::write(
        declared.join("films.json"),
        svrngs_node::node::approving(&films),
    )
    .unwrap();
    let root = tempfile::tempdir().unwrap();
    let at_ana = synced_in(ana, root.path(), &group).await;
    carry(&at_ana, "Reader");
    std::fs::write(at_ana.join("apps/Reader/reads.txt"), "films\n").unwrap();
    std::mem::forget(root);
    let origin = origin_of(&listed(ana, &group, &["Reader"]).await, "Reader");
    let app = origin
        .trim_start_matches("http://")
        .split('.')
        .next()
        .unwrap();
    let label =
        svrngs_core::pass::Label::of(signing(2).verifying_key().as_bytes(), "films").to_string();
    let yes =
        json!({ actor_of(&signing(1)): { app: { "said": "yes", "at": 1, "lends": [label] } } });
    std::fs::write(dirs[0].path().join("reaching.json"), yes.to_string()).unwrap();
    (nodes, dirs, origin, label, asked)
}

/// `secs` s of eight loops at once, each reading `label` through `origin`'s `/svrngs-lend/`, each stopping at its first
/// refusal when `stops`.
async fn reading_loop(
    node: &Node,
    origin: &str,
    label: &str,
    secs: u64,
    stops: bool,
) -> (usize, usize, Option<(u16, String, String, Option<u64>)>) {
    let until_at = std::time::Instant::now() + Duration::from_secs(secs);
    let url = format!("http://{}/svrngs-lend/{label}/films", node.api_addr());
    let host = origin.trim_start_matches("http://").trim_end_matches('/');
    // One client, its connections kept: a refusal is answered so fast that
    // a connection each runs this computer out of ports within a minute.
    let client = http();
    let one = || async {
        let (mut read, mut refused, mut last) = (0, 0, None);
        // A loop that stops ends at its refusal or past twice the rate: no
        // time a loaded machine can move decides it.
        while stops || std::time::Instant::now() < until_at {
            let ask = client.get(&url).header("host", host);
            let answer = ask.asked_as_you().send().await.unwrap();
            if answer.status().is_success() {
                read += 1;
                // Never refused, a paused clock would never end the loop.
                if stops && read > 2 * READS_A_MINUTE {
                    break;
                }
                continue;
            }
            refused += 1;
            let status = answer.status().as_u16();
            let word = (answer.headers().get("x-svrngs-refused"))
                .map(|v| v.to_str().unwrap().to_string())
                .unwrap_or_default();
            let wait =
                (answer.headers().get("retry-after")).and_then(|v| v.to_str().ok()?.parse().ok());
            last = Some((status, word, answer.text().await.unwrap_or_default(), wait));
            if stops {
                break;
            }
        }
        (read, refused, last)
    };
    let all = tokio::join!(one(), one(), one(), one(), one(), one(), one(), one());
    let all = [all.0, all.1, all.2, all.3, all.4, all.5, all.6, all.7];
    (all.into_iter()).fold((0, 0, None), |(w, r, l), (w2, r2, l2)| {
        (w + w2, r + r2, l.or(l2))
    })
}

/// The rate's number (door/limit.rs `READS_A_MINUTE`), said here apart so
/// a change to it is a change to this test too.
const READS_A_MINUTE: usize = 600;

/// The most a service may be asked in `elapsed`: the burst at once, and one
/// for each refill in the seconds it took, a minute's being the burst again.
fn read_at_most(elapsed: Duration) -> usize {
    READS_A_MINUTE + READS_A_MINUTE * (elapsed.as_secs() as usize + 1) / 60
}

/// **A folder app reading a lend as fast as it can stops at the rate** (EXTENSION_POINT §6.2): 429 `limit`. Planted:
/// `lend_for` off; `Retry-After` out.
#[tokio::test]
async fn a_folder_app_reading_as_fast_as_it_can_stops_at_the_rate() {
    use std::sync::atomic::Ordering::Relaxed;
    let (nodes, _dirs, origin, label, asked) = reading(45).await;
    // The door's clock is the runtime's (door.rs `now`): paused, it moves only when every task waits, so the refill
    // does not race the loops (seam C).
    tokio::time::pause();
    let started = tokio::time::Instant::now();
    let (read, _, last) = reading_loop(&nodes[0], &origin, &label, 20, true).await;
    let served = asked.load(Relaxed);
    let (status, word, said, wait) = last.expect("the loop was told no");
    assert!(
        read >= READS_A_MINUTE
            && served <= read_at_most(started.elapsed())
            && (status, word.as_str()) == (429, "limit"),
        "a loop of 8 stops at the rate, refused limit: read {read}, served {served}, {status} {word}: {said}"
    );
    assert!(
        wait.is_some_and(|w| w >= 1),
        "Retry-After says when: {wait:?}"
    );
    let error: Value = serde_json::from_str(&said).unwrap();
    let words = error["error"].as_str().unwrap();
    assert!(
        words.contains("reading films faster than an app may")
            && words.contains("ben’s computer serves it")
            && words.contains("Read once and keep the answer"),
        "the words say what, why and what to change: {words}"
    );
    let own = at(
        &nodes[0],
        &format!("http://{label}.localhost/"),
        "GET",
        "/films",
        None,
    )
    .await;
    assert!(
        own.status().is_success(),
        "Ana's own open is no app's read: {}",
        own.status()
    );
    for node in &nodes {
        node.net().close().await;
    }
}

/// EXTENSION_POINT §6.2 by hand (`SVRNGS_WRITE_LOOP_SECS`, default 60): the service is asked no more than the rate.
/// Before it, 24,824 of 24,824.
#[tokio::test]
#[ignore = "beside `a_folder_app_reading_as_fast_as_it_can_stops_at_the_rate`, which the gate runs: the 60-second run of §6.2"]
async fn a_folder_app_reading_for_sixty_seconds() {
    use std::sync::atomic::Ordering::Relaxed;
    let (nodes, _dirs, origin, label, asked) = reading(44).await;
    let secs = std::env::var("SVRNGS_WRITE_LOOP_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(60);
    let started = std::time::Instant::now();
    let (read, refused, last) = reading_loop(&nodes[0], &origin, &label, secs, false).await;
    let served = asked.load(Relaxed);
    eprintln!("RESULT: {secs} s, read {read}, refused {refused}, last {last:?}, the service asked {served}");
    assert!(
        served >= READS_A_MINUTE && served <= read_at_most(started.elapsed()),
        "{served}"
    );
    for node in &nodes {
        node.net().close().await;
    }
}

/// Ben lends `embed` (a [`keeping_at`] service, `sends:` `POST /v1/embeddings`, CONTRACTS §2); Ana carries `Sender`,
/// sending to embed alone, on `yes`.
async fn sending(
    salt: u8,
    yes: impl Fn(&str) -> Value,
) -> (
    Vec<Node>,
    Vec<tempfile::TempDir>,
    String,
    String,
    std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    String,
) {
    let (nodes, dirs) = computers().await;
    let (ana, ben, cy) = (&nodes[0], &nodes[1], &nodes[2]);
    let group = found("house", salt, ana, &[(ben, 2), (cy, 3)]);
    for node in [cy, ben, ana] {
        round(node).await;
    }
    let (port, asked) = keeping_at(ben);
    let declared = svrngs_node::lend::lends_dir(dirs[1].path());
    std::fs::create_dir_all(&declared).unwrap();
    let embed = json!({ "groups": [group], "port": port, "kind": "embed", "refused": ["/admin"],
        "sends": ["POST /v1/embeddings"] });
    std::fs::write(
        declared.join("embed.json"),
        svrngs_node::node::approving(&embed),
    )
    .unwrap();
    let root = tempfile::tempdir().unwrap();
    let at_ana = synced_in(ana, root.path(), &group).await;
    carry(&at_ana, "Sender");
    std::fs::write(at_ana.join("apps/Sender/sends.txt"), "embed\n").unwrap();
    std::mem::forget(root);
    let label =
        svrngs_core::pass::Label::of(signing(2).verifying_key().as_bytes(), "embed").to_string();
    let seen = reads_listed(ana, &group, "Sender").await;
    let sender = of_kind(&seen, "Sender")[0].clone();
    let origin = sender["origin"].as_str().unwrap().to_string();
    let app = origin
        .trim_start_matches("http://")
        .split('.')
        .next()
        .unwrap();
    let said = json!({ actor_of(&signing(1)): { app: yes(&label) } });
    std::fs::write(dirs[0].path().join("reaching.json"), said.to_string()).unwrap();
    (nodes, dirs, origin, label, asked, group)
}

/// What Ana's home page's open of Sender says of Ben's embed (surface.rs
/// `opening`): the one lend it names.
async fn opened(ana: &Node, group: &str) -> Value {
    let seen = lends(ana, group).await;
    let reading = &of_kind(&seen, "Sender")[0]["reading"];
    assert_eq!(reading.as_array().map(Vec::len), Some(1), "{seen:#}");
    reading[0].clone()
}

/// `body` sent by `method` to `path` of lend `label`, from the carried app at `origin` on `node`, as its page's
/// `fetch`: status, refusal word, body.
async fn sent(
    node: &Node,
    origin: &str,
    (method, label, path): (&str, &str, &str),
    body: Option<(&str, Vec<u8>)>,
) -> (u16, String, String) {
    let host = origin.trim_start_matches("http://").trim_end_matches('/');
    let url = format!("http://{}/svrngs-lend/{label}{path}", node.api_addr());
    let mut ask = (http().request(method.parse().unwrap(), url))
        .header("host", host)
        .asked_as_you();
    if let Some((kind, body)) = body {
        ask = ask.header("content-type", kind).body(body);
    }
    let answer = ask.send().await.unwrap();
    let status = answer.status().as_u16();
    let word = (answer.headers().get("x-svrngs-refused"))
        .map(|v| v.to_str().unwrap().to_string())
        .unwrap_or_default();
    (status, word, answer.text().await.unwrap_or_default())
}

/// A JSON body of Taste's shape (apps/taste/index.js), `{"input": [..]}`.
fn texts(said: &str) -> Option<(&'static str, Vec<u8>)> {
    let body = json!({ "model": "embed", "input": [said] }).to_string();
    Some(("application/json; charset=utf-8", body.into_bytes()))
}

/// **A carried app sends one method to one exact path, and nothing else reaches the service** (CONTRACTS §6.4, §6.5).
/// Planted: path spelling; `inert`.
#[tokio::test]
async fn a_carried_app_sends_one_method_to_one_exact_path() {
    let yes = |label: &str| json!({ "said": "yes", "at": 1, "lends": [label], "sends": [label] });
    let (nodes, _dirs, origin, label, asked, group) = sending(51, yes).await;
    let ana = &nodes[0];
    let open = opened(ana, &group).await;
    assert_eq!(
        (&open["sends"], &open["sending"]),
        (&json!(["POST /v1/embeddings"]), &json!(true)),
        "the open shows where it sends, ticked by the last yes: {open}"
    );
    let embed = |path| ("POST", label.as_str(), path);
    let (status, word, said) = sent(ana, &origin, embed("/v1/embeddings"), texts("a film")).await;
    assert_eq!((status, word.as_str()), (200, ""), "{said}");
    crate::common::contract_case!(
        "sendLend",
        assert_eq!(said, r#"{"data":[{"embedding":[0.5,0.25]}]}"#)
    );
    let first = asked.lock().unwrap().clone();
    assert_eq!(first.len(), 1, "{first:#?}");
    let head = first[0].to_ascii_lowercase();
    assert!(
        head.starts_with("post /v1/embeddings http/1.1")
            && head.contains("content-type: application/json\r\n")
            && head.ends_with(r#"{"input":["a film"],"model":"embed"}"#),
        "the send reaches the service as svrngs built it: {head}"
    );
    let big = Some(("application/json", vec![b' '; (1 << 20) + 1]));
    for (method, path, body) in [
        ("POST", "/V1/embeddings", texts("a")),
        ("POST", "/v1//embeddings", texts("a")),
        ("POST", "/v1/%65mbeddings", texts("a")),
        ("POST", "/v1/embeddings/", texts("a")),
        ("POST", "/v1/embeddings?x=1", texts("a")),
        ("PUT", "/v1/embeddings", texts("a")),
        (
            "POST",
            "/v1/embeddings",
            Some(("text/plain", b"a film".to_vec())),
        ),
        ("POST", "/v1/embeddings", big),
    ] {
        let (status, word, said) = sent(ana, &origin, (method, &label, path), body).await;
        assert_eq!(
            (status, word.as_str()),
            (403, "closed"),
            "{method} {path}: {said}"
        );
    }
    assert_eq!(
        asked.lock().unwrap().len(),
        1,
        "nothing refused reached the service"
    );
    let (status, word, said) = sent(ana, &origin, embed("/v1/embeddings"), texts("script")).await;
    assert_eq!(
        (status, word.as_str()),
        (403, "closed"),
        "a script in a send's answer never reaches the page: {said}"
    );
    for node in &nodes {
        node.net().close().await;
    }
}

/// **A yes to reading never covers a send** (CONTRACTS §6.6): the POST is refused `unasked`, as is an old yes with no
/// `sends`. Planted: `reach` off.
#[tokio::test]
async fn a_yes_to_reading_never_covers_a_send() {
    let yes = |label: &str| json!({ "said": "yes", "at": 1, "lends": [label] });
    let (nodes, dirs, origin, label, asked, group) = sending(52, yes).await;
    let ana = &nodes[0];
    let open = opened(ana, &group).await;
    assert_eq!(
        (&open["sends"], &open["sending"]),
        (&json!(["POST /v1/embeddings"]), &json!(false)),
        "never preticked but by a yes that named it: {open}"
    );
    let (status, word, said) = sent(ana, &origin, ("GET", &label, "/v1/models"), None).await;
    crate::common::contract_case!(
        "readLend",
        assert_eq!(
            (status, word.as_str(), said.as_str()),
            (200, "", r#"{"data":[{"embedding":[0.5,0.25]}]}"#)
        )
    );
    assert!(asked.lock().unwrap()[0].starts_with("GET /v1/models HTTP/1.1\r\n"));
    for told in [
        json!({ "said": "yes", "at": 1, "lends": [label] }),
        json!({ "said": "yes", "at": 1, "lends": [label], "sends": [] }),
    ] {
        let app = origin
            .trim_start_matches("http://")
            .split('.')
            .next()
            .unwrap();
        let kept = json!({ actor_of(&signing(1)): { app: told } });
        std::fs::write(dirs[0].path().join("reaching.json"), kept.to_string()).unwrap();
        let (status, word, said) = sent(
            ana,
            &origin,
            ("POST", &label, "/v1/embeddings"),
            texts("a film"),
        )
        .await;
        assert_eq!((status, word.as_str()), (403, "unasked"), "{told}: {said}");
        assert!(
            said.contains("open it from your home page, and tick where it sends"),
            "it says what to do: {said}"
        );
    }
    assert_eq!(
        asked.lock().unwrap().len(),
        1,
        "only the read reached the service"
    );
    for node in &nodes {
        node.net().close().await;
    }
}

/// **A carried Taste sends** (EXTENSION_POINT §10 row 13): a real llama-server; never-ran, said, without it or the
/// model. Planted: door.rs `asked`.
#[tokio::test]
#[ignore = "run by name by scripts/check.sh: linux host, in the gate image"]
async fn a_carried_taste_sends() {
    let model = match model::here() {
        Ok(model) => model,
        Err(why) => return unjudged::never_ran(&format!("carried a_carried_taste_sends: {why}")),
    };
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    let mut llama = tokio::process::Command::new(&model.server)
        .args([
            "-m",
            &model.gguf.to_string_lossy(),
            "--embeddings",
            "--pooling",
            "mean",
            "--host",
            "127.0.0.1",
            "--port",
            &port.to_string(),
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let health = format!("http://127.0.0.1:{port}/health");
    let mut up = false;
    // The real llama-server on its port, asked as any client asks it.
    for _ in 0..120 {
        if computers::http()
            .get(&health)
            .send()
            .await
            .is_ok_and(|a| a.status().is_success())
        {
            up = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    assert!(up, "llama-server answers /health within a minute");

    let (nodes, dirs) = computers().await;
    let (ana, ben, cy) = (&nodes[0], &nodes[1], &nodes[2]);
    let group = found_group(ana, ben, cy).await;
    // Ben's door on this test's wire reaches the real llama-server: each
    // connection it opens piped to 127.0.0.1:`port` (common/on_wire.rs).
    on_wire::forward(ben, port);
    let asked = svrngs_node::share::Share {
        port: std::num::NonZeroU16::new(port).unwrap(),
        name: None,
        kind: Some(svrngs_node::lend::Program::parse("llama-server").unwrap()),
        limit: None,
        refused: Vec::new(),
        upload: None,
        reads: Vec::new(),
        declares: Default::default(),
        asks: None,
        sign_in: false,
        readers: false,
        raw: None,
        audience: svrngs_node::lend::Audience::Selected(vec![group.clone()]),
        pid: None,
        replace: false,
        tells_origin: false,
    };
    let mut lend = svrngs_node::share::lend_of(&asked, None, "").unwrap();
    // What answers on its port approved, as `svrngs share` approves it
    // (da9cf2bb): llama-server, read by this computer's own reader.
    svrngs_node::node::approve(&mut lend);
    // The sends svrngs ships for llama-server (programs/llama-server.txt).
    let sends = ["POST /v1/embeddings", "POST /v1/chat/completions"];
    assert_eq!(
        lend.terms
            .sends
            .iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>(),
        sends
    );
    svrngs_node::lend::declare(dirs[1].path(), &lend, None).unwrap();
    let root = tempfile::tempdir().unwrap();
    let at_ana = synced_in(ana, root.path(), &group).await;
    let taste = at_ana.join("apps/Taste");
    std::fs::create_dir_all(&taste).unwrap();
    let carried = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/taste");
    for file in [
        "index.html",
        "index.js",
        "style.css",
        "reads.txt",
        "sends.txt",
    ] {
        std::fs::copy(carried.join(file), taste.join(file)).unwrap();
    }
    let seen = reads_listed(ana, &group, "Taste").await;
    let taste_lend = of_kind(&seen, "Taste")[0].clone();
    let open = &taste_lend["reading"][0];
    assert_eq!(
        (&open["kind"], &open["sends"], &open["sending"]),
        (&json!("llama-server"), &json!(sends), &json!(false)),
        "the open shows the send, unticked until her yes: {seen:#}"
    );
    let origin = taste_lend["origin"].as_str().unwrap().to_string();
    let app = origin
        .trim_start_matches("http://")
        .split('.')
        .next()
        .unwrap();
    let label = open["label"].as_str().unwrap().to_string();
    let yes = json!({ actor_of(&signing(1)): { app: { "said": "yes", "at": 1, "lends": [label], "sends": [label] } } });
    std::fs::write(dirs[0].path().join("reaching.json"), yes.to_string()).unwrap();

    let input: Vec<String> = (0..64)
        .map(|i| format!("Film {i} ({}). Science Fiction. A crew aboard a failing station reroutes power, take {i}.", 1990 + i))
        .collect();
    let body = json!({ "input": input, "encoding_format": "float" }).to_string();
    let started = std::time::Instant::now();
    let (status, word, said) = sent(
        ana,
        &origin,
        ("POST", &label, "/v1/embeddings"),
        Some(("application/json", body.into_bytes())),
    )
    .await;
    assert_eq!(
        (status, word.as_str()),
        (200, ""),
        "{}",
        &said[..said.len().min(400)]
    );
    let answer: Value = serde_json::from_str(&said).unwrap();
    let data = answer["data"].as_array().unwrap();
    let widths: std::collections::BTreeSet<usize> = data
        .iter()
        .map(|d| d["embedding"].as_array().map_or(0, Vec::len))
        .collect();
    eprintln!(
        "RESULT: a carried Taste sent 64 films to Ben's llama-server through its own origin in {} ms: {} answered, widths {widths:?}",
        started.elapsed().as_millis(),
        data.len()
    );
    assert_eq!(data.len(), 64);
    assert!(
        widths.len() == 1 && widths.first().is_some_and(|w| *w > 0),
        "{widths:?}"
    );
    let _ = llama.kill().await;
    for node in &nodes {
        node.net().close().await;
    }
}

/// Ana founds House with Ben and Cy in it, each standing, as `reading` and
/// `sending` stand them up: the group.
async fn found_group(ana: &Node, ben: &Node, cy: &Node) -> String {
    let group = found("house", 53, ana, &[(ben, 2), (cy, 3)]);
    for node in [cy, ben, ana] {
        round(node).await;
    }
    group
}

/// `person` standing in `group` on `ana`'s computer from a phone, signing with `seed`, its browser device redeeming a
/// link Ana made.
fn from_a_phone(ana: &Node, group: &str, person: &str, seed: u8) {
    use svrngs_node::{Device, Person, Redemption};
    let append = |act| {
        let fixture = svrngs_core::tests_support::Fixture { act };
        let lines = ana.rail().commit(group, &fixture).unwrap().unwrap();
        lines.lines()[0].clone()
    };
    let invite = append(RailAct::Invite {
        key: actor_of(&signing(seed + 1)),
        until: i64::MAX,
        device_of: None,
    });
    let person = Person::parse(person).unwrap();
    let redeemed = Redemption::sign(&signing(seed), group, &invite.id, &person, Device::Browser);
    append(RailAct::Admit {
        invite: Some(redeemed),
        person,
        key: actor_of(&signing(seed)),
    });
}

/// `body` posted as JSON to `node`'s home page at `path`, as its own page
/// posts it, with the proof of the key its origin enrolled: the answer.
async fn on_home(node: &Node, path: &str, body: &Value) -> Answer {
    let home = format!("svrngs.localhost:{}", node.api_addr().port());
    let text = body.to_string();
    http()
        .post(format!("http://{}{path}", node.api_addr()))
        .header("host", &home)
        .headers(on_wire::proved(node, None, "POST", path, &text).await)
        .header("sec-fetch-site", "same-origin")
        .header("sec-fetch-mode", "cors")
        .header("origin", format!("http://{home}"))
        .header("content-type", "application/json")
        .body(text)
        .send()
        .await
        .unwrap()
}

/// **A folder app the policy blanks is told so in its open, before anyone opens it** (EXTENSION_POINT §6.3, §7 G3).
/// Planted: no `check`; wrong name.
#[tokio::test]
async fn a_carried_app_the_policy_blanks_is_listed_with_why() {
    let (nodes, _dirs) = computers().await;
    let ana = &nodes[0];
    let group = found("house", 60, ana, &[]);
    round(ana).await;
    let root = tempfile::tempdir().unwrap();
    let folder = synced_in(ana, root.path(), &group).await;
    carry(&folder, "Money");
    let blank = folder.join("apps/Blank");
    std::fs::create_dir_all(&blank).unwrap();
    let page = "<!doctype html><title>Blank</title>\n\
        <link rel=stylesheet href=\"https://fonts.googleapis.com/css2?family=Inter\">\n\
        <script>document.body.textContent = 'ran';</script>\n";
    std::fs::write(blank.join("index.html"), page).unwrap();
    let seen = listed(ana, &group, &["Blank", "Money"]).await;
    let check = of_kind(&seen, "Blank")[0]["check"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    for said in [
        "This page asks fonts.googleapis.com for a font, and apps load only their own files. That way, opening an app tells nobody outside your group you were here. To fix it, save the .woff2 beside index.html and point @font-face at it.",
        "This page has a script written inside it, and apps run scripts only from their own files. Move it to a .js file beside index.html.",
    ] {
        assert!(check.contains(said), "Blank's check lacks {said:?}:\n{seen:#}");
    }
    assert_eq!(of_kind(&seen, "Money")[0]["check"], Value::Null, "{seen:#}");
    ana.net().close().await;
}

/// **A carried app says its own name and line, and who brought it.** Planted: surface.rs `lends` asking no app what it
/// says of itself.
#[tokio::test]
async fn a_carried_app_says_its_own_name_and_line_and_who_brought_it() {
    let (nodes, _dirs) = computers().await;
    let ana = &nodes[0];
    let group = found("house", 61, ana, &[]);
    round(ana).await;
    let root = tempfile::tempdir().unwrap();
    let folder = synced_in(ana, root.path(), &group).await;
    carry(&folder, "Money");
    let fridge = folder.join("apps/fridge");
    std::fs::create_dir_all(&fridge).unwrap();
    let page = "<!doctype html><title>Fridge  words</title>\n\
        <meta name=\"description\" content=\"Word magnets your group shares.\">\n";
    std::fs::write(fridge.join("index.html"), page).unwrap();
    let seen = timing::until(
        "fridge and Money listed, each with who brought it",
        || async {
            let seen = lends(ana, &group).await;
            let brought = |k| (of_kind(&seen, k).first()).is_some_and(|l| l["brought"].is_object());
            match brought("fridge") && brought("Money") {
                true => Ok(seen),
                false => Err(format!("{seen:#}")),
            }
        },
    )
    .await;
    let (fridge, money) = (of_kind(&seen, "fridge")[0], of_kind(&seen, "Money")[0]);
    assert_eq!(
        (&fridge["title"], &fridge["about"]),
        (
            &json!("Fridge words"),
            &json!("Word magnets your group shares.")
        ),
        "{seen:#}"
    );
    assert_eq!(
        (&money["title"], &money["about"]),
        (
            &json!("Money"),
            &json!("Who owes whom in your group, and for what.")
        ),
        "{seen:#}"
    );
    let ana_key = actor_of(&signing(1));
    assert_eq!(fridge["brought"]["by_key"], json!(ana_key), "{seen:#}");
    assert!(
        fridge["brought"]["at"]
            .as_i64()
            .is_some_and(|at| at > 1_700_000_000),
        "{seen:#}"
    );
    ana.net().close().await;
}

/// **An app carried since before pages said their own line keeps its line** (update from v1.14.0). Planted: `said`
/// reading the group's own page alone.
#[tokio::test]
async fn an_app_carried_since_before_pages_said_their_line_keeps_the_shelf_s() {
    let (nodes, _dirs) = computers().await;
    let ana = &nodes[0];
    let group = found("house", 63, ana, &[]);
    round(ana).await;
    let root = tempfile::tempdir().unwrap();
    let folder = synced_in(ana, root.path(), &group).await;
    carry(&folder, "Money");
    carry(&folder, "ledger");
    let seen = listed(ana, &group, &["ledger", "Money"]).await;
    let (ledger, money) = (of_kind(&seen, "ledger")[0], of_kind(&seen, "Money")[0]);
    let line = json!("Who owes whom in your group, and for what.");
    assert_eq!(
        (&money["title"], &money["about"]),
        (&json!("Money"), &line),
        "{seen:#}"
    );
    assert_eq!(ledger["about"], Value::Null, "{seen:#}");
    ana.net().close().await;
}

/// **A yes runs an app's new version for its person alone, from a computer or a phone** (canon-pin (c);
/// WHAT_RUNS_AS_YOU §3). Planted: `runs_as`.
#[tokio::test]
async fn a_yes_runs_the_new_version_for_its_person_alone_from_a_computer_or_a_phone() {
    use svrngs_core::pass::{Label, Pass};
    let (nodes, _dirs) = computers().await;
    let (ana, ben) = (&nodes[0], &nodes[1]);
    let group = found("house", 61, ana, &[(ben, 2)]);
    from_a_phone(ana, &group, "bo", 7);
    for node in [ben, ana] {
        round(node).await;
    }
    let roots: Vec<_> = (0..2).map(|_| tempfile::tempdir().unwrap()).collect();
    let at_ana = synced_in(ana, roots[0].path(), &group).await;
    let at_ben = synced_in(ben, roots[1].path(), &group).await;
    carry(&at_ana, "Money");
    let script = |dir: &Path| std::fs::read_to_string(dir.join("apps/Money/app.js"));
    let brought = "// Money's script\n";
    let all = [ana, ben];
    until_on("Money reaches Ben's folder", &all, || {
        script(&at_ben).is_ok_and(|s| s == brought)
    })
    .await;
    let bens = "// Ben's script, run once each person says yes\n";
    std::fs::write(at_ben.join("apps/Money/app.js"), bens).unwrap();
    until_on("Ben's change reaches Ana's folder", &all, || {
        script(&at_ana).is_ok_and(|s| s == bens)
    })
    .await;
    assert_eq!(
        served(ana, &group, 1).await,
        (brought.to_string(), true),
        "Ana runs Money as brought, and is asked"
    );

    // What Bo's phone runs: Money's script read by his holder under his pass.
    let listed = lends(ana, &group).await;
    let origin = of_kind(&listed, "Money")[0]["origin"]
        .as_str()
        .unwrap()
        .to_string();
    let label = origin
        .trim_start_matches("http://")
        .split('.')
        .next()
        .unwrap()
        .to_string();
    let holder = signing(9);
    let until_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let pass = Pass::sign(
        &signing(7),
        &actor_of(&holder),
        (Label::parse(&label).unwrap(), vec![]),
        until_at + 600,
    )
    .encode();
    let holds = bridge_as(&holder, ana, svrngs_core::alpn::Alpn::Lend).await;
    let bos = || async {
        let route = format!("http://{}/lend/{label}/app.js", holds.local_addr());
        let read = http()
            .get(&route)
            .header("x-svrngs-pass", &pass)
            .send()
            .await;
        let read = read.unwrap();
        assert_eq!(read.status(), 200);
        read.text().await.unwrap()
    };
    assert_eq!(bos().await, brought, "Bo runs Money as brought");

    let said = on_home(ana, "/runs", &json!([group, "Money"])).await;
    assert!(said.status().is_success(), "{:?}", said.text().await);
    assert_eq!(
        served(ana, &group, 1).await,
        (bens.to_string(), false),
        "Ana runs Money as Ben changed it once she says yes"
    );
    assert_eq!(
        bos().await,
        brought,
        "Bo runs Money as brought, whatever Ana said"
    );

    let phone = bridge_as(&signing(7), ana, svrngs_core::alpn::Alpn::Member).await;
    let named = http()
        .post(format!("http://{}/runs", phone.local_addr()))
        .json(&json!([group, "Money"]))
        .send()
        .await
        .unwrap();
    assert_eq!(named.status(), 200, "{:?}", named.text().await);
    let named: Value = named.json().await.unwrap();
    let act = RailAct::from_json(named["sign"].clone()).unwrap();
    let line = svrngs_core::sign_act(
        &signing(7),
        &group,
        until_at,
        0,
        None,
        act,
        None,
        None,
        None,
    );
    let carried = http()
        .post(format!("http://{}/carry", phone.local_addr()))
        .json(&json!([group, line]))
        .send()
        .await
        .unwrap();
    assert_eq!(carried.status(), 200, "{:?}", carried.text().await);
    assert_eq!(
        bos().await,
        bens,
        "Bo runs Money as Ben changed it once he says yes"
    );
    for node in all {
        node.net().close().await;
    }
}

/// **A phone brings from the shelf through the computer it reaches** (v1ui-shelf (c)); nothing is written over.
/// Planted: no `/shelf` route, 404.
#[tokio::test]
async fn a_phone_brings_from_the_shelf_through_the_computer_it_reaches() {
    let (nodes, _dirs) = computers().await;
    let ana = &nodes[0];
    let group = found("house", 62, ana, &[]);
    from_a_phone(ana, &group, "bo", 7);
    round(ana).await;
    let root = tempfile::tempdir().unwrap();
    let own = synced_at(ana, root.path().join("house"), &group).await;
    let phone = bridge_as(&signing(7), ana, svrngs_core::alpn::Alpn::Member).await;
    let bring = || async {
        let asked = http().post(format!("http://{}/shelf", phone.local_addr()));
        let answer = asked
            .json(&json!([group, ["Money", "Events"]]))
            .send()
            .await;
        let answer = answer.unwrap();
        assert_eq!(answer.status(), 200, "{:?}", answer.text().await);
        answer.json::<Value>().await.unwrap()
    };
    assert_eq!(
        bring().await,
        json!([{ "app": "Money", "already": false }, { "app": "Events", "already": false }])
    );
    for app in ["Money", "Events"] {
        assert!(
            own.join("apps").join(app).join("index.html").is_file(),
            "{app}"
        );
    }
    let seen = listed(ana, &group, &["Money", "Events"]).await;
    for app in ["Money", "Events"] {
        let listed = of_kind(&seen, app);
        assert_eq!(listed.len(), 1, "{app}:\n{seen:#}");
        assert_eq!(
            listed[0]["group"],
            group.as_str(),
            "{app} the group's:\n{seen:#}"
        );
    }
    let mine = own.join("apps/Money/index.js");
    std::fs::write(&mine, "// kept\n").unwrap();
    assert_eq!(
        bring().await,
        json!([{ "app": "Money", "already": true }, { "app": "Events", "already": true }])
    );
    assert_eq!(std::fs::read_to_string(mine).unwrap(), "// kept\n");
    ana.net().close().await;
}

/// Ana in house and book club, Ben in house: the groups' ids, Ana's folder of each, then Ben's of house.
async fn two_groups(
    (ana, ben): (&Node, &Node),
    roots: &[tempfile::TempDir; 2],
) -> ([String; 2], [PathBuf; 3]) {
    let house = found("house", 71, ana, &[(ben, 2)]);
    let club = found("book club", 72, ana, &[]);
    for node in [ben, ana] {
        round(node).await;
    }
    let ana_at = |name: &str| roots[0].path().join(name);
    let folders = [
        synced_at(ana, ana_at("house"), &house).await,
        synced_at(ana, ana_at("book club"), &club).await,
        synced_at(ben, roots[1].path().join("house"), &house).await,
    ];
    ([house, club], folders)
}

/// **A copy is the version its copier runs, never a change they haven't opened.** Planted: the folder's files now.
#[tokio::test]
async fn an_app_copied_between_groups_is_the_version_its_copier_runs() {
    let (nodes, _dirs) = computers().await;
    let (ana, ben) = (&nodes[0], &nodes[1]);
    let roots = [(); 2].map(|()| tempfile::tempdir().unwrap());
    let ([house, club], [at_house, at_club, bens]) = two_groups((ana, ben), &roots).await;
    carry(&at_house, "Recipes");
    let script = |dir: &Path| std::fs::read_to_string(dir.join("apps/Recipes/app.js"));
    let brought = "// Recipes's script\n";
    until_on("Recipes reaches Ben's folder", &[ana, ben], || {
        script(&bens).is_ok_and(|s| s == brought)
    })
    .await;
    std::fs::write(bens.join("apps/Recipes/app.js"), "// Ben's change\n").unwrap();
    until_on("Ben's change reaches Ana's folder", &[ana, ben], || {
        script(&at_house).is_ok_and(|s| s == "// Ben's change\n")
    })
    .await;
    // What the group put in it: an entry in house's record.
    let seen = listed(ana, &house, &["Recipes"]).await;
    let origin = origin_of(&seen, "Recipes");
    let entry = json!({ "op": { "kind": "note", "text": "house's soup" } });
    let kept = at(ana, &origin, "POST", "/svrngs/acts", Some(entry)).await;
    assert!(kept.status().is_success(), "{:?}", kept.text().await);

    let tick = json!([club, [format!("{house}/Recipes")]]);
    let copied = on_home(ana, "/shelf", &tick).await;
    assert_eq!(copied.status(), 200, "{:?}", copied.text().await);
    let answered: Value = copied.json().await.unwrap();
    assert_eq!(answered, json!([{ "app": "Recipes", "already": false }]));
    assert_eq!(
        script(&at_club).unwrap(),
        brought,
        "as Ana runs it in house"
    );
    let source = std::fs::read(at_club.join("apps/Recipes/source.json")).unwrap();
    let source: Value = serde_json::from_slice(&source).unwrap();
    let by = json!({ "group": house, "by": "ana", "by_key": actor_of(&signing(1)) });
    assert_eq!(
        (&source["name"], &source["copied"]),
        (&json!("Recipes"), &by)
    );
    assert!(
        !at_house.join("apps/Recipes/source.json").exists(),
        "the original is left as it was"
    );
    let seen = listed(ana, &club, &["Recipes"]).await;
    let read = at(
        ana,
        &origin_of(&seen, "Recipes"),
        "GET",
        "/svrngs/acts",
        None,
    )
    .await;
    let read = read.text().await.unwrap();
    assert!(
        !read.contains("house's soup"),
        "nothing of house's record: {read}"
    );

    std::fs::write(at_club.join("apps/Recipes/app.js"), "// kept\n").unwrap();
    let again = on_home(ana, "/shelf", &tick).await;
    let answered: Value = again.json().await.unwrap();
    assert_eq!(answered, json!([{ "app": "Recipes", "already": true }]));
    assert_eq!(script(&at_club).unwrap(), "// kept\n");
    for node in [ana, ben] {
        node.net().close().await;
    }
}

/// **Only someone in both groups copies between them.** Planted: `copied` read as this computer's person.
#[tokio::test]
async fn an_app_is_copied_only_by_someone_in_both_groups() {
    let (nodes, _dirs) = computers().await;
    let (ana, ben) = (&nodes[0], &nodes[1]);
    let roots = [(); 2].map(|()| tempfile::tempdir().unwrap());
    let ([house, club], [at_house, at_club, _]) = two_groups((ana, ben), &roots).await;
    // Bo stands in book club alone, on a phone dialling Ana's computer, which holds both.
    from_a_phone(ana, &club, "bo", 7);
    carry(&at_house, "Recipes");
    listed(ana, &house, &["Recipes"]).await;
    let phone = bridge_as(&signing(7), ana, svrngs_core::alpn::Alpn::Member).await;
    let asked = |to: String, from: String| {
        let asked = http().post(format!("http://{}/shelf", phone.local_addr()));
        let tick = format!("{from}/Recipes");
        async move {
            let answer = asked.json(&json!([to, [tick]])).send().await.unwrap();
            (answer.status().as_u16(), answer.text().await.unwrap())
        }
    };
    let (status, words) = asked(club.clone(), house.clone()).await;
    assert_eq!(status, 403, "{words}");
    assert!(
        words.contains("you can copy an app only from a group you’re in"),
        "{words}"
    );
    let unknown = asked(club.clone(), "0".repeat(64)).await;
    assert_eq!((status, words), unknown, "as a group nobody here holds");
    let into = asked(house.clone(), club.clone()).await;
    assert_eq!(into.0, 403, "{}", into.1);
    assert!(!at_club.join("apps/Recipes").exists(), "nothing written");
    for node in [ana, ben] {
        node.net().close().await;
    }
}

/// **A copy brings all or nothing, and never a group's cards.** Planted: written as found; Give copied from a group.
#[cfg(unix)]
#[tokio::test]
async fn a_copy_brings_all_or_nothing_and_never_a_group_s_cards() {
    let (nodes, _dirs) = computers().await;
    let (ana, ben) = (&nodes[0], &nodes[1]);
    let roots = [(); 2].map(|()| tempfile::tempdir().unwrap());
    let ([house, club], [at_house, at_club, _]) = two_groups((ana, ben), &roots).await;
    let given = on_home(ana, "/shelf", &json!([house, ["give"]])).await;
    assert_eq!(given.status(), 200, "{:?}", given.text().await);
    let cards = |dir: &Path| std::fs::read_to_string(dir.join("apps/give/cards.json")).unwrap();
    let svrngs_own = cards(&at_house);
    std::fs::write(at_house.join("apps/give/cards.json"), "[\"house's\"]").unwrap();
    listed(ana, &house, &["give"]).await;

    let gone = json!([club, ["Money", format!("{house}/Recipes")]]);
    let gone = on_home(ana, "/shelf", &gone).await;
    let status = gone.status();
    let words = gone.text().await.unwrap();
    assert!(!status.is_success(), "{words}");
    assert!(words.contains("has no app by that name now"), "{words}");
    assert!(!at_club.join("apps").exists(), "nothing brought beside it");

    let give = on_home(ana, "/shelf", &json!([club, [format!("{house}/give")]])).await;
    assert_eq!(give.status(), 200, "{:?}", give.text().await);
    assert_eq!(cards(&at_club), svrngs_own);
    for node in [ana, ben] {
        node.net().close().await;
    }
}

/// `form` posted to `node`'s home page at `/reaching`, as the open's button posts it in a tab of its own
/// (home/page/reach.js `Reach`).
async fn reaching(node: &Node, form: String) {
    let home = format!("svrngs.localhost:{}", node.api_addr().port());
    let answer = http()
        .post(format!("http://{}/reaching", node.api_addr()))
        .header("host", &home)
        .header("sec-fetch-site", "same-origin")
        .header("origin", format!("http://{home}"))
        .asked_as_you()
        .header("content-type", "application/x-www-form-urlencoded")
        .body(form)
        .send()
        .await
        .unwrap();
    let status = answer.status();
    assert!(
        status.is_redirection(),
        "{status}: {:?}",
        answer.text().await
    );
}

/// **The home page's Open, its send ticked, is the yes to that send** (CONTRACTS §6.6, §7). Planted: home.rs `reaching`
/// dropping the form's `sends`.
#[tokio::test]
async fn the_home_page_s_open_with_its_send_ticked_is_the_yes_to_the_send() {
    let (nodes, dirs, origin, label, asked, group) = sending(63, |_| json!({})).await;
    let ana = &nodes[0];
    std::fs::remove_file(dirs[0].path().join("reaching.json")).unwrap();
    let app = origin
        .trim_start_matches("http://")
        .split('.')
        .next()
        .unwrap();
    let embed = ("POST", label.as_str(), "/v1/embeddings");
    let (status, word, said) = sent(ana, &origin, embed, texts("a film")).await;
    assert_eq!((status, word.as_str()), (403, "unasked"), "{said}");
    assert_eq!(opened(ana, &group).await["sending"], json!(false));
    reaching(ana, format!("app={app}&reads={label}&sends=")).await;
    assert_eq!(
        opened(ana, &group).await["sending"],
        json!(false),
        "a read alone"
    );
    let (status, word, _) = sent(ana, &origin, embed, texts("a film")).await;
    assert_eq!((status, word.as_str()), (403, "unasked"));
    assert_eq!(asked.lock().unwrap().len(), 0, "the service is not asked");
    reaching(ana, format!("app={app}&reads={label}&sends={label}")).await;
    assert_eq!(
        opened(ana, &group).await["sending"],
        json!(true),
        "ticked, by that yes"
    );
    let (status, word, said) = sent(ana, &origin, embed, texts("a film")).await;
    assert_eq!((status, word.as_str()), (200, ""), "{said}");
    assert_eq!(said, r#"{"data":[{"embedding":[0.5,0.25]}]}"#);
    let kept = asked.lock().unwrap().clone();
    assert_eq!(
        kept.len(),
        1,
        "the service is asked once, after the yes: {kept:#?}"
    );
    assert!(
        kept[0].ends_with(r#"{"input":["a film"],"model":"embed"}"#),
        "{kept:#?}"
    );
    for node in &nodes {
        node.net().close().await;
    }
}

/// **A carried page is told each lend it reads at its own origin** (DESIGN §3 call 6; surface.rs `reads`), no
/// capability in it. Planted: no `to`.
#[tokio::test]
async fn a_carried_page_is_told_each_lend_it_reads_at_its_own_origin() {
    let yes = |label: &str| json!({ "said": "yes", "at": 1, "lends": [label], "sends": [label] });
    let (nodes, _dirs, origin, label, asked, _group) = sending(64, yes).await;
    let ana = &nodes[0];
    let told = at(ana, &origin, "GET", "/svrngs-reads", None).await;
    crate::common::contract_case!("readLends", assert_eq!(told.status(), 200));
    let told: Value = told.json().await.unwrap();
    let address = format!("{origin}svrngs-lend/{label}/");
    let ben = actor_of(&signing(2));
    assert_eq!(
        told["lends"],
        json!([{ "kind": "embed", "name": "embed", "lender": "ben", "address": address,
            "to": format!("{origin}svrngs-to?lender={ben}&lend=embed") }]),
        "{told:#}"
    );
    let path = format!("{}v1/embeddings", address.trim_start_matches(&origin));
    let answer = at(
        ana,
        &origin,
        "POST",
        &format!("/{path}"),
        Some(json!({ "input": ["a film"] })),
    )
    .await;
    assert_eq!(answer.status(), 200, "{:?}", answer.text().await);
    assert_eq!(asked.lock().unwrap().len(), 1);
    for node in &nodes {
        node.net().close().await;
    }
}

/// Board, an app with a schema.sql of one table, `cards(id, title)`,
/// carried in `group`'s folder on `ana`, once she lists it: its origin, and
/// the folder.
async fn board(ana: &Node, group: &str) -> (String, PathBuf) {
    common::traced();
    let root = tempfile::tempdir().unwrap();
    let at_ana = synced_in(ana, root.path(), group).await;
    carry(&at_ana, "Board");
    let schema = "CREATE TABLE cards (id TEXT NOT NULL PRIMARY KEY, title TEXT);\n";
    std::fs::write(at_ana.join("apps/Board/schema.sql"), schema).unwrap();
    std::mem::forget(root);
    (board_on(ana, group).await, at_ana)
}

/// `body` posted to Board's database at `origin` on `node`: its status and
/// answer.
async fn sql(node: &Node, origin: &str, body: Value) -> (u16, Value) {
    let answer = at(node, origin, "POST", "/svrngs/sql", Some(body)).await;
    (answer.status().as_u16(), answer.json().await.unwrap())
}

/// The lines of `group`'s record on `node`.
async fn record(node: &Node, group: &str) -> usize {
    let url = format!("http://{}/v1/rail/log?namespace={group}", node.api_addr());
    let log: Value = http()
        .get(url)
        .asked_as_you()
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    log["ops"].as_array().unwrap().len()
}

/// The next event of a subscription's stream, its `data:` as JSON, inside
/// the hang guard (common/timing.rs).
async fn next_event(body: &mut axum::body::Body) -> Value {
    use http_body_util::BodyExt;
    let mut text = String::new();
    let event = async {
        loop {
            let frame = body.frame().await.expect("the stream goes on").unwrap();
            text.push_str(std::str::from_utf8(&frame.into_data().unwrap()).unwrap());
            if let Some((event, _)) = text.split_once("\n\n") {
                return serde_json::from_str(event.strip_prefix("data: ").unwrap()).unwrap();
            }
        }
    };
    tokio::time::timeout(timing::HANG_GUARD, event)
        .await
        .expect("an event of the subscription, inside the hang guard")
}

/// **An app keeps its own database at its own origin** (APP_STATE §4; invariants 1 and 10), apart from the group's
/// record; each plant watched failing.
#[tokio::test]
async fn an_app_keeps_its_own_database_at_its_origin() {
    let (nodes, dirs) = computers().await;
    let ana = &nodes[0];
    let group = found("house", 70, ana, &[]);
    round(ana).await;
    let (origin, folder) = board(ana, &group).await;
    let lines = record(ana, &group).await;

    let host = origin.trim_start_matches("http://").trim_end_matches('/');
    let q = "SELECT%20id%2C%20title%20FROM%20cards%20ORDER%20BY%20id";
    let ask = http().get(format!("http://{}/svrngs/sql?q={q}", ana.api_addr()));
    let ask = ask
        .header("host", host)
        .header("accept", "text/event-stream");
    let stream = ask.asked_as_you().sent().await.unwrap();
    crate::common::contract_case!("watchSql", assert_eq!(stream.status(), 200));
    let mut events = stream.into_body();
    let fresh = next_event(&mut events).await;
    assert_eq!(
        fresh,
        json!({ "rows": [], "more": false }),
        "a fresh board, not syncing"
    );

    let milk = json!({ "write": [{ "insert": "cards", "row": { "id": "c1", "title": "milk" } }] });
    crate::common::contract_case!(
        "askSql",
        assert_eq!(sql(ana, &origin, milk).await, (200, json!({ "count": 1 })))
    );
    let pushed = next_event(&mut events).await;
    assert_eq!(
        pushed["rows"],
        json!([{ "id": "c1", "title": "milk" }]),
        "pushed: {pushed}"
    );
    let read = json!({ "sql": "SELECT title FROM cards WHERE id = ?", "params": ["c1"] });
    let (status, answer) = sql(ana, &origin, read.clone()).await;
    let rows = json!({ "rows": [{ "title": "milk" }], "more": false });
    assert_eq!(
        (status, &answer),
        (200, &rows),
        "no other computer to sync with"
    );
    let as_sql = json!({ "sql": "UPDATE cards SET title = 'eggs'" });
    let (status, refused) = sql(ana, &origin, as_sql).await;
    assert_eq!(
        (status, &refused["refused"]),
        (400, &json!("not-a-read")),
        "{refused}"
    );
    assert!(
        refused["words"]
            .as_str()
            .unwrap()
            .contains("{write: [op, ...]}"),
        "{refused}"
    );
    for _ in 0..3 {
        round(ana).await;
    }
    assert_eq!(
        record(ana, &group).await,
        lines,
        "no line of the database in the record"
    );
    // A write past the most the route reads is refused in its own shape,
    // nothing of it kept.
    let rows = (0..2_000).map(|i| json!({ "insert": "cards", "row": { "id": format!("c{i:04}"), "title": "a long pasted line" } }));
    let (status, refused) = sql(ana, &origin, json!({ "write": rows.collect::<Vec<_>>() })).await;
    assert_eq!(
        (status, &refused["refused"]),
        (400, &json!("too-large")),
        "{refused}"
    );
    assert_eq!(refused["words"], "This is more than 65 KiB, the most svrngs/sql takes at once, so nothing of it was kept. Send a long list in parts, a write of fewer rows each.");
    let count = json!({ "sql": "SELECT count(*) AS n FROM cards" });
    assert_eq!(
        sql(ana, &origin, count).await.1["rows"],
        json!([{ "n": 1 }]),
        "nothing of it kept"
    );

    carry(&folder, "Plain");
    let plain = origin_of(&listed(ana, &group, &["Plain"]).await, "Plain");
    let (status, said) = sql(ana, &plain, read.clone()).await;
    assert_eq!(status, 404, "{said}");
    assert_eq!(
        said["error"],
        "this app keeps no database: it has no schema.sql"
    );

    // Ana's yes to Board reading others' lends makes it a reader for good.
    let app = host.split('.').next().unwrap();
    let yes = json!({ actor_of(&signing(1)): { app: { "said": "yes", "at": 1, "lends": [] } } });
    std::fs::write(dirs[0].path().join("reaching.json"), yes.to_string()).unwrap();
    let eggs = json!({ "write": [{ "insert": "cards", "row": { "id": "c2", "title": "eggs" } }] });
    let (status, refused) = sql(ana, &origin, eggs).await;
    assert_eq!(
        (status, &refused["refused"]),
        (403, &json!("reads")),
        "{refused}"
    );
    assert_eq!(
        refused["words"],
        "Board reads your friends’ apps, so it can’t write in your group’s database: what it read stays apart from what the group keeps."
    );
    let (status, answer) = sql(ana, &origin, read).await;
    assert_eq!(
        (status, &answer["rows"]),
        (200, &json!([{ "title": "milk" }])),
        "a reader reads"
    );
    for node in &nodes {
        node.net().close().await;
    }
}

/// **A page writes only its own person's rows of an owned table** (APP_STATE §4; invariant 13): `not-yours`. Plant: a
/// record binding no key.
#[tokio::test]
async fn a_page_writes_only_its_own_person_s_rows() {
    let (nodes, _dirs) = computers().await;
    let ana = &nodes[0];
    let group = found("house", 71, ana, &[]);
    round(ana).await;
    let root = tempfile::tempdir().unwrap();
    let at_ana = synced_in(ana, root.path(), &group).await;
    carry(&at_ana, "Votes");
    let schema = "CREATE TABLE votes (person_key TEXT NOT NULL, film TEXT NOT NULL, yes INTEGER, PRIMARY KEY (person_key, film)) STRICT;\n";
    std::fs::write(at_ana.join("apps/Votes/schema.sql"), schema).unwrap();
    let origin = origin_of(&listed(ana, &group, &["Votes"]).await, "Votes");
    let acts: Value = at(ana, &origin, "GET", "/svrngs/acts", None)
        .await
        .json()
        .await
        .unwrap();
    let vote = |person: &Value| json!({ "write": [{ "insert": "votes", "row": { "person_key": person, "film": "f1", "yes": 1 } }] });
    assert_eq!(
        sql(ana, &origin, vote(&acts["you_key"])).await,
        (200, json!({ "count": 1 }))
    );
    let (status, refused) = sql(ana, &origin, vote(&json!(actor_of(&signing(2))))).await;
    assert_eq!(
        (status, &refused["refused"]),
        (403, &json!("not-yours")),
        "{refused}"
    );
    assert_eq!(refused["words"], "This write changes a row of votes whose person_key isn't yours, and only that person's own devices change it. To fix it, give the row your own you_key, from svrngs/acts, as its person_key.");
    for node in &nodes {
        node.net().close().await;
    }
}

/// **A write to an app's database is its own computer's alone** (DESIGN §6), and the carry's copy is the root, synced
/// (APP_STATE §7, invariant 8).
#[tokio::test]
async fn a_write_to_an_app_s_database_is_its_own_computer_s_alone() {
    let (nodes, _dirs) = computers().await;
    let (ana, ben) = (&nodes[0], &nodes[1]);
    let group = found("house", 71, ana, &[(ben, 2)]);
    for node in [ben, ana] {
        round(node).await;
    }
    let (origin, _) = board(ana, &group).await;
    let label = origin
        .trim_start_matches("http://")
        .split('.')
        .next()
        .unwrap();
    let bridge = bridge_as(&signing(2), ana, svrngs_core::alpn::Alpn::Member).await;
    let route = format!("http://{}/lend/{label}/svrngs/sql", bridge.local_addr());
    let milk = json!({ "write": [{ "insert": "cards", "row": { "id": "c1", "title": "milk" } }] });
    let wrote = http().post(&route).json(&milk).send().await.unwrap();
    assert_eq!(
        wrote.status(),
        403,
        "Ana's computer writes nothing as Ben's"
    );
    let said: Value = wrote.json().await.unwrap();
    assert_eq!(said["refused"], "elsewhere", "{said}");
    assert_eq!(
        said["words"],
        "Board writes only from your own computer for now, so this isn’t kept. Open Board from your computer’s home page to write in it."
    );
    let read = json!({ "sql": "SELECT count(*) AS n FROM cards" });
    let read = http().post(&route).json(&read).send().await.unwrap();
    assert_eq!(read.status(), 200, "Ana's copy answers Ben's reads");
    let synced = json!({ "rows": [{ "n": 0 }], "more": false });
    assert_eq!(
        read.json::<Value>().await.unwrap(),
        synced,
        "nothing written, from the root, said synced"
    );
    let (status, read) = sql(
        ana,
        &origin,
        json!({ "sql": "SELECT count(*) AS n FROM cards" }),
    )
    .await;
    assert_eq!(
        (status, read),
        (200, synced),
        "Ana's own read, from the root she carried"
    );
    for node in &nodes {
        node.net().close().await;
    }
}

/// Board's origin on `node`, once it lends it in `group`.
async fn board_on(node: &Node, group: &str) -> String {
    origin_of(&listed(node, group, &["Board"]).await, "Board")
}

/// **An app's database syncs between the group's computers** (APP_STATE §4, "What travels"; invariant 8). Plants:
/// databases left out; first sync unkept.
#[tokio::test]
async fn an_app_s_database_syncs_between_the_group_s_computers() {
    let (nodes, _dirs) = computers().await;
    let (ana, ben) = (&nodes[0], &nodes[1]);
    let group = found("house", 72, ana, &[(ben, 2)]);
    for node in [ben, ana] {
        round(node).await;
    }
    let (origin_a, folder) = board(ana, &group).await;
    let root = tempfile::tempdir().unwrap();
    let at_ben = synced_in(ben, root.path(), &group).await;
    let schema = at_ben.join("apps/Board/schema.sql");
    until_on("Board reaches Ben’s folder", &[ana, ben], || {
        schema.exists()
    })
    .await;
    drop(folder);
    let origin_b = board_on(ben, &group).await;
    round(ben).await;

    // Read before Ana writes: her sealed write nudges her own round (src/carried.rs `nudge`), which may reach Ben first.
    let read = json!({ "sql": "SELECT id, title FROM cards ORDER BY id" });
    let (_, ben_first) = sql(ben, &origin_b, read.clone()).await;
    assert_eq!(
        ben_first,
        json!({ "rows": [], "more": false }),
        "Ben's copy, kept from his round, the group's before Ana wrote"
    );
    let milk = json!({ "write": [{ "insert": "cards", "row": { "id": "c1", "title": "milk" } }] });
    assert_eq!(
        sql(ana, &origin_a, milk).await,
        (200, json!({ "count": 1 }))
    );
    let milk_row = json!([{ "id": "c1", "title": "milk" }]);
    let synced = || async {
        let (_, b) = sql(ben, &origin_b, read.clone()).await;
        b["rows"] == milk_row && b.get("syncing").is_none()
    };
    let mut took = false;
    for _ in 0..10 {
        for node in [ana, ben] {
            round(node).await;
        }
        if synced().await {
            took = true;
            break;
        }
    }
    let (_, ben_now) = sql(ben, &origin_b, read.clone()).await;
    assert!(took, "Ben's copy has Ana's card, synced: {ben_now}");

    let eggs = json!({ "write": [{ "insert": "cards", "row": { "id": "c2", "title": "eggs" } }] });
    assert_eq!(
        sql(ben, &origin_b, eggs).await,
        (200, json!({ "count": 1 }))
    );
    for node in [ben, ana] {
        round(node).await;
    }
    let both = json!({ "rows": [{ "id": "c1", "title": "milk" }, { "id": "c2", "title": "eggs" }], "more": false });
    assert_eq!(
        sql(ana, &origin_a, read).await,
        (200, both),
        "Ben's card on Ana's copy, synced"
    );
    for node in &nodes {
        node.net().close().await;
    }
}

/// The sets an app may seal as one person on a computer at once
/// (`carried.rs` `SETS_AN_HOUR`), said here apart so a change to it fails here.
const SETS_AN_HOUR: usize = 1_800;

/// **An app's writes to its database are counted in sets** (APP_STATE §4, "What SQL may do"): 429 `limit` with
/// `Retry-After`. Plant: no refill.
#[tokio::test]
async fn an_app_s_writes_to_its_database_are_counted_in_sets() {
    let (nodes, _dirs) = computers().await;
    let ana = &nodes[0];
    let group = found("house", 77, ana, &[]);
    round(ana).await;
    let (origin, _folder) = board(ana, &group).await;
    let started = std::time::Instant::now();
    let paste: Vec<Value> = (0..300)
        .map(|n| json!({ "insert": "cards", "row": { "id": format!("p{n}"), "title": "pasted" } }))
        .collect();
    let pasted = sql(ana, &origin, json!({ "write": paste })).await;
    assert_eq!(
        pasted,
        (200, json!({ "count": 300 })),
        "a paste is one write"
    );
    let origin = origin.as_str();
    let one = |w: usize| async move {
        for n in 0.. {
            let card =
                json!({ "insert": "cards", "row": { "id": format!("w{w}-{n}"), "title": "fast" } });
            let answer = at(
                ana,
                origin,
                "POST",
                "/svrngs/sql",
                Some(json!({ "write": [card] })),
            )
            .await;
            if !answer.status().is_success() {
                let after = answer
                    .headers()
                    .get("retry-after")
                    .map(|v| v.to_str().unwrap().to_owned());
                let said: Value = answer.json().await.unwrap();
                return (n, after, said);
            }
            assert!(n < SETS_AN_HOUR, "loop {w} is never refused");
        }
        unreachable!()
    };
    let loops = n0_future::join_all((0..8).map(one)).await;
    let wrote = 1 + loops.iter().map(|(n, ..)| n).sum::<usize>();
    let most = SETS_AN_HOUR + started.elapsed().as_secs() as usize / 2 + 1;
    assert!(
        (SETS_AN_HOUR..=most).contains(&wrote),
        "an hour's sets, and the refill since: wrote {wrote}, at most {most}"
    );
    for (_, after, said) in loops {
        assert_eq!(said["refused"], "limit", "{said}");
        let words = said["words"].as_str().unwrap();
        assert!(
            words.contains(&format!("about {} writes a minute", SETS_AN_HOUR / 60)),
            "the words name the rate: {words}"
        );
        assert!(
            after.is_some_and(|s| s.parse::<u64>().is_ok_and(|s| s > 0)),
            "{said}"
        );
    }
    for node in &nodes {
        node.net().close().await;
    }
}

/// **A phone's carried sets are counted as its writes are** (security-review-2026-11-23, L4): 429 `limit`. Plant:
/// `{carry}` passing no refill.
#[tokio::test]
async fn a_phone_s_carried_sets_are_counted_as_its_writes_are() {
    let (nodes, _dirs) = computers().await;
    let ana = &nodes[0];
    let group = found("house", 78, ana, &[]);
    phone(ana, &group, 7, "bo");
    round(ana).await;
    let (origin, _folder) = board(ana, &group).await;
    let (route, pass) = as_phone(ana, &origin, 7, 9).await;
    let post = |body: Value| {
        http()
            .post(&route)
            .header("x-svrngs-pass", &pass)
            .json(&body)
            .send()
    };
    let milk = json!([{ "insert": "cards", "row": { "id": "c1", "title": "milk" } }]);
    let prepared: Value = post(json!({ "prepare": milk }))
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let set = carried(&group, &milk, &prepared);
    let started = std::time::Instant::now();
    let one = |_| async {
        for n in 0.. {
            let answer = post(set.clone()).await.unwrap();
            if !answer.status().is_success() {
                return (n, answer.status(), answer.json::<Value>().await.unwrap());
            }
            assert!(n < SETS_AN_HOUR, "a loop is never refused");
        }
        unreachable!()
    };
    let loops = n0_future::join_all((0..8).map(one)).await;
    let carried = loops.iter().map(|(n, ..)| n).sum::<usize>();
    let most = SETS_AN_HOUR + started.elapsed().as_secs() as usize / 2 + 1;
    assert!(
        (SETS_AN_HOUR..=most).contains(&carried),
        "an hour's sets, and the refill since: carried {carried}, at most {most}"
    );
    for (_, status, said) in loops {
        assert_eq!(
            (status.as_u16(), &said["refused"]),
            (429, &json!("limit")),
            "{said}"
        );
        let words = said["words"].as_str().unwrap();
        assert!(
            words.contains(&format!("about {} writes a minute", SETS_AN_HOUR / 60)),
            "{words}"
        );
    }
    let tea = json!([{ "insert": "cards", "row": { "id": "c2", "title": "tea" } }]);
    let again = post(json!({ "prepare": tea })).await.unwrap();
    assert_eq!(again.status(), 200, "a prepare's budget is its own");
    for node in &nodes {
        node.net().close().await;
    }
}

/// **A write that seals a set wakes the round** (seat's decision 2026-11-22: a lid closed in the round's minute
/// stranded a move). Plant: no nudge.
#[tokio::test]
async fn a_write_that_seals_a_set_wakes_the_round() {
    const A_DAY: Duration = Duration::from_secs(86_400);
    let dirs: Vec<_> = (0..2).map(|_| tempfile::tempdir().unwrap()).collect();
    let mut nodes = Vec::new();
    for (seed, dir) in [1, 2].into_iter().zip(&dirs) {
        // A build relay the wire was never told is up: they meet direct.
        let build = "http://127.0.0.1:1/";
        nodes.push(on_wire::relayed(signing(seed), dir.path(), build, &[], A_DAY).await);
    }
    let (ana, ben) = (&nodes[0], &nodes[1]);
    let group = found("house", 78, ana, &[(ben, 2)]);
    for node in [ben, ana] {
        round(node).await;
    }
    let (origin_a, _folder) = board(ana, &group).await;
    let root = tempfile::tempdir().unwrap();
    let at_ben = synced_in(ben, root.path(), &group).await;
    let schema = at_ben.join("apps/Board/schema.sql");
    until_on("Board reaches Ben’s folder", &[ana, ben], || {
        schema.exists()
    })
    .await;
    let origin_b = board_on(ben, &group).await;
    for node in [ben, ana] {
        round(node).await;
    }
    let read = json!({ "sql": "SELECT id, title FROM cards ORDER BY id" });
    assert_eq!(
        sql(ben, &origin_b, read.clone()).await,
        (200, json!({ "rows": [], "more": false })),
        "Ben's copy, synced, before Ana writes"
    );
    let milk = json!({ "write": [{ "insert": "cards", "row": { "id": "c1", "title": "milk" } }] });
    assert_eq!(
        sql(ana, &origin_a, milk).await,
        (200, json!({ "count": 1 }))
    );
    let card = json!({ "rows": [{ "id": "c1", "title": "milk" }], "more": false });
    let began = std::time::Instant::now();
    let what = "Ana's card on Ben's copy inside the hang guard, by the round her write woke";
    timing::until(what, || async {
        let seen = sql(ben, &origin_b, read.clone()).await.1;
        (seen == card).then_some(()).ok_or(seen)
    })
    .await;
    timing::timing("woken-round-carried", began.elapsed(), None);
    for node in &nodes {
        node.net().close().await;
    }
}

/// **Leaving a group closes its app databases and keeps their files** (removal.rs `leave`). Plant: the round leaving a
/// left group's databases open.
#[tokio::test]
async fn leaving_a_group_closes_its_app_databases_and_keeps_their_files() {
    use svrngs_node::removal::{LeaveAsk, Outcome, LEAVES_ROUTE};
    let (nodes, dirs) = computers().await;
    let (ana, ben) = (&nodes[0], &nodes[1]);
    let group = found("house", 75, ana, &[(ben, 2)]);
    for node in [ben, ana] {
        round(node).await;
    }
    let (origin_a, _folder) = board(ana, &group).await;
    let milk = json!({ "write": [{ "insert": "cards", "row": { "id": "c1", "title": "milk" } }] });
    assert_eq!(
        sql(ana, &origin_a, milk).await,
        (200, json!({ "count": 1 }))
    );
    let kept = dirs[1].path().join("state").join(&group).join("Board.db");
    let wal = kept.with_extension("db-wal");
    for node in [ben, ana, ben] {
        round(node).await;
    }
    assert!(
        wal.exists(),
        "Ben's copy open, its WAL beside it: {}",
        wal.display()
    );
    let left = http()
        .post(format!("http://{}{LEAVES_ROUTE}", ben.api_addr()))
        .asked_as_you()
        .json(&LeaveAsk {
            group: group.clone(),
        })
        .send();
    let left = left.await.unwrap().json::<Outcome>().await.unwrap();
    assert_eq!(left, Outcome::Left);
    round(ben).await;
    assert!(
        kept.exists() && !wal.exists(),
        "Ben's copy closed and kept: file {}, WAL {}",
        kept.exists(),
        wal.exists()
    );
    for node in &nodes {
        node.net().close().await;
    }
}

/// **Every computer whose person said yes to an app keeps its database, opened there or not** (APP_STATE Decisions
/// 2026-11-22): the yes consents to it.
#[tokio::test]
async fn every_computer_whose_person_said_yes_keeps_the_app_s_database() {
    let (nodes, dirs) = computers().await;
    let (ana, ben, cy) = (&nodes[0], &nodes[1], &nodes[2]);
    let group = found("house", 74, ana, &[(ben, 2), (cy, 3)]);
    for node in [cy, ben, ana] {
        round(node).await;
    }
    let roots: Vec<_> = (0..3).map(|_| tempfile::tempdir().unwrap()).collect();
    let mut folders = Vec::new();
    for (node, root) in [ana, ben, cy].into_iter().zip(&roots) {
        folders.push(synced_in(node, root.path(), &group).await);
    }
    carry(&folders[0], "Board");
    let all = [ana, ben, cy];
    let has = |f: &str| {
        folders
            .iter()
            .all(|d| d.join("apps/Board").join(f).exists())
    };
    until_on("Board reaches every folder", &all, || has("index.html")).await;
    let said = on_home(ben, "/runs", &json!([group, "Board"])).await;
    assert!(said.status().is_success(), "{:?}", said.text().await);
    let schema = "CREATE TABLE cards (id TEXT NOT NULL PRIMARY KEY, title TEXT);\n";
    std::fs::write(folders[0].join("apps/Board/schema.sql"), schema).unwrap();
    until_on("its schema reaches every folder", &all, || {
        has("schema.sql")
    })
    .await;
    let origin_a = board_on(ana, &group).await;
    let milk = json!({ "write": [{ "insert": "cards", "row": { "id": "c1", "title": "milk" } }] });
    assert_eq!(
        sql(ana, &origin_a, milk).await,
        (200, json!({ "count": 1 }))
    );
    for node in [cy, ana, ben] {
        round(node).await;
    }
    let read = json!({ "sql": "SELECT id, title FROM cards ORDER BY id" });
    let card = json!({ "rows": [{ "id": "c1", "title": "milk" }], "more": false });
    let origin_c = board_on(cy, &group).await;
    assert_eq!(
        sql(cy, &origin_c, read.clone()).await,
        (200, card.clone()),
        "Cy's computer kept Ana's card, synced, before any page of his asked"
    );
    let bens = dirs[1].path().join("state").join(&group).join("Board.db");
    assert!(
        !bens.exists(),
        "no copy on Ben's computer before his yes to its schema"
    );

    on_wire::asleep(ana.net().id());
    on_wire::part(ben, cy);
    let said = on_home(ben, "/runs", &json!([group, "Board"])).await;
    assert!(said.status().is_success(), "{:?}", said.text().await);
    round(ben).await;
    assert!(
        bens.exists(),
        "a copy on Ben's computer once he says yes to its schema"
    );
    let origin_b = board_on(ben, &group).await;
    assert_eq!(
        sql(ben, &origin_b, read.clone()).await,
        (200, json!({ "rows": [], "more": false, "syncing": true })),
        "Ben's copy, before it meets a synced one"
    );
    round(cy).await;
    assert_eq!(
        sql(ben, &origin_b, read).await,
        (200, card),
        "Ben's copy has Ana's card, synced, from Cy's computer"
    );
    for node in &nodes {
        node.net().close().await;
    }
}

/// A phone of `bo`'s admitted to `group` by Ana's computer, its key
/// `signing(seed)`, as `a_computer_writes_nothing_as_a_phone_s_person`
/// admits one.
fn phone(ana: &Node, group: &str, seed: u8, bo: &str) -> String {
    use svrngs_node::{Device, Person, Redemption};
    let append = |act| {
        let fixture = svrngs_core::tests_support::Fixture { act };
        ana.rail().commit(group, &fixture).unwrap().unwrap().lines()[0].clone()
    };
    let link = signing(seed + 100);
    let invite = append(RailAct::Invite {
        key: actor_of(&link),
        until: i64::MAX,
        device_of: None,
    });
    let bo = Person::parse(bo).unwrap();
    let redeemed = Redemption::sign(&signing(seed), group, &invite.id, &bo, Device::Browser);
    append(RailAct::Admit {
        invite: Some(redeemed),
        person: bo,
        key: actor_of(&signing(seed)),
    });
    actor_of(&signing(seed))
}

/// Where the holder `holder` of a pass `phone` signs for the carried lend at
/// `origin` on `node` asks the app's database, and the pass.
async fn as_phone(node: &Node, origin: &str, phone: u8, holder: u8) -> (String, String) {
    use svrngs_core::pass::{Label, Pass};
    let label = origin
        .trim_start_matches("http://")
        .split('.')
        .next()
        .unwrap();
    let until = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
        + 600;
    let app = (Label::parse(label).unwrap(), vec![]);
    let pass = Pass::sign(&signing(phone), &actor_of(&signing(holder)), app, until).encode();
    let bridge = bridge_as(&signing(holder), node, svrngs_core::alpn::Alpn::Lend).await;
    (
        format!("http://{}/lend/{label}/svrngs/sql", bridge.local_addr()),
        pass,
    )
}

/// **A phone reads and subscribes through any computer keeping the app, a removed device's through none** (APP_STATE
/// §4). Plant: standing unread.
#[tokio::test]
async fn a_phone_reads_through_any_computer_that_keeps_the_app_and_a_removed_one_through_none() {
    use http_body_util::BodyExt;
    let (nodes, _dirs) = computers().await;
    let (ana, ben) = (&nodes[0], &nodes[1]);
    let group = found("house", 75, ana, &[(ben, 2)]);
    let bo = phone(ana, &group, 7, "bo");
    for node in [ben, ana] {
        round(node).await;
    }
    let (origin_a, folder) = board(ana, &group).await;
    let root = tempfile::tempdir().unwrap();
    let at_ben = synced_in(ben, root.path(), &group).await;
    let schema = at_ben.join("apps/Board/schema.sql");
    until_on("Board reaches Ben’s folder", &[ana, ben], || {
        schema.exists()
    })
    .await;
    drop(folder);
    let origin_b = board_on(ben, &group).await;
    let milk = json!({ "write": [{ "insert": "cards", "row": { "id": "c1", "title": "milk" } }] });
    assert_eq!(
        sql(ana, &origin_a, milk).await,
        (200, json!({ "count": 1 }))
    );
    let read = json!({ "sql": "SELECT id, title FROM cards ORDER BY id" });
    let milk_row = json!([{ "id": "c1", "title": "milk" }]);
    for _ in 0..10 {
        for node in [ana, ben] {
            round(node).await;
        }
        if sql(ben, &origin_b, read.clone()).await.1["rows"] == milk_row {
            break;
        }
    }

    let (route, pass) = as_phone(ben, &origin_b, 7, 9).await;
    let asked = http()
        .post(&route)
        .header("x-svrngs-pass", &pass)
        .json(&read);
    let answer = asked.send().await.unwrap();
    assert_eq!(
        answer.status(),
        200,
        "Bo's phone reads through Ben's computer"
    );
    let answer: Value = answer.json().await.unwrap();
    assert_eq!(
        answer["rows"], milk_row,
        "Ana's card, through Ben's copy: {answer}"
    );
    let q = "SELECT%20id%2C%20title%20FROM%20cards%20ORDER%20BY%20id";
    let ask = http()
        .get(format!("{route}?q={q}"))
        .header("x-svrngs-pass", &pass);
    let stream = ask
        .header("accept", "text/event-stream")
        .sent()
        .await
        .unwrap();
    assert_eq!(
        stream.status(),
        200,
        "Bo's phone subscribes through Ben's computer"
    );
    let mut events = stream.into_body();
    assert_eq!(next_event(&mut events).await["rows"], milk_row);
    let eggs = json!({ "write": [{ "insert": "cards", "row": { "id": "c2", "title": "eggs" } }] });
    assert_eq!(
        sql(ana, &origin_a, eggs).await,
        (200, json!({ "count": 1 }))
    );
    for node in [ana, ben] {
        round(node).await;
    }
    let both = json!([{ "id": "c1", "title": "milk" }, { "id": "c2", "title": "eggs" }]);
    assert_eq!(
        next_event(&mut events).await["rows"],
        both,
        "pushed through Ben's computer"
    );

    let fixture = svrngs_core::tests_support::Fixture {
        act: RailAct::Remove {
            key: bo.clone(),
            through: vec![],
        },
    };
    ana.rail().commit(&group, &fixture).unwrap().unwrap();
    for node in [ana, ben] {
        round(node).await;
    }
    let jam = json!({ "write": [{ "insert": "cards", "row": { "id": "c3", "title": "jam" } }] });
    assert_eq!(sql(ana, &origin_a, jam).await, (200, json!({ "count": 1 })));
    for node in [ana, ben] {
        round(node).await;
    }
    let ended = tokio::time::timeout(timing::HANG_GUARD, events.frame()).await;
    let ended = ended.expect("the stream ends, inside the hang guard");
    assert!(
        ended.is_none(),
        "the removed phone's open subscription ends: {ended:?}"
    );
    for (node, origin) in [(ben, &origin_b), (ana, &origin_a)] {
        let (route, pass) = as_phone(node, origin, 7, 9).await;
        let asked = http()
            .post(&route)
            .header("x-svrngs-pass", &pass)
            .json(&read);
        let refused = asked.send().await.unwrap();
        let status = refused.status();
        let words = refused.text().await.unwrap();
        assert_eq!(status, 403, "a removed phone's read refused: {words}");
        let said = json!({ "error": "You are no longer in this group, so nothing of it is open to you.", "kind": "removed" });
        assert_eq!(serde_json::from_str::<Value>(&words).unwrap(), said);
        let ask = http()
            .get(format!("{route}?q={q}"))
            .header("x-svrngs-pass", &pass);
        let stream = ask
            .header("accept", "text/event-stream")
            .sent()
            .await
            .unwrap();
        assert_eq!(
            stream.status(),
            403,
            "a removed phone's subscription refused"
        );
    }
    for node in &nodes {
        node.net().close().await;
    }
}

/// **A removed phone's open subscription ends, the database unchanged** (carried.rs `subscribed`); its time a reading
/// on a 2 s line.
#[tokio::test]
async fn a_removed_phone_s_open_subscription_ends_with_no_change_to_the_database() {
    let (nodes, _dirs) = computers().await;
    let ana = &nodes[0];
    let group = found("house", 76, ana, &[]);
    let bo = phone(ana, &group, 7, "bo");
    let (origin, _folder) = board(ana, &group).await;
    let milk = json!({ "write": [{ "insert": "cards", "row": { "id": "c1", "title": "milk" } }] });
    assert_eq!(sql(ana, &origin, milk).await.0, 200);
    let (route, pass) = as_phone(ana, &origin, 7, 9).await;
    let q = "SELECT%20id%2C%20title%20FROM%20cards%20ORDER%20BY%20id";
    let ask = http()
        .get(format!("{route}?q={q}"))
        .header("x-svrngs-pass", &pass);
    let stream = ask.header("accept", "text/event-stream").sent().await;
    let mut events = stream.unwrap().into_body();
    assert_eq!(next_event(&mut events).await["rows"][0]["title"], "milk");

    let remove = RailAct::Remove {
        key: bo,
        through: vec![],
    };
    let fixture = svrngs_core::tests_support::Fixture { act: remove };
    ana.rail().commit(&group, &fixture).unwrap().unwrap();
    let removed = std::time::Instant::now();
    let ended = tokio::time::timeout(timing::HANG_GUARD, async {
        use http_body_util::BodyExt;
        while let Some(Ok(_)) = events.frame().await {}
    })
    .await;
    assert!(ended.is_ok(), "the removed phone's subscription carries on");
    let line = Some(Duration::from_secs(2));
    timing::timing("subscription-cut-removed", removed.elapsed(), line);
}

/// The set Bo's phone's signer (`web/src/set.rs`) makes for `ops` in `group` from `prepared`, under a pass naming
/// `signing(10)`, at seq 1.
fn carried(group: &str, ops: &Value, prepared: &Value) -> Value {
    let text = |f: &str| prepared[f].as_str().unwrap().to_owned();
    let (group, app, ops) = (group.to_owned(), "Board".to_owned(), ops.clone());
    use svrngs_core::pass::{Label, Pass};
    let carried = Label::carried(&app, &group);
    let (label, approver) = (carried.to_string(), actor_of(&signing(10)));
    let pass = Pass::approvable(
        &signing(7),
        &"h".repeat(64),
        (carried, vec![]),
        i64::MAX,
        Some(approver),
    );
    let asked = set::Asked {
        group,
        app,
        ops,
        prepared: text("prepared"),
        by: text("by"),
        sig: text("sig"),
        pass: pass.encode(),
        ts: 1_000,
        store: [7; 16],
        seq: 1,
    };
    let (message, set, _) = set::signed(&label, &asked)
        .unwrap()
        .expect("a set, as it changes rows");
    let sig = svrngs_core::sign_message(&signing(10), &message);
    json!({ "carry": set::sealed(&set, &sig).unwrap() })
}

// The phone's signer, the page's file compiled here, formatted by its own
// crate's rustfmt.toml.
#[path = "../../../web/src/set.rs"]
#[allow(dead_code)]
#[rustfmt::skip]
mod set;

/// **A phone's write is prepared by a computer and carried back signed as the phone's own** (APP_STATE §4, "Phones");
/// forged sets are refused.
#[tokio::test]
async fn a_phone_s_write_is_prepared_by_a_computer_and_carried_back_signed() {
    let (nodes, _dirs) = computers().await;
    let ana = &nodes[0];
    let group = found("house", 76, ana, &[]);
    phone(ana, &group, 7, "bo");
    round(ana).await;
    let (origin, _folder) = board(ana, &group).await;
    let (route, pass) = as_phone(ana, &origin, 7, 9).await;
    let post = |body: Value| {
        http()
            .post(&route)
            .header("x-svrngs-pass", &pass)
            .json(&body)
            .send()
    };
    let milk = json!([{ "insert": "cards", "row": { "id": "c1", "title": "milk" } }]);
    let prepared = post(json!({ "prepare": milk })).await.unwrap();
    assert_eq!(prepared.status(), 200);
    let prepared: Value = prepared.json().await.unwrap();
    assert_eq!(
        prepared["by"],
        actor_of(&signing(1)),
        "prepared and signed by Ana's computer"
    );
    let message =
        svrngs_core::set::prepared(&group, "Board", prepared["prepared"].as_str().unwrap());
    assert!(svrngs_core::verify_hex(
        &actor_of(&signing(1)),
        &message,
        prepared["sig"].as_str().unwrap()
    ));

    use base64::{engine::general_purpose::STANDARD, Engine as _};
    let set = carried(&group, &milk, &prepared);
    let bytes = STANDARD.decode(set["carry"].as_str().unwrap()).unwrap();
    let mut forged: svrngs_db::Set = postcard::from_bytes(&bytes).unwrap();
    forged.head.sig = svrngs_db::Sig::parse(&"0".repeat(128)).unwrap();
    let forged = json!({ "carry": STANDARD.encode(postcard::to_allocvec(&forged).unwrap()) });
    let forged = post(forged).await.unwrap();
    assert_eq!(forged.status(), 422);
    assert_eq!(
        forged.json::<Value>().await.unwrap()["refused"],
        "not-its-device"
    );
    let junk = post(json!({ "carry": "bm90IGEgc2V0" })).await.unwrap();
    assert_eq!(junk.status(), 400, "bytes that are no set");
    let read = json!({ "sql": "SELECT id, title FROM cards" });
    assert_eq!(
        sql(ana, &origin, read.clone()).await.1["rows"],
        json!([]),
        "neither reached the copy"
    );

    let took = post(set.clone()).await.unwrap();
    assert_eq!(took.status(), 200);
    assert_eq!(
        took.json::<Value>().await.unwrap(),
        json!({ "took": "taken" })
    );
    let card = json!([{ "id": "c1", "title": "milk" }]);
    assert_eq!(
        sql(ana, &origin, read).await.1["rows"],
        card,
        "Bo's card, on Ana's copy"
    );
    let again = post(set).await.unwrap().json::<Value>().await.unwrap();
    assert_eq!(again, json!({ "took": "held" }), "a retry's same bytes");
    let same = json!([{ "update": "cards", "key": { "id": "c1" }, "set": { "title": "milk" } }]);
    let unchanged: Value = post(json!({ "prepare": same }))
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        (unchanged["by"].as_str(), unchanged["prepared"].is_string()),
        (Some(actor_of(&signing(1)).as_str()), true),
        "a write that changes nothing, prepared and signed for the phone to check, as every one is: {unchanged}"
    );
    let wrote = post(json!({ "write": milk })).await.unwrap();
    assert_eq!(
        wrote.status(),
        403,
        "a phone's write goes prepared, and signed by it"
    );
    for node in &nodes {
        node.net().close().await;
    }
}

/// **Every computer takes the widest version a member runs, an author's draft among them** (APP_STATE §4; W5). Plant:
/// own person's version alone.
#[tokio::test]
async fn every_computer_takes_the_widest_version_a_member_runs() {
    let (nodes, _dirs) = computers().await;
    let (ana, ben) = (&nodes[0], &nodes[1]);
    let group = found("house", 79, ana, &[(ben, 2)]);
    for node in [ben, ana] {
        round(node).await;
    }
    let (origin_a, folder) = board(ana, &group).await;
    let root = tempfile::tempdir().unwrap();
    let at_ben = synced_in(ben, root.path(), &group).await;
    let schema = at_ben.join("apps/Board/schema.sql");
    until_on("Board reaches Ben’s folder", &[ana, ben], || {
        schema.exists()
    })
    .await;
    let origin_b = board_on(ben, &group).await;
    let milk = json!({ "write": [{ "insert": "cards", "row": { "id": "c1", "title": "milk" } }] });
    assert_eq!(sql(ana, &origin_a, milk).await.0, 200);

    let wider = "CREATE TABLE cards (id TEXT NOT NULL PRIMARY KEY, title TEXT, note TEXT);\n";
    std::fs::write(folder.join("apps/Board/schema.sql"), wider).unwrap();
    let read = json!({ "sql": "SELECT * FROM cards ORDER BY id" });
    let noted = json!([{ "id": "c1", "title": "milk", "note": null }]);
    timing::until("Ana's copy made wider, her card kept", || async {
        let seen = sql(ana, &origin_a, read.clone()).await.1;
        (seen["rows"] == noted).then_some(()).ok_or(seen)
    })
    .await;
    let note = json!({ "write": [{ "update": "cards", "key": { "id": "c1" }, "set": { "note": "two" } }] });
    assert_eq!(sql(ana, &origin_a, note).await.0, 200);

    let both = json!([{ "id": "c1", "title": "milk", "note": "two" }]);
    let mut took = false;
    for _ in 0..15 {
        for node in [ana, ben] {
            round(node).await;
        }
        if sql(ben, &origin_b, read.clone()).await.1["rows"] == both {
            took = true;
            break;
        }
    }
    assert!(
        took,
        "Ben's copy made wider by Ana's version, her note on it: {}",
        sql(ben, &origin_b, read).await.1
    );
    for node in &nodes {
        node.net().close().await;
    }
}

/// `carried.rs` `READS_AN_HOUR` and `SUBSCRIPTIONS_MOST`, said here apart so a change to either fails here.
const READS_AN_HOUR: usize = 3_600;
const SUBSCRIPTIONS_MOST: usize = 8;

/// **A person's subscriptions to an app and reads of its database are bounded** (APP_STATE §4; invariant 9). Plants:
/// oldest never ended; no refill.
#[tokio::test]
async fn a_person_s_subscriptions_and_reads_are_bounded() {
    // Each phase said with its time on stderr, past libtest's capture: on Windows this test once ran silent past 30
    // minutes (run 46627990209).
    common::traced();
    let began = std::time::Instant::now();
    let said = |what: &str| {
        use std::io::Write;
        let line = format!("subscriptions: {:.1?} {what}", began.elapsed());
        let _ = writeln!(std::io::stderr(), "{line}");
    };
    let (nodes, _dirs) = computers().await;
    let ana = &nodes[0];
    let group = found("house", 81, ana, &[]);
    round(ana).await;
    let (origin, _folder) = board(ana, &group).await;
    said("Board carried");
    let started = std::time::Instant::now();
    let host = origin.trim_start_matches("http://").trim_end_matches('/');
    let q = "SELECT%20id%20FROM%20cards%20ORDER%20BY%20id";
    let mut streams = Vec::new();
    for _ in 0..=SUBSCRIPTIONS_MOST {
        let ask = http().get(format!("http://{}/svrngs/sql?q={q}", ana.api_addr()));
        let ask = ask
            .header("host", host)
            .header("accept", "text/event-stream");
        let mut events = ask.asked_as_you().sent().await.unwrap().into_body();
        assert_eq!(next_event(&mut events).await["rows"], json!([]));
        streams.push(events);
        said(&format!("subscription {} open", streams.len()));
    }
    use http_body_util::BodyExt;
    let ended = tokio::time::timeout(timing::HANG_GUARD, streams[0].frame()).await;
    assert!(matches!(ended, Ok(None)), "the oldest ended: {ended:?}");
    let milk = json!({ "write": [{ "insert": "cards", "row": { "id": "c1", "title": "milk" } }] });
    assert_eq!(sql(ana, &origin, milk).await.0, 200);
    assert_eq!(
        next_event(&mut streams[1]).await["rows"],
        json!([{ "id": "c1" }])
    );
    said("the second subscription pushed the card");

    let origin = origin.as_str();
    let one = |l| async move {
        let read = json!({ "sql": "SELECT count(*) AS n FROM cards" });
        for n in 0.. {
            if n % 100 == 0 {
                said(&format!("loop {l} at read {n}"));
            }
            let answer = at(ana, origin, "POST", "/svrngs/sql", Some(read.clone())).await;
            if !answer.status().is_success() {
                let after = answer
                    .headers()
                    .get("retry-after")
                    .map(|v| v.to_str().unwrap().to_owned());
                return (n, after, answer.json::<Value>().await.unwrap());
            }
            assert!(n < READS_AN_HOUR, "a loop is never refused");
        }
        unreachable!()
    };
    let loops = n0_future::join_all((0..8).map(one)).await;
    said("every loop refused");
    let read = SUBSCRIPTIONS_MOST + 1 + loops.iter().map(|(n, ..)| n).sum::<usize>();
    let most = READS_AN_HOUR + started.elapsed().as_secs() as usize + 1;
    assert!(
        (READS_AN_HOUR..=most).contains(&read),
        "an hour's reads, and the refill since: read {read}, at most {most}"
    );
    for (_, after, said) in loops {
        assert_eq!(said["refused"], "limit", "{said}");
        let words = said["words"].as_str().unwrap();
        assert!(
            words.contains(&format!("about {} reads a minute", READS_AN_HOUR / 60)),
            "{words}"
        );
        assert!(
            after.is_some_and(|s| s.parse::<u64>().is_ok_and(|s| s > 0)),
            "{said}"
        );
    }
    // Each node's close said too: on Windows the test once held past 10 minutes after "every loop refused", its streams
    // still open (run 46742608901).
    said("judged; closing the nodes");
    for (i, node) in nodes.iter().enumerate() {
        node.net().close().await;
        said(&format!("node {i} closed"));
    }
    // Each drop said: the check once held past 1,500 s after "node 2 closed"; past the last line, the runtime's end held.
    drop(streams);
    for (i, node) in nodes.into_iter().enumerate() {
        drop(node);
        said(&format!("node {i} dropped"));
    }
}

/// Where each run of Ana's computer in the kill loop is killed, drawn from
/// this seed, so a seed names a loop.
const KILLED_SEED: u64 = 0x5eed_0b0a;
/// How many times the kill loop kills Ana's computer.
const KILLS: usize = 12;

/// splitmix64's next draw from `state`, below `below`.
fn drawn(state: &mut u64, below: u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (z ^ (z >> 31)) % below
}

/// The cards write `n` of run `run` inserts: one to three, each its own id.
fn killed_cards(run: usize, n: usize) -> Vec<String> {
    (0..=n % 3)
        .map(|i| format!("k{run:02}-{n:03}-{i}"))
        .collect()
}

/// Write `n` of run `run`, in the write form: [`killed_cards`], each titled
/// by its write.
fn killed_write(run: usize, n: usize) -> Value {
    let cards = killed_cards(run, n)
        .into_iter()
        .map(|id| json!({ "insert": "cards", "row": { "id": id, "title": format!("{run}.{n}") } }));
    json!({ "write": cards.collect::<Vec<_>>() })
}

/// Not a check: Ana's computer in its own process, writing cards over `KILLED_DIR` and saying `acked <n>` per 200;
/// without `KILLED_DIR`, nothing.
#[tokio::test]
#[ignore = "a process of its own: Ana's computer, which the kill loop below starts and kills"]
async fn writing_until_killed() {
    let Some(dir) = std::env::var_os("KILLED_DIR") else {
        return;
    };
    let run: usize = std::env::var("KILLED_RUN").unwrap().parse().unwrap();
    let group = std::env::var("KILLED_GROUP").unwrap();
    let ana = start(1, Path::new(&dir)).await;
    let origin = board_on(&ana, &group).await;
    for n in 0.. {
        let (status, said) = sql(&ana, &origin, killed_write(run, n)).await;
        if status != 200 {
            println!("refused {n} {status} {said}");
            return;
        }
        println!("acked {n}");
    }
}

/// **A write answered 200 is kept through `kill -9`, and reaches another computer** (APP_STATE §11, W2); a killed child
/// process is not a seam.
#[cfg(unix)]
#[tokio::test]
async fn a_write_answered_is_kept_through_kill_9_and_reaches_another_computer() {
    use std::collections::BTreeSet;
    use std::io::BufRead as _;
    use std::os::unix::process::ExitStatusExt as _;
    use std::sync::mpsc::RecvTimeoutError;
    let root = tempfile::tempdir().unwrap();
    let (ana_dir, ben_dir) = (root.path().join("ana"), root.path().join("ben"));
    let ana = start(1, &ana_dir).await;
    let ben = start(2, &ben_dir).await;
    let group = found("house", 83, &ana, &[(&ben, 2)]);
    for node in [&ben, &ana] {
        round(node).await;
    }
    let (_, _folder) = board(&ana, &group).await;
    let at_ben = synced_in(&ben, root.path(), &group).await;
    let schema = at_ben.join("apps/Board/schema.sql");
    until_on("Board reaches Ben’s folder", &[&ana, &ben], || {
        schema.exists()
    })
    .await;
    let origin_b = board_on(&ben, &group).await;
    round(&ben).await;
    ana.net().close().await;
    drop(ana);

    let mut seed = KILLED_SEED;
    let (mut acked, mut in_flight) = (BTreeSet::new(), Vec::new());
    for run in 0..KILLS {
        let (after, wait) = (1 + drawn(&mut seed, 12), drawn(&mut seed, 2_000));
        let log = root.path().join(format!("run-{run}.log"));
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "writing_until_killed",
                "--ignored",
                "--nocapture",
            ])
            .env("KILLED_DIR", &ana_dir)
            .env("KILLED_RUN", run.to_string())
            .env("KILLED_GROUP", &group)
            .stdout(std::process::Stdio::piped())
            .stderr(std::fs::File::create(&log).unwrap())
            .spawn()
            .unwrap();
        let out = child.stdout.take().unwrap();
        let (said, heard) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
                if said.send(line).is_err() {
                    return;
                }
            }
        });
        let mut answered = 0;
        loop {
            let line = match heard.recv_timeout(Duration::from_secs(60)) {
                Ok(line) => line,
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {
                    let _ = child.kill();
                    panic!(
                        "run {run}: Ana's computer said nothing for 60 s; its log is {}",
                        log.display()
                    );
                }
            };
            if let Some(n) = line.strip_prefix("acked ") {
                assert_eq!(
                    n,
                    answered.to_string(),
                    "run {run}: writes answered in turn"
                );
                acked.extend(killed_cards(run, answered));
                answered += 1;
                if answered as u64 == after {
                    std::thread::sleep(Duration::from_micros(wait));
                    child.kill().unwrap();
                }
            } else if line.starts_with("refused") {
                let _ = child.kill();
                panic!("run {run}: {line}");
            }
        }
        let ended = child.wait().unwrap();
        let log = std::fs::read_to_string(&log).unwrap_or_default();
        assert_eq!(
            ended.signal(),
            Some(9),
            "run {run} wrote until killed: {ended:?}\n{log}"
        );
        in_flight.push(killed_cards(run, answered));
    }

    let ana = start(1, &ana_dir).await;
    let origin_a = board_on(&ana, &group).await;
    let read = json!({ "sql": "SELECT id, title FROM cards ORDER BY id" });
    let (status, kept) = sql(&ana, &origin_a, read.clone()).await;
    assert_eq!((status, &kept["more"]), (200, &json!(false)), "{kept}");
    let held: BTreeSet<String> = (kept["rows"].as_array().unwrap().iter())
        .map(|r| r["id"].as_str().unwrap().to_owned())
        .collect();
    let lost: Vec<_> = acked.difference(&held).collect();
    assert!(
        lost.is_empty(),
        "every card of a write answered 200 kept through {KILLS} kills; lost: {lost:?}"
    );
    for cards in &in_flight {
        let there = cards.iter().filter(|c| held.contains(*c)).count();
        assert!(there == 0 || there == cards.len(), "a write in flight as Ana's computer was killed kept whole or not at all: {cards:?}, {there} there");
    }
    let unasked: Vec<_> = (held.iter())
        .filter(|c| !acked.contains(*c) && !in_flight.iter().flatten().any(|f| f == *c))
        .collect();
    assert!(unasked.is_empty(), "no card no write made: {unasked:?}");
    for row in kept["rows"].as_array().unwrap() {
        let id = row["id"].as_str().unwrap();
        let (run, n) = (&id[1..3], &id[4..7]);
        let title = format!(
            "{}.{}",
            run.parse::<usize>().unwrap(),
            n.parse::<usize>().unwrap()
        );
        assert_eq!(row["title"], title, "each card as its write wrote it");
    }
    let after = sql(&ana, &origin_a, killed_write(KILLS, 0)).await;
    assert_eq!(
        after.0, 200,
        "Ana's computer writes on after the kills: {}",
        after.1
    );
    let (_, kept) = sql(&ana, &origin_a, read.clone()).await;

    let mut seen = Value::Null;
    for _ in 0..15 {
        for node in [&ana, &ben] {
            round(node).await;
        }
        seen = sql(&ben, &origin_b, read.clone()).await.1;
        if seen == kept {
            break;
        }
    }
    let theirs: BTreeSet<_> = (seen["rows"].as_array().into_iter().flatten())
        .filter_map(|r| r["id"].as_str())
        .collect();
    let missing: Vec<_> = held
        .iter()
        .filter(|c| !theirs.contains(c.as_str()))
        .collect();
    assert_eq!(
        seen, kept,
        "Ben's copy holds exactly Ana's, synced; missing there: {missing:?}"
    );
    for node in [&ana, &ben] {
        node.net().close().await;
    }
}

/// **A member's schema.sql that runs an expression or makes rows is refused on every computer; each keeps its version**
/// (APP_STATE §4, "Its schema").
#[tokio::test]
async fn a_member_s_version_that_runs_an_expression_or_makes_rows_is_refused_everywhere() {
    use std::collections::BTreeSet;
    let (said, _heard) = heard("folder=debug");
    let (nodes, _dirs) = computers().await;
    let (ana, ben) = (&nodes[0], &nodes[1]);
    let group = found("house", 84, ana, &[(ben, 2)]);
    for node in [ben, ana] {
        round(node).await;
    }
    let (origin_a, folder) = board(ana, &group).await;
    let root = tempfile::tempdir().unwrap();
    let at_ben = synced_in(ben, root.path(), &group).await;
    let schema = at_ben.join("apps/Board/schema.sql");
    until_on("Board reaches Ben’s folder", &[ana, ben], || {
        schema.exists()
    })
    .await;
    let origin_b = board_on(ben, &group).await;
    round(ben).await;
    let card = |id: &str, by: &str| json!({ "write": [{ "insert": "cards", "row": { "id": id, "title": by } }] });
    assert_eq!(sql(ana, &origin_a, card("c1", "ana")).await.0, 200);

    let read = json!({ "sql": "SELECT * FROM cards ORDER BY id" });
    let first = "CREATE TABLE cards (id TEXT NOT NULL PRIMARY KEY, title TEXT);\n";
    let versions = [
        format!("{first}CREATE TABLE tags (id TEXT NOT NULL PRIMARY KEY, mark BLOB DEFAULT (randomblob(16)));\n"),
        format!("{first}INSERT INTO cards (id, title) VALUES ('s1', 'made by schema.sql');\n"),
    ];
    // Ben's computer alone judges Ana's version as a member's: hers, while
    // her own is refused, judges none of the others'.
    let ana_key = actor_of(&signing(1));
    let refusals = || {
        let traced = String::from_utf8_lossy(&said.0.lock().unwrap()).into_owned();
        let of_ana = |l: &&str| {
            l.contains("made wider by the version a member runs") && l.contains(&ana_key)
        };
        let refused = |l: &str| {
            Some(
                l.split_once("refused=")?
                    .1
                    .split(" key=")
                    .next()?
                    .to_owned(),
            )
        };
        let lines: Vec<_> = traced.lines().filter(of_ana).filter_map(refused).collect();
        lines
            .into_iter()
            .filter(|r| r.contains("Schema("))
            .collect::<BTreeSet<_>>()
    };
    for (n, version) in versions.iter().enumerate() {
        std::fs::write(folder.join("apps/Board/schema.sql"), version).unwrap();
        let (status, refused) = timing::until(&format!("version {n} refused"), || async {
            let (status, said) = sql(ana, &origin_a, read.clone()).await;
            match status {
                200 => Err(said),
                _ => Ok((status, said)),
            }
        })
        .await;
        assert_eq!(
            (status, &refused["refused"]),
            (500, &json!("schema")),
            "version {n}: {refused}"
        );
        let words = refused["words"].as_str().unwrap();
        assert!(
            words.contains("schema.sql") && words.contains("To fix it"),
            "{words}"
        );

        // Ben judges a version only once his folder holds it, so wait on those two events, not on a count of rounds or
        // lines; inside the hang guard.
        let wanted = ["randomblob", "Insert"][n];
        let theirs = at_ben.join("apps/Board/schema.sql");
        let what = format!("version {n} ({wanted}) refused on Ben's computer once his folder held it, said at debug");
        timing::until(&what, || async {
            for node in [ana, ben] {
                round(node).await;
            }
            let held = std::fs::read_to_string(&theirs).is_ok_and(|t| t == *version);
            let said = refusals();
            let judged = held && said.iter().any(|r| r.contains(wanted));
            judged.then_some(()).ok_or_else(|| format!("{said:?}"))
        })
        .await;
        let mine = format!("b{n}");
        assert_eq!(
            sql(ben, &origin_b, card(&mine, "ben")).await.0,
            200,
            "Ben's copy takes his card"
        );
        let (status, rows) = sql(ben, &origin_b, read.clone()).await;
        assert_eq!(status, 200, "{rows}");
        let rows = rows["rows"].as_array().unwrap().clone();
        assert!(
            rows.iter()
                .all(|r| r.as_object().unwrap().keys().eq(["id", "title"].iter())),
            "Ben's copy holds the columns it had: {rows:?}"
        );
        assert!(rows.iter().any(|r| r["id"] == mine.as_str()), "{rows:?}");
        assert!(
            rows.iter().all(|r| r["id"] != "s1"),
            "no row schema.sql made: {rows:?}"
        );
    }

    std::fs::write(folder.join("apps/Board/schema.sql"), first).unwrap();
    let every = json!([
        { "id": "b0", "title": "ben" },
        { "id": "b1", "title": "ben" },
        { "id": "c1", "title": "ana" },
    ]);
    let what = "Ana's copy, her version back, every card and nothing schema.sql made";
    timing::until(what, || async {
        for node in [ana, ben] {
            round(node).await;
        }
        let seen = sql(ana, &origin_a, read.clone()).await.1;
        (seen["rows"] == every).then_some(()).ok_or(seen)
    })
    .await;
    assert_eq!(sql(ben, &origin_b, read).await.1["rows"], every);
    for node in &nodes {
        node.net().close().await;
    }
}

/// **A value far past any bound is refused at write, nothing kept** (APP_STATE §4; W4): `too-large` now, or svrngs-db's
/// `Unfit::Long`; either holds.
#[tokio::test]
async fn a_value_far_past_any_bound_is_refused_at_write() {
    let (nodes, _dirs) = computers().await;
    let ana = &nodes[0];
    let group = found("house", 85, ana, &[]);
    round(ana).await;
    let (origin, _folder) = board(ana, &group).await;
    let big = json!({ "write": [{ "insert": "cards", "row": { "id": "c1", "title": "x".repeat(8 << 20) } }] });
    let (status, refused) = sql(ana, &origin, big).await;
    assert!((400..500).contains(&status), "refused: {status}");
    assert!(refused["refused"].is_string(), "{refused}");
    assert!(
        refused["words"].as_str().is_some_and(|w| !w.is_empty()),
        "{refused}"
    );
    let count = json!({ "sql": "SELECT count(*) AS n FROM cards" });
    assert_eq!(
        sql(ana, &origin, count).await,
        (200, json!({ "rows": [{ "n": 0 }], "more": false })),
        "nothing of it kept"
    );
    for node in &nodes {
        node.net().close().await;
    }
}

/// **A folder change is never carried** (`/carry`). Planted: Ben's `Synced` line naming bytes no computer holds; red:
/// 200.
#[tokio::test]
async fn a_folder_change_is_never_carried() {
    let (nodes, _dirs) = computers().await;
    let (ana, ben) = (&nodes[0], &nodes[1]);
    let group = found("house", 42, ana, &[(ben, 2)]);
    let bridge = bridge_as(&signing(2), ana, svrngs_core::alpn::Alpn::Member).await;
    let act = json!({ "op": "synced", "folder": "Shared", "changes": [
        { "path": "notes/x.md", "now": ["ab".repeat(32), 4], "base": null }
    ] });
    let act = RailAct::from_json(act).unwrap();
    let line = svrngs_core::sign_act(&signing(2), &group, 1, 0, None, act, None, None, None);
    let at = format!("http://{}/carry", bridge.local_addr());
    let took = http()
        .post(at)
        .json(&json!([group, line]))
        .send()
        .await
        .unwrap();
    assert_eq!(took.status(), 403, "`closed`, refused `not_carried`");
    assert!(!ana
        .rail()
        .admission(&group)
        .unwrap()
        .layout()
        .iter()
        .any(|p| p.folder == "Shared"));
    for node in &nodes {
        node.net().close().await;
    }
}

/// Two independent holders approving expenses as the same person at the last slot.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_last_slot_is_shared_by_a_persons_holders() {
    use svrngs_core::pass::{Label, Pass};
    let (nodes, _dirs) = computers().await;
    let (ana, ben) = (&nodes[0], &nodes[1]);
    let group = found("house", 42, ana, &[(ben, 2)]);
    let bridge = bridge_as(&signing(2), ana, svrngs_core::alpn::Alpn::Member).await;
    let carry = |line: &svrngs_core::Op<svrngs_core::SignedOp>| {
        let at = format!("http://{}/carry", bridge.local_addr());
        http().post(at).json(&json!([group, line])).send()
    };
    let (now, _) = at_last_slot(ana, &group);
    let app = Label::carried("Money", &group);
    let approver = signing(8);
    let trial = |seed: u8| {
        let holder = signing(seed);
        let p = Pass::approvable(
            &signing(2),
            &actor_of(&holder),
            (app.clone(), vec![]),
            now + 600,
            Some(actor_of(&approver)),
        );
        let sign = |pass| {
            svrngs_core::sign_act(
                &holder,
                &group,
                now,
                0,
                None,
                expense(300 + seed as usize),
                None,
                None,
                Some(pass),
            )
        };
        let grant = p.approve(&approver, &sign(p.clone()), &group, now).unwrap();
        sign(grant)
    };

    let (left, right) = (trial(9), trial(10));
    let (a, b) = tokio::join!(carry(&left), carry(&right));
    let (a, b) = (a.unwrap(), b.unwrap());
    assert_ne!(a.status(), b.status(), "exactly one approval fits");
    let (won, lost) = if a.status() == 200 {
        (&left, b)
    } else {
        (&right, a)
    };
    assert_eq!(lost.status(), 429);
    let replay = carry(won).await.unwrap();
    let reply: Value = replay.json().await.unwrap();
    assert_eq!(reply["id"], json!(won.id));
    assert_eq!(reply["counted"], true);
    let read = ana.rail().admission(&group).unwrap();
    let person = actor_of(&signing(2));
    assert_eq!(read.writes_wait("Money", &person, 1, now), 18);
    assert_eq!(read.writes_wait("Money", &person, 1, now + 18), 0);
    assert_eq!(read.writes_wait("Money", &actor_of(&signing(1)), 1, now), 0);
    assert_eq!(read.writes_wait("Other", &person, 1, now), 0);
    assert_eq!(holds(ana, &group, "Money/").await, WRITES_AN_HOUR);
    for node in &nodes {
        node.net().close().await;
    }
}

fn expense(n: usize) -> RailAct {
    RailAct::from_json(json!({ "op": "record", "payload": { "kind": "Money/expense", "n": n } }))
        .unwrap()
}

fn at_last_slot(ana: &Node, group: &str) -> (i64, Vec<svrngs_core::Op<svrngs_core::SignedOp>>) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
        + 1;
    let mut lines = Vec::new();
    let mut prev = None;
    for n in 0..=WRITES_AN_HOUR {
        let line = svrngs_core::sign_act(
            &signing(2),
            group,
            now,
            n as u64,
            prev.clone(),
            expense(n),
            None,
            None,
            None,
        );
        prev = Some(line.id.clone());
        lines.push(line);
    }
    // Replicate the prefix in one batch: hundreds of HTTP round trips under
    // load can outlast a refill, so they would no longer describe a burst.
    let prefix = &lines[..WRITES_AN_HOUR - 1];
    assert_eq!(ana.rail().ingest_all(group, prefix).unwrap(), prefix.len());
    (now, lines)
}

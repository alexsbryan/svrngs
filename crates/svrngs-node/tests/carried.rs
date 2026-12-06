//! An app the group carries (v1ui-shelf (a); svrn-docs
//! `rings/current/V1_UI_BUILD.md` §3.4, §7; `COMMUNITY_APPS.md` §6-§7): a
//! folder in the group's synced folder, served at its own origin by each
//! computer that holds it, from the store; its route, reading only the
//! app's own acts and writing only as the person; the floor's headers on
//! every answer. Ana, Ben and Cy in one group, three nodes in one process
//! on one wire (common/on_wire.rs; docs/CHECKS.md, harness 3), no
//! endpoint, as `folders.rs` stands them up; a lent service still listens
//! on a loopback port, as a person's does, and the door dials it there.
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
use computers::{found, round, signing, until_on as until};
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

/// The ops of an app's route's answer that a fold counts, each `[by, op]`:
/// not voided, and stating something. `by` as the apps read it
/// (`apps/expenses/expenses.js`): `on_behalf_of` when the op names one,
/// else its `person`.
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

/// **An app Ana's computer carried opens and writes on Cy's with Ana's
/// stopped** (V1_UI_BUILD §7, 3.4's first bar, the computer's half): Ana
/// writes Money into the group's folder; it reaches Cy's; Ana's computer
/// stops. Cy's home page lists Money once, at Cy's own origin (found 4),
/// its page and script come from Cy's store with the floor's headers, and
/// an expense written there is Cy's, read back by the route. Planted: a
/// carried app served only by whoever brought it — the carried apps read
/// from the entries this computer wrote — and Cy lists no Money.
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
    assert!(
        until(&[ana, cy], || page.exists() && script.exists()).await,
        "Money reaches Cy's folder"
    );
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

/// **A carried app opens one lend of its group and no more** (the node's
/// half of browser::opens::a_carried_app_opens_one_lend_of_its_group_and_no_more;
/// docs/APP_ACCESS_AND_STOP.md A4, §5; surface.rs `to`). Probe, carried in
/// house on Ana's computer, asks at its own origin whether Ben's notes
/// open, Ben's `hidden`, lent to another group alone, and Cy's notes, Cy
/// removed by Ana: the first opens, 204, told nothing more; neither other
/// is lent there, 404. Asked as its tab follows the link, Ben's notes are
/// sent on to their plain origin, 303, no code, capability or proof in the
/// address. That the notes, reading films, still wait for Ana's yes there
/// is surface.rs a_yes_names_lends_so_a_new_one_waits_for_the_next_open.
/// Planted: the lend found by its name alone (`l.key == to.lender`
/// dropped), and Cy's notes open; the opener sending the tab on with a
/// code (`at.sessions.open`), and the address carries one.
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
    let mut origin = None;
    let waited = std::time::Instant::now();
    while waited.elapsed() < timing::HANG_GUARD {
        round(ana).await;
        let listed = lends(ana, &group).await;
        origin = of_kind(&listed, "Probe")
            .first()
            .map(|p| p["origin"].as_str().unwrap().to_string());
        if origin.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    let origin = origin.expect("Probe is carried on Ana's computer");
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
    assert_eq!(
        (followed.status().as_u16(), &followed.headers()["location"]),
        (303, &plain.parse::<axum::http::HeaderValue>().unwrap()),
        "sent on to the lend's plain origin, no code, capability or proof in it"
    );
    for node in [cy, ben, ana] {
        node.net().close().await;
    }
}

/// **An app reads only its own acts and writes only as the person, from
/// its route** (V1_UI_BUILD §7, 3.4's second bar; COMMUNITY_APPS §6.2,
/// §7 found 6): Money and Events carried on Cy's computer. Events reads
/// none of Money's acts; an act it writes naming another person, or
/// another app's kind, is still its own and Cy's; it may not correct
/// Money's act, and Money may. Planted: the stamp read from the
/// request's body — Events' act is Ben's. A correction with no `op` is
/// no act, never a void, and a write past an act's most is told so, not
/// that it is no JSON (#165). Planted: HEAD before #165's fix, which voided
/// Money's act on `{corrects}` alone.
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
    let listed = || async { lends(cy, &group).await };
    let mut seen = listed().await;
    let waited = std::time::Instant::now();
    while waited.elapsed() < timing::HANG_GUARD {
        if of_kind(&seen, "Money").len() == 1 && of_kind(&seen, "Events").len() == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        seen = listed().await;
    }
    let origin = |kind: &str| {
        of_kind(&seen, kind)[0]["origin"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let (money, events) = (origin("Money"), origin("Events"));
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
    assert_eq!(
        read["ops"],
        json!([]),
        "Events reads none of Money's acts:\n{read:#}"
    );

    let as_ben = json!({ "op": { "kind": "Money/expense", "amount_cents": 1 }, "on_behalf_of": "ben", "by": "ben" });
    let posted = at(cy, &events, "POST", "/svrngs/acts", Some(as_ben)).await;
    assert!(posted.status().is_success(), "{:?}", posted.text().await);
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
    assert_eq!(refused.status(), 422, "{{corrects}} alone is no act");
    let read: Value = at(cy, &money, "GET", "/svrngs/acts", None)
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(live(&read).len(), 1, "and voids nothing:\n{read:#}");
    let big = json!({ "op": { "kind": "note", "text": "x".repeat(70 * 1024) } });
    let refused = at(cy, &money, "POST", "/svrngs/acts", Some(big)).await;
    assert_eq!(refused.status(), 413);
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

/// **A carried app is its own group's alone, and its name carries the
/// group** (COMMUNITY_APPS §7, found 2 and 3): Ana's computer carries a
/// Money in each of two groups, Ben in one and Cy in the other. Ana's
/// lists one Money in each, at two origins; Ben's computer is told only
/// his group's, and its door lets Ben into his alone.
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
        let mut seen = lends(ana, group).await;
        let waited = std::time::Instant::now();
        while waited.elapsed() < timing::HANG_GUARD {
            if !of_kind(&seen, "Money").is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
            seen = lends(ana, group).await;
        }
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

/// **A file the store holds but cannot read is said so, not as not held
/// yet** (#163): Ana carries an app with a 100 KiB file, which her store
/// keeps outside its database, and it opens; then its data is cut to
/// nothing under the store. The file is refused 500, `fault`, as unread
/// from this computer's store, never 503 "does not hold it yet", which is
/// a computer that has not been reached. Planted: HEAD before #163's fix,
/// which said every failed read as not held yet.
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
    let mut origin = None;
    let waited = std::time::Instant::now();
    while waited.elapsed() < timing::HANG_GUARD {
        let seen = lends(ana, &group).await;
        origin = of_kind(&seen, "Money")
            .first()
            .map(|l| l["origin"].as_str().unwrap().to_string());
        if let Some(o) = &origin {
            if at(ana, o, "GET", "/big.js", None).await.status() == 200 {
                break;
            }
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    let origin = origin.expect("Money is listed");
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

/// **Bringing from the shelf traces why it could not write** (#164): Ana's
/// folder of the group made unwritable, her home page brings Money; it is
/// refused 500 in the page's words, and the trace names the write's own
/// error, which the page is not told. Planted: HEAD before #164's fix,
/// whose trace said the status alone.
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

/// **An app brought from the shelf lands in the group's own folder**
/// (docs/guide/folders.md, "The apps you bring from your home page live
/// here too, under `apps/`"): Ana keeps `house`'s folder and shares
/// another, `drop`, in it; Money brought lands in `house/apps/`, never in
/// `drop/`. Planted: the app written into the group's first folder by
/// name, `drop`.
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

/// **A group's own folder placed apart takes what is brought** (group.rs
/// `apart`): where `house` was taken, Ana's folder of the group is
/// `house-<id8>`; Money brought lands there. Planted: the folder matched
/// by its directory's name alone, which refused it 409.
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
    ana.net().close().await;
}

/// **A folder under apps/ no lend can be named by is traced as left out**
/// (#167): Ana's folder holds Money and `apps/no kind!/`, whose name is no
/// kind; Money is carried, and the trace names the other as left out.
/// Planted: HEAD before #167's fix, which dropped it untraced.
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
    let mut seen = lends(ana, &group).await;
    let waited = std::time::Instant::now();
    while waited.elapsed() < timing::HANG_GUARD {
        if !of_kind(&seen, "Money").is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        seen = lends(ana, &group).await;
    }
    assert_eq!(of_kind(&seen, "Money").len(), 1, "{seen:#}");
    let traced = String::from_utf8_lossy(&said.0.lock().unwrap()).into_owned();
    let left = |l: &str| l.contains("no kind!") && l.contains("left out");
    assert!(
        traced.lines().any(left),
        "the folder left out is named:\n{traced}"
    );
    ana.net().close().await;
}

/// **A carried app runs as it was brought after a member changes its
/// files** (canon-pin; svrn-docs `rings/current/WHAT_RUNS_AS_YOU.md` §2,
/// §3): Ana brings Money into the group's folder and it reaches Ben's and
/// Cy's; Ben replaces its `app.js` in his folder, and his change reaches
/// Ana's and Cy's. Each of their computers still serves Money's `app.js`
/// as Ana brought it. Red at HEAD (canon-pin (a)): a carried app's file is
/// served by the hash the group's layout places now (carried.rs `file`),
/// so every member's browser runs Ben's script at once, writing as them.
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
    assert!(
        until(&[ana, ben, cy], || (0..3)
            .all(|i| script(i).is_ok_and(|s| s == brought)))
        .await,
        "Money reaches every folder"
    );
    let changed = "// Ben's script, run as whoever opens Money\n";
    std::fs::write(folders[1].join("apps/Money/app.js"), changed).unwrap();
    assert!(
        until(&[ben, ana, cy], || [0, 2]
            .iter()
            .all(|&i| script(i).is_ok_and(|s| s == changed)))
        .await,
        "Ben's change reaches Ana's and Cy's folders"
    );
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

/// **Give's cards wait for a lending person's own yes.** A computer keeps
/// a group's apps only by cards its person said yes to or placed, never as
/// brought (custody/cards.rs, can-e71d529ac3eb), so the home page asks them.
/// Ana brings Give with its cards. Ben, not lending, is asked nothing;
/// lending, he is asked until he says yes. Ana, lending, placed them, and
/// is asked nothing. Planted, watched failing: carried.rs `unsaid` reading
/// Ben's own placing alone, and Ben is still asked after his yes.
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
    assert!(
        until(&[ana, ben], || there(1)).await,
        "Give's cards reach Ben's folder"
    );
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

/// **An author's own change runs for them at once, and anyone else's still
/// waits on their yes** (svrn-docs `rings/current/EXTENSION_POINT.md` §7,
/// G5: an agent editing and retrying can't stop for a click each time).
/// Ana brings Money; Ben replaces its `app.js`. Ben's computer serves Ben
/// his own `app.js`, and lists no new version for him to open, while Ana's
/// still serves her Money as brought and lists Ben's change. Then Cy changes
/// its `index.html`: Ben's own `app.js` no longer runs for him alone, since
/// a change of Cy's would run with it, so he is served Money as brought and
/// asked again. Planted, watched failing: `runs_as` as `Runs::of` alone, and
/// Ben is served Money as Ana brought it.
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
    assert!(
        until(&all, || (0..3)
            .all(|i| read(i, "app.js").is_ok_and(|s| s == brought)))
        .await
    );
    let bens = "// Ben's script, his own change\n";
    std::fs::write(folders[1].join("apps/Money/app.js"), bens).unwrap();
    assert!(
        until(&all, || [0, 2]
            .iter()
            .all(|&i| read(i, "app.js").is_ok_and(|s| s == bens)))
        .await
    );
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
    assert!(until(&all, || read(1, "index.html").is_ok_and(|s| s == cys)).await);
    assert_eq!(
        served(ben, &group, 2).await,
        (brought.to_string(), true),
        "Cy's change waits on Ben's yes"
    );
    for node in [ana, ben, cy] {
        node.net().close().await;
    }
}

/// **A computer that never held an app as it was brought fetches it**
/// (canon-pin (b)): Ana brings Money and Ben changes its script before Cy
/// keeps a folder of the group, so Cy's folder and store take Ben's
/// version alone. Cy's computer serves Money's script as Ana brought it,
/// fetched from a member's. Planted: no fetch — 503, "does not hold it
/// yet", for as long as Cy's computer is on.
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
    assert!(until(&[ana, ben], || script(&at_ben).is_ok_and(|s| s == brought)).await);
    std::fs::write(at_ben.join("apps/Money/app.js"), changed).unwrap();
    assert!(until(&[ben, ana], || script(&at_ana).is_ok_and(|s| s == changed)).await);
    // Cy's record takes Ben's change first, so Cy's folder never fetches
    // Money as it was brought.
    round(cy).await;
    let at_cy = synced_in(cy, roots[2].path(), &group).await;
    assert!(
        until(&[cy, ana, ben], || script(&at_cy)
            .is_ok_and(|s| s == changed))
        .await
    );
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

/// **A house's history, asked** (canon-spans (a)): Ana founds a group, Ben
/// joins, Cy joins and then leaves, and Ana's computer is asked
/// `svrngs/acts` for Money. It answers each person's time in the group,
/// Cy's with when Cy left, so a house's rules count a past decision with
/// whoever stood then; `people` stays today's names, so Money is
/// untouched. Each time is read against Ana's register, never this host's
/// clock: a commit is timed after every act it holds (svrngs-core
/// command.rs `commit`), so may run ahead of it. Red at ce3396d8: the
/// answer had today's names alone. Planted (canon-spans (b)): `left` read
/// as none for everyone, and Cy reads as standing still. Each stretch names
/// its person's first key, `person_key`, which Money and Events tell two
/// of one name apart by; red without it, and planted: the name as the key.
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
    assert!(
        until(&[ana], || ana.rail().standing_anywhere(&cy_key).is_none()).await,
        "Cy's leave reaches Ana's computer"
    );
    let mut seen = lends(ana, &group).await;
    let waited = std::time::Instant::now();
    while waited.elapsed() < timing::HANG_GUARD {
        if !of_kind(&seen, "Money").is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        seen = lends(ana, &group).await;
    }
    let origin = of_kind(&seen, "Money")[0]["origin"]
        .as_str()
        .unwrap()
        .to_string();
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

/// **A line a device signed is carried unchanged, and only one its signer
/// stands to sign** (capability-signed; `demo/runs/authorship/2026-10-24/
/// DESIGN.md` §3, "The computer's part"): Ben's phone carries lines to
/// Ana's computer by `/carry`. A line a stranger's key signed, and Ben's
/// line with another act put under his signature, are each refused,
/// `not_signed`, "This entry was not signed by anyone in …", and Ana's copy
/// holds neither. Kept: Ben's own line is stored as he signed it, its
/// bytes, its actor and its person his, and counts, and Ana's computer
/// writes no line of its own for it. Planted: the signature's check left
/// out — the tampered line is stored.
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
        assert_eq!(answer.status(), 422, "{}", refused.actor);
        let said: Value = answer.json().await.unwrap();
        assert_eq!(said["kind"], "not_signed", "{said}");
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

/// **A phone's act in an app is signed on the phone, and any computer
/// carries it as that phone's person's** (capability-signed; `demo/runs/
/// authorship/2026-10-24/DESIGN.md` §3, §4): the holder Ben's phone keeps
/// for Money, its pass on each line, carries a line to Ana's computer by
/// `/carry` on the holders' protocol, which any key may speak. Kept: the
/// line is stored unchanged and counts, its actor the holder and its person
/// Ben, once the approver Ben's pass names approved its exact content
/// (HOLDER_APPROVAL §3.D). Refused, `not_signed`, and not held: a holder
/// line under a pass a stranger signed, and one under Ben's pass with its
/// person rewritten to Ana's key; `not_approved`: Ben's line its approver
/// never approved.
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
        assert_eq!(answer.status(), 422);
        let said: Value = answer.json().await.unwrap();
        assert_eq!(said["kind"], "not_signed", "{said}");
    }
    let unapproved = carry(&line(pass(2))).await.unwrap();
    assert_eq!(unapproved.status(), 422);
    let said: Value = unapproved.json().await.unwrap();
    assert_eq!(said["kind"], "not_approved", "{said}");
    let approved = pass(2)
        .approve(&approver, &line(pass(2)), &group, now)
        .unwrap();
    let own = line(approved);
    let said: Value = carry(&own).await.unwrap().json().await.unwrap();
    assert_eq!(said["counted"], true, "{said}");
    // Its answer lost, the phone carries the same bytes with its next entry
    // (web/lend.js `carried`): the same one line, counted (KEEP_GOING_AT_HOME
    // 19), read from the file, since the fold counts a line once anyway.
    // Planted, watched failing: `ingest_all` taking every line it is handed,
    // and the file held two.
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

/// **A member's home page opens this computer's own copy, and another
/// computer never writes as them** (capability-signed; DESIGN.md §7 beside
/// `demo/runs/authorship/2026-10-24/`, the case the scenes found, c7452b2c):
/// Ana carries Money and it reaches Cy's computer, both on. Cy's list names
/// both copies at one origin (svrngs-core `Label::carried`), Cy's own
/// first, so Money's origin on Cy's computer is served by Cy's copy
/// (origin.rs `serving`), whose acts Cy's computer signs. Refused: a write
/// from Cy's computer reaching Ana's door, which Ana's computer would sign
/// `on_behalf_of` Cy: 403, "Open Money from your home page to write in
/// it.", and nothing written; Ana's copy still answers Cy's reads. A page
/// kept at Ana's copy's label from before wire version 6 is told Money's
/// address moved, 410, never "nothing is lent". Kept: Cy's write is Cy's.
/// Planted: the list sorted by person alone, as before, and Ana's copy is
/// first; the old label answered 404.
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
    assert!(
        until(&[ana, cy], || script.exists()).await,
        "Money reaches Cy's folder"
    );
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
        410,
        "a page kept at Ana's copy's label from before"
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

/// **A phone's write in an app is the phone's own: the computer it reaches
/// writes nothing as its person** (capability-signed; `demo/runs/
/// authorship/2026-10-24/DESIGN.md` §3, §5): Bo stands in house from a
/// phone, and Bo's holder, under Bo's pass for Money, posts an expense to
/// Money's route on Ana's computer, as a phone's worker did before it
/// signed its own lines. Refused, 403, and nothing written: Ana's computer
/// would sign it `on_behalf_of` Bo, which no copy can tell from a forgery;
/// Bo's phone signs its own and carries it (`/carry`). Kept: the holder's
/// read of the route.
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
    let mut origin = None;
    let waited = std::time::Instant::now();
    while waited.elapsed() < timing::HANG_GUARD {
        let seen = lends(ana, &group).await;
        origin = (of_kind(&seen, "Money").first()).map(|l| l["origin"].to_string());
        if origin.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    let origin = origin.expect("Money is listed");
    let label = origin.trim_matches('"').trim_start_matches("http://");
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

/// **An app is told the link a member opens it by** (svrn-docs
/// MAGNETS_BUILD S7): a carried page doesn't know its group's ordinary link,
/// and on a computer its own address is loopback, so `svrngs/acts` gives
/// `link`, the group's page opening the app's label, `<page>#open=<label>`,
/// as a phone's group page opens a lend (`web/app.js`); none while no page
/// is kept. Plant, watched failing: the link built on the page's own origin,
/// and it names the loopback address.
#[tokio::test]
async fn an_app_is_told_the_link_a_member_opens_it_by() {
    let (nodes, _dirs) = computers().await;
    let ana = &nodes[0];
    let group = found("house", 10, ana, &[]);
    round(ana).await;
    let root = tempfile::tempdir().unwrap();
    carry(&synced_in(ana, root.path(), &group).await, "Money");
    let mut seen = lends(ana, &group).await;
    let waited = std::time::Instant::now();
    while waited.elapsed() < timing::HANG_GUARD {
        if !of_kind(&seen, "Money").is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        seen = lends(ana, &group).await;
    }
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

/// **An app is told the page its group's https links print on**
/// (give-page-host (a)): Give's install line names the page this
/// computer's svrngs came from, not always ours, so the carried route says
/// beside its group the page `link` prints on: none while neither the group
/// nor the computer keeps one; this computer's once install.sh has kept it;
/// the group's own once a link names one (`link --origin`). Red at
/// 47d46706: the route answered no `page`. Planted: the computer's page
/// alone, never the group's — the third read is the computer's.
#[tokio::test]
async fn an_app_is_told_the_page_its_group_s_links_print_on() {
    use svrngs_core::link::Origin;
    let (nodes, _dirs) = computers().await;
    let ana = &nodes[0];
    let group = found("house", 9, ana, &[]);
    round(ana).await;
    let root = tempfile::tempdir().unwrap();
    carry(&synced_in(ana, root.path(), &group).await, "Money");
    let mut seen = lends(ana, &group).await;
    let waited = std::time::Instant::now();
    while waited.elapsed() < timing::HANG_GUARD {
        if !of_kind(&seen, "Money").is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        seen = lends(ana, &group).await;
    }
    let origin = of_kind(&seen, "Money")[0]["origin"]
        .as_str()
        .unwrap()
        .to_string();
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

/// The most entries an app may write as one person in an hour: the
/// budget's number (`carried.rs` `WRITES_AN_HOUR`), said here apart so a
/// change to it is a change a test sees.
const WRITES_AN_HOUR: usize = 200;

/// A folder app's writes as fast as the computer takes them for up to
/// `secs` seconds, from eight loops at once as a page's unawaited `fetch`
/// loop is, each stopping at its first refusal when `stops`: how many were
/// written, how many refused, and the last refused answer's status, header
/// and body.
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
    let mut seen = lends(ana, &group).await;
    let waited = std::time::Instant::now();
    while waited.elapsed() < timing::HANG_GUARD {
        if of_kind(&seen, "Loop").len() == 1 && of_kind(&seen, "Other").len() == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        seen = lends(ana, &group).await;
    }
    let origin = |kind: &str| {
        of_kind(&seen, kind)[0]["origin"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let (looped, other) = (origin("Loop"), origin("Other"));
    (nodes, dirs, group, looped, other)
}

/// The most a run of `elapsed` may have written: the budget at once, and
/// one for every 18 seconds it took (`carried.rs` `spent`, 3600 / 200).
fn at_most(elapsed: Duration) -> usize {
    WRITES_AN_HOUR + elapsed.as_secs() as usize / 18 + 1
}

/// **A folder app writing as fast as it can stops at its budget, and every
/// member's copy holds no more** (svrn-docs EXTENSION_POINT §6.1, here
/// short of 60 s since the budget is met first; the run of the whole 60 s,
/// [`a_folder_app_for_sixty_seconds`], is by hand): eight loops at once,
/// each stopped at its first refusal: refused `limit` at 429, its words
/// naming the limit, and Ben's copy holds exactly the budget of entries.
/// Another app of the person's is untouched, so a budget is per app and a
/// read goes on. Planted: `Budgeted::decide`'s check off, and the loop is
/// never told no.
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

/// **A phone's line is held to its app's budget** (svrn-docs
/// EXTENSION_POINT §6.1's twin for a phone, `/carry`): Ben's phone-signed
/// lines of Money, a chain of `WRITES_AN_HOUR`: its prefix replicated in
/// one batch, its last carried and taken, the next refused `limit` and not
/// held. Kept: a line Ana's copy already counts,
/// carried again, is taken again. A line that only voids is held to the
/// same budget, the app found from what it corrects. Planted:
/// `line_spent`'s check off, and the extra line is taken, 200; its
/// `of_corrected` off, and the void is, 200.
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
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
        + 1;
    let act = |n: usize| {
        RailAct::from_json(
            json!({ "op": "record", "payload": { "kind": "Money/expense", "n": n } }),
        )
        .unwrap()
    };
    let mut lines = Vec::new();
    let mut prev = None;
    for n in 0..=WRITES_AN_HOUR {
        let line = svrngs_core::sign_act(
            &signing(2),
            &group,
            now,
            n as u64,
            prev.clone(),
            act(n),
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
    assert_eq!(ana.rail().ingest_all(&group, prefix).unwrap(), prefix.len());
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

/// **A loop voiding one of its own entries stops at the budget as well**
/// (EXTENSION_POINT §7, G1): each void is an entry every member keeps. One
/// record and then voids of that same record, the core taking each (a void
/// of a voided entry is admitted, voiding nothing more): refused `limit` at
/// the record's budget, 429. Planted: `spent` counting only entries that
/// state something, and the loop is never told no.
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

/// **A burst to the limit is told its wait, and a write after it is taken.**
/// A phone's lines, stamped directly and their prefix replicated in one
/// batch: the budget at once, then the next
/// refused `limit` with a `Retry-After`; after waiting that long a new line
/// is taken and the one after it waits again, so the refill is one entry
/// and proved, not assumed. A line stamped far ahead of this computer's
/// clock does not lock its person out: neither `stamp` nor `/carry` refuses
/// one, so `spent` clamps it. Planted: the walk's `max(ts)` taken out and
/// the wait read from the count alone, so a burst never recovers: the
/// write after the wait is refused. The clamp `ts.min(now)` taken out: the
/// line after the far-stamped one is refused.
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

/// EXTENSION_POINT §6.1 itself, by hand, 60 s by default: a folder app
/// writes as fast as it can, and Ben's copy holds no more than the budget
/// (`SVRNGS_WRITE_LOOP_SECS`). Before the budget a 60-second run wrote
/// 624 entries and Ben held all 624 (`git log`, this test's commit).
///
/// `SVRNGS_WRITE_LOOP_SECS=60 cargo test -p svrngs-node --test carried
/// a_folder_app_for_sixty_seconds -- --ignored --nocapture`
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

/// A lent service on `ben`'s computer at [`PORT`], answered in this
/// process (on_wire.rs `serve`, harness 2), that counts each request it is
/// asked and answers each with JSON: its port, and the count.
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

/// Ben lends `films` to a [`counting`] service; Ana's computer carries
/// `Reader`, whose reads.txt names films, and Ana's yes names Ben's films:
/// the nodes, Reader's origin, the films' label and the service's count.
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
    let mut seen = lends(ana, &group).await;
    let waited = std::time::Instant::now();
    while waited.elapsed() < timing::HANG_GUARD {
        if of_kind(&seen, "Reader").len() == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        seen = lends(ana, &group).await;
    }
    let origin = of_kind(&seen, "Reader")[0]["origin"]
        .as_str()
        .unwrap()
        .to_string();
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

/// `secs` seconds of eight loops at once, as a page's unawaited `fetch`
/// loop is, each reading `label` through `origin`'s `/svrngs-lend/`: how
/// many were answered 2xx, how many refused, and the last refusal's status,
/// word, body and `Retry-After`, each stopping at its first when `stops`.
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

/// **A folder app reading a lend as fast as it can stops at the rate, and
/// the service is asked no more** (svrn-docs EXTENSION_POINT §6.2, short
/// of 60 s; the whole 60 s, [`a_folder_app_reading_for_sixty_seconds`], is
/// by hand): eight loops at once through Reader's own `/svrngs-lend/`,
/// until refused `limit` at 429 with `Retry-After` and words saying why
/// and what to change. Ana opening Ben's films herself, at their own
/// origin with the token, is not an app's read and goes on. Planted: the
/// door's check in `lend_for` off, and the loop runs its whole 20 s
/// unrefused; `Retry-After` left out of origin.rs `inert`, and the page is
/// not told when.
#[tokio::test]
async fn a_folder_app_reading_as_fast_as_it_can_stops_at_the_rate() {
    use std::sync::atomic::Ordering::Relaxed;
    let (nodes, _dirs, origin, label, asked) = reading(45).await;
    // The door's clock is the runtime's (door.rs `now`): paused once the
    // lend is read, it moves only when every task waits, so the rate's
    // refill is no race with the loops (seam C).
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

/// EXTENSION_POINT §6.2 itself, by hand, 60 s by default: a folder app
/// reads a lend as fast as it can, and the lent service is asked no more
/// than the rate (`SVRNGS_WRITE_LOOP_SECS`). Before the rate a 60-second
/// run read 24,824 times and the service was asked all 24,824 (`git log`,
/// this test's commit).
///
/// `SVRNGS_WRITE_LOOP_SECS=60 cargo test -p svrngs-node --test carried
/// a_folder_app_reading_for_sixty_seconds -- --ignored --nocapture`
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

/// Ben lends `embed`, a [`keeping_at`] service, its lend's `sends:` row
/// `POST /v1/embeddings` (as `share` keeps it on Ben's yes, CONTRACTS §2);
/// Ana's computer carries `Sender`, whose sends.txt names embed and which
/// reads nothing else. Ana's yes, as her last open from the home page said
/// it: `yes`, its JSON. The nodes, Sender's origin, embed's label, what
/// the service was asked, and the group.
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
    let mut seen = lends(ana, &group).await;
    let waited = std::time::Instant::now();
    while waited.elapsed() < timing::HANG_GUARD {
        let reading = of_kind(&seen, "Sender")
            .first()
            .map(|s| s["reading"].clone());
        if reading.is_some_and(|r| r.as_array().is_some_and(|r| !r.is_empty())) {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        seen = lends(ana, &group).await;
    }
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

/// `body` sent by `method` to `path` of the lend `label`, from the carried
/// app at `origin` on `node`, as its page's `fetch` sends it: its status,
/// its refusal's word, its body.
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

/// **A carried app sends one method to one exact path, and nothing else
/// reaches the service** (svrn-docs `rings/current/CONTRACTS.md` §6.4,
/// §6.5): Ana said yes to Sender sending to Ben's embed, and her home
/// page's open shows its row, ticked. Its `POST /v1/embeddings` of JSON
/// reaches the service as Ana's computer built it (the body whole, typed
/// `application/json`, none of the page's headers but Accept) and its JSON
/// answer comes back. Each of `/V1/embeddings`, `/v1//embeddings`,
/// `/v1/%65mbeddings`, `/v1/embeddings/`, `/v1/embeddings?x=1`, a PUT, a
/// body not JSON, and one past 1 MiB is refused, the service never asked;
/// so is a send whose answer is a page with a script in it (§6.5, `inert`).
/// Planted, each watched failing: the door's `Asked::Send` arm matching
/// `RefusedPath::covers`'s spelling (the five reach the service); `inert`
/// skipped for a send (the script reaches the page); `to_bytes` unbounded
/// (the 1 MiB + 1 body reaches the service).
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
    assert_eq!(said, r#"{"data":[{"embedding":[0.5,0.25]}]}"#);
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

/// **A yes to reading never covers a send** (CONTRACTS §6.6): Ana's yes
/// names Ben's embed to read and not to send to, so the open shows its row
/// unticked; Sender's GET of embed goes, its POST on the row's own path is
/// refused `unasked`, with what to do, the service never asked. A yes kept
/// from before sends, with no `sends` at all, is the same. Planted, watched
/// failing: origin.rs `reach`'s check off (the POST reaches the service).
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
    let (status, _, said) = sent(ana, &origin, ("GET", &label, "/v1/models"), None).await;
    assert_eq!(status, 200, "a read goes: {said}");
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

/// **A carried Taste sends** (svrn-docs `rings/current/EXTENSION_POINT.md`
/// §10 row 13): Ben lends a real llama-server with `--embeddings`, its
/// lend decided from the terms svrngs ships (`share::lend_of`, its sends
/// rows) and kept, as his yes keeps it; Ana's computer carries apps/taste
/// as `Taste`, whose sends.txt names llama-server. Her open shows the
/// sends under Ben's llama-server; with her yes ticking them, a run of 64
/// films, as Taste's page sends one, goes through Taste's own origin and
/// comes back as 64 lists of numbers. The model is the one
/// `common/model.rs` finds, pooled to one list a film (`--pooling mean`);
/// never-ran, said with what was missing and how to get it, where
/// llama-server or the model is not on this computer. Planted, watched
/// failing in the gate image: the door asking every send as a write
/// (door.rs `asked`).
///
/// `cargo test -p svrngs-node --test carried a_carried_taste_sends --
/// --ignored --nocapture`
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
        asks: None,
        sign_in: false,
        readers: false,
        raw: None,
        audience: svrngs_node::lend::Audience::Selected(vec![group.clone()]),
        pid: None,
        replace: false,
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
    let mut seen = lends(ana, &group).await;
    let waited = std::time::Instant::now();
    while waited.elapsed() < timing::HANG_GUARD {
        let reading = of_kind(&seen, "Taste")
            .first()
            .map(|s| s["reading"].clone());
        if reading.is_some_and(|r| r.as_array().is_some_and(|r| !r.is_empty())) {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        seen = lends(ana, &group).await;
    }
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

/// `person` standing in `group` on `ana`'s computer from a phone, the key
/// `seed` signs as, a browser's device redeeming a link Ana made, as
/// a_computer_writes_nothing_as_a_phone_s_person stands Bo.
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

/// **A folder app the policy blanks is told so in its open, before anyone
/// opens it** (svrn-docs `rings/current/EXTENSION_POINT.md` §6.3; §7, G3):
/// Blank, carried in the group's folder, has a script written in its page
/// and a font from fonts.googleapis.com. Ana's computer lists it with
/// `check`, both in the words `svrngs check` prints (check.rs
/// `Refused::words`), which the home page's open draws after what the app
/// does (home/question.js `agreed`); Money, of its own files, with none.
/// Planted, each watched failing: surface.rs `lends` sending no `check`;
/// carried.rs `checked` reading an app's folder under the wrong name.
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
    let mut seen = lends(ana, &group).await;
    let waited = std::time::Instant::now();
    while waited.elapsed() < timing::HANG_GUARD {
        if !of_kind(&seen, "Blank").is_empty() && !of_kind(&seen, "Money").is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        seen = lends(ana, &group).await;
    }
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

/// **A carried app says its own name and line, and who brought it** (a
/// group's page): Ana brings Money, whose page names no line, so the
/// shelf's is said (the test after this one), and Fridge,
/// whose page names itself and says what it is. Ana's computer lists each
/// with what its page says, as the version that runs as her, and who first
/// placed it and when, by her first key, which the page names "you".
/// Planted, watched failing: surface.rs `lends` asking no app what it says
/// of itself (who last changed it is svrngs-core's `synced` test).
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
    let mut seen = lends(ana, &group).await;
    let waited = std::time::Instant::now();
    while waited.elapsed() < timing::HANG_GUARD {
        let both = ["fridge", "Money"].map(|k| {
            of_kind(&seen, k)
                .first()
                .is_some_and(|l| l["brought"].is_object())
        });
        if both == [true, true] {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        seen = lends(ana, &group).await;
    }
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

/// **An app carried since before pages said their own line keeps its
/// line** (an update from v1.14.0): Money as that release placed it, a
/// page with a title and no `<meta name="description">`, is listed with the
/// line the shelf's Money says now, with nothing done by anyone; an app the
/// shelf does not hold, saying no line, is listed with none. Planted,
/// watched failing: carried.rs `said` reading the group's own page alone.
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
    let mut seen = lends(ana, &group).await;
    let waited = std::time::Instant::now();
    while waited.elapsed() < timing::HANG_GUARD {
        if ["ledger", "Money"]
            .iter()
            .all(|k| !of_kind(&seen, k).is_empty())
        {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        seen = lends(ana, &group).await;
    }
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

/// **A yes runs an app's new version for its person alone, said from a
/// computer or a phone** (canon-pin (c); svrn-docs
/// `rings/current/WHAT_RUNS_AS_YOU.md` §3): Ana brings Money, Ben changes
/// its `app.js`. Ana's computer serves Ana Money as brought, and Bo, in the
/// group from a phone, through his holder under his pass, the same. Ana's
/// yes, from her home page (`POST /runs`, as home/page/acts.js posts it):
/// Money runs as Ben changed it for her, and no longer lists a change for
/// her; for Bo still as brought. Bo's yes, from his phone: the computer
/// names the act at `/runs` on the members' protocol, the phone signs it
/// as its own line and carries it (`/carry`, web/page/acts.js `running`),
/// and Money runs as Ben changed it for Bo. Planted, watched failing:
/// carried.rs `runs_as` serving every person the files now (Ana runs Ben's
/// before her yes).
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
    assert!(until(&all, || script(&at_ben).is_ok_and(|s| s == brought)).await);
    let bens = "// Ben's script, run once each person says yes\n";
    std::fs::write(at_ben.join("apps/Money/app.js"), bens).unwrap();
    assert!(until(&all, || script(&at_ana).is_ok_and(|s| s == bens)).await);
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

/// **A phone brings from the shelf through the computer it reaches**
/// (v1ui-shelf (c); web/page/shelf.js `bring`, dial.js `through`): Bo,
/// in the group from a phone, posts `[group, ["Money", "Events"]]` to
/// `/shelf` on the members' protocol, as his key; both land in the
/// group's own folder on Ana's computer, each said not there already, and
/// her computer lists each as the group's. Again, each is said there
/// already, and nothing is written over. Planted, watched failing: the
/// members' router without `/shelf` (node.rs `people_router`), 404.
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
    let mut seen = lends(ana, &group).await;
    let waited = std::time::Instant::now();
    while waited.elapsed() < timing::HANG_GUARD {
        if ["Money", "Events"]
            .iter()
            .all(|k| !of_kind(&seen, k).is_empty())
        {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        seen = lends(ana, &group).await;
    }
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

/// `form` posted to `node`'s home page at `/reaching`, as the open's
/// button posts it in a tab of its own (home/page/reach.js `Reach`): sent
/// on, to the app or back to the page.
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

/// **The home page's Open, its send ticked, is the yes to that send**
/// (svrn-docs `rings/current/CONTRACTS.md` §6.6, §7): Sender, carried on
/// Ana's computer, names Ben's embed in its sends.txt, and Ana has said
/// nothing of it. Its POST to embed's row is refused `unasked`, the
/// service never asked, and its open shows the send unticked. Ana's Open
/// posts `/reaching` as the home page's form does (home/page/reach.js
/// `Reach`), naming embed to read and to send to: the open shows the send
/// ticked, and Sender's POST reaches the service, its answer back. A form
/// naming embed to read alone keeps no send. Planted, watched failing:
/// home.rs `reaching` dropping the form's `sends` (the open unticked).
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

/// **A carried page is told each lend it reads at its own origin**
/// (DESIGN §3, "Lent apps", call 6; surface.rs `reads`): Sender, carried
/// on Ana's computer, its yes naming Ben's embed, asks `/svrngs-reads` at
/// its origin and is told embed by kind, name and lender, its address
/// under its own origin's `/svrngs-lend/<label>/`, and `to`, svrngs's
/// opener of Ben's own page, `/svrngs-to?lender=<Ben's key>&lend=embed`,
/// no capability in either; a POST at that address plus the row's path
/// reaches the service (as apps/taste/index.js sends). Planted, watched
/// failing: `reads` giving a carried page no `to`.
#[tokio::test]
async fn a_carried_page_is_told_each_lend_it_reads_at_its_own_origin() {
    let yes = |label: &str| json!({ "said": "yes", "at": 1, "lends": [label], "sends": [label] });
    let (nodes, _dirs, origin, label, asked, _group) = sending(64, yes).await;
    let ana = &nodes[0];
    let told = at(ana, &origin, "GET", "/svrngs-reads", None).await;
    assert_eq!(told.status(), 200);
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
    let waited = std::time::Instant::now();
    while waited.elapsed() < timing::HANG_GUARD {
        if let Some(board) = of_kind(&lends(ana, group).await, "Board").first() {
            return (board["origin"].as_str().unwrap().to_string(), at_ana);
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    panic!("Board is never listed");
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

/// **An app keeps its own database at its own origin** (svrn-docs
/// `rings/current/APP_STATE.md` §4, "What a page can do"; invariants 1 and
/// 10): Board, carried on Ana's computer in a group of one, writes cards by
/// key, `{count}`, and reads them by SQL; a write sent as SQL is refused
/// naming the write form; its subscription has the rows now and again
/// after a write; its writes add no line to the group's record; an app with
/// no schema.sql keeps no database; and once Ana's yes lets Board read
/// others' lends, its write is refused and its reads still answered; and
/// alone in its group, its copy is never said to be syncing.
/// A write past the most the route reads is refused as the route's own,
/// `too-large`, saying to send it in parts.
/// Plants, each watched failing: the route also writing through the
/// record's `append_act` (the record gains its lines); the route reading
/// none of the door's verdict (the reader's write answered 200); no word
/// to the subscription of a write (no event within 10 s); the body's limit
/// said as an act's (413 `{error, kind}`, no `refused`).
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
    assert_eq!(stream.status(), 200);
    let mut events = stream.into_body();
    let fresh = next_event(&mut events).await;
    assert_eq!(
        fresh,
        json!({ "rows": [], "more": false }),
        "a fresh board, not syncing"
    );

    let milk = json!({ "write": [{ "insert": "cards", "row": { "id": "c1", "title": "milk" } }] });
    assert_eq!(sql(ana, &origin, milk).await, (200, json!({ "count": 1 })));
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
        (413, &json!("too-large")),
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
    let mut listed = lends(ana, &group).await;
    let waited = std::time::Instant::now();
    while waited.elapsed() < timing::HANG_GUARD {
        if !of_kind(&listed, "Plain").is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        listed = lends(ana, &group).await;
    }
    let plain = of_kind(&listed, "Plain")[0]["origin"]
        .as_str()
        .unwrap()
        .to_string();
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

/// **A page writes only its own person's rows of an owned table**
/// (svrn-docs APP_STATE §4, "Who may write which row"; invariant 13): Votes,
/// a table whose key begins with `person_key`, takes Ana's vote under the
/// `you_key` `svrngs/acts` gives her page, and refuses one under another
/// key, `not-yours`, in words that say what to write instead. The route
/// judges it by the group's record. Plant, watched failing: the route
/// passing a record that binds no key, and Ana's own vote is refused.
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
    let mut listed = lends(ana, &group).await;
    let waited = std::time::Instant::now();
    while waited.elapsed() < timing::HANG_GUARD {
        if !of_kind(&listed, "Votes").is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        listed = lends(ana, &group).await;
    }
    let origin = of_kind(&listed, "Votes")[0]["origin"]
        .as_str()
        .unwrap()
        .to_string();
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

/// **A write to an app's database is its own computer's alone**, as an
/// act is (capability-signed; DESIGN §6, "An entry's author is its
/// signer"): Ben's write reaching Ana's door is refused, saying where to
/// write, and his read is answered. A phone's own is prepared here and
/// signed on the phone (`a_phone_s_write_is_prepared_by_a_computer_and_carried_back_signed`).
/// **And the copy made as the app is
/// carried is the root, synced from the start** (APP_STATE §7, invariant
/// 8): Ana carried Board, so her copy says nothing syncing, to her or to
/// Ben, though another computer stands in the group. Plants, each watched
/// failing: the route's `elsewhere` taken out (Ben's write answered 200);
/// the carry step making no root (both reads said syncing).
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
    let waited = std::time::Instant::now();
    while waited.elapsed() < timing::HANG_GUARD {
        if let Some(board) = of_kind(&lends(node, group).await, "Board").first() {
            return board["origin"].as_str().unwrap().to_string();
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    panic!("Board is never listed");
}

/// **An app's database syncs between the group's computers** (svrn-docs
/// `rings/current/APP_STATE.md` §4, "What travels"; invariant 8): Board,
/// carried on Ana's computer, reaches Ben's folder, and each computer keeps
/// its own copy, Ben's from his round, synced there with Ana's. Ana writes a
/// card. A round later Ben's copy has her card and is said syncing no more;
/// his card reaches hers the same way. (A copy said syncing until it first
/// syncs in full is the next test's.) Plants, each watched
/// failing: the round leaving the databases out (Ben never has Ana's card);
/// a copy's first full sync never kept (Ben's still said syncing).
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
    assert!(
        until(&[ana, ben], || schema.exists()).await,
        "Board reaches Ben’s folder"
    );
    drop(folder);
    let origin_b = board_on(ben, &group).await;
    round(ben).await;

    let milk = json!({ "write": [{ "insert": "cards", "row": { "id": "c1", "title": "milk" } }] });
    assert_eq!(
        sql(ana, &origin_a, milk).await,
        (200, json!({ "count": 1 }))
    );
    let read = json!({ "sql": "SELECT id, title FROM cards ORDER BY id" });
    let (_, ben_first) = sql(ben, &origin_b, read.clone()).await;
    assert_eq!(
        ben_first,
        json!({ "rows": [], "more": false }),
        "Ben's copy, kept from his round, the group's before Ana wrote"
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

/// **An app's writes to its database are counted in sets** (svrn-docs
/// `rings/current/APP_STATE.md` §4, "What SQL may do": "a write refill per
/// person that counts change sets"): Ana's Board pastes 300 cards in one
/// write, one set, then eight loops write a card each at a time as fast as
/// they can until refused. Every write taken, the paste's one among them,
/// is within an hour's budget and the refill since; each loop is refused
/// 429 `limit`, its words naming the rate, with `Retry-After`. Plant,
/// watched failing: the refill counting nothing (no loop is refused).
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

/// **A phone's carried sets are counted as its writes are** (svrn-docs
/// `app-state-diligence/security-review-2026-11-23/`, L4): Bo's phone
/// carries one set to Ana's computer from eight loops at once, as fast as
/// they can, until refused. Every carry taken or held is within an hour's
/// sets and the refill since, and each loop is refused 429 `limit`, its
/// words naming the rate; a prepare after is still answered, its budget
/// its own. Plant, watched failing: `{carry}` passing no refill (no loop
/// is refused).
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

/// **A write that seals a set wakes the round** (the seat's decision,
/// 2026-11-22: a lid closed within the round's minute stranded a move, on
/// every platform): Ben's copy keeps Board, synced, and no round is asked
/// after Ana writes a card, but Ben's copy has it. Each computer's own
/// round comes once a day (`on_wire::relayed`'s `every`), so only a round
/// the write woke carries it inside the hang guard (common/timing.rs); how
/// soon is a reading. Plant, watched failing: the route's nudge taken out
/// (Ben's copy lacks the card).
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
    assert!(
        until(&[ana, ben], || schema.exists()).await,
        "Board reaches Ben’s folder"
    );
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
    let mut seen = Value::Null;
    while began.elapsed() < timing::HANG_GUARD {
        seen = sql(ben, &origin_b, read.clone()).await.1;
        if seen == card {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(
        seen, card,
        "Ana's card on Ben's copy inside the hang guard, by the round her write woke"
    );
    timing::timing("woken-round-carried", began.elapsed(), None);
    for node in &nodes {
        node.net().close().await;
    }
}

/// **Leaving a group closes its app databases and keeps their files,** as
/// leaving keeps the group's other files: held here, none of it live
/// (removal.rs `leave`). Ben's computer keeps Board's database from its
/// round, open with its WAL beside it. Ben leaves, and after his next round
/// the database is closed, its WAL folded in and gone as SQLite's last
/// connection closes, and its file is still on his disk. Plant, watched
/// failing: the round leaving a left group's databases open (Ben's WAL
/// still there).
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

/// **Every computer whose person said yes to an app keeps its database,
/// a page opened there or not** (svrn-docs `rings/current/APP_STATE.md`,
/// Decisions, 2026-11-22): the yes is the consent to its schema. Ana brings
/// Board without a schema; Ben says yes to it as it is. Ana adds its
/// `schema.sql`, which runs as everyone who never said yes, Ana and Cy, and
/// as Ben only after a yes to it. Ana writes a card, and a round later Cy's
/// computer has it, though Cy never opened Board, while Ben's holds no copy.
/// Ana's lid closes, and Ben says yes: his computer keeps a copy at once,
/// said syncing while no synced copy answers it (invariant 8), and Cy's
/// round brings it Ana's card. Plant, watched failing: the round opening no
/// database for a yes (Cy's first read is a fresh copy, syncing, no card).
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
    assert!(
        until(&all, || has("index.html")).await,
        "Board reaches every folder"
    );
    let said = on_home(ben, "/runs", &json!([group, "Board"])).await;
    assert!(said.status().is_success(), "{:?}", said.text().await);
    let schema = "CREATE TABLE cards (id TEXT NOT NULL PRIMARY KEY, title TEXT);\n";
    std::fs::write(folders[0].join("apps/Board/schema.sql"), schema).unwrap();
    assert!(
        until(&all, || has("schema.sql")).await,
        "its schema reaches every folder"
    );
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

/// **A phone reads and subscribes through any computer that keeps the
/// app, and a removed device's phone through none** (svrn-docs
/// `rings/current/APP_STATE.md` §4, "Phones" and "A removed device";
/// MAGNETS_BUILD §3, slice C): Board carried on Ana's computer reaches
/// Ben's, which keeps a copy of its own. Bo's phone, under its pass for
/// Ben's lend of Board, reads Ana's card through Ben's computer, and its
/// subscription there is pushed her next card once Ben's copy takes it.
/// Ana removes Bo's phone; once each computer's record holds that, its open
/// subscription ends as the database next changes, and neither computer
/// answers its read or a new subscription, each saying why. Plant, watched
/// failing: the stream reading none of its asker's standing (the removed
/// phone is pushed Ana's card written after the removal).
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
    assert!(
        until(&[ana, ben], || schema.exists()).await,
        "Board reaches Ben’s folder"
    );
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

/// The set Bo's phone's signer (`web/src/set.rs`, compiled here) makes for
/// `ops` in `group` as `prepared`, a prepare's answer, gave them back,
/// under a pass Bo's phone signed naming its open's approver, `signing(10)`,
/// which signs it at seq 1 of its store, the first place its signer picks
/// there, as `{carry}` holds it.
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

/// **A phone's write is prepared by a computer and carried back signed as
/// the phone's own** (svrn-docs `rings/current/APP_STATE.md` §4, "Phones"):
/// Bo's phone, under its pass for Board on Ana's computer, has a card
/// prepared there, signed by Ana's computer; its signer signs the set as
/// its own and it carries it, and Ana's copy takes it, the card shown; the
/// same bytes again are held. A write that changes nothing is prepared
/// and signed too, for the phone's signer to check. A set whose signature isn't its device's is
/// refused as not its device's, and
/// bytes that are no set are refused saying what a carry is; neither
/// reaches the copy. Bo's phone's write sent as a write is refused, as it
/// signs its own. Plant, watched failing: the route answering a carry as
/// no database here (404 for the forged set's 422).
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

/// **Every computer takes the widest version a member runs, an author's
/// draft among them** (svrn-docs `rings/current/APP_STATE.md` §4, "Every
/// computer takes the widest"; W5; the seat's decision 4 for slice E):
/// Board, carried on Ana's computer with one table, reaches Ben's, and Ana
/// writes a card. Ana adds a note to its schema.sql, her own change, which
/// runs for her at once. Her page's next ask makes her copy wider, her card
/// kept, its note NULL, and she writes a note. Ben's person runs the
/// version he had, yet his copy is made wider at his round by the version
/// Ana runs, and takes her note. Plant, watched failing: the round making
/// a copy wider by this computer's own person's version alone (Ben's copy
/// never has a note).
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
    assert!(
        until(&[ana, ben], || schema.exists()).await,
        "Board reaches Ben’s folder"
    );
    let origin_b = board_on(ben, &group).await;
    let milk = json!({ "write": [{ "insert": "cards", "row": { "id": "c1", "title": "milk" } }] });
    assert_eq!(sql(ana, &origin_a, milk).await.0, 200);

    let wider = "CREATE TABLE cards (id TEXT NOT NULL PRIMARY KEY, title TEXT, note TEXT);\n";
    std::fs::write(folder.join("apps/Board/schema.sql"), wider).unwrap();
    let read = json!({ "sql": "SELECT * FROM cards ORDER BY id" });
    let noted = json!([{ "id": "c1", "title": "milk", "note": null }]);
    let mut wide = false;
    let waited = std::time::Instant::now();
    while waited.elapsed() < timing::HANG_GUARD {
        if sql(ana, &origin_a, read.clone()).await.1["rows"] == noted {
            wide = true;
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    assert!(
        wide,
        "Ana's copy made wider, her card kept: {}",
        sql(ana, &origin_a, read.clone()).await.1
    );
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

/// The reads a person may make of an app's database at once, and the
/// subscriptions they keep open of it (`carried.rs` `READS_AN_HOUR`,
/// `SUBSCRIPTIONS_MOST`), said here apart so a change to either fails here.
const READS_AN_HOUR: usize = 3_600;
const SUBSCRIPTIONS_MOST: usize = 8;

/// **A person's subscriptions to an app and their reads of its database are
/// bounded** (svrn-docs `rings/current/APP_STATE.md` §4, "What SQL may do";
/// invariant 9's plants, "a page opening 500 subscriptions" and "a read
/// loop"): Ana's Board opens nine subscriptions. Her first ends as the ninth
/// opens, the oldest past the most, and her second is still pushed her
/// next card. Then eight loops read as fast as they can until refused:
/// every read taken, the subscriptions' among them, is within an hour's
/// reads and the refill since, and each loop is refused 429 `limit`, its
/// words naming the rate, with `Retry-After`. Plants, each watched failing:
/// the oldest subscription never ended (the first still open); no read
/// refill (a loop never refused).
#[tokio::test]
async fn a_person_s_subscriptions_and_reads_are_bounded() {
    // Each phase said with its time on stderr, past libtest's capture: on
    // Windows this test once ran past its suites step's 30 minutes, saying
    // nothing (run 46627990209), where Linux takes 2 s.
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
    // Each node's close said too: on Windows the test once held past its
    // suite's 10 minutes after "every loop refused" (run 46742608901), its
    // subscriptions' streams still open as the nodes close.
    said("judged; closing the nodes");
    for (i, node) in nodes.iter().enumerate() {
        node.net().close().await;
        said(&format!("node {i} closed"));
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

/// Not a check: Ana's computer in a process of its own, which the test
/// below starts and kills. Over `KILLED_DIR`, on a wire of its own, it
/// writes Board's cards one write after another as a page does, and says
/// `acked <n>` on stdout as write `n` is answered 200, before it sends the
/// next; for any other answer it says `refused <n>` and the answer, and
/// stops. Without `KILLED_DIR`, nothing.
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

/// **A write answered 200 is kept through `kill -9`, and reaches another
/// computer** (svrn-docs `rings/current/APP_STATE.md` §11, W2, "Nothing
/// acknowledged is lost"): Ana and Ben keep Board, synced. Then Ana's
/// computer runs in a process of its own ([`writing_until_killed`]),
/// writing cards one write after another as a page does, and is killed by
/// SIGKILL [`KILLS`] times, each at a point drawn from [`KILLED_SEED`]:
/// after 1 to 12 writes are answered, and up to 2 ms more, so the kill lands
/// anywhere in a write, its commit among them. Each time she starts again
/// over her data dir. Then, started here: every card of every write
/// answered 200 is in her copy, with its title; any other is of the one
/// write each run had in flight, whole or not there at all; she writes on.
/// At the next rounds Ben's copy holds exactly hers, and only sets travel,
/// so each write's set was kept with it. On a wire in each process, no
/// socket: a child process killed is not a seam (docs/CHECKS.md, "Seam
/// migration ledger"), so wherever a kill lands, the verdict is the same.
/// Plants, each watched failing: the route answering 200 before the write
/// commits (a card of an answered write missing); the set kept in a
/// transaction of its own after the write's commits (Ben's copy lacks a
/// card Ana's holds).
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
    assert!(
        until(&[&ana, &ben], || schema.exists()).await,
        "Board reaches Ben’s folder"
    );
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

/// **A member's version whose schema.sql runs an expression or makes rows
/// is refused on every computer, and each keeps working on the version it
/// holds** (svrn-docs `rings/current/APP_STATE.md` §4, "Its schema": one
/// decider, svrngs-db's, for every copy): Board, carried on Ana's computer,
/// reaches Ben's, and Ana writes a card. Ana changes Board's schema.sql, her
/// own change, which runs for her at once: first a version whose new table
/// has a DEFAULT that calls randomblob, then one that inserts a row. Each
/// time her page's read is refused `schema`, 422, in words naming
/// schema.sql; Ben's round refuses to make his copy wider by it, said at
/// debug, and his copy works on as it was: a card he writes is read back
/// with the columns it had, and reaches Ana's copy. Once she puts the
/// version back, her page reads every card, no row schema.sql made and no
/// column it added, as Ben's does. Plants, each watched failing: the node's
/// call site taking a member's version without asking svrngs-db
/// (`Folders::database` not calling `States::widen`: Ana's read answered
/// 200); svrngs-db's schema rule letting every function and insert through
/// (Ana's copy made wider by her version, her read answered 200).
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
    assert!(
        until(&[ana, ben], || schema.exists()).await,
        "Board reaches Ben’s folder"
    );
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
        let mut answer = (0, Value::Null);
        let waited = std::time::Instant::now();
        while waited.elapsed() < timing::HANG_GUARD {
            answer = sql(ana, &origin_a, read.clone()).await;
            if answer.0 != 200 {
                break;
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        let (status, refused) = answer;
        assert_eq!(
            (status, &refused["refused"]),
            (422, &json!("schema")),
            "version {n}: {refused}"
        );
        let words = refused["words"].as_str().unwrap();
        assert!(
            words.contains("schema.sql") && words.contains("To fix it"),
            "{words}"
        );

        // Ben judges a version only once his folder holds it, and the folder
        // syncs by rounds, so wait on those two events, the version arrived
        // and its own refusal said, not on a count of rounds or of lines.
        // Waited inside the hang guard (common/timing.rs).
        let wanted = ["randomblob", "Insert"][n];
        let theirs = at_ben.join("apps/Board/schema.sql");
        let deadline = tokio::time::Instant::now() + timing::HANG_GUARD;
        let mut judged = false;
        while !judged && tokio::time::Instant::now() < deadline {
            for node in [ana, ben] {
                round(node).await;
            }
            let held = std::fs::read_to_string(&theirs).is_ok_and(|t| t == *version);
            judged = held && refusals().iter().any(|r| r.contains(wanted));
        }
        assert!(
            judged,
            "version {n} ({wanted}) refused on Ben's computer once his folder held it, said at debug: {:?}",
            refusals()
        );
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
    let mut seen = Value::Null;
    let waited = std::time::Instant::now();
    while waited.elapsed() < timing::HANG_GUARD {
        for node in [ana, ben] {
            round(node).await;
        }
        seen = sql(ana, &origin_a, read.clone()).await.1;
        if seen["rows"] == every {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    assert_eq!(
        seen["rows"], every,
        "Ana's copy, her version back, every card and nothing schema.sql made: {seen}"
    );
    assert_eq!(sql(ben, &origin_b, read).await.1["rows"], every);
    for node in &nodes {
        node.net().close().await;
    }
}

/// **A value far past any bound is refused at write, and nothing of it
/// kept** (svrn-docs `rings/current/APP_STATE.md` §4, "What SQL may do";
/// W4): Board's page writes one card whose title is 8 MiB. It is refused,
/// named and in words, and Board holds no card. Today the route's own cap
/// on what it reads refuses it, `too-large`, before svrngs-db's parse would
/// (`Unfit::Long`); either holds. Plant, watched failing: the route reading
/// any body and the parse taking any value (the card kept, 200).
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

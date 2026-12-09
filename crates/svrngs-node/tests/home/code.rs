// SPDX-License-Identifier: AGPL-3.0-or-later
//! A lend's code on its lender's page (source/page.rs): a folder's list, the yes by the token of the list seen, what
//! waits since, and stop.

use serde_json::{json, Value};
use svrngs_node::lend::{self, LendName};
use svrngs_node::source::{disk, Yes};

use super::computers::found;
use super::on_wire::{start, Browser};
use super::{ask, Got};

/// One press on plotter's code, as the page sends it.
fn press(to: Value) -> String {
    json!({ "lend": "plotter", "to": to }).to_string()
}

/// Plant: a yes taken whatever list was seen (page.rs `pressed` without its token check): the yes after a file was
/// added keeps a list nobody saw.
#[cfg(unix)]
#[tokio::test]
async fn the_page_s_yes_shows_only_the_list_its_lender_saw() {
    let (dir, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let ana = start(1, dir.path()).await;
    let house = found("house", 33, &ana, &[]);
    let lends = lend::lends_dir(dir.path());
    std::fs::create_dir_all(&lends).unwrap();
    let body = json!({ "port": 9, "kind": "plotter", "groups": [house] });
    std::fs::write(
        lends.join("plotter.json"),
        svrngs_node::node::approving(&body),
    )
    .unwrap();
    std::fs::write(code.path().join("plotter.mjs"), "// plots\n").unwrap();
    std::fs::write(code.path().join(".env"), "TOKEN=1").unwrap();
    let (name, folder) = (
        LendName::parse("plotter").unwrap(),
        code.path().display().to_string(),
    );
    let browser = &Browser::of(&ana);
    let home = format!("svrngs.localhost:{}", ana.api_addr().port());
    let own =
        format!("Sec-Fetch-Site: same-origin\r\nSec-Fetch-Mode: cors\r\nOrigin: http://{home}\r\n");
    let post =
        async |to: Value| -> Got { ask(browser, "POST", &home, "/code", &own, &press(to)).await };
    let stands = async || {
        ask(browser, "GET", &home, "/code?lend=plotter", &own, "")
            .await
            .json()
    };

    assert_eq!(
        stands().await,
        json!({ "suggested": null }),
        "nothing answers on its port to suggest"
    );
    let looked = post(json!({ "look": folder })).await;
    assert_eq!(looked.status, 200, "{}", looked.body);
    let seen = looked.json();
    assert_eq!(seen["files"][0]["path"], "plotter.mjs", "{seen:#}");
    assert_eq!(
        seen["held"],
        json!([[".env", "named like a secrets file"]]),
        "{seen:#}"
    );
    std::fs::write(code.path().join("notes.txt"), "later").unwrap();
    let stale = post(json!({ "yes": { "folder": folder, "token": seen["token"] } })).await;
    assert_eq!(stale.status, 409, "{}", stale.body);
    assert!(
        stale
            .body
            .contains("The folder changed while you read the list. Here it is again."),
        "{}",
        stale.body
    );
    assert_eq!(
        stale.json()["list"]["files"].as_array().map(Vec::len),
        Some(2),
        "{}",
        stale.body
    );
    assert!(
        disk::kept(dir.path(), &name, true).is_none(),
        "a list nobody saw is never kept"
    );
    let token = stale.json()["list"]["token"].clone();
    let yes = post(json!({ "yes": { "folder": folder, "token": token } })).await;
    assert_eq!(yes.status, 204, "{}", yes.body);
    // The record the terminal keeps (disk.rs `said_yes`), for the lend's groups.
    let kept = disk::kept(dir.path(), &name, true).expect("a yes kept");
    let (root, id) = disk::root(code.path(), None).unwrap();
    let walked = disk::walk(code.path(), &root, None).unwrap();
    let folder_was = std::fs::canonicalize(code.path()).unwrap();
    assert_eq!(
        kept,
        Yes::of(folder_was, id, &walked, [house.clone()].into())
    );

    std::fs::write(code.path().join("new.txt"), "added").unwrap();
    lend::set_audience(dir.path(), &name, vec![house.clone(), "lab".into()]).unwrap();
    let shown = stands().await["shown"].clone();
    assert_eq!(shown["groups"], "house", "{shown:#}");
    assert_eq!(shown["waiting"], json!(["new.txt"]), "{shown:#}");
    assert_eq!(
        shown["files"].as_array().map(Vec::len),
        Some(2),
        "{shown:#}"
    );
    let groups = post(json!({ "groups": shown["tokens"][0] })).await;
    assert_eq!(
        groups.status, 409,
        "the files' token shows no group: {}",
        groups.body
    );
    for (to, token) in [
        ("files", &shown["tokens"][0]),
        ("groups", &shown["tokens"][1]),
    ] {
        let widened = post(json!({ to: token })).await;
        assert_eq!(widened.status, 204, "{to}: {}", widened.body);
    }
    let kept = disk::kept(dir.path(), &name, true).unwrap();
    assert!(
        kept.files.iter().any(|f| f.as_str() == "new.txt"),
        "{kept:?}"
    );
    assert!(kept.groups.contains("lab"), "{kept:?}");

    // Folders refused exactly as at the terminal: svrngs's own.
    let own_data = post(json!({ "look": dir.path() })).await;
    assert_eq!(own_data.status, 400, "{}", own_data.body);
    assert!(
        own_data
            .body
            .contains("is svrngs's own, and holds this computer's keys."),
        "{}",
        own_data.body
    );
    let stop = post(json!("stop")).await;
    assert_eq!(stop.status, 204, "{}", stop.body);
    assert!(disk::kept(dir.path(), &name, true).is_none());
    assert_eq!(
        lend::read(dir.path(), &name).unwrap().unwrap().terms.source,
        None
    );
    ana.net().close().await;
}

/// Plant: Not now kept with nothing dropped (page.rs `pressed`). A proposal is its lender's: on /lent, not in a
/// member's lends; Not now, unshare drop it.
#[cfg(unix)]
#[tokio::test]
async fn an_agent_s_proposal_is_its_lender_s_alone_and_not_now_drops_it() {
    use svrngs_node::source::Proposed;
    let (dir, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let ana = start(1, dir.path()).await;
    let house = found("house", 33, &ana, &[]);
    let lends = lend::lends_dir(dir.path());
    std::fs::create_dir_all(&lends).unwrap();
    let body = json!({ "port": 9, "kind": "plotter", "groups": [house] });
    std::fs::write(
        lends.join("plotter.json"),
        svrngs_node::node::approving(&body),
    )
    .unwrap();
    let name = LendName::parse("plotter").unwrap();
    let folder = code.path().join("plotter-code");
    let proposed = Proposed {
        folder: folder.clone(),
        at: 1,
    };
    disk::propose(dir.path(), &name, &proposed).unwrap();
    let browser = &Browser::of(&ana);
    let home = format!("svrngs.localhost:{}", ana.api_addr().port());
    let own =
        format!("Sec-Fetch-Site: same-origin\r\nSec-Fetch-Mode: cors\r\nOrigin: http://{home}\r\n");
    let lent = ask(browser, "GET", &home, "/lent", &own, "").await.json();
    assert_eq!(
        lent["proposed"]["plotter"],
        folder.display().to_string(),
        "{lent:#}"
    );
    let members = ask(
        browser,
        "GET",
        &home,
        &format!("/v1/lends?namespace={house}"),
        &own,
        "",
    )
    .await;
    assert_eq!(members.status, 200, "{}", members.body);
    assert!(
        members.body.contains(r#""name":"plotter""#),
        "{}",
        members.body
    );
    assert!(!members.body.contains("plotter-code"), "{}", members.body);
    let not_now = ask(
        browser,
        "POST",
        &home,
        "/code",
        &own,
        &press(json!("not-now")),
    )
    .await;
    assert_eq!(not_now.status, 204, "{}", not_now.body);
    assert_eq!(disk::proposed(dir.path(), &name), None);
    disk::propose(dir.path(), &name, &proposed).unwrap();
    assert!(lend::withdraw(dir.path(), &name).unwrap());
    assert_eq!(
        disk::proposed(dir.path(), &name),
        None,
        "unsharing drops it"
    );
    ana.net().close().await;
}

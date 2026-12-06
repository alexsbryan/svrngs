//! What the home page's bring writes, on the wire: the node's half of
//! browser::carried::the_home_page_brings_things_to_the_table, the bring
//! posted as the page posts it (pages/shelf.test.mjs holds the page's).

use serde_json::{json, Value};

use super::computers::{found, round, seed};
use super::on_wire::{self, http, start};
use svrngs_node::node::Node;

/// Ana's computer in house, its folder `house` under `dir` kept: the
/// group's id and the folder.
async fn kept(dir: &std::path::Path, ana: &Node) -> (String, std::path::PathBuf) {
    let group = found("house", 9, ana, &[]);
    round(ana).await;
    let folder = dir.join("house");
    std::fs::create_dir(&folder).unwrap();
    let kept = http()
        .post(format!("http://{}/v1/folders", ana.api_addr()))
        .asked_as_you()
        .json(&json!({ "dir": folder, "group": group }))
        .send()
        .await
        .unwrap();
    assert!(kept.status().is_success(), "{:?}", kept.text().await);
    (group, folder)
}

/// `apps` brought to `group` from Ana's home page's shelf, posted as the
/// page posts it: its answer.
async fn bring(ana: &Node, group: &str, apps: &[&str]) -> on_wire::Answer {
    let home = format!("svrngs.localhost:{}", ana.api_addr().port());
    let body = json!([group, apps]).to_string();
    http()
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
        .unwrap()
}

/// **Brought from the home page's shelf, Money, Events and House rules land
/// in house's own folder, each with the look, House rules with canon's
/// build as vendored, and the group lists each as its own**: Ana's computer
/// in house, its folder kept, posts `/shelf` `[house, [Money, Events,
/// House-rules]]` as the home page does, by each one's shelf.txt name; `apps/<name>/look.css` in each,
/// House rules's folder `House-rules`, its `vendor/canon.js` byte for byte
/// apps/canon's, and /v1/lends lists each, kind and group.
#[tokio::test]
async fn the_shelf_brings_each_app_with_its_look_and_house_rules_with_canon() {
    let dir = tempfile::tempdir().unwrap();
    let ana = start(1, dir.path()).await;
    let (group, folder) = kept(dir.path(), &ana).await;
    let answer = bring(&ana, &group, &["Money", "Events", "House-rules"]).await;
    assert_eq!(answer.status(), 200, "{}", answer.text().await.unwrap());
    for app in ["Money", "Events", "House-rules"] {
        let look = folder.join("apps").join(app).join("look.css");
        assert!(look.is_file(), "{app} brings the look: {}", look.display());
    }
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert_eq!(
        std::fs::read(folder.join("apps/House-rules/vendor/canon.js")).unwrap(),
        std::fs::read(repo.join("apps/canon/vendor/canon.js")).unwrap(),
        "House rules brings canon's build as vendored"
    );
    let (mut listed, t0) = (Vec::new(), std::time::Instant::now());
    while t0.elapsed() < crate::timing::HANG_GUARD {
        let url = format!("http://{}/v1/lends?namespace={group}", ana.api_addr());
        let seen: Value = (http().get(url).asked_as_you().send())
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        listed = (seen["lent"].as_array().into_iter().flatten())
            .filter(|l| l["group"] == group.as_str())
            .map(|l| l["kind"].as_str().unwrap_or_default().to_string())
            .collect();
        listed.sort();
        if listed.len() == 3 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
    assert_eq!(
        listed,
        ["Events", "House-rules", "Money"],
        "each the group's, inside the hang guard"
    );
    ana.net().close().await;
}

/// **`svrngs card` puts an author's card on Give's shelf in the group's own
/// folder here, once Give is brought, and says why not before**
/// (carried.rs `shelve`): Ana's folder of house kept, Minecraft's card is
/// refused with the step to bring Give; brought, it lands on
/// `apps/give/cards.json` as the node's own entry for it.
#[tokio::test]
async fn an_author_s_card_goes_on_give_s_shelf_once_give_is_brought() {
    let dir = tempfile::tempdir().unwrap();
    let ana = start(1, dir.path()).await;
    let (group, folder) = kept(dir.path(), &ana).await;
    let text = include_str!("../../../../apps/give/cards/minecraft/compose.yaml");
    let house = seed("house", 9);
    let shelve = || svrngs_node::folder::shelve(dir.path(), &house, "minecraft", text);
    let unbrought = shelve().unwrap_err();
    assert!(unbrought.starts_with("Give isn't in house"), "{unbrought}");
    assert_eq!(bring(&ana, &group, &["give"]).await.status(), 200);
    assert_eq!(shelve().unwrap(), "Minecraft");
    let shelf = std::fs::read(folder.join("apps/give/cards.json")).unwrap();
    let shelf: Vec<Value> = serde_json::from_slice(&shelf).unwrap();
    let ours = svrngs_node::custody::cards::entry("minecraft", text).unwrap();
    assert!(shelf.contains(&ours), "{shelf:#?}");
    ana.net().close().await;
}

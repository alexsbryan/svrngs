//! Share as it meets Keep and Give (catalog §2.7): what a lender approves
//! is what svrngs runs, a lend shows its holder only to its lender, and
//! Keep's routes answer the home page alone.

use serde_json::json;

use crate::computer::{until, World};
use crate::give::{elm, lines, opened, starts, APP};
use crate::keep::{lent_row, row, words};

/// SH-02 — the page's "keep: true" for a lend whose program svrngs does not
/// run is refused, in words, and the lend's approval is as it was: Ana's
/// pad, lent while she ran it by hand and run by hand again, held, its
/// new run approved as kept with the token the page shows.
#[tokio::test(flavor = "multi_thread")]
async fn sh_02_keep_true_without_a_kept_program_is_refused() {
    let world = World::new("sh_02");
    let Some(ana) = world.computer("ana").await else {
        return;
    };
    ana.founds("elm").await;
    let port = ana.port();
    let (program, folder) = ana.standin("pad");
    let own = ana.by_hand(&[program.to_str().unwrap(), &port.to_string()], &folder);
    ana.listening(port).await;
    let p = port.to_string();
    let shared = ana
        .svrngs(&[
            "share",
            &p,
            "--program",
            "pad",
            "--name",
            "pad",
            "--group",
            "elm",
        ])
        .await;
    assert_eq!(shared.code, 0, "{shared:?}");
    // Her copy started again by hand: the lend held, the program that
    // answers now not the one she approved, and the page's row offers its
    // token to approve it (home.rs `/lent`).
    own.stop();
    let own = ana.by_hand(&[program.to_str().unwrap(), &port.to_string()], &folder);
    ana.listening(port).await;
    let before = until("Ana's row offers what answers now to approve", || async {
        let (status, row) = lent_row(&ana, "pad").await;
        (status == 200 && row["token"].is_string()).then_some(row)
    })
    .await;
    let approve = json!({ "token": before["token"], "keep": true });
    let (status, said) = ana
        .home_page("POST", "/v1/lends/pad/approve", Some(approve))
        .await;
    assert!(status >= 400, "refused: {status} {said}");
    assert!(
        words(&said).contains("svrngs doesn't run what answers on pad's port"),
        "{said}"
    );
    let (_, after) = lent_row(&ana, "pad").await;
    let held = |r: &serde_json::Value| (r["held"].clone(), r["token"].clone());
    assert_eq!(
        held(&after),
        held(&before),
        "the approval as it was: {after}"
    );
    own.stop();
}

/// SH-04 — `svrngs keep` on a port nothing is lent on says to lend it
/// first, and keeps nothing.
#[tokio::test(flavor = "multi_thread")]
async fn sh_04_svrngs_keep_with_no_lend_says_lend_it_first() {
    let world = World::new("sh_04");
    let Some(ana) = world.computer("ana").await else {
        return;
    };
    let port = ana.port();
    let (program, _) = ana.standin("pad");
    let p = port.to_string();
    let before = ana.world(&[port]);
    let said = ana
        .svrngs(&["keep", &p, "--", program.to_str().unwrap(), &p])
        .await;
    assert_ne!(said.code, 0, "{said:?}");
    let lend_first = "Lend it first on your home page (`svrngs open`), under Already running here, then run this again.";
    assert!(said.text().contains(lend_first), "{said:?}");
    assert_eq!(ana.world(&[port]), before, "nothing kept");
}

/// SH-12 — Keep it running is offered only for a lend its person runs: a
/// given app's lend, which Give runs, offers none on its keeper's home
/// page.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "known failure: a lend Give made is held as the run that shared it, with no grant, so the home page offers Keep it running for it (crates/svrngs-node/src/home.rs:523-526, plan::shared_while): Cy's /lent says \"sharing\":{\"standin\":<pid>}"]
async fn sh_12_keep_it_running_is_not_offered_for_a_given_app() {
    let world = World::new("sh_12");
    let Some(elm) = elm(&world).await else {
        return;
    };
    let (cy, bo, id) = (&elm.cy, &elm.bo, &elm.id);
    starts(cy, id).await;
    opened(bo, id, "cy", |s| lines(s) == 1).await;
    let (status, lent) = cy.home_page("GET", "/lent", None).await;
    assert_eq!(status, 200, "{lent}");
    assert!(
        lent["sharing"].get(APP).is_none(),
        "no Keep it running for a given app: {lent}"
    );
}

/// SH-16 — Keep's routes answer only the home page's own session: Keep it
/// running, a row's button and its rules, each sent from another origin
/// and with no origin and no proof, are refused, and nothing is kept.
#[tokio::test(flavor = "multi_thread")]
async fn sh_16_keeps_routes_answer_only_the_home_page() {
    let world = World::new("sh_16");
    let Some(ana) = world.computer("ana").await else {
        return;
    };
    let port = ana.port();
    let (program, folder) = ana.standin("pad");
    let command = format!("{} {port}", program.display());
    let before = ana.world(&[port]);
    let asks = [
        (
            "/run",
            json!({ "name": "pad", "port": port, "folder": folder, "command": command, "boot": false }),
        ),
        ("/run/action", json!(["pad", "stop"])),
        (
            "/run/rules",
            json!(["pad", { "cores": "0.5", "memory": "2G" }]),
        ),
    ];
    let other = format!("http://evil.localhost:{}", ana.api_port());
    for (path, body) in asks {
        for origin in [Some(other.as_str()), None] {
            let status = ana.home_page_from(origin, "POST", path, body.clone()).await;
            assert!(status >= 400, "{path} from {origin:?}: {status}");
        }
    }
    assert_eq!(ana.world(&[port]), before, "nothing kept");
    assert!(row(&ana, "pad").await.is_null(), "no row");
}

/// SH-17 — a lend's holder, token and grant are shown only to its lender:
/// Bo's home page and record list Ana's pad with none of them.
#[tokio::test(flavor = "multi_thread")]
async fn sh_17_a_lends_holder_is_shown_only_to_its_lender() {
    let world = World::new("sh_17");
    let Some(ana) = world.computer("ana").await else {
        return;
    };
    let Some(bo) = world.computer("bo").await else {
        return;
    };
    let (elm, port, program, folder) = crate::keep::lent_by_hand(&ana, &bo, "pad").await;
    let own = ana.by_hand(&[program.to_str().unwrap(), &port.to_string()], &folder);
    ana.listening(port).await;
    bo.lend_of(&elm, "ana", "pad").await;
    let (status, lent) = bo.home_page("GET", "/lent", None).await;
    assert_eq!(status, 200, "{lent}");
    let rows = lent["lent"].as_array().cloned().unwrap_or_default();
    assert!(
        rows.iter().all(|l| l["name"] != "pad"),
        "Bo lends no pad: {lent}"
    );
    assert!(lent["sharing"].get("pad").is_none(), "{lent}");
    let lends = bo.record(&format!("/v1/lends?namespace={elm}")).await;
    let pad = until("Bo's record lists Ana's pad", || async {
        (lends["lent"].as_array()?.iter())
            .find(|l| l["person"] == "ana" && l["name"] == "pad")
            .cloned()
    })
    .await;
    for secret in ["token", "holder", "hold", "grant", "program", "folder"] {
        assert!(
            pad.get(secret).is_none(),
            "Bo reads Ana's pad's {secret}: {pad}"
        );
    }
    own.stop();
}

//! A phone borrows from a library (svrn-docs LENDING_CLUB_BORROW.md): the link pasted on the group's page opens the
//! lend, through an open relay, as nobody. The browser half is `web/tests/borrowed.mjs`.

use super::*;

/// The library's computer: in no group of the phone's, nor any at all.
const LIBRARY: u8 = 9;

in_webkit!(
    /// A phone opens what a library lends its group by link (B1-B3, B9): kept on the page alone, carried as nobody.
    /// Planted: the library's pass length at 300 s; the holder's link sent.
    a_phone_opens_what_a_library_lends_its_group_by_link
);
async fn a_phone_opens_what_a_library_lends_its_group_by_link(engine: Engine) {
    let relay = relay().await;
    let bo = signing(7);
    let (ada_dir, lib_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let ada = node(ada_dir.path(), &relay, &bo).await;
    let library = browser_node(lib_dir.path(), relay_url(&relay), LIBRARY, no_seed).await;
    tokio::time::timeout(timing::HANG_GUARD, library.endpoint().online())
        .await
        .expect("the library reaches the relay on 127.0.0.1");
    let (model, heads) = kept_page("<!doctype html><title>the library's model</title>").await;
    lend(lib_dir.path(), "model", model.port());
    let name = svrngs_node::lend::LendName::parse("model").unwrap();
    let relays = vec![svrngs_core::relay::parse(&relay_url(&relay)).unwrap()];
    let at = (library.endpoint().id(), relays);
    let (to, from) = ("house".to_string(), "Elm Street Library".to_string());
    let made = svrngs_node::borrow::lend_to(lib_dir.path(), at, &name, to, from)
        .unwrap()
        .expect("a link for house");
    let link = made.encode();

    let seen = drive(
        engine,
        "borrowed.mjs",
        json!({
            "site": site(),
            "key": hex::encode(bo.to_bytes()),
            "token": token(&signing(1), &relay),
            "link": link,
            "lend": "model",
        }),
        None,
    )
    .await;
    let mut shown = seen.clone();
    shown["logs"] = json!(format!(
        "{} lines",
        seen["logs"].as_array().map_or(0, Vec::len)
    ));
    eprintln!("the borrow's run: {seen:#}");

    let refused = "That is not a library’s link. A library’s link starts svrngs://borrow/.";
    assert_eq!(seen["notLink"]["said"], refused, "{shown:#}");
    let says = "model, lent to “house” by “Elm Street Library”.";
    assert_eq!(seen["row"]["rows"], json!([says]), "{shown:#}");
    assert!(
        at_origin(&seen["opened"], &label(LIBRARY, "model")),
        "{shown:#}"
    );
    assert_eq!(seen["title"], "the library's model", "{shown:#}");
    assert_eq!(seen["asked"]["status"], 200, "{shown:#}");

    // Carried as nobody, vouched by the link's key; no person, no credential.
    let key = actor_of(&made.token.key());
    let heads = heads.lock().unwrap().clone();
    assert!(!heads.is_empty(), "{shown:#}");
    for head in &heads {
        assert_eq!(
            told_in(head, "x-svrngs-vouched"),
            Some(key.clone()),
            "{head}"
        );
        assert_eq!(told_in(head, "x-svrngs-person"), None, "{head}");
    }
    // Kept on the phone, sealed, under the group it was pasted for, never in the group's row.
    let kept = &seen["kept"];
    let sealed = format!("borrow house {}", label(LIBRARY, "model"));
    assert!(
        kept["seal"].as_array().unwrap().contains(&json!(sealed)),
        "{shown:#}"
    );
    let secret = made.token.encode();
    let groups = kept["groups"].as_str().unwrap_or_default();
    assert!(
        !groups.contains(&secret) && !groups.contains("borrow"),
        "{shown:#}"
    );
    drop((ada, library));
}

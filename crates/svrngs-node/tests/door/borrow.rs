// SPDX-License-Identifier: AGPL-3.0-or-later
//! A borrow link (svrn-docs rings/current/LENDING_CLUB_BORROW.md, B9): the
//! library makes a link for one group and one lend
//! (`svrngs_node::borrow::lend_to`), and a pass its key signs opens that
//! lend and nothing else the library lends. A lends `model` and `shelf`,
//! each to no group; Nora stands in no group held here.

use super::{actor_of, ask, origins, unix_now, World};
use svrngs_core::alpn::Alpn;
use svrngs_core::pass::{Label, Pass};
use svrngs_node::borrow::{lend_to, Borrow};
use svrngs_node::lend::{self, LendName};

const NORA: u8 = 20;

/// `by`'s pass to Nora for `label` alone, for a minute.
fn pass_for(by: &ed25519_dalek::SigningKey, label: &Label) -> String {
    let nora = actor_of(&super::signing(NORA));
    let pass = Pass::sign(by, &nora, (label.clone(), Vec::new()), unix_now() + 60);
    format!("x-svrngs-pass: {}\r\n", pass.encode())
}

/// **A link opens the one lend it was made for (B9).** Film Club's link
/// for `model` lists its key on `model` alone, in Film Club's name: its
/// pass opens `model` to Nora, and its pass for `shelf` is refused there,
/// the service never asked. The link reads back to its label and both
/// names, and no trace of the making carries the link or its secret.
/// Planted, watched failing: the key listed on `shelf` as well.
#[tokio::test]
async fn link_opens_the_one_lend_it_was_made_for() {
    let (heard, _heard) = super::common::heard("borrow=debug,lend=debug,door=debug");
    let world = World::new(|_| {}).await;
    let (origin, heads) = origins::head_origin().await;
    for name in ["model", "shelf"] {
        let body = serde_json::json!({ "port": origin.port(), "kind": "k", "groups": [] });
        world.lend(name, body);
    }
    let (dir, model) = (world.dir.path(), LendName::parse("model").unwrap());
    let at = (world.a.net().id(), Vec::new());
    let (film, library) = ("Film Club".to_string(), "Elm Street Library".to_string());
    let made = lend_to(dir, at, &model, film, library).unwrap().unwrap();

    let link = made.encode();
    let read = Borrow::parse(&link).expect("the link reads back");
    assert_eq!(
        (read.lend.as_str(), read.from.as_str()),
        ("model", "Elm Street Library")
    );
    assert_eq!(read.to, "Film Club");
    assert_eq!(read.token, made.token);
    let key = made.token.key();
    let keys = |name: &str| {
        let lent = lend::read(dir, &LendName::parse(name).unwrap())
            .unwrap()
            .unwrap();
        lent.terms
            .keys
            .into_iter()
            .map(|k| (k.key.to_string(), k.name))
            .collect::<Vec<_>>()
    };
    assert_eq!(keys("model"), [(actor_of(&key), "Film Club".to_string())]);
    assert_eq!(keys("shelf"), [], "listed on another lend");

    let nora = world.as_key(NORA, Alpn::Lend).await;
    let opened = async |name: &str| {
        let label = world.label(name);
        let pass = pass_for(&key, &label);
        ask(nora, "GET", &format!("/lend/{label}/"), &pass).await
    };
    let model = opened("model").await;
    assert_eq!(model.status, 200, "{}", model.text);
    let shelf = opened("shelf").await;
    assert_eq!(
        shelf.status, 403,
        "the link opened another lend: {}",
        shelf.text
    );
    assert_eq!(
        heads.lock().unwrap().len(),
        1,
        "the service was asked for shelf"
    );

    let traced = String::from_utf8_lossy(&heard.0.lock().unwrap()).into_owned();
    let secret: String = made
        .token
        .secret
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    for kept in [
        link.as_str(),
        &made.token.encode(),
        &secret,
        &hex::encode(key.to_bytes()),
    ] {
        assert!(
            !traced.contains(kept),
            "a trace carries the link or its secret: {kept}"
        );
    }
}

// SPDX-License-Identifier: AGPL-3.0-or-later
use std::path::Path;

use serde_json::{json, Value};

use super::{card, entry, Missing};
use crate::keep::Card;

const TEXT: &str = include_str!("../../../../../apps/give/cards/minecraft/compose.yaml");

fn shelf(entries: &[(&str, &str, &str)]) -> Vec<u8> {
    let all: Vec<_> = (entries.iter())
        .map(|(kind, version, text)| json!({ "kind": kind, "version": version, "text": text }))
        .collect();
    serde_json::to_vec(&all).unwrap()
}

fn version() -> String {
    Card::parse(TEXT).unwrap().version
}

#[test]
fn a_card_on_the_shelf_its_person_runs_is_kept_by() {
    let v = version();
    let runs = shelf(&[("minecraft", &v, TEXT)]);
    let got = card(Some(&runs), Some(&runs), "minecraft", &v).unwrap();
    assert_eq!(got.version, v);
}

#[test]
fn a_card_only_on_the_shelf_now_waits_for_its_persons_yes() {
    let v = version();
    let now = shelf(&[("minecraft", &v, TEXT)]);
    let runs = shelf(&[("minecraft", "older", "x")]);
    assert_eq!(
        card(Some(&runs), Some(&now), "minecraft", &v),
        Err(Missing::Unsaid)
    );
    assert_eq!(
        card(None, Some(&now), "minecraft", &v),
        Err(Missing::Unsaid)
    );
}

#[test]
fn a_version_on_neither_shelf_is_another_version_than_the_one_here() {
    let v = version();
    let runs = shelf(&[("minecraft", &v, TEXT)]);
    let other = card(Some(&runs), Some(&runs), "minecraft", "another");
    assert_eq!(other, Err(Missing::Other { here: Some(v) }));
    let none = card(None, None, "minecraft", "another");
    assert_eq!(none, Err(Missing::Other { here: None }));
}

#[test]
fn an_entry_whose_text_is_not_its_version_is_refused() {
    let runs = shelf(&[("minecraft", "claimed", TEXT)]);
    let got = card(Some(&runs), None, "minecraft", "claimed");
    assert!(matches!(got, Err(Missing::Unread(why)) if why.contains("not the claimed")));
}

/// Give's own cards as the shelf brings them (apps/give/page/cards.json,
/// crates/svrngs-node/src/shelf.txt): each entry as [`entry`] makes it from
/// its card's compose file under apps/give/cards/, every card there and
/// only those, so the page a group is brought and the card a computer
/// keeps an app by never part.
#[test]
fn the_shelf_brings_gives_own_cards_as_their_files_are() {
    let give = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/give");
    let mut kinds: Vec<_> = std::fs::read_dir(give.join("cards"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    kinds.sort();
    let text =
        |kind: &str| std::fs::read_to_string(give.join("cards").join(kind).join("compose.yaml"));
    let want: Vec<Value> = (kinds.iter())
        .map(|kind| entry(kind, &text(kind).unwrap()).unwrap())
        .collect();
    let at = give.join("page/cards.json");
    let has: Value =
        serde_json::from_str(&std::fs::read_to_string(&at).unwrap_or_default()).unwrap_or_default();
    if has == Value::from(want.clone()) {
        return;
    }
    if std::env::var_os("GIVE_CARDS_WRITE").is_some() {
        let text = serde_json::to_string_pretty(&want).unwrap() + "\n";
        return std::fs::write(&at, text).unwrap();
    }
    panic!(
        "apps/give/page/cards.json is not Give's cards as their compose files are: \
         GIVE_CARDS_WRITE=1 cargo test -p svrngs-node --lib custody::cards writes it"
    );
}

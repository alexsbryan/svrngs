// SPDX-License-Identifier: AGPL-3.0-or-later
use std::path::Path;

use serde_json::{json, Value};

use super::{card, entry, shelved, Missing};
use crate::keep::Card;

const TEXT: &str = include_str!("../../../../../apps/give/cards/minecraft/compose.yaml");

fn shelf(entries: &[(&str, &str, &str)]) -> Vec<u8> {
    let all: Vec<_> = (entries.iter())
        .map(|(kind, version, text)| json!({ "kind": kind, "version": version, "text": text }))
        .collect();
    serde_json::to_vec(&all).unwrap()
}

/// An author's card replaces its kind's shelf entry, others kept; bad cards, names and shelves refused in words. Plant:
/// without `retain`, the old stayed.
#[test]
fn an_author_s_card_takes_its_kind_s_place_on_the_shelf() {
    let had = shelf(&[("minecraft", "0", "old"), ("factorio", "1", "kept")]);
    let (title, now) = shelved(&had, "minecraft", TEXT).unwrap();
    let now: Vec<Value> = serde_json::from_slice(&now).unwrap();
    assert_eq!(Some(title.as_str()), now[1]["title"].as_str());
    assert_eq!(now[0]["text"], "kept");
    assert_eq!(now[1], entry("minecraft", TEXT).unwrap());
    assert_eq!(now.len(), 2, "{now:#?}");
    let no_card = shelved(&had, "minecraft", "services: {}").unwrap_err();
    assert!(
        no_card.starts_with("its compose.yaml isn't a card svrngs can keep: "),
        "{no_card}"
    );
    let named = shelved(&had, "Mine Craft", TEXT).unwrap_err();
    assert!(named.contains("`Mine Craft` can't name an app"), "{named}");
    let unread = shelved(b"{}", "minecraft", TEXT).unwrap_err();
    assert!(
        unread.starts_with("Give's shelf in the group's folder isn't a list of cards"),
        "{unread}"
    );
}

fn version() -> String {
    Card::parse(TEXT).unwrap().version
}

#[test]
fn a_card_on_the_shelf_its_person_runs_is_kept_by() {
    let v = version();
    let runs = shelf(&[("minecraft", &v, TEXT)]);
    let got = card(Some(&runs), Some(&runs), "minecraft", &v, &[]).unwrap();
    assert_eq!(got.version, v);
}

#[test]
fn a_card_only_on_the_shelf_now_waits_for_its_persons_yes() {
    let v = version();
    let now = shelf(&[("minecraft", &v, TEXT)]);
    let runs = shelf(&[("minecraft", "older", "x")]);
    assert_eq!(
        card(Some(&runs), Some(&now), "minecraft", &v, &[]),
        Err(Missing::Unsaid)
    );
    assert_eq!(
        card(None, Some(&now), "minecraft", &v, &[]),
        Err(Missing::Unsaid)
    );
}

#[test]
fn a_version_on_neither_shelf_is_another_version_than_the_one_here() {
    let v = version();
    let runs = shelf(&[("minecraft", &v, TEXT)]);
    let other = card(Some(&runs), Some(&runs), "minecraft", "another", &[]);
    assert_eq!(other, Err(Missing::Other { here: Some(v) }));
    let none = card(None, None, "minecraft", "another", &[]);
    assert_eq!(none, Err(Missing::Other { here: None }));
}

#[test]
fn an_entry_whose_text_is_not_its_version_is_refused() {
    let runs = shelf(&[("minecraft", "claimed", TEXT)]);
    let got = card(Some(&runs), None, "minecraft", "claimed", &[]);
    assert!(matches!(got, Err(Missing::Unread(why)) if why.contains("not the claimed")));
}

/// A shelf of 1.18.0's holds versions alone: a card is read by a text held here of its version, never another's.
#[test]
fn an_entry_with_no_text_is_read_by_a_text_held_here_of_its_version() {
    let v = version();
    let runs = shelf(&[("minecraft", &v, TEXT)]);
    let mut entries: Value = serde_json::from_slice(&runs).unwrap();
    entries[0].as_object_mut().unwrap().remove("text");
    let runs = serde_json::to_vec(&entries).unwrap();
    let other = TEXT.replace("Minecraft", "Mine craft");
    let known = [other, TEXT.to_string()];
    let got = card(Some(&runs), Some(&runs), "minecraft", &v, &known);
    assert_eq!(got.map(|c| c.version), Ok(v.clone()));
    let unread = card(Some(&runs), Some(&runs), "minecraft", &v, &known[..1]);
    assert_eq!(unread, Err(Missing::Unread("it holds no text".into())));
}

/// Give's shelf (apps/give/page/cards.json) is exactly [`entry`] of each compose file under apps/give/cards/, so page
/// and kept card never part.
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

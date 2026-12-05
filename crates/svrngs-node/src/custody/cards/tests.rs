// SPDX-License-Identifier: AGPL-3.0-or-later
use serde_json::json;

use super::{card, Missing};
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

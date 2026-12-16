// SPDX-License-Identifier: AGPL-3.0-or-later
//! `governed` in a lend's head: read whole or refused, refused by older svrngs, kept through changes (APP_CONTRACT
//! fixtures).
use crate::lend::{self, LendError, LendName, Terms};

/// What an svrngs of 1.22.0 wrote for a page's lend: the head, then its terms.
const LEGACY: &str = r#"{
  "port": 4410,
  "kind": "catalogue",
  "groups": [
    "home"
  ],
  "refused": []
}"#;

fn governed(max: i64) -> serde_json::Value {
    serde_json::json!({ "v": 1, "ops": [{ "verb": "feature",
        "key": { "name": "days", "unit": "days", "min": 1, "max": max, "step": 1, "may_lower": false } }] })
}

fn with(governed: serde_json::Value) -> String {
    let mut file: serde_json::Value = serde_json::from_str(LEGACY).unwrap();
    file["governed"] = governed;
    file.to_string()
}

/// `text` kept as lend `films` in a fresh folder, and read as the door reads it.
fn read(text: &str) -> (tempfile::TempDir, Result<Option<lend::Lend>, LendError>) {
    let dir = tempfile::tempdir().unwrap();
    let lends = lend::lends_dir(dir.path());
    std::fs::create_dir_all(&lends).unwrap();
    std::fs::write(lends.join("films.json"), text).unwrap();
    let read = lend::read(dir.path(), &LendName::parse("films").unwrap());
    (dir, read)
}

/// The reader of 1.22.0, as lend.rs `parse` was: its head's keys taken, the rest read as strict terms.
fn old_reader(text: &str) -> Result<Terms, serde_json::Error> {
    let mut file: serde_json::Map<String, serde_json::Value> = serde_json::from_str(text)?;
    for k in [
        "port", "raw", "kind", "device", "owner", "sandbox", "command",
    ] {
        file.remove(k);
    }
    serde_json::from_value(file.into())
}

/// Legacy bytes read as before by this reader and the old; the old refuses a governed file. Planted: `governed` left
/// to the terms.
#[test]
fn legacy_bytes_stay_readable_and_an_old_reader_refuses_governed() {
    let (_d, legacy) = read(LEGACY);
    assert_eq!(legacy.unwrap().unwrap().terms.governed, None);
    assert!(old_reader(LEGACY).is_ok());
    let text = with(governed(3));
    let error = old_reader(&text).unwrap_err().to_string();
    assert!(error.contains("unknown field `governed`"), "{error}");
    let (_d, read) = read(&text);
    let op = read.unwrap().unwrap().terms.governed.unwrap();
    assert_eq!(op.op("feature").unwrap().key.as_ref().unwrap().max, 3);
}

/// Every value that isn't a whole v1 declaration refuses the lend, never reads as ungoverned. Planted: `null` read as
/// absent by a plain `Option`.
#[test]
fn an_unsupported_null_empty_or_malformed_governed_never_falls_back() {
    let op = |key: serde_json::Value| serde_json::json!({ "v": 1, "ops": [{ "verb": "feature", "key": key }] });
    let key = governed(3)["ops"][0]["key"].clone();
    let mut bad = vec![
        serde_json::json!(null),
        serde_json::json!({}),
        serde_json::json!([]),
        serde_json::json!({ "v": 2, "ops": governed(3)["ops"] }),
        serde_json::json!({ "v": 1, "ops": [] }),
        serde_json::json!({ "v": 1, "ops": [{ "verb": "Feature" }] }),
        serde_json::json!({ "v": 1, "ops": [{ "verb": "feature" }, { "verb": "feature" }] }),
        serde_json::json!({ "v": 1, "ops": [{ "verb": "feature", "alias": "x" }] }),
        op(serde_json::json!(null)),
        op(serde_json::json!({ "name": "days", "unit": "days", "min": 1, "max": 3, "step": 1 })),
        op(serde_json::json!({ "name": "days", "unit": "days", "min": 4, "max": 3, "step": 1, "may_lower": false })),
        op(serde_json::json!({ "name": "days", "unit": "days", "min": 1, "max": 3, "step": 0, "may_lower": false })),
    ]
    .into_iter()
    .map(with)
    .collect::<Vec<_>>();
    // A key written twice, which a map read first would keep the last of.
    bad.push(with(governed(3)).replacen("\"governed\"", "\"governed\":null,\"governed\"", 1));
    bad.push(with(op(key)).replacen("\"max\":3", "\"max\":30,\"max\":3", 1));
    for text in bad {
        let (_d, read) = read(&text);
        assert!(
            matches!(read, Err(LendError::Malformed { .. })),
            "{text}: {read:?}"
        );
    }
}

/// No edit, publication or re-lend strips `governed` unseen; a raw port can't govern. Planted: `changed` not keeping it.
#[test]
fn an_edit_or_a_publication_keeps_governed_and_a_raw_port_refuses_it() {
    let (dir, read) = read(&with(governed(3)));
    let name = LendName::parse("films").unwrap();
    let was = read.unwrap().unwrap().terms.governed;
    assert!(lend::mutate(dir.path(), &name, |l| l.terms.limit =
        std::num::NonZeroU16::new(2))
    .unwrap());
    let mut again = lend::read(dir.path(), &name).unwrap().unwrap();
    assert_eq!(again.terms.governed, was, "kept through an edit");
    again.terms.governed = None;
    let rev = lend::revision(dir.path(), &name).unwrap();
    lend::publish(dir.path(), again, rev, (lend::Credentials::Keep, true)).unwrap();
    let kept = lend::read(dir.path(), &name).unwrap().unwrap();
    assert_eq!(
        kept.terms.governed, was,
        "kept through a publication that didn't know it"
    );
    let raw = with(governed(3)).replacen("\"port\":4410", "\"port\":4410,\"raw\":\"udp\"", 1);
    let (_d, read) = self::read(&raw);
    assert!(matches!(read, Err(LendError::Malformed { .. })), "{read:?}");
}

/// The applied top of `feature` in lend `films` as read now: the lower of the declared and its lender's most.
fn applied(dir: &std::path::Path) -> i64 {
    let lend = lend::read(dir, &LendName::parse("films").unwrap())
        .unwrap()
        .unwrap();
    let bound = lend.terms.governed.unwrap().applied(&lend.terms.most);
    bound.op("feature").unwrap().key.as_ref().unwrap().max
}

/// Lowered to 2 and raised back to 3, a most holds through an edit and a publication. Planted: judged by the applied
/// top; `publish` not keeping it.
#[test]
fn its_lender_lowers_the_most_and_raises_it_back_within_the_declared_range() {
    let (dir, _) = read(&with(governed(3)));
    let name = LendName::parse("films").unwrap();
    assert_eq!(
        lend::most(dir.path(), &name, ("feature", 2, "days")).unwrap(),
        lend::Most::Set
    );
    let now = lend::read(dir.path(), &name).unwrap().unwrap().terms;
    let declared: lend::governed::Governed = serde_json::from_value(governed(3)).unwrap();
    assert_eq!(
        now.governed.as_ref(),
        Some(&declared),
        "the declared range kept"
    );
    assert_eq!(applied(dir.path()), 2);
    assert_eq!(
        lend::most(dir.path(), &name, ("feature", 3, "days")).unwrap(),
        lend::Most::Set
    );
    assert_eq!(applied(dir.path()), 3, "raised back");
    lend::most(dir.path(), &name, ("feature", 1, "days")).unwrap();
    lend::mutate(dir.path(), &name, |l| {
        l.terms.limit = std::num::NonZeroU16::new(2)
    })
    .unwrap();
    let mut again = lend::read(dir.path(), &name).unwrap().unwrap();
    again.terms.most.clear();
    let rev = lend::revision(dir.path(), &name).unwrap();
    lend::publish(dir.path(), again, rev, (lend::Credentials::Keep, true)).unwrap();
    assert_eq!(
        applied(dir.path()),
        1,
        "kept through an edit and a publication"
    );
    let gone = LendName::parse("shelf").unwrap();
    assert_eq!(
        lend::most(dir.path(), &gone, ("feature", 2, "days")).unwrap(),
        lend::Most::Unlent
    );
}

/// Declared again: a lower top clamps the lender's most, a higher keeps it, another unit closes it. Planted: `applied`
/// taking the declared top.
#[test]
fn a_new_declaration_keeps_its_lenders_lower_most_and_clamps_it_to_a_lower_range() {
    let (dir, _) = read(&with(governed(5)));
    let name = LendName::parse("films").unwrap();
    lend::most(dir.path(), &name, ("feature", 3, "days")).unwrap();
    let file = lend::lends_dir(dir.path()).join("films.json");
    let declare = |key: serde_json::Value| {
        let mut text: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        text["governed"]["ops"][0]["key"] = key;
        std::fs::write(&file, text.to_string()).unwrap();
    };
    let key = |max: i64, unit: &str| serde_json::json!({ "name": "days", "unit": unit, "min": 1, "max": max, "step": 1, "may_lower": false });
    for (max, unit, want) in [(7, "days", 3), (2, "days", 2), (7, "hours", 1)] {
        declare(key(max, unit));
        assert_eq!(applied(dir.path()), want, "declared {max} {unit}");
    }
}

/// Out of range, off step, another unit or undeclared: refused, the file untouched. Planted: `judged` without its `max`
/// or unit arm; any verb taken.
#[test]
fn a_most_out_of_range_in_another_unit_or_undeclared_is_refused_and_nothing_is_written() {
    let mut step = governed(3);
    step["ops"][0]["key"]["step"] = 2.into();
    for (declared, asked, words) in [
        (
            governed(3),
            ("feature", 4, "days"),
            "Feature goes up to 3 days at a time, no higher.",
        ),
        (
            governed(3),
            ("feature", 0, "days"),
            "Feature takes at least 1 days at a time.",
        ),
        (
            step,
            ("feature", 2, "days"),
            "Feature goes in steps of 2 days from 1.",
        ),
        (
            governed(3),
            ("feature", 2, "hours"),
            "Feature is counted in days, not hours.",
        ),
        (
            governed(3),
            ("pin", 2, "days"),
            "It takes no change called “pin”: it takes feature.",
        ),
    ] {
        let text = with(declared);
        let (dir, _) = read(&text);
        let name = LendName::parse("films").unwrap();
        let file = lend::lends_dir(dir.path()).join("films.json");
        let before = std::fs::read(&file).unwrap();
        match lend::most(dir.path(), &name, asked).unwrap() {
            lend::Most::Refused(why) => assert_eq!(why.to_string(), words, "{asked:?}"),
            other => panic!("{asked:?} kept: {other:?}"),
        }
        assert_eq!(
            std::fs::read(&file).unwrap(),
            before,
            "{asked:?}: nothing written"
        );
    }
    let (dir, _) = read(LEGACY);
    let name = LendName::parse("films").unwrap();
    let said = lend::most(dir.path(), &name, ("feature", 2, "days")).unwrap();
    let words = "It takes no change called “feature”, nor any with a most.";
    assert!(matches!(said, lend::Most::Refused(why) if why.to_string() == words));
}

// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;

/// Each reason the group gives has its sentence, and each sentence the door asks is held, filled. Planted:
/// `shut.full`'s line taken out of words.txt.
#[test]
fn every_sentence_the_door_asks_is_its_own() {
    let reasons = [
        "malformed",
        "unread",
        "incomplete",
        "unsure",
        "limit",
        "unreadable",
        "guests",
        "members",
        "full",
        "not_activated",
        "stale_activation",
        "mixed_revisions",
        "awaiting_acceptance",
        "withdrawn",
        "nobody_holds",
        "not_appointed",
        "over_group",
        "over_owner",
        "unsupported",
    ];
    for word in reasons {
        let r: Reason = serde_json::from_value(word.into()).expect("one of the group's reasons");
        assert_eq!(key("shut", r), format!("shut.{word}"));
        assert!(
            !say(&key("shut", r), &[("name", "films")]).contains('{'),
            "{word}"
        );
    }
    let named = [
        "shut.incomplete.missing",
        "shut.unsure.forked",
        "shut.limit.forked",
        "change.offer",
        "change.shut",
        "change.role_unread",
        "change.unnamed",
        "change.pass",
        "change.waited",
        "change.unsupported",
        "change.members",
        "change.not_activated",
        "change.stale_activation",
        "change.mixed_revisions",
        "change.awaiting_acceptance",
        "change.withdrawn",
        "change.nobody_holds",
        "change.not_appointed",
        "change.over_owner",
    ];
    for key in named {
        let fills = [
            ("name", "films"),
            ("who", "Bo"),
            ("value", "3"),
            ("unit", "days"),
            ("shut", "Shut."),
        ];
        let fills = [
            &fills[..],
            &[("role", "curator"), ("most", "3"), ("offer", "")],
        ]
        .concat();
        assert!(!say(key, &fills).contains('{'), "{key}");
    }
    let said = say(
        "change.over_group",
        &[
            ("name", "films"),
            ("most", "3"),
            ("unit", "days"),
            ("offer", ""),
            ("role", "curator"),
        ],
    );
    assert_eq!(said, "Your group's rule lets its curator ask at most 3 days of films, so nothing was sent. Your group can change that limit in Group rules.");
}

/// A value is put in once and never read for placeholders itself. Planted: each fill replaced in turn over the whole.
#[test]
fn a_filled_value_is_never_filled_again() {
    let said = say("change.withdrawn", &[("role", "{name}"), ("name", "films")]);
    assert_eq!(said, "Your group took back your appointment as {name}, so nothing was sent. You can still use films, and ask your group to reconsider in Group rules.");
}

/// Whether `sentence`, its placeholders aside, says house: a word of it "house", "houses" or "house's".
fn names_a_house(sentence: &str) -> bool {
    let mut parts = sentence.split('{');
    let mut bare = parts.next().unwrap_or_default().to_string();
    for part in parts {
        bare.push_str(part.split_once('}').map_or(part, |(_, rest)| rest));
    }
    let word = |w: &str| {
        w.trim_matches(|c: char| !c.is_alphabetic() && c != '\'' && c != '’')
            .to_lowercase()
    };
    bare.split_whitespace()
        .map(word)
        .any(|w| matches!(w.as_str(), "house" | "houses" | "house's" | "house’s"))
}

/// People never read "house" for a group (the operator, 2026-12-15): no door sentence names one. Planted: a sentence
/// put back to "your house".
#[test]
fn no_sentence_the_door_says_names_a_house() {
    let sentences: Vec<&str> = WORDS
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('\t').map(|(_, s)| s))
        .collect();
    assert!(sentences.len() > 30, "words.txt read: {}", sentences.len());
    assert!(
        names_a_house("Ask your house's {who}."),
        "the test itself finds one"
    );
    assert!(
        !names_a_house("Through {house}: {said}"),
        "a placeholder is no word"
    );
    let named: Vec<&str> = sentences.into_iter().filter(|s| names_a_house(s)).collect();
    assert!(named.is_empty(), "{named:#?}");
}

// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a person shut out by their group, or refused a change, is told: svrngs's own sentences (words.txt), filled
//! here; Group rules keeps its own.

use eudoxia_community::group::Reason;

/// Each sentence after its keys and a tab, one a line.
const WORDS: &str = include_str!("words.txt");

/// The sentence under `key`, each `{name}` filled from `fills` in one pass, so a value is never filled again; every key
/// asked is held (words_tests).
pub(crate) fn say(key: &str, fills: &[(&str, &str)]) -> String {
    filled(key, fills, false).unwrap_or_else(|| panic!("words.txt holds no sentence for {key}"))
}

/// The sentence under `key` with every `{name}` it asks filled from `fills`; none if none is kept or one isn't given.
pub(crate) fn said(key: &str, fills: &[(&str, &str)]) -> Option<String> {
    filled(key, fills, true)
}

fn filled(key: &str, fills: &[(&str, &str)], whole: bool) -> Option<String> {
    let keyed = |(keys, _): &(&str, &str)| keys.split(' ').any(|k| k == key);
    let (_, sentence) = WORDS
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .find(keyed)?;
    let mut parts = sentence.split('{');
    let fill = |said: String, part: &str| {
        let (name, rest) = part.split_once('}').unwrap_or((part, ""));
        match fills.iter().find(|(n, _)| *n == name) {
            Some((_, value)) => Some(said + value + rest),
            None => (!whole).then(|| format!("{said}{{{part}")),
        }
    };
    let head = parts.next().unwrap_or_default().to_string();
    parts.try_fold(head, fill)
}

/// `kind`'s key for reason `r`, as eudoxia spells it: `change.not_activated`.
pub(crate) fn key(kind: &str, r: Reason) -> String {
    let word = serde_json::to_value(r).unwrap_or_default();
    format!("{kind}.{}", word.as_str().unwrap_or_default())
}

#[cfg(test)]
#[path = "words_tests.rs"]
mod tests;

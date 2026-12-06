// SPDX-License-Identifier: AGPL-3.0-or-later
//! The cards a group's apps are kept by: a computer keeps an app only by a card its person said yes to or wrote
//! (canon-pin (c); can-e71d529ac3eb).

use serde_json::{json, Value};
use svrngs_keeper::card::Protocol;

use crate::keep::Card;

/// Where the shelf is in a group's folder, as its carried page reads it.
pub const SHELF: &str = "apps/give/cards.json";

/// Why no card of a kind and version runs here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Missing {
    /// The shelf now has it, and this computer's person has not said yes to
    /// the shelf as it is now: it waits for their yes.
    Unsaid,
    /// The shelf this computer's person runs has another version of the
    /// kind, or none (`here`), and so does the shelf now.
    Other { here: Option<String> },
    /// The shelf's entry is not a card: why, by its own parser.
    Unread(String),
}

/// The shelf entry for the card of `kind` from compose file `text`: what Give's page shows of it, and the text itself,
/// which a computer keeps it by.
pub fn entry(kind: &str, text: &str) -> Result<Value, String> {
    let card = Card::parse(text).map_err(|e| e.to_string())?;
    let asks = card
        .asks
        .iter()
        .map(|a| json!({ "say": a.say, "link": a.link }));
    let door = match card.door.protocol {
        Protocol::Http => "http",
        Protocol::Tcp => "tcp",
        Protocol::Udp => "udp",
    };
    Ok(json!({
        "kind": kind,
        "title": card.title,
        "about": card.about,
        "door": door,
        "asks": asks.collect::<Vec<_>>(),
        "version": card.version,
        "text": text,
    }))
}

/// `shelf` with the card of `kind` in place of the kind's entry, as `svrngs card` puts one: the card's title and the
/// new bytes, or why not.
pub fn shelved(shelf: &[u8], kind: &str, text: &str) -> Result<(String, Vec<u8>), String> {
    let named = crate::keep::Name::new(&format!("give-{kind}"));
    named.map_err(|_| format!("a card is named by its folder, and `{kind}` can't name an app: use lowercase letters, digits and dashes, 35 at most"))?;
    let entry = entry(kind, text)
        .map_err(|e| format!("its compose.yaml isn't a card svrngs can keep: {e}"))?;
    let unread = |e: String| {
        format!("Give's shelf in the group's folder isn't a list of cards ({e}): put apps/give/cards.json back as it was, then try again")
    };
    let shelf: Value = serde_json::from_slice(shelf).map_err(|e| unread(e.to_string()))?;
    let Value::Array(mut shelf) = shelf else {
        return Err(unread("it holds no list".into()));
    };
    shelf.retain(|e| e["kind"] != kind);
    let title = entry["title"].as_str().unwrap_or(kind).to_string();
    tracing::debug!(target: "custody", kind, title, others = shelf.len(), "custody: a card put on Give's shelf by its author, in place of its kind's");
    shelf.push(entry);
    Ok((
        title,
        serde_json::to_vec_pretty(&shelf).expect("a JSON value is written"),
    ))
}

/// Each card on the shelf `bytes` whose text reads as one, by its kind.
pub fn all(bytes: &[u8]) -> Vec<(String, Card)> {
    let shelf: Value = serde_json::from_slice(bytes).unwrap_or_default();
    let entries = shelf.as_array().into_iter().flatten();
    let card = |e: &Value| {
        Some((
            e["kind"].as_str()?.into(),
            Card::parse(e["text"].as_str()?).ok()?,
        ))
    };
    entries.filter_map(card).collect()
}

/// The card of `kind` at `version` from the shelf run here (`runs`), or why none; an entry with no text (1.18.0's)
/// read by `known`.
pub fn card(
    runs: Option<&[u8]>,
    now: Option<&[u8]>,
    kind: &str,
    version: &str,
    known: &[String],
) -> Result<Card, Missing> {
    let entry = |bytes: Option<&[u8]>| -> Option<Value> {
        let shelf: Value = serde_json::from_slice(bytes?).ok()?;
        (shelf.as_array()?.iter())
            .rfind(|e| e["kind"] == kind)
            .cloned()
    };
    let (ran, there) = (entry(runs), entry(now));
    let at = |e: &Option<Value>| e.as_ref().filter(|e| e["version"] == version).cloned();
    let decided = match (at(&ran), at(&there)) {
        (Some(e), _) => match e["text"].as_str().map(Card::parse).or_else(|| {
            let mut parsed = known.iter().map(|text| Card::parse(text));
            parsed.find(|c| c.as_ref().is_ok_and(|c| c.version == version))
        }) {
            Some(Ok(card)) if card.version == version => Ok(card),
            Some(Ok(card)) => Err(Missing::Unread(format!(
                "its text is version {}, not the {version} it says",
                card.version
            ))),
            Some(Err(e)) => Err(Missing::Unread(e.to_string())),
            None => Err(Missing::Unread("it holds no text".into())),
        },
        (None, Some(_)) => Err(Missing::Unsaid),
        (None, None) => Err(Missing::Other {
            here: ran.and_then(|e| e["version"].as_str().map(str::to_owned)),
        }),
    };
    tracing::debug!(target: "custody", kind, version, runs = runs.is_some(), now = now.is_some(), known = known.len(), missing = ?decided.as_ref().err(), "custody: the card a start names, from the shelf its person runs");
    decided
}

#[cfg(test)]
#[path = "cards/tests.rs"]
mod tests;

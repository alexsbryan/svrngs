// SPDX-License-Identifier: AGPL-3.0-or-later
//! A house's command approvals in force (HOUSE_ACCESS_RIGOR §3), by canon's institution reader for its adopted room,
//! never the fold.

use canon_core::{Act, ActId, ActKind, Commitment, Scope, Status};
use canon_institution::{Adopted, adopted};
use serde::{Deserialize, Serialize};

/// The house's room, where membership gives a say, and its commands' room under it, which nothing else adopted opts
/// in.
const ROOT: &str = "house";
const ROOM: &str = "house.commands";

/// The words a house votes on, one exact command, in canonical JSON: the bytes voted on and none other.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Approval {
    #[serde(rename = "svrngs.command")]
    command: Command,
}

/// One command the house approves: `people` (first keys) may send `verb` on `lender`'s `resource`, its key or none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Command {
    pub v: u8,
    pub lender: String,
    pub resource: String,
    pub verb: String,
    pub key: Option<Key>,
    pub people: Vec<String>,
    /// Each of `people`'s name, as its lender gives it: words to read, never what decides.
    #[serde(default)]
    pub names: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub name: String,
    pub unit: String,
    pub min: i64,
    pub max: i64,
}

/// A person's time in the group, as the node states it: their name, and when they joined and left.
#[derive(Debug, Deserialize)]
pub struct Span {
    pub person: String,
    pub joined: Option<i64>,
    pub left: Option<i64>,
    /// Their first key, the same across rejoining: one name with two keys is two people, and binds neither.
    pub person_key: Option<String>,
}

/// The commands `group`'s house approves at `at`, each with its rule's id, from its `entries` and `spans`; an
/// unreadable entry is an error.
pub fn in_force(
    group: &str,
    entries: &[serde_json::Value],
    spans: &[Span],
    at: i64,
) -> Result<Vec<(ActId, Command)>, String> {
    let room = room(group, entries, spans, at)?.unwrap_or_default();
    Ok(room
        .into_iter()
        .filter(|h| h.2 == "approved")
        .map(|(id, c, _)| (id, c))
        .collect())
}

/// Each exact approval in `group`'s commands room at `at`: "approved", "waiting" or "ended"; none if no procedure.
pub fn room(group: &str, entries: &[serde_json::Value], spans: &[Span], at: i64) -> Result<Option<Vec<Held>>, String> {
    let (root, room) = Scope::new(ROOT).zip(Scope::new(ROOM)).ok_or("no room")?;
    let stated = membership(group, spans, &root);
    let ours: Vec<_> = stated.iter().map(|a| a.id.clone()).collect();
    let acts =
        (entries.iter().map(|e| Ok(written(e, &ours, &root)?.map(|a| (a, e))))).collect::<Result<Vec<_>, String>>()?;
    // Each act is its signer's alone, by the one key its name holds; else the room is withheld (house-review): a
    // dropped vote could be the objection.
    let key = |p: &str| {
        let mut held = spans.iter().filter(|s| s.person == p).map(|s| s.person_key.as_deref());
        let first = held.next().flatten();
        held.all(|k| k == first).then_some(first).flatten()
    };
    if let Some(s) = spans.iter().find(|s| key(&s.person).is_none()) {
        let both = format!("two of its people are both called {}, and it counts by name", s.person);
        return Err(if s.person_key.is_some() { both } else { OLD.into() });
    }
    let mut signed = std::collections::HashMap::new();
    for (a, e) in acts.iter().flatten() {
        let who = e["person"].as_str().unwrap_or("someone");
        let k = e["person_key"].as_str().unwrap_or("");
        if let Some(whose) = e["on_behalf_of"].as_str().filter(|w| *w != who) {
            let said = format!("{whose}’s entry was written on {who}’s computer, not their own");
            return Err(said);
        }
        if key(who) != Some(k) || signed.insert(a.id.to_string(), k).is_some_and(|was| was != k) {
            return Err(format!("an entry signed as {who} isn’t by {who}’s key"));
        }
    }
    let acts: Vec<_> = acts.into_iter().flatten().map(|(a, _)| a).collect();
    let Adopted::Read(_, read) = adopted(&acts, &stated, &room, at)? else {
        return Ok(None);
    };
    let (state, pending) = (read.projection(), read.to_json()["pending"].take());
    let ended = |c: &Commitment| {
        if *c.status() == Status::Active {
            "approved"
        } else {
            "ended"
        }
    };
    let held = (state.commitments().iter()).filter(|c| state.scope_of(c.id()) == Some(&room));
    let mut all: Vec<_> = held
        .map(|c| (c.id().to_string(), c.text().to_owned(), ended(c)))
        .collect();
    for p in pending.as_array().into_iter().flatten() {
        if p["scope"] == ROOM && p["status"]["status"] == "proposed" {
            all.push((
                p["id"].as_str().unwrap_or("").into(),
                p["text"].as_str().unwrap_or("").into(),
                "waiting",
            ));
        }
    }
    // Only its lender may put one forward: by another, its words name a lend that isn't theirs, so it isn't one.
    let parse = |(id, text, s): (String, String, _)| {
        let c = exact(&text).filter(|c| signed.get(&id) == Some(&c.lender.as_str()))?;
        Some((serde_json::from_value(id.into()).ok()?, c, s))
    };
    Ok(Some(all.into_iter().filter_map(parse).collect()))
}

/// Why a room is withheld where its record names no keys: only an svrngs older than its page leaves them out.
const OLD: &str = "svrngs on this computer is too old to tell its people apart, so update it";

/// One exact approval in the room: its id, the command, and how it stands.
pub type Held = (ActId, Command, &'static str);

/// `text` as one exact approval, only if it is that and in its one canonical form.
fn exact(text: &str) -> Option<Command> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let approval: Approval = serde_json::from_value(value.clone()).ok()?;
    let canonical = value.to_string();
    (canonical == text).then_some(approval.command)
}

/// The house's membership as canon facts, as the page states them (house.js `membership`): its room's holders,
/// joining to leaving.
fn membership(group: &str, spans: &[Span], root: &Scope) -> Vec<Act> {
    let house = format!("house:{group}");
    let grant = |holder| ActKind::Grant {
        holder,
        scope: root.clone(),
        horizon: None,
        rationale: String::new(),
    };
    let mut stated = vec![Act::new(grant(house.clone()), 0, house.as_str())];
    for s in spans {
        let human = format!("human:{}", s.person);
        stated.push(Act::new(grant(human.clone()), s.joined.unwrap_or(1), house.as_str()));
        if let Some(left) = s.left {
            let out = ActKind::Withdraw {
                holder: human,
                scope: root.clone(),
                rationale: String::new(),
            };
            stated.push(Act::new(out, left, house.as_str()));
        }
    }
    stated
}

/// One entry as the canon act the page hands canon (house.js `recorded`), none for one it never counts; one canon
/// can't read is an error, never skipped.
fn written(entry: &serde_json::Value, ours: &[ActId], root: &Scope) -> Result<Option<Act>, String> {
    let payload = &entry["payload"];
    if entry["voided"].as_bool() == Some(true) || payload["kind"] != "act" || payload["app"] != "canon" {
        return Ok(None);
    }
    let by = entry["on_behalf_of"]
        .as_str()
        .or(entry["person"].as_str())
        .ok_or("an entry names nobody")?;
    let ts = entry["ts_unix"].as_i64().ok_or("an entry has no time")?;
    let mut act = payload["act"].clone();
    let fields = act.as_object_mut().ok_or("an entry's act is not an object")?;
    let human = format!("human:{by}");
    if fields.get("actor").is_some_and(|a| *a != human.as_str()) || ts <= 1 {
        return Ok(None);
    }
    for envelope in ["id", "v", "ts_unix", "actor", "refs", "sig"] {
        fields.remove(envelope);
    }
    let kind: ActKind = serde_json::from_value(act).map_err(|e| format!("one of its entries can’t be read ({e})"))?;
    let never = match &kind {
        ActKind::Key { .. } => true,
        ActKind::Grant { scope, .. } | ActKind::Withdraw { scope, .. } => root.covers(scope),
        ActKind::Revert { targets, .. } => targets.iter().any(|t| ours.contains(t)),
        _ => false,
    };
    Ok((!never).then(|| Act::new(kind, ts, human)))
}

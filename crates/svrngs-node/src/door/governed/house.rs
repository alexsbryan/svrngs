// SPDX-License-Identifier: AGPL-3.0-or-later
//! A governed lend's command judged by Eudoxia's group door through octavia (`group::replay`): svrngs states; Eudoxia
//! decides.

use std::collections::BTreeMap;

use octavia::eudoxia;
use octavia::group::door::{Answer, Comes, Lend, Part, Refused, Sent, Stated, Unbound, Using};
use octavia::group::replay::{self, By, Decided};
use octavia::group::{
    self, Caution, Command, Declared, Learned, Limit, Reading, Reason, Record, Seated, Status,
};
use svrngs_runtime::RingRail;

use super::Asked;
use crate::lend::Governed;

/// The app whose entries hold a group's decisions.
const APP: &str = "House-rules";

/// `me`'s first key in `group` and the group's record as Eudoxia reads it, as this computer holds it; none if `me`
/// doesn't stand in it.
pub(crate) fn record(
    rail: &RingRail,
    group: &str,
    me: &str,
) -> Result<Option<(String, Record)>, String> {
    let unread = |e: &dyn std::fmt::Display| format!("its record can’t be read here ({e})");
    let Some((_, lender)) = rail.standing_in(me, |g| g == group) else {
        return Ok(None);
    };
    let admission = rail.admission(group).map_err(|e| unread(&e))?;
    let spans = serde_json::to_value(admission.membership().spans()).map_err(|e| unread(&e))?;
    let entries = admission.app_wire(APP).map_err(|e| unread(&e))?;
    let record = house_rules_reader::record(group, entries, spans)?;
    Ok(Some((lender.person_key, record)))
}

/// `group`'s approvals in force at `now` of `me`'s lends there; none if `me` isn't in it; else why it approves none.
pub(crate) fn held(
    rail: &RingRail,
    group: &str,
    me: &str,
    now: i64,
) -> Result<Vec<Command>, String> {
    let Some((lender, record)) = record(rail, group, me)? else {
        return Ok(Vec::new());
    };
    let now = held_at([&record], now);
    let (state, _) = group::fold(&record, now, &Learned::default(), Caution::Light);
    let room = group::room(&state).map_err(house_rules_reader::why)?;
    let mine = |p: &group::Placed| p.status == Status::Approved && p.command.lender == lender;
    let placed = room.into_iter().flatten().filter(mine);
    Ok(placed.map(|p| p.command).collect())
}

/// Each setting `group`'s `record` has in force on `lender`'s `governed` that binds only on her yes, or never: said,
/// with why, its members by `names`.
pub(crate) fn unbound(
    lender: &str,
    governed: &Governed,
    (group, record): (&str, Record),
    names: &BTreeMap<String, String>,
    now: i64,
) -> Result<Vec<serde_json::Value>, String> {
    let Some(command) = governed.commands.first() else {
        return Ok(Vec::new());
    };
    let now = held_at([&record], now);
    // The lender's command as one of the group's own: what binds on one member's command binds on each of theirs.
    let sender = Sender {
        person: lender.into(),
        comes: Comes::Member,
        through: Some(group.into()),
        using: BTreeMap::new(),
    };
    // Asked of this group alone: another group's record, unread here, would hide what this one has in force.
    let mut alone = governed.clone();
    alone.requires.retain(|g| g.as_str() == group);
    let (state, _) = group::fold(&record, now, &Learned::default(), Caution::Light);
    let asked = (command, command.key.as_ref().map(|k| k.min));
    let records = [(group.to_string(), record)].into();
    let decided = decide(lender, (&alone, asked), &sender, &records, now)?;
    let said = |u: Unbound| {
        let held = (state.views.iter().flat_map(|v| &v.settings)).find(|h| h.act == u.act);
        let limit = match held.and_then(|h| h.value.clone()) {
            Some(group::Value::Limit(l)) => l,
            _ => Limit::default(),
        };
        let members = (limit.members.iter().flatten()).filter_map(|k| names.get(k));
        serde_json::json!({ "group": u.group, "part": u.part, "why": u.why, "at_once": limit.at_once,
            "members": members.collect::<Vec<_>>() })
    };
    Ok(decided.walk.said.into_iter().map(said).collect())
}

/// When `records` are judged: the later of the clock and their newest entry's time, as the page asks (house.js `fold`),
/// at most AHEAD_SECS on.
pub(crate) fn held_at<'a>(records: impl IntoIterator<Item = &'a Record>, now: i64) -> i64 {
    let reach = now.saturating_add(svrngs_core::AHEAD_SECS);
    let times = (records.into_iter().flat_map(|r| &r.entries)).map(|e| e.ts_unix);
    let at = times.filter(|&t| t <= reach).fold(now, i64::max);
    tracing::debug!(target: "door", now, at, "door: a group's record judged at its newest entry's time up to AHEAD_SECS past the clock, else at the clock");
    at
}

/// Who sends a command: first key, how the door let them in, and the group they came through (none: the lender's own).
#[derive(Debug, Clone)]
pub(crate) struct Sender {
    pub person: String,
    pub comes: Comes,
    pub through: Option<String>,
    /// How many of each group's own people use the thing with this command; a group not counted is left out.
    pub using: BTreeMap<String, u32>,
}

/// Eudoxia's decision on `asked` of `lender`'s `governed`, from each group's record held here; a group on its path with
/// no record is missing.
pub(crate) fn decide(
    lender: &str,
    (governed, asked): (&Governed, Asked<'_>),
    sender: &Sender,
    records: &BTreeMap<String, Record>,
    now: i64,
) -> Result<Decided, String> {
    let ops = (governed.commands.iter()).map(|c| {
        // Its range and step are held before this, by its declaration ([`super::command`]).
        let unit = |k: &crate::lend::Input| Declared::Amount {
            unit: k.unit.to_string(),
            most: None,
        };
        let declared = c.key.as_ref().map_or(Declared::NoAmount, unit);
        (c.verb.to_string(), declared)
    });
    let resource = governed.resource.to_string();
    let lend = Lend {
        lender: lender.into(),
        offer: house_rules_reader::offer(&resource, ops.collect()),
        resource,
        requires: governed.requires.iter().map(ToString::to_string).collect(),
        narrows: sender.through.iter().cloned().collect(),
        // svrngs hands no group more than its door and turns: what it decides beyond them is said, never enforced.
        gives: BTreeMap::new(),
    };
    let key: [u8; 32] = (hex::decode(&sender.person).ok())
        .and_then(|k| k.try_into().ok())
        .ok_or("a person's key")?;
    let principal =
        eudoxia::Principal::new(key).map_err(|e| format!("eudoxia can’t judge it: {e:?}"))?;
    let amount = (asked.0.key.as_ref().zip(asked.1)).map(|(k, value)| Stated {
        name: k.name.to_string(),
        unit: k.unit.to_string(),
        value,
    });
    let sent = Sent {
        person: sender.person.clone(),
        principal,
        comes: sender.comes,
        verb: asked.0.verb.to_string(),
        amount,
        // The lender's own limit is the door's (`limit`): only each group's is counted here.
        using: Using {
            everyone: None,
            ours: sender.using.clone(),
        },
        // No job is named: a seat in a job keeping the verb is found by Eudoxia from the record alone.
        jobs: Vec::new(),
    };
    let records = (records.iter())
        .map(|(g, r)| {
            let bytes = serde_json::to_vec(r).map_err(|e| e.to_string())?;
            Ok((g.clone(), (bytes, Learned::default(), Caution::Light)))
        })
        .collect::<Result<_, String>>()?;
    replay::decide(By::Fold, &lend, &records, &sent, now)
        .map_err(|e| format!("eudoxia can’t judge it: {e:?}"))
}

/// Eudoxia's decision on `asked` of `me`'s `governed` for `sender`, and none when permitted, or each group that kept it
/// out and why.
pub(crate) fn judged(
    rail: &RingRail,
    me: &str,
    (governed, asked): (&Governed, Asked<'_>),
    sender: &Sender,
    now: i64,
) -> Result<(Decided, Option<String>), String> {
    let (_, lender) = rail
        .standing_anywhere(me)
        .ok_or("this computer stands in no group")?;
    let mut records = BTreeMap::new();
    let path = (governed.requires.iter().map(|g| g.as_str())).chain(sender.through.as_deref());
    for group in path {
        let read = record(rail, group, me)
            .map_err(|e| format!("{group} can’t approve commands right now: {e}"));
        records.extend(read?.map(|(_, r)| (group.to_string(), r)));
    }
    let now = held_at(records.values(), now);
    let decided = decide(&lender.person_key, (governed, asked), sender, &records, now)?;
    let (verdict, answers) = (decided.kept.decision.decision, &decided.kept.answers);
    tracing::debug!(target: "door", person = sender.person, verb = asked.0.verb.as_str(), ?verdict, ?answers, unbound = ?decided.walk.said, "door: eudoxia's group door decided this exact command, each group's answer as it read it");
    let no = refusal(&decided, &records, now);
    Ok((decided, no))
}

/// Why `decided` keeps a command out, from the `records` it read at `now`: each group that kept it out, why, and who
/// clears it up; none if let in.
pub(crate) fn refusal(
    decided: &Decided,
    records: &BTreeMap<String, Record>,
    now: i64,
) -> Option<String> {
    if decided.kept.decision.decision == eudoxia::Decision::Permitted {
        return None;
    }
    let no = (decided.kept.answers.iter()).filter_map(|(g, a)| {
        let unsure = matches!(a, Answer::Unknown { reason } if *reason == Reason::Unsure);
        let step = records.get(g).filter(|_| unsure);
        let step = step.and_then(|r| two_ways(r, now));
        Some(said(g, a)? + &step.map(|s| format!(": {s}")).unwrap_or_default())
    });
    let no: Vec<_> = no.collect();
    // Every group let it in and the kernel still refused: said as the lender's own terms, never as nothing.
    Some(match no.is_empty() {
        true => "its lender’s terms don’t let it through".into(),
        false => no.join("; "),
    })
}

/// What one group's yes let a command in on, as it cites them: its approvals, by act, and the seats it stood on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Warrant {
    pub by: Vec<String>,
    pub seats: Vec<Seated>,
}

/// The warrant each group let a command in on, by group: what its handoff is held to.
pub(crate) type Pinned = BTreeMap<String, Warrant>;

/// What each group of `decided` let it in on, every approval and seat its yes cites, none picked by the door; none
/// where a group only narrows.
pub(crate) fn pinned(decided: &Decided) -> Pinned {
    let cited = |(group, answer): (&String, &Answer)| match answer {
        Answer::Yes { by, seats, .. } if !by.is_empty() || !seats.is_empty() => {
            let (by, seats) = (by.clone(), seats.clone());
            Some((group.clone(), Warrant { by, seats }))
        }
        _ => None,
    };
    decided.kept.answers.iter().filter_map(cited).collect()
}

/// Each group of `pins` whose yes in `decided` no longer cites every approval and seat pinned: none other stands in.
pub(crate) fn unheld<'a>(pins: &'a Pinned, decided: &Decided) -> Vec<&'a str> {
    let holds = |group: &String, w: &Warrant| match decided.kept.answers.get(group) {
        Some(Answer::Yes { by, seats, .. }) => {
            w.by.iter().all(|id| by.contains(id)) && w.seats.iter().all(|s| seats.contains(s))
        }
        _ => false,
    };
    (pins.iter())
        .filter(|(g, w)| !holds(g, w))
        .map(|(g, _)| g.as_str())
        .collect()
}

/// The first entry of `record` that reads two ways at `now`, whose it is, and who clears it up, in its people's words;
/// none if no entry does.
fn two_ways(record: &Record, now: i64) -> Option<String> {
    use Reading::{Forked, Unbound, Unsure};
    let (state, _) = group::fold(record, now, &Learned::default(), Caution::Light);
    let two = |r: &&group::EntryRead| matches!(r.reading, Forked | Unbound { .. } | Unsure { .. });
    let read = state.entries.iter().find(two)?;
    let entry = record.entries.iter().find(|e| e.id == read.id)?;
    let (id, who) = (&entry.id, &entry.person);
    let whose = entry.on_behalf_of.as_ref().unwrap_or(who);
    let what = match read.reading {
        Forked => format!("{who}’s record forked at entry {id}"),
        Unsure { .. } => format!("entry {id} by {who} names something two ways"),
        _ if whose != who => format!(
            "entry {id} was written by {who} for {whose}, so it may or may not be {whose}’s"
        ),
        _ => format!("entry {id} by {who} names no key, so it may or may not be theirs"),
    };
    // Only its own writer's word reads one way: a fresh approval of the same words waits while the first is open.
    Some(format!(
        "{what}; {whose} clears it up by answering again from their own computer"
    ))
}

/// What kept a command out at `group`, in the words its people read: each reason Eudoxia gave; none if let in.
pub(crate) fn said(group: &str, answer: &Answer) -> Option<String> {
    let why = match answer {
        Answer::Yes { .. } => return None,
        Answer::Unknown { reason } => vec![format!(
            "can’t be asked right now: {}",
            house_rules_reader::why(*reason)
        )],
        Answer::No { why } => why.iter().map(|r| refused(r).to_string()).collect(),
    };
    Some(format!("{group} {}", why.join(", and ")))
}

/// One reason a group kept a command out, said after its name.
fn refused(why: &Refused) -> &'static str {
    match why {
        Refused::Unapproved => "hasn’t approved this for you yet",
        Refused::Unseated { .. } => "hasn’t seated you in a job that may ask this",
        Refused::Offer { .. } => "is lent on terms that don’t let it through",
        Refused::Setting { part, .. } => match part {
            Part::AtOnce => "lets only so many of its people use it at once, and that many are",
            Part::NoGuests => "doesn’t let anyone on a visit use it",
            Part::Members => "lets only some of its people use it, and you aren’t one",
            Part::Most => "lets each person ask only so much of it, and this asks more",
            Part::Sanction => "has paused or lowered what you may ask of it",
            _ => "has a rule on it this computer can’t read",
        },
    }
}

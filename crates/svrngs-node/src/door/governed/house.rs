// SPDX-License-Identifier: AGPL-3.0-or-later
//! Whether a house a governed lend requires approves one exact command (§3): its record read here, by House rules'
//! own reader.

use house_rules_reader::{in_force, Command, Span};
use svrngs_runtime::RingRail;

use super::Asked;
use crate::lend::Governed;

/// The app whose entries hold a house's decisions.
const APP: &str = "House-rules";

/// `group`'s approvals in force at `now` of `me`'s lends there; none if `me` isn't in it; else why it approves none.
pub(crate) fn held(
    rail: &RingRail,
    group: &str,
    me: &str,
    now: i64,
) -> Result<Vec<Command>, String> {
    let unread = |e: &dyn std::fmt::Display| format!("its record can’t be read here ({e})");
    let Some((_, lender)) = rail.standing_in(me, |g| g == group) else {
        return Ok(Vec::new());
    };
    let admission = rail.admission(group).map_err(|e| unread(&e))?;
    let spans =
        serde_json::to_value(admission.membership().spans()).and_then(serde_json::from_value);
    let spans: Vec<Span> = spans.map_err(|e| unread(&e))?;
    let entries = admission.app_wire(APP).map_err(|e| unread(&e))?;
    // The reader's own words, for its lender's page and the asker alike.
    let held = in_force(group, &entries, &spans, now)?;
    Ok(held
        .into_iter()
        .map(|(_, c)| c)
        .filter(|c| c.v == 1 && c.lender == lender.person_key)
        .collect())
}

/// Whether `group`'s approvals at `now` cover `asked` for `person`, lent by `me`'s person there; unreadable is an
/// error, never yes.
fn approves(
    rail: &RingRail,
    (group, me): (&str, &str),
    (governed, asked): (&Governed, Asked<'_>),
    person: &str,
    now: i64,
) -> Result<bool, String> {
    let held = held(rail, group, me, now)
        .map_err(|e| format!("{group} can’t approve commands right now: {e}"))?;
    let covers = |c: &Command| {
        let key = match (&c.key, &asked.0.key, asked.1) {
            (None, None, None) => true,
            (Some(k), Some(d), Some(n)) => {
                k.name == d.name.as_str()
                    && k.unit == d.unit.as_str()
                    && (k.min..=k.max).contains(&n)
            }
            _ => false,
        };
        c.resource == governed.resource.as_str()
            && c.verb == asked.0.verb.as_str()
            && key
            && c.people.iter().any(|p| p == person)
    };
    let yes = held.iter().any(covers);
    tracing::debug!(target: "door", group, person, verb = asked.0.verb.as_str(), held = held.len(), yes, "door: house — its approvals in force, and whether one covers this exact command");
    Ok(yes)
}

/// The lender's yes (its lend let the person in) and each house's answer, composed by eudoxia: none when permitted, or
/// who did not approve.
pub(crate) fn judged(
    rail: &RingRail,
    me: &str,
    (governed, asked): (&Governed, Asked<'_>),
    person: &str,
    now: i64,
) -> Result<Option<String>, String> {
    let mut answers = vec![("lender".to_string(), true)];
    for group in &governed.requires {
        let yes = approves(rail, (group.as_str(), me), (governed, asked), person, now)?;
        answers.push((format!("house.{group}"), yes));
    }
    let said: Vec<_> = answers.iter().map(|(o, yes)| (o.as_str(), *yes)).collect();
    let args: Vec<_> = asked.1.into_iter().collect();
    let what = (
        governed.resource.as_str(),
        asked.0.verb.as_str(),
        args.as_slice(),
    );
    if super::compose::permits(&said, person, what, now)? {
        return Ok(None);
    }
    let no = said.iter().filter(|(_, yes)| !yes);
    let no: Vec<_> = no.map(|(o, _)| o.trim_start_matches("house.")).collect();
    let no = if no.is_empty() { vec!["eudoxia"] } else { no };
    Ok(Some(format!("{} has", no.join(", "))))
}

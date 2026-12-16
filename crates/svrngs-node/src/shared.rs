// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a group's people share with it, as a carried page reads it in `svrngs/acts` `shared` (contract/svrngs.yaml):
//! only lends reaching that group.

use std::collections::BTreeMap;
use std::time::Duration;

use serde::Deserialize as _;
use tokio::sync::watch;
use tokio::time::Instant;

use crate::door::Door;
use crate::lend::governed::{Governed, Op};
use crate::lend::{Lend, Source, ThingId};
use crate::node::{Lends, Named};
use crate::register::Member;
use crate::Person;

/// How old a group's list may be before a read asks again: what's shared changes seldom, and a read never waits on it.
const FRESH: Duration = Duration::from_secs(20);

/// One operation as the page is told it: its verb, and its amount's unit and the lender's most, if it has one.
pub(crate) type Governs = svrngs_contract::Governs<String, String, i64>;
/// One lend: name, id, label, lender and first key, how many at once, guests (door/house.rs `offer`), its operations;
/// `None` where unreadable.
pub(crate) type One = svrngs_contract::SharedLend<
    String,
    Option<ThingId>,
    String,
    String,
    String,
    Option<u16>,
    bool,
    Option<Vec<Governs>>,
>;
/// The list: each lend reaching the group, and each person whose computer didn't say, by name and first key.
pub(crate) type List = svrngs_contract::Shared<Vec<One>, Vec<Named>>;

/// Each group's list as last heard, and when it was asked: one ask serves every page of the group for [`FRESH`].
#[derive(Clone, Default)]
pub(crate) struct Heard(watch::Sender<BTreeMap<String, (Instant, List)>>);

/// `group`'s list for a page read by `people`: as heard if fresh; if stale, as heard while asked again behind the read;
/// asked now if never heard.
pub(crate) async fn told(door: &Door, group: &str, people: &BTreeMap<String, Member>) -> List {
    let kept = door.shared.0.borrow().get(group).cloned();
    let age = kept.as_ref().map(|(at, _)| at.elapsed());
    tracing::debug!(target: "folder", group, ?age, "shared: what the group's people share, as heard, asked again behind the read, or asked now");
    match kept {
        Some((at, list)) if at.elapsed() < FRESH => list,
        Some((_, list)) => {
            // Marked asked now, so the pages reading meanwhile start no second ask.
            door.shared.0.send_modify(|all| {
                all.insert(group.to_owned(), (Instant::now(), list.clone()));
            });
            tokio::spawn(ask(door.clone(), group.to_owned(), people.clone()));
            list
        }
        None => ask(door.clone(), group.to_owned(), people.clone()).await,
    }
}

/// Asks this computer's lends and every other computer's in `group`, and keeps what they say.
async fn ask(door: Door, group: String, people: BTreeMap<String, Member>) -> List {
    let own = crate::lend::all(&door.data_dir).inspect_err(|e| tracing::warn!(target: "folder", group, error = %e, "shared: this computer's lends can't be read, so it is said unlisted"));
    let own = own.ok().map(|all| {
        let read = |l: Result<Lend, _>| l.inspect_err(|e| tracing::warn!(target: "folder", error = %e, "shared: a lend can't be read, so it is left out")).ok();
        all.into_iter().filter_map(read).collect::<Vec<_>>()
    });
    let groups = [(group.clone(), people.clone())];
    let others = door.folders.host.lends_in(&groups, None).await;
    let me = (door.folders.host.actor.as_str(), &door.key);
    let list = of(&group, &people, (me, own), others);
    tracing::debug!(target: "folder", group, lends = list.lends.len(), unlisted = list.unlisted.len(), "shared: heard");
    door.shared.0.send_modify(|all| {
        all.insert(group, (Instant::now(), list.clone()));
    });
    list
}

/// What reaches `group` of this computer's lends `own` (`None`: unreadable) and `others`', named by `people`, told
/// alike; never a carried app.
pub(crate) fn of(
    group: &str,
    people: &BTreeMap<String, Member>,
    ((me, key), own): ((&str, &[u8; 32]), Option<Vec<Lend>>),
    others: Lends,
) -> List {
    let whose = |actor: &str| (people.get(actor)).map(|m| (m.person.clone(), m.person_key.clone()));
    let u = others.unlisted;
    let mut unlisted: Vec<Named> = [u.unanswered, u.unheard, u.refused, u.older].concat();
    let reach = |l: &&Lend| !matches!(l.source, Source::Carried(..)) && l.reaches(group);
    let mine = match (whose(me), own) {
        (Some(lender), Some(own)) => (own.iter().filter(reach))
            .map(|l| {
                let bound = (l.terms.governed.as_ref()).map(|g| g.applied(&l.terms.most));
                let governed = bound.and_then(|g| serde_json::to_value(g).ok());
                let (name, label) = (l.name.to_string(), l.label(key).as_str().to_owned());
                let offer = (l.terms.limit.map(|n| n.get()), l.guests_own());
                (
                    lender.clone(),
                    (name, l.terms.thing.clone()),
                    label,
                    offer,
                    governed,
                )
            })
            .collect(),
        (Some((person, person_key)), None) => {
            unlisted.push(Named { person, person_key });
            Vec::new()
        }
        (None, _) => {
            tracing::debug!(target: "folder", group, "shared: this computer stands in no seat of the group, so none of its lends is said");
            Vec::new()
        }
    };
    let theirs = others.lent.into_iter().filter_map(|l| {
        let (o, lender) = (l.offered, whose(&l.key)?);
        let groups = o.groups.as_ref();
        let reach = o.group.is_none() && groups.is_some_and(|g| g.iter().any(|g| g == group));
        let label = o.label(&l.key, l.version).filter(|_| reach)?;
        let name = (o.name.to_string(), o.thing);
        // A port's or a device's takes guests, never raw bytes (lend.rs `guests_own`); a carried app is never listed.
        let offer = (o.limit.map(|n| n.get()), o.raw.is_none());
        Some((
            lender,
            name,
            label.as_str().to_owned(),
            offer,
            bound(o.governed, o.most),
        ))
    });
    // Its own and others' alike, as sent: what this svrngs can't read is said as unread.
    let one = |((lender, lender_key), (name, thing), label, (at_once, guests), governed): (
        (Person, String),
        (String, Option<ThingId>),
        _,
        _,
        _,
    )| {
        let read = Option::map(governed, Governed::deserialize).transpose();
        let read = read.inspect_err(|e| tracing::debug!(target: "folder", lend = %name, error = %e, "shared: its operations can't be read here, so they're said as unread"));
        let governed = read.ok().map(|g| g.as_ref().map_or_else(Vec::new, said));
        let lender = lender.to_string();
        One {
            name,
            thing,
            label,
            lender,
            lender_key,
            at_once,
            guests,
            governed,
        }
    };
    let mut lends: Vec<One> = mine.into_iter().chain(theirs).map(one).collect();
    unlisted.sort_by(|a, b| (&a.person, &a.person_key).cmp(&(&b.person, &b.person_key)));
    unlisted.dedup();
    lends.sort_by(|a, b| (&a.lender, &a.name, &a.label).cmp(&(&b.lender, &b.name, &b.label)));
    tracing::debug!(target: "folder", group, lends = lends.len(), unlisted = unlisted.len(), "shared: what reaches the group, and whose computers didn't say");
    List { lends, unlisted }
}

/// Each operation `g` declares under its lender's most ([`Governed::applied`]); a most this svrngs can't read leaves
/// them `null`, never the top.
fn bound(
    governed: Option<serde_json::Value>,
    most: Option<serde_json::Value>,
) -> Option<serde_json::Value> {
    let (Some(governed), Some(most)) = (governed.clone(), most) else {
        return governed;
    };
    let read = Governed::deserialize(governed)
        .ok()
        .zip(serde_json::from_value(most).ok());
    tracing::debug!(target: "folder", read = read.is_some(), "shared: another's operations, bound by its lender's most, or unread");
    Some(
        read.and_then(|(g, m)| serde_json::to_value(g.applied(&m)).ok())
            .unwrap_or(serde_json::Value::Null),
    )
}

fn said(g: &Governed) -> Vec<Governs> {
    let one = |o: &Op| Governs {
        verb: o.verb.as_str().to_owned(),
        unit: o.key.as_ref().map(|k| k.unit.as_str().to_owned()),
        most: o.key.as_ref().map(|k| k.max),
    };
    g.ops().iter().map(one).collect()
}

#[cfg(test)]
#[path = "shared_tests.rs"]
mod tests;

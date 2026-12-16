// SPDX-License-Identifier: AGPL-3.0-or-later
//! The door and a lender using their own lend: the hold, who waits on it, and the refusal's words (svrn-docs
//! rings/current/LENDER_HOLD.md §3.2-3.4).

use axum::http::header;
use axum::response::{IntoResponse, Response};

use super::limit::{Bound, House, Verdict, WINDOW};
use super::{lender_of, member_for, refusal, refuse, refuse_with, unix_now, Door, InFlight, Kind};
use crate::lend::{self, Back, Held, Lend, Mine};
use crate::network::Whereabouts;
use eudoxia_community::lend::Facing as Rules;
use svrngs_core::pass::Label;

/// How a request meets its lender's hold: counted, counted against one fewer, let in as the lender uncounted, or
/// waiting on a lock or unreadable hold.
pub(crate) enum Facing {
    Counted(Lend),
    Kept(Lend),
    Own,
    Waits(Waited),
}

/// How a request for `lend`, the lender's own (`own`) or not, meets its
/// hold, if it has one.
pub(crate) fn facing(door: &Door, lend: &Lend, own: impl FnOnce() -> bool) -> Facing {
    let held = held_on(door, lend);
    // Whose it is is asked only of a held lend (the register walked, door.rs).
    let own = !matches!(held, Ok(None)) && own();
    tracing::debug!(target: "door", lend = %lend.name, own, held = ?held.as_ref().ok(), "door: how this request meets its lender's hold: counted (one fewer while they keep a place), the lender's own place uncounted, or waiting");
    match eudoxia_community::lend::facing(held, own) {
        Rules::Counted => Facing::Counted(lend.clone()),
        Rules::Own => Facing::Own,
        Rules::Waits(waited) => Facing::Waits(waited),
        Rules::Kept(others) => {
            let mut counted = lend.clone();
            counted.terms.limit = Some(others);
            Facing::Kept(counted)
        }
    }
}

/// The count for `actor` of the lend, and of the group's own number `housed` unless `own`; the lender past the limit,
/// unlimited (DESIGN §3).
pub(super) async fn ask(
    door: &Door,
    (facing, counted): (&Facing, &Lend),
    (actor, at): (&str, Whereabouts),
    reading: Option<&Label>,
    (housed, own): (Option<House>, bool),
) -> Option<(Verdict, Option<InFlight>)> {
    // Every way in is judged by its group first (house.rs), so a group narrows them all; never the lender's own use.
    tracing::debug!(target: "door", actor, lend = %counted.name, ?housed, own, "door: a use counted, under its group's number unless the lender's own");
    let housed = housed.filter(|_| !own);
    let asked = door
        .using
        .ask((counted, None, housed), actor, at, reading)
        .await;
    let full = matches!(asked, Some((Verdict::Full { .. }, _)));
    if !(full && matches!(facing, Facing::Counted(_)) && own) {
        return asked;
    }
    tracing::debug!(target: "door", actor, lend = %counted.name, "door: its lender's own request, past the limit, let in and counted — a lender is never refused by their own limit");
    let mut unlimited = counted.clone();
    unlimited.terms.limit = None;
    door.using
        .ask((&unlimited, None, None), actor, at, None)
        .await
}

/// Why one group a person asked through didn't let them in: its settings shut them, or its own number is full.
pub(crate) enum Barred {
    Shut(super::house::Shut),
    Full(u32, std::num::NonZeroU16),
}

/// Each group a person asked through and why it didn't let them in, in the order asked.
pub(crate) type Refusals = Vec<(String, Barred)>;

/// Each group as it judged the person, in the order asked: let in under its own number, or shut.
pub(crate) type Judged = Vec<(String, Result<House, super::house::Shut>)>;

/// Each of `groups` as it judges `person` (a guest if `guest`) using `lend`; the lender's own use judged by none.
pub(super) async fn judged(
    door: &Door,
    lend: &Lend,
    groups: Vec<String>,
    (person, guest, own): (&str, bool, bool),
) -> Judged {
    let mut judged = Vec::new();
    for group in groups {
        let through = match own {
            true => Ok((group.clone(), None)),
            false => super::house::through(door, lend, (&group, guest), person).await,
        };
        judged.push((group, through));
    }
    judged
}

/// [`ask`] through each group `judged` lets in; of two or more, counted in one step ([`super::Using::through`]).
pub(super) async fn ask_through(
    door: &Door,
    faced: (&Facing, &Lend),
    asker: (&str, Whereabouts),
    mut reading: Option<&Label>,
    (judged, own): (Judged, bool),
) -> Result<(String, Option<(Verdict, Option<InFlight>)>), Refusals> {
    let groups: Vec<String> = judged.iter().map(|(g, _)| g.clone()).collect();
    let mut barred = Vec::new();
    if let ([_, _, ..], false) = (&judged[..], own) {
        let mut houses_in = Vec::new();
        for (group, judged) in judged {
            match judged {
                Ok(house) => houses_in.push(house),
                Err(shut) => barred.push((group, Barred::Shut(shut))),
            }
        }
        let theirs = (houses_in, groups.clone());
        let Some(asked) = door.using.through(faced.1, theirs, asker, reading).await else {
            return Ok((groups[0].clone(), None));
        };
        match asked {
            Ok((group, verdict, held)) => {
                tracing::debug!(target: "door", actor = asker.0, lend = %faced.1.name, group, ?verdict, "door: answered through this group: let in, or refused by the lender's own number");
                return Ok((group, Some((verdict, held))));
            }
            Err(full) => barred.extend(full.into_iter().filter_map(|(g, v)| match v {
                Verdict::Full { using, limit, .. } => Some((g, Barred::Full(using, limit))),
                _ => None,
            })),
        }
        barred.sort_by_key(|(g, _)| groups.iter().position(|h| h == g));
    } else {
        for (group, judged) in judged {
            let housed = match judged {
                Ok(house) => house,
                Err(shut) => {
                    barred.push((group, Barred::Shut(shut)));
                    continue;
                }
            };
            let asked = ask(door, faced, asker, reading, (Some(housed), own)).await;
            tracing::debug!(target: "door", actor = asker.0, lend = %faced.1.name, group, "door: a use counted through one of the person's groups, the next only if its number is full");
            match asked {
                Some((
                    Verdict::Full {
                        using,
                        limit,
                        whose: Bound::House,
                    },
                    _,
                )) => {
                    // An app's read was counted by this ask, so the next group doesn't count it again.
                    reading = None;
                    barred.push((group, Barred::Full(using, limit)));
                }
                asked => return Ok((group, asked)),
            }
        }
    }
    let refused: Vec<_> = barred.iter().map(|(g, _)| g).collect();
    tracing::debug!(target: "door", actor = asker.0, lend = %faced.1.name, ?refused, "door: refused — none of the person's groups lets them in");
    Err(barred)
}

/// The lender's name where they keep a place, for the words of someone past
/// the others' limit ([`super::busy_words`]).
pub(crate) fn keeps(door: &Door, facing: &Facing) -> Option<String> {
    let kept = matches!(facing, Facing::Kept(_));
    tracing::debug!(target: "door", kept, "door: whether its lender keeps a place, named in the words of someone past the others' limit");
    kept.then(|| lender(door))
}

/// `lend`'s hold as a list tells it; an unreadable one is listed as a lock with no end, never left out, so its lender's
/// row keeps the way out.
pub(crate) fn listed(door: &Door, lend: &Lend) -> Option<lend::Using> {
    let held = held_on(door, lend);
    tracing::debug!(target: "door", lend = %lend.name, held = ?held.as_ref().ok(), "door: its hold as a list tells it, one that can't be read listed as a lock with no end");
    let (back, held) = match held {
        Ok(held) => held.map(|(m, held)| (Some(m.back), held))?,
        Err(_) => (None, Held::Lock),
    };
    Some(lend::Using { back, held })
}

/// Whose lend it is, by name, as the words say it.
fn lender(door: &Door) -> String {
    lender_of(door).map_or("Its lender".into(), |p| p.to_string())
}

/// The hold on `lend` now and what it does, or none; a hold that can't be
/// read is said as a fault by [`refused`], never read as none.
pub(crate) fn held_on(door: &Door, lend: &Lend) -> Result<Option<(Mine, Held)>, lend::LendError> {
    let mine = lend::mine(&door.data_dir, lend.counted_as(), unix_now())?;
    Ok(mine.map(|m| (m, Held::of(lend.terms.limit))))
}

/// Whether `person`, asking through `group`, is the person this computer's
/// key stands as there: the lender, who never waits on their own hold.
pub(crate) fn lenders_own(door: &Door, group: &str, person: &str) -> bool {
    super::Here::now(&door.rail).lenders_own(group, person)
}

/// The hold that cuts `device`'s use of `lend` once it outlasts the lock by [`WINDOW`], asked each sweep; an unreadable
/// hold cuts at once (ARCH 6).
pub(crate) fn past_grace(door: &Door, lend: &Lend, device: Option<&str>) -> Option<Waited> {
    let live = super::udp::live(door, lend).unwrap_or_else(|_| lend.clone());
    let (mine, held) = match held_on(door, &live) {
        Ok(Some((mine, held))) => (Ok(mine), held),
        Ok(None) => return None,
        Err(e) => (Err(e), Held::Lock),
    };
    let standing = device.and_then(|d| member_for(&door.rail, &live, d));
    let own = standing.is_some_and(|(g, m)| lenders_own(door, &g, &m.person_key));
    let end = mine.as_ref().ok().map(|m| m.from + WINDOW.as_secs() as i64);
    let cut = eudoxia_community::lend::cut(held, own, end, unix_now());
    tracing::debug!(target: "door", lend = %lend.name, device, own, ?held, ?end, cut, "door: a use cut once its lender's lock is past its grace; never the lender's own, nor under one place, by the community profile's rules");
    cut.then_some(mine)
}

/// A hold someone waits on: as kept, or why it can't be read.
pub(crate) type Waited = Result<Mine, lend::LendError>;

/// What one waiting on `lend`'s lock is told: who uses it, when it is back, seconds for `Retry-After`; a link holder,
/// that it works (LENDER_HOLD §3.6).
pub(crate) fn words(
    door: &Door,
    lend: &Lend,
    mine: &Waited,
    linked: bool,
) -> (String, Option<i64>) {
    let (by, name) = (lender(door), &lend.name);
    tracing::debug!(target: "door", lend = %name, mine = ?mine.as_ref().ok(), "door: refused — its lender is using it whole, or whether they are cannot be read");
    let (when, wait) = match mine.as_ref().map(|m| m.back) {
        Err(e) => {
            tracing::warn!(target: "door", lend = %name, error = %e, "door: whether its lender is using it cannot be read");
            let said = format!("{by}’s computer can’t read whether they are using {name}.");
            return (format!("{said} Try again later."), None);
        }
        Ok(Back::Done) => ("until they’re done. Try again later.".into(), None),
        Ok(Back::At(at)) => {
            let wait = (at - unix_now().unwrap_or(at)).max(1);
            (format!("now. It’s back in {}.", about(wait)), Some(wait))
        }
    };
    let link = if linked {
        " Your link still works."
    } else {
        ""
    };
    (format!("{by} is using {name} {when}{link}"), wait)
}

/// [`words`] as the door's answer: `using`, 503, with the hold's end and lender's name for a page ([`crate::origin`]);
/// an unreadable hold, a fault.
pub(crate) fn refused(door: &Door, lend: &Lend, mine: Waited, linked: bool) -> Response {
    let (error, wait) = words(door, lend, &mine, linked);
    let Ok(mine) = mine else {
        return refuse(Kind::Fault, error);
    };
    let mut said = refusal(Kind::Using, error);
    (said.back, said.lender) = (Some(mine.back), Some(lender(door)));
    let said = refuse_with(said);
    let retry = wait.map(|s| [(header::RETRY_AFTER, s.to_string())]);
    (retry, said).into_response()
}

/// `secs` from now, as a person says a wait: "about a minute", "about 40
/// minutes", "about 3 hours".
fn about(secs: i64) -> String {
    let minutes = secs.unsigned_abs().div_ceil(60);
    match minutes {
        0 | 1 => "about a minute".into(),
        2..90 => format!("about {minutes} minutes"),
        _ => format!("about {} hours", minutes.div_ceil(60)),
    }
}

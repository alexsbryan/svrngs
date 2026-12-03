// SPDX-License-Identifier: AGPL-3.0-or-later
//! The door and a lender using their own lend (svrn-docs
//! rings/current/LENDER_HOLD.md §3.2-3.4): the hold read at each request
//! and sweep ([`crate::lend::mine`]), what it does decided once from the
//! lend's limit ([`Held::of`]), who waits, and the refusal's words.
//!
//! **Who waits:** everyone but the lender's own person — a request the
//! door resolved by a group, as nobody's guest, to the person key the
//! lender's own computer stands as in that group: their computers, the
//! room this computer dials as itself, and their phone, whose pass its own
//! device signed. A key's request (a borrow link) and a guest's always
//! wait. **A lock** refuses them at once, and cuts what they had open once
//! [`WINDOW`] has passed since the hold began; **one place** asks the count
//! against one fewer and cuts nothing. The lender's own use while they hold
//! it is their place, never counted.
//!
//! **With no hold** the lender's own person is counted on their lend as
//! anyone is, and never refused by its limit ([`ask`]).

use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};

use super::limit::{Verdict, WINDOW};
use super::{lender_of, member_for, unix_now, Door, InFlight, LendRefusal};
use crate::lend::{self, Back, Held, Lend, Mine};
use crate::network::Whereabouts;
use svrngs_core::pass::Label;

/// How a request meets its lender's hold: counted against the lend as it
/// reads now; counted against one fewer while they keep a place; let in as
/// the lender, their place, uncounted; or waiting, on a lock or on a hold
/// that can't be read.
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
    match (held, own) {
        (Ok(None), _) => Facing::Counted(lend.clone()),
        (Ok(Some(_)) | Err(_), true) => Facing::Own,
        (Ok(Some((mine, Held::Lock))), false) => Facing::Waits(Ok(mine)),
        (Err(e), false) => Facing::Waits(Err(e)),
        (Ok(Some((_, Held::OnePlace(others)))), false) => {
            let mut counted = lend.clone();
            counted.terms.limit = Some(others);
            Facing::Kept(counted)
        }
    }
}

/// The count asked for `actor` at `at`, through the app `reading` if one is
/// ([`super::Using::ask`]), of the lend as `facing` counts it; and where it
/// refuses them as past the limit of a lend with no hold, asked again of
/// that lend with no limit if the request is its lender's `own`: a lender
/// is counted on their own lend and never refused by its limit (DESIGN §3,
/// "Too many at once"). Whose it is walks the register, so it is asked only
/// of that refusal, and never under a hold, where [`facing`] asked it and
/// was told no. The app's read was counted by the first ask, so the second
/// names none.
pub(super) async fn ask(
    door: &Door,
    (facing, counted): (&Facing, &Lend),
    (actor, at): (&str, Whereabouts),
    reading: Option<&Label>,
    own: impl FnOnce() -> bool,
) -> Option<(Verdict, Option<InFlight>)> {
    let asked = door.using.ask((counted, None), actor, at, reading).await;
    let full = matches!(asked, Some((Verdict::Full { .. }, _)));
    if !(full && matches!(facing, Facing::Counted(_)) && own()) {
        return asked;
    }
    tracing::debug!(target: "door", actor, lend = %counted.name, "door: its lender's own request, past the limit, let in and counted — a lender is never refused by their own limit");
    let mut unlimited = counted.clone();
    unlimited.terms.limit = None;
    door.using.ask((&unlimited, None), actor, at, None).await
}

/// The lender's name where they keep a place, for the words of someone past
/// the others' limit ([`super::busy_words`]).
pub(crate) fn keeps(door: &Door, facing: &Facing) -> Option<String> {
    let kept = matches!(facing, Facing::Kept(_));
    tracing::debug!(target: "door", kept, "door: whether its lender keeps a place, named in the words of someone past the others' limit");
    kept.then(|| lender(door))
}

/// `lend`'s hold as a list tells it ([`lend::Using`]): one that can't be
/// read listed as a lock with no end, never left out, so its lender's row
/// keeps the way out.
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
    let mine = lend::mine(&door.data_dir, &lend.name, unix_now())?;
    Ok(mine.map(|m| (m, Held::of(lend.terms.limit))))
}

/// Whether `person`, asking through `group`, is the person this computer's
/// key stands as there: the lender, who never waits on their own hold.
pub(crate) fn lenders_own(door: &Door, group: &str, person: &str) -> bool {
    let me = hex::encode(door.key);
    let own = door.rail.standing_in(&me, |g| g == group);
    let own = own.is_some_and(|(_, m)| m.person_key == person);
    tracing::debug!(target: "door", group, person, own, "door: whether the asker is the person this computer stands as, the lender");
    own
}

/// The hold that cuts the use of `lend` by `device` (a member's or a pass's
/// signer's key; none for a guest's or a key's, which always wait), once
/// it has outlasted its lender's lock by [`WINDOW`], asked each sweep: work
/// already underway had that long to finish, and is told the hold's words
/// ([`refused`]). A hold that can't be read cuts at once (ARCH 6).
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
    let past = end.zip(unix_now()).is_none_or(|(e, now)| now >= e);
    tracing::debug!(target: "door", lend = %lend.name, device, own, ?held, ?end, past, "door: a use cut once its lender's lock is past its grace; never the lender's own, nor under one place");
    (!own && held == Held::Lock && past).then_some(mine)
}

/// A hold someone waits on: as kept, or why it can't be read.
pub(crate) type Waited = Result<Mine, lend::LendError>;

/// What someone waiting on `lend`'s lock is told, or on a hold that can't
/// be read: who is using it and when it is back, in words for a program,
/// and the seconds until then for `Retry-After`; a link's holder, `linked`,
/// told it still works, a member nothing of a link (LENDER_HOLD §3.6).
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

/// [`words`] as the door's answer: `using`, 503, with the hold's end and
/// the lender's name beside the words for a page to say in its reader's
/// own time ([`crate::origin`]); a hold that can't be read, a fault.
pub(crate) fn refused(door: &Door, lend: &Lend, mine: Waited, linked: bool) -> Response {
    let (error, wait) = words(door, lend, &mine, linked);
    let Ok(mine) = mine else {
        return LendRefusal::fault(error);
    };
    let body = serde_json::json!({ "error": error, "back": mine.back, "lender": lender(door) });
    let said = LendRefusal::Using.said(StatusCode::SERVICE_UNAVAILABLE, body);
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

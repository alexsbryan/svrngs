// SPDX-License-Identifier: AGPL-3.0-or-later
//! Removal as this computer's person asks it (U7; DESIGN §6): the node commits svrngs-core's [`Removal`] or
//! [`HandOnTo`]; the fold decides cut or ask.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};

use crate::iroh::{actor_key, Contact};
use crate::node::{Asking, Host};
use crate::peer_wire::RingSyncRequest;
use crate::ring_routes::told_with;
use crate::ring_sync::{ExchangeStop, To};
use crate::{
    register::Register, Command, Device, HandOnRefusal, HandOnTo, Joined, Leave, Office, Person,
    Refused, Removal, RemovalRefusal, Take, NO_BUDGET,
};

/// Where the command asks a removal.
pub const REMOVALS_ROUTE: &str = "/v1/removals";

/// Where the command asks a hand-on.
pub const HANDOVERS_ROUTE: &str = "/v1/handovers";

/// Where the command and the home page ask this computer's person's leave
/// (groups-leave), of the group a [`LeaveAsk`] names.
pub const LEAVES_ROUTE: &str = "/v1/leaves";

/// Where the command and the home page ask this computer to take the order
/// of removals a hand-on left waiting, of the group a [`LeaveAsk`] names.
pub const ACCEPTS_ROUTE: &str = "/v1/accepts";

/// What a leave asks: the group, by its id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeaveAsk {
    pub group: String,
}

/// What the command asks: the group by its id, and a person by name and,
/// of two people of one name, by when they joined (bash-same-name).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemovalAsk {
    pub group: String,
    pub person: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joined: Option<Joined>,
}

/// What happened, for the command to say.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum Outcome {
    /// The cut: the person is out.
    Out,
    /// An ask: `decides`, the person who decides removals, may make it.
    Asked { decides: Option<Person> },
    /// The person now decides removals.
    Handed,
    /// The person decides removals once they accept it on their computer.
    Offered,
    /// This computer's person decides removals now: they accepted it, or
    /// took back their own hand-on.
    Taken,
    /// No hand-on waits for this computer to accept or take back.
    NotOffered,
    /// The group's record would not count it, so nothing was written.
    Uncounted,
    /// This computer's person left the group.
    Left,
    /// This computer's person left a sources-v1 group whose order of
    /// removals they kept: nobody keeps it now, until the others recover it.
    LeftVacant,
    /// Nobody of that name is in the group.
    NotInGroup,
    /// The ask names no one person (several share the name, or none joined when it says), so nothing is written;
    /// answered with when each joined.
    Which { joined: Vec<Joined> },
    /// The person decides removals, so is not removed: they hand that on
    /// first.
    Decides,
    /// The person is the one asking: a leave, not a removal.
    Own,
    /// Only `decides` hands deciding on.
    NotDecider { decides: Option<Person> },
    /// Only the removals decider hands deciding on, and who that is couldn't be read: said at warn, never as a group
    /// nobody decides (REVIEW_FINDINGS #123).
    NotDeciderUnread,
    /// This computer is not in the group.
    NotIn,
    /// An older svrngs made the group, so nothing in it changes
    /// (`svrngs_core::made_older`).
    Older,
    /// The group's record could not be read or written here: said at warn.
    Fault,
}

impl IntoResponse for Outcome {
    fn into_response(self) -> Response {
        let status = match self {
            Outcome::Out
            | Outcome::Asked { .. }
            | Outcome::Handed
            | Outcome::Offered
            | Outcome::Taken
            | Outcome::Left
            | Outcome::LeftVacant => StatusCode::OK,
            Outcome::Fault => StatusCode::INTERNAL_SERVER_ERROR,
            _ => StatusCode::CONFLICT,
        };
        (status, Json(self)).into_response()
    }
}

/// The routes, for [`crate::api::router`] to serve behind its check.
pub(crate) fn router(asking: Asking) -> Router {
    Router::new()
        .route(REMOVALS_ROUTE, post(remove))
        .route(HANDOVERS_ROUTE, post(hand_over))
        .route(LEAVES_ROUTE, post(leave))
        .route(ACCEPTS_ROUTE, post(take))
        .with_state(asking)
}

/// The person who decides removals in `register`.
fn decides(register: &Register) -> Option<Person> {
    let keeper = register.keeper.as_ref()?;
    register.members.get(keeper).map(|m| m.person.clone())
}

async fn remove(State(at): State<Asking>, Json(asked): Json<RemovalAsk>) -> Outcome {
    let Ok(person) = Person::parse(&asked.person) else {
        tracing::debug!(target: "removal", ?asked, "removal: refused — the name asked is no name, so nobody of it is in the group");
        return Outcome::NotInGroup;
    };
    let joined = asked.joined;
    cut(at, &asked.group, &Removal { person, joined }).await
}

/// This computer's person leaves (svrngs-core's [`Leave`]): the group stays held but nobody stands in it here; no
/// round, sync or lend. Nothing deleted.
async fn leave(State(at): State<Asking>, Json(asked): Json<LeaveAsk>) -> Outcome {
    let me = Leave(at.host.actor.clone());
    cut(at, &asked.group, &me).await
}

/// Writes `command` (a removal or leave) in `group`; the cut is told once, with what it covers ([`tell`]), to computers
/// the round wouldn't reach (#179).
async fn cut<C: Command<Refusal = RemovalRefusal>>(
    at: Asking,
    group: &str,
    command: &C,
) -> Outcome {
    let rail = &at.host.rail;
    let Ok(before) = rail.register(group) else {
        tracing::warn!(target: "removal", group, "removal: the group's register cannot be read");
        return Outcome::Fault;
    };
    let recorded = match rail.commit(group, command) {
        Ok(Ok(recorded)) => recorded,
        Ok(Err(refused)) => {
            tracing::debug!(target: "removal", group, ?refused, "removal: refused");
            return match refused {
                Refused::Older => Outcome::Older,
                Refused::NoStanding => Outcome::NotIn,
                Refused::Uncounted(_) => Outcome::Uncounted,
                // A removal is an authority act, which commit never paces, and far within a line's bound.
                Refused::Paced { .. } | Refused::TooMany | Refused::TooLarge => Outcome::Fault,
                Refused::Command(RemovalRefusal::NotInGroup) => Outcome::NotInGroup,
                Refused::Command(RemovalRefusal::Which(joined)) => Outcome::Which { joined },
                Refused::Command(RemovalRefusal::Keeps) => Outcome::Decides,
                Refused::Command(RemovalRefusal::Own) => Outcome::Own,
            };
        }
        Err(e) => {
            tracing::warn!(target: "removal", group, error = %e, "removal: the group's record cannot be written");
            return Outcome::Fault;
        }
    };
    let Ok(after) = rail.register(group) else {
        tracing::warn!(target: "removal", group, "removal: written, and the register cannot be read back");
        return Outcome::Fault;
    };
    let cut: Vec<String> = after
        .removed
        .keys()
        .filter(|k| !before.removed.contains_key(*k))
        .cloned()
        .collect();
    let left = cut.contains(&at.host.actor);
    tracing::debug!(target: "removal", group, written = recorded.lines().len(), ?cut, left,
        "removal: written — the cut when this computer decides or leaves, else an ask; the round woken");
    if cut.is_empty() {
        return Outcome::Asked {
            decides: decides(&after),
        };
    }
    // The computers cut are told now, each at the relay named before the cut; the rest hear by the round, a leave's
    // until each has answered (#190).
    let computers = (before.members.into_iter())
        .filter(|(k, m)| m.device == Device::Computer && *k != at.host.actor && cut.contains(k))
        .map(|(k, m)| (k, m.relay))
        .collect();
    let (host, group) = (at.host.clone(), group.to_string());
    tokio::spawn(async move { tell(&host, &group, computers).await });
    match (left, after.office) {
        (true, Office::Vacant) => Outcome::LeftVacant,
        (true, _) => Outcome::Left,
        _ => Outcome::Out,
    }
}

/// Tells each of `computers` the signed cut with what it covers ([`told`]), all at once; returns those that answered,
/// so the round retells only the rest.
pub(crate) async fn tell(
    host: &Host,
    group: &str,
    computers: Vec<(String, Option<svrngs_core::relay::Url>)>,
) -> Vec<String> {
    let told = computers.into_iter().filter_map(|(actor, relay)| {
        let Some(key) = actor_key(&actor) else {
            tracing::debug!(target: "removal", group, actor, "removal: the removed key is no computer's address, so it is not told");
            return None;
        };
        Some(async move {
            let at = (&host.meeting(group), host.held.borrow().tier);
            let contact = Contact::named(key, at, relay.as_ref());
            let told = told(host, group, (&*host.transport, &contact)).await;
            told.inspect(|how| tracing::debug!(target: "removal", group, actor, how, "removal: a computer told the cut"))
                .inspect_err(|e| tracing::warn!(target: "removal", group, actor, error = e, "removal: a computer not told the cut with what it covers, so it is asked again, never sent the cut alone"))
                .is_ok()
                .then_some(actor)
        })
    });
    let answered = n0_future::join_all(told.collect::<Vec<_>>()).await;
    answered.into_iter().flatten().collect()
}

/// Tells the computer at `to` the cut and what it covers (#211), one budget at a time until its digest covers it,
/// taking none of its acts.
async fn told(host: &Host, group: &str, to: To<'_>) -> Result<&'static str, String> {
    let (mut ops, mut theirs) = (Vec::new(), None);
    loop {
        let request = RingSyncRequest {
            namespace: group.to_string(),
            digest: host.rail.digest(group).map_err(|e| e.to_string())?,
            ops,
        };
        let answer = match crate::ring_sync::post(to, &request).await {
            Ok(answer) => answer.digest,
            Err(ExchangeStop::Refused { .. }) => return Ok("it refused this computer"),
            Err(
                stop @ (ExchangeStop::Asleep(_)
                | ExchangeStop::Late(_)
                | ExchangeStop::Unreached(_)
                | ExchangeStop::Here(_)),
            ) => return Err(stop.to_string()),
        };
        tracing::debug!(target: "removal", group, sent = request.ops.len(), "removal: a computer asked its digest, or sent the cut's chain it lacked");
        if theirs.as_ref() == Some(&answer) {
            return Err("its digest did not move with the acts sent".into());
        }
        let lacks = host.rail.ops_missing_from_within(group, &answer, NO_BUDGET);
        let Some(next) = told_with(lacks.map_err(|e| e.to_string())?.0, &host.actor, group) else {
            return Ok("its digest covers the cut");
        };
        (ops, theirs) = (next, Some(answer));
    }
}

async fn hand_over(State(at): State<Asking>, Json(asked): Json<RemovalAsk>) -> Outcome {
    let Ok(person) = Person::parse(&asked.person) else {
        tracing::debug!(target: "removal", ?asked, "removal: refused — the name asked is no name, so nobody of it is in the group");
        return Outcome::NotInGroup;
    };
    let group = asked.group.as_str();
    let joined = asked.joined;
    // A sources-v1 group's hand-on waits on its recipient's Accept.
    let written = |r: Register| match r.office {
        Office::Pending { .. } => Outcome::Offered,
        _ => Outcome::Handed,
    };
    handing(&at, group, &HandOnTo { person, joined }, written)
}

/// This computer takes the order of removals a hand-on left waiting (svrngs-core's [`Take`]): its own yes, or its
/// taking back its own. Person-only.
async fn take(State(at): State<Asking>, Json(asked): Json<LeaveAsk>) -> Outcome {
    let me = Take(at.host.actor.clone());
    handing(&at, &asked.group, &me, |_| Outcome::Taken)
}

/// `command`, a hand-on or a take, written in `group`, and what happened:
/// `written` of the register after it, once written.
fn handing<C: Command<Refusal = HandOnRefusal>>(
    at: &Asking,
    group: &str,
    command: &C,
    written: impl FnOnce(Register) -> Outcome,
) -> Outcome {
    let rail = &at.host.rail;
    let outcome = match rail.commit(group, command) {
        Ok(Ok(_)) => match rail.register(group) {
            Ok(register) => written(register),
            Err(e) => {
                tracing::warn!(target: "removal", group, error = %e, "removal: written, and the register cannot be read back");
                Outcome::Fault
            }
        },
        Ok(Err(Refused::Older)) => Outcome::Older,
        Ok(Err(Refused::NoStanding)) => Outcome::NotIn,
        Ok(Err(Refused::Uncounted(_))) => Outcome::Uncounted,
        // A hand-on, accept or leave is an authority act, which commit never paces, and far within a line's bound.
        Ok(Err(Refused::Paced { .. } | Refused::TooMany | Refused::TooLarge)) => Outcome::Fault,
        Ok(Err(Refused::Command(HandOnRefusal::NotInGroup))) => Outcome::NotInGroup,
        Ok(Err(Refused::Command(HandOnRefusal::Which(joined)))) => Outcome::Which { joined },
        Ok(Err(Refused::Command(HandOnRefusal::NotOffered))) => Outcome::NotOffered,
        Ok(Err(Refused::Command(HandOnRefusal::NotKeeper))) => match rail.register(group) {
            Ok(register) => Outcome::NotDecider {
                decides: decides(&register),
            },
            Err(e) => {
                tracing::warn!(target: "removal", group, error = %e,
                    "removal: a hand-on refused, and the register that names who decides cannot be read");
                Outcome::NotDeciderUnread
            }
        },
        Err(e) => {
            tracing::warn!(target: "removal", group, error = %e, "removal: the group's record cannot be written");
            Outcome::Fault
        }
    };
    tracing::debug!(target: "removal", group, ?outcome, "removal: a hand-on or a take asked; the round woken when written");
    outcome
}

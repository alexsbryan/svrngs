// SPDX-License-Identifier: AGPL-3.0-or-later
//! Joining a group by its link, in one place for `svrngs join` and the home page (arch-command (a)); the command keeps
//! the relay wait and its words.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};

use crate::folder::carried::Handled;
use crate::group::{self, Name, Seed};
use crate::iroh::{EndpointAddr, PublicKey};
use crate::link::{Link, Token};
use crate::node::{Asking, Host};
use crate::redeem::{ask, redeem, AskRequest, Asked, RedeemError, RedeemRequest, Redeemed};
use crate::{register::Standing, Device, Person};
use iroh::TransportAddr;

/// The issuer's computer, as iroh names it.
pub fn key(token: &Token) -> PublicKey {
    PublicKey::from_bytes(token.issuer.as_bytes())
        .expect("the token's key was checked as iroh checks one (iroh-base key.rs:122-127)")
}

/// How the issuer's computer is dialled: its key, and every relay the
/// token carries (relay fallbacks).
pub fn addr(token: &Token) -> EndpointAddr {
    let relays = token
        .relays
        .iter()
        .map(|r| TransportAddr::Relay(r.clone().into()));
    EndpointAddr::from_parts(key(token), relays)
}

/// A join that let this computer in, or found it in already.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entered {
    /// Let in by the link's issuer, as `person`.
    In { seed: Seed, person: Name },
    /// This computer holds the group already; nothing was redeemed.
    AlreadyIn(Seed),
}

/// Why a join did not let this computer in, in the home page's words (arch-command (c)); the command says each in its
/// own, told as [`Outcome::Not`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum NotJoined {
    #[error("This link lets nobody new in: ask whoever sent it for a new one.")]
    LinkRefused,
    #[error("Someone in {group} already goes by {holder}, so you were not let in as them. If that’s you, press “Add your phone or another computer” on a computer already in {group}, and paste that link here. Else join under another name.")]
    NameTaken { holder: Name, group: Name },
    #[error("This computer is online, but the computer that sent this link did not answer. It may be off: try again later.")]
    IssuerAway,
    /// This computer reached no relay within [`crate::node::ONLINE_WAIT`], so the link's computer had no way to answer.
    #[error("This computer isn’t online yet, so it couldn’t reach the computer that sent this link. Check your internet connection, then try again.")]
    Offline,
    #[error("This computer cannot keep {group} on its disk.")]
    Keep { group: Name },
    /// This computer left the group, or was removed, and its one key never
    /// stands again (groups-leave; DESIGN §6, "Leaving a group").
    #[error("You’re no longer in {group} on this computer, and you can’t join it again from here yet. Join from your phone or another computer instead.")]
    Left { group: Name },
    /// The link ended, and its computer holds this join as an ask until its person lets it in (redeem.rs `hold`).
    #[error("This invitation to {group} ended, so the person who sent it has to let you in. Send them this code: {code}. You’ll join once they do.")]
    Asked { code: String, group: Name },
    /// Its sender's computer did not answer, and they are in `groups` with this computer: which one it is for is not guessed.
    #[error("You’re already in {} with {person}. If this invitation is for another group, try again once {person}’s computer is on.", groups.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>().join(", "))]
    InWith {
        person: String,
        groups: Vec<(String, Name)>,
    },
    /// An older svrngs made the group, so nobody joins it now (svrn-docs
    /// EUDOXIA_JUDGE §2a).
    #[error("{}", svrngs_core::made_older(group.as_str()))]
    Older { group: Name },
}

impl Host {
    /// What `link` is for, asked of its issuer once online, the seed believed only if it hashes to the named group;
    /// holds no link relay.
    pub async fn asked(&self, link: &Link) -> Result<(Asked, Seed), NotJoined> {
        // Dialled before its relay was reached, a computer behind a hotspot got no answer (svrn-docs first-home-run, B1).
        let online = self.online().await;
        tracing::debug!(target: "join", online, relays = ?link.token.relays, "join: asking what a link is for, through its relays for this dial alone");
        let request = AskRequest::sign(&link.token.key(), self.rail.signer());
        let asked = ask(&*self.transport, addr(&link.token), &request).await;
        let asked = asked.map_err(|e| match (not_let_in(e, None), self.with(&link.token)) {
            (NotJoined::IssuerAway, _) if !online => {
                tracing::debug!(target: "join", "join: unanswered, and this computer reached no relay, so it is said offline");
                NotJoined::Offline
            }
            (NotJoined::IssuerAway, Some((person, groups))) => NotJoined::InWith { person, groups },
            (why, _) => why,
        })?;
        let Some(seed) = group::answered(&asked.group, &asked.seed) else {
            tracing::debug!(target: "join", group = %asked.group, "join: the issuer's answer is not believed, so nothing is redeemed");
            return Err(NotJoined::LinkRefused);
        };
        let group = || seed.name().clone();
        if seed.older() {
            tracing::debug!(target: "join", group = %seed.id(), "join: refused — an older svrngs made the group, so nothing is redeemed");
            return Err(NotJoined::Older { group: group() });
        }
        match self.rail.standing(&seed.id()) {
            Ok(Standing::Left(_)) => {
                tracing::debug!(target: "join", group = %seed.id(), "join: refused — this computer's key was cut in the group, so nothing is redeemed");
                return Err(NotJoined::Left { group: group() });
            }
            Err(e) => {
                tracing::debug!(target: "join", group = %seed.id(), error = %e, "join: whether this computer was cut in the group cannot be read here, so the issuer judges it (#181)")
            }
            Ok(_) => {}
        }
        Ok((asked, seed))
    }

    /// The person who sent `token` and the groups this computer stands in with them, by id and name; `None` with none.
    pub(crate) fn with(&self, token: &Token) -> Option<(String, Vec<(String, Name)>)> {
        let issuer = hex::encode(token.issuer.as_bytes());
        let shared = group::groups(self.rail.root())
            .into_iter()
            .filter_map(|seed| {
                let standing = self.rail.standing(&seed.id()).ok()?;
                standing.member(&self.actor)?;
                let them = standing.member(&issuer)?.person.to_string();
                Some((them, (seed.id(), seed.name().clone())))
            });
        let (people, groups): (Vec<_>, Vec<_>) = shared.unzip();
        tracing::debug!(target: "join", in_with = groups.len(), "join: the groups this computer stands in with the link's sender");
        Some((people.into_iter().next()?, groups))
    }

    /// Redeem `link` as `person`, online first ([`Host::asked`]); nothing is written until the issuer lets this
    /// computer in (PLAN §4, U2).
    pub async fn join(&self, link: &Link, person: &Name) -> Result<Entered, NotJoined> {
        let key = self.rail.signer();
        let (issuer, link_key) = (addr(&link.token), link.token.key());
        self.meet_at(&link.token.relays).await;
        let (asked, seed) = self.asked(link).await?;
        let id = seed.id();
        if group::groups(self.rail.root()).iter().any(|s| s.id() == id) {
            tracing::debug!(target: "join", group = %id, "join: this computer holds the group already, so nothing is redeemed");
            return Ok(Entered::AlreadyIn(seed));
        }
        // A device link's person is who this computer joins as, asked no name
        // (bash-devices); else the name given.
        let person = asked.person.unwrap_or_else(|| Person::from(person.clone()));
        tracing::debug!(target: "join", group = %id, %person, "join: redeeming as this person");
        let request = RedeemRequest::sign(
            &link_key,
            key,
            &id,
            &asked.invite,
            &person,
            Device::Computer,
        );
        let redeemed = redeem(&*self.transport, issuer.clone(), &request)
            .await
            .map_err(|e| not_let_in(e, Some(seed.name())))?;
        tracing::debug!(target: "join", group = %id, redeemed = ?redeemed, "join: let in");
        // Kept as the node keeps a group, as `new` keeps it (Host::keep_group),
        // the link's relays where an old group meets until its keeper names them.
        let kept = self.keep_group(&seed, link.origin.as_ref(), &link.token.relays);
        kept.map_err(|why| {
            tracing::debug!(target: "join", group = %id, why, "join: refused — the group cannot be kept here");
            NotJoined::Keep { group: seed.name().clone() }
        })?;
        if link.origin.is_none() {
            tracing::debug!(target: "join", group = %id, "join: a client's link, so no origin is kept");
        }
        let synced = self.sync_with(&id, &issuer).await;
        // Where the group meets, from the record the sync brought, decided now: till then only the link's relays were
        // known, and the next round is a minute off.
        self.refresh();
        self.decide(None).await;
        match &synced.stop {
            None => {
                tracing::debug!(target: "join", group = %id, pulled = synced.pulled, "join: synced once from the issuer")
            }
            Some(stop) => {
                tracing::warn!(target: "join", group = %id, stop = ?stop, pulled = synced.pulled, "join: let in, and the first sync stopped; the round carries on")
            }
        }
        if matches!(redeemed, Redeemed::AlreadyIn) {
            tracing::debug!(target: "join", group = %id, "join: the issuer says this key stood already; this computer now keeps its copy");
        }
        let person = person.name().clone();
        Ok(Entered::In { seed, person })
    }
}

/// The issuer did not let this computer in: it refused, or never answered.
fn not_let_in(e: RedeemError, group: Option<&Name>) -> NotJoined {
    tracing::debug!(target: "join", error = %e, "join: not let in");
    match (e, group.cloned()) {
        (RedeemError::Refused(_), _) => NotJoined::LinkRefused,
        (RedeemError::Asked(code), Some(group)) => NotJoined::Asked { code, group },
        (RedeemError::NameTaken(holder), Some(group)) => NotJoined::NameTaken { holder, group },
        (RedeemError::Cut, Some(group)) => NotJoined::Left { group },
        // Only a redemption answers that a name is taken, or that the key was cut (#181): to an ask either is an
        // answer this build cannot read.
        (RedeemError::Unjudged | RedeemError::NoAnswer(_), _) | (_, None) => NotJoined::IssuerAway,
    }
}

/// Where the command asks a join of the svrngs running here (join-while-running): `POST /v1/joins`, behind the record's
/// checks ([`crate::api::router`]).
pub const JOINS_ROUTE: &str = "/v1/joins";

/// What the command asks: the whole link, and the person it joins as.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoinAsk {
    pub link: String,
    pub person: String,
}

/// What came of a join here, for the command to say (cli.rs `Said`, `Refusal`): in, or held already, with seed, person
/// and folder; or why not, tagged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum Outcome {
    In {
        seed: String,
        person: Name,
        dir: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        placed: Option<String>,
    },
    AlreadyIn {
        seed: String,
        dir: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        placed: Option<String>,
    },
    #[serde(untagged)]
    Not(NotJoined),
}

impl IntoResponse for Outcome {
    fn into_response(self) -> Response {
        let status = match self {
            Outcome::In { .. } | Outcome::AlreadyIn { .. } => StatusCode::OK,
            _ => StatusCode::CONFLICT,
        };
        (status, Json(self)).into_response()
    }
}

/// The route, for [`crate::api::router`] to serve behind its checks.
pub(crate) fn router(asking: Asking) -> Router {
    Router::new()
        .route(JOINS_ROUTE, post(joined_here))
        .route(crate::home::LINKS_ROUTE, post(crate::home::link))
        .route(group::NEW_ROUTE, post(made_here))
        .with_state(asking)
}

/// `POST /v1/new`: a group made by the svrngs running here for the
/// command's `new` ([`Asking::made`]), or why not, refused as the record
/// refuses.
async fn made_here(State(at): State<Asking>, Json(asked): Json<group::NewAsk>) -> Response {
    match at.made(asked).await {
        Ok(made) => Json(made).into_response(),
        Err(why) => not_taken(StatusCode::CONFLICT, "not_made", why),
    }
}

/// An ask the record cannot take, in the record's one refusal shape.
fn not_taken(status: StatusCode, kind: &str, error: String) -> Response {
    tracing::debug!(target: "join", kind, "join: an ask the record cannot take");
    crate::api::refuse(status, kind, error)
}

/// `POST /v1/joins`: the link's group joined here as the home page does, nothing written until its issuer lets this
/// computer in; its folder placed.
async fn joined_here(State(at): State<Asking>, Json(asked): Json<JoinAsk>) -> Handled {
    let link = crate::borrow::joining(&asked.link).map_err(|why| {
        let why = why.unwrap_or("That is not a whole link: paste all of it, to its end.".into());
        not_taken(StatusCode::BAD_REQUEST, "no_link", why)
    })?;
    let person = Name::parse(&asked.person).map_err(|why| why.to_string());
    let person = person.map_err(|why| not_taken(StatusCode::BAD_REQUEST, "no_name", why))?;
    let entered = at.host.join(&link, &person).await.map_err(|why| {
        tracing::debug!(target: "join", why = %why, "join: not let in, for the command");
        Outcome::Not(why).into_response()
    })?;
    let (seed, person) = match entered {
        Entered::In { seed, person } => (seed, Some(person)),
        Entered::AlreadyIn(seed) => (seed, None),
    };
    tracing::debug!(target: "join", group = %seed.id(), ?person, "join: answered the command's join, by the svrngs running here");
    let (dir, placed) = at.door.folders.place(&seed);
    let (dir, placed) = (dir.display().to_string(), placed.err());
    let seed = seed.to_text();
    Ok(match person {
        Some(person) => Outcome::In {
            seed,
            person,
            dir,
            placed,
        },
        None => Outcome::AlreadyIn { seed, dir, placed },
    }
    .into_response())
}

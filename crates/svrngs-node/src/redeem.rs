// SPDX-License-Identifier: AGPL-3.0-or-later
//! Redeeming a link (DESIGN §6; PLAN §4, U2): a joiner asks, then redeems on [`Alpn::Redeem`]; membership's fold
//! decides; refusals say one sentence.

use std::path::Path;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Extension, Json};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::invite::Unminted;
use crate::iroh::{Alpn, Dialer, EndpointAddr, Net};
use crate::node::{Asking, Host};
use crate::register::Standing;
use crate::ring_routes::err;
use crate::{actor_of, Name, NotAName, OpId, Person, RailError, RingRail, Visit};
use std::collections::BTreeMap;
use svrngs_core::RedeemRefusal;
use svrngs_core::{Admission, Invited};

pub use svrngs_core::joining::{AskRequest, Asked, RedeemRequest};

/// The redemption's path.
const ROUTE: &str = "/redeem";

/// The ask's path.
const ASK_ROUTE: &str = "/ask";

/// A guest's link's path (guests-link).
const VISIT_ROUTE: &str = "/visit";

/// How the issuer's node reads a group's seed from its directory to answer an ask; `Ok(None)` when none is kept there.
/// The command's, handed in at start.
pub type SeedText = fn(&Path) -> Result<Option<String>, String>;

/// The one answer to every refusal: it names no group and no reason.
pub const REFUSAL: &str = "this link lets nobody in";

/// The answer when the issuer's node could not judge — its own journal
/// unreadable — which is not the link's fault and is not a refusal.
pub const UNJUDGED: &str = "the computer that sent this link cannot let anyone in just now";

/// What a redemption did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Redeemed {
    /// The `Admit` this node wrote.
    Admitted(OpId),
    /// The key stood already; nothing was written.
    AlreadyIn,
}

/// Why the issuer's node did not admit the joiner — one per check, each
/// traced, and answered as [`REFUSAL`] but for [`NotAdmitted::Unjudged`].
#[derive(Debug)]
enum NotAdmitted {
    /// The request did not come on an iroh stream.
    NoDialer,
    /// The key presented is not the key that dialled.
    NotTheDialer,
    /// The link's key did not sign the request.
    LinkUnsigned,
    /// The person's name does not parse; answered with why.
    NotAName(NotAName),
    /// This node holds no such group, or holds it with no seed.
    NotHeld,
    /// Asked, no group held here holds this node's `Invite` naming the link's key.
    NoInvite,
    /// The redemption's decider refused it ([`svrngs_core::Redeem`]).
    Decided(RedeemRefusal),
    /// This node could not read its own journal.
    Unjudged(RailError),
    /// The interpreter would not count the `Visit`, so nothing is written:
    /// past a bound, or none of this computer's slots free.
    Uncounted,
    /// An ended link's redemption held as an ask, with its code ([`Host::hold`]).
    Asked(String),
}

/// What a guest's page presents (GUESTS §5): a fresh ask proving it holds the link and dials as its key, and the name
/// the guest gives.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisitRequest {
    pub ask: AskRequest,
    pub guest: String,
    /// The visit key's consent to be this computer's guest
    /// ([`svrngs_core::visit_consent_message`]).
    pub consent: String,
}

/// The ask and redemption routes, served on [`Alpn::Redeem`] to any dialer.
pub(crate) fn router(at: Asking) -> axum::Router {
    axum::Router::new()
        .route(ASK_ROUTE, post(ask_route))
        .route(ROUTE, post(redeem_route))
        .route(VISIT_ROUTE, post(visit_route))
        .with_state(at)
}

async fn ask_route(
    State(at): State<Asking>,
    dialer: Option<Extension<Dialer>>,
    axum::extract::Query(welcome): axum::extract::Query<Welcome>,
    Json(req): Json<AskRequest>,
) -> Response {
    let asked = serve_ask(&at, dialer.map(|Extension(d)| d.actor()), &req);
    let asked = asked.and_then(|asked| {
        if !welcome.native.unwrap_or(false) { return Ok(serde_json::json!(asked)); }
        let (_, inviter) = at.host.own_person(&asked.group).map_err(|_| NotAdmitted::NotHeld)?;
        tracing::debug!(target: "redeem", group = %asked.group, "redeem: native welcome, no admission");
        Ok(serde_json::json!({ "asked": asked, "inviter": inviter }))
    });
    answer("ask", &req.key, asked)
}

#[derive(serde::Deserialize)]
struct Welcome {
    native: Option<bool>,
}

async fn redeem_route(
    State(at): State<Asking>,
    dialer: Option<Extension<Dialer>>,
    Json(req): Json<RedeemRequest>,
) -> Response {
    let redeemed = serve_redeem(&at.host, dialer.map(|Extension(d)| d.actor()), &req);
    answer("redeem", &req.key, redeemed)
}

async fn visit_route(
    State(at): State<Asking>,
    dialer: Option<Extension<Dialer>>,
    Json(req): Json<VisitRequest>,
) -> Response {
    let visited = serve_visit(&at, dialer.map(|Extension(d)| d.actor()), &req);
    answer("visit", &req.ask.key, visited)
}

/// A guest's link redeemed: claimed once, then a `Visit` written opening this computer's lends for the link's length;
/// the interpreter alone decides.
fn serve_visit(
    at: &Asking,
    dialer: Option<String>,
    req: &VisitRequest,
) -> Result<serde_json::Value, NotAdmitted> {
    parse_ask(dialer.as_deref(), &req.ask)?;
    let guest = Name::kept(req.guest.clone()).map_err(NotAdmitted::NotAName)?;
    let unjudged = |e: &dyn std::fmt::Display| NotAdmitted::Unjudged(RailError::Io(e.to_string()));
    let now = (crate::door::unix_now()).ok_or(NotAdmitted::Unjudged(RailError::Clock))?;
    let (group, length, _) =
        (at.host.claim_visit(&req.ask.link, now)).ok_or(NotAdmitted::NoInvite)?;
    let (rail, group) = (&at.host.rail, group.as_str());
    let host = match at.host.own_person(group) {
        Ok((_, host)) => host,
        Err(Unminted::NotIn) => return Err(NotAdmitted::NotHeld),
        Err(e) => return Err(unjudged(&e)),
    };
    let lends = crate::lend::all(&at.door.data_dir).map_err(|e| unjudged(&e))?;
    // What the door opens to this group's guest: the Visit stays in its record; other groups' lends stay theirs.
    let lent: BTreeMap<String, String> = (lends.into_iter().flatten())
        .filter(|l| l.guests_own() && l.reaches(group))
        .map(|l| (l.name.as_str().to_string(), l.kind.as_str().to_string()))
        .collect();
    let visit = Visit {
        guest: Person::from(guest),
        key: req.ask.key.clone(),
        opens: [(actor_of(rail.signer()), lent.keys().cloned().collect())].into(),
        until: now + length,
        consent: req.consent.clone(),
        under: None,
    };
    let (id, until) = (recorded(rail, group, &visit)?, visit.until);
    tracing::debug!(target: "redeem", group, key = %req.ask.key, %id, until, ?lent,
        "redeem: a guest's link redeemed and its Visit written, as the interpreter counts it");
    // Its version, so a guest's page knows this door takes a holder's link.
    let version = crate::version::VERSION;
    Ok(serde_json::json!({ "host": host, "until": until, "lent": lent, "version": version }))
}

/// `visit` written, or [`NotAdmitted::Uncounted`] with nothing written: the commit refuses, under the write lock, a
/// line the interpreter wouldn't count.
fn recorded(rail: &RingRail, group: &str, visit: &Visit) -> Result<OpId, NotAdmitted> {
    let recorded = rail.commit_said(group, visit).map_err(|e| match e {
        RailError::Rejected(_) => NotAdmitted::Uncounted,
        e => NotAdmitted::Unjudged(e),
    })?;
    let Ok(recorded) = recorded;
    Ok(recorded.lines()[0].id.clone())
}

/// A decision as the wire carries it: what was done, [`UNJUDGED`], or the
/// one [`REFUSAL`].
fn answer<T: Serialize>(route: &str, key: &str, decided: Result<T, NotAdmitted>) -> Response {
    match decided {
        Ok(done) => (StatusCode::OK, Json(done)).into_response(),
        Err(NotAdmitted::Unjudged(e)) => {
            tracing::warn!(target: "redeem", route, error = %e,
                "redeem: could not judge — this node's own journal is unreadable");
            err(StatusCode::SERVICE_UNAVAILABLE, UNJUDGED)
        }
        Err(NotAdmitted::NotAName(why)) => {
            tracing::debug!(target: "redeem", route, key, why = ?why,
                "redeem: refused — the name is not one; answered with why, naming no group");
            err(StatusCode::FORBIDDEN, why.to_string())
        }
        Err(NotAdmitted::Decided(RedeemRefusal::Cut)) => {
            tracing::debug!(target: "redeem", route, key,
                "redeem: refused — the group cut this key, by its person's leave or a removal; answered 410, so it is said as that, never as a refused link (#181)");
            err(StatusCode::GONE, REFUSAL)
        }
        Err(NotAdmitted::Asked(code)) => {
            tracing::debug!(target: "redeem", route, key, %code, "redeem: held as an ask; answered 423 with its code");
            (StatusCode::LOCKED, code).into_response()
        }
        Err(NotAdmitted::Decided(RedeemRefusal::NameTaken(holder))) => {
            tracing::debug!(target: "redeem", route, key, %holder,
                "redeem: refused — a standing person goes by the name; answered 409 with theirs");
            err(StatusCode::CONFLICT, holder.to_string())
        }
        Err(why) => {
            tracing::debug!(target: "redeem", route, key, why = ?why,
                "redeem: refused, by the decider (`Decided`) or before it, in the one sentence every refusal shares");
            err(StatusCode::FORBIDDEN, REFUSAL)
        }
    }
}

/// The ask, as an adapter: parse ([`parse_ask`]), find this node's newest `Invite` naming the link's key, and answer
/// that group's seed as kept.
fn serve_ask(at: &Asking, dialer: Option<String>, req: &AskRequest) -> Result<Asked, NotAdmitted> {
    parse_ask(dialer.as_deref(), req)?;
    let rail = &at.host.rail;
    let found = rail.invite_for(&req.link).map_err(NotAdmitted::Unjudged)?;
    let (group, invite, person) = found.ok_or(NotAdmitted::NoInvite)?;
    let dir = rail.group_dir(&group).map_err(NotAdmitted::Unjudged)?;
    let seed = (at.seeds)(&dir)
        .map_err(|e| NotAdmitted::Unjudged(RailError::Io(e)))?
        .ok_or(NotAdmitted::NotHeld)?;
    tracing::debug!(target: "redeem", group, key = %req.key, invite = %invite, ?person,
        "redeem: asked — the link's key is named by this node's Invite; answering its group's seed, and a device link's person");
    Ok(Asked {
        group,
        seed,
        invite,
        person,
    })
}

/// An ask judged on what arrived alone: the dialer is the key asking, and
/// the link's key signed. Reads nothing, so a refused ask opens no journal.
fn parse_ask(dialer: Option<&str>, req: &AskRequest) -> Result<(), NotAdmitted> {
    presented(dialer, &req.key, || req.signed_by_link())
}

/// What both routes require before reading a request: a dialer, the request's key that dialer's, and the link's key its
/// signer, checked in that order.
fn presented(
    dialer: Option<&str>,
    key: &str,
    signed: impl FnOnce() -> bool,
) -> Result<(), NotAdmitted> {
    let dialer = dialer.ok_or(NotAdmitted::NoDialer)?;
    if dialer != key {
        return Err(NotAdmitted::NotTheDialer);
    }
    if !signed() {
        return Err(NotAdmitted::LinkUnsigned);
    }
    Ok(())
}

/// The redemption, as an adapter: parsed, its group held here, any ask met ([`Host::hold`]), then `commit` decides under the
/// write lock.
fn serve_redeem(
    host: &Host,
    dialer: Option<String>,
    req: &RedeemRequest,
) -> Result<Redeemed, NotAdmitted> {
    let rail = &host.rail;
    let person = parse_redeem(dialer.as_deref(), req)?;
    let group = req.group.as_str();
    match rail.standing(group) {
        Ok(Standing::Members(_)) => {}
        Ok(_) => return Err(NotAdmitted::NotHeld),
        Err(e) => return Err(NotAdmitted::Unjudged(e)),
    }
    let mut asks = (host.asks.lock()).unwrap_or_else(std::sync::PoisonError::into_inner);
    let admission = rail.admission(group).map_err(NotAdmitted::Unjudged)?;
    let register = admission.membership();
    let mine = (register.invites.values()).filter(|i| i.issuer == host.actor && i.key == req.link);
    let ask = asks.get(&req.key).filter(|a| a.req.link == req.link);
    let member = register.standing.contains(&req.key);
    let held = !member && ask.map_or(mine.count() > 1, |a| !a.yes);
    tracing::debug!(target: "redeem", key = %req.key, member, ?ask, held,
        "redeem: held as an ask while its key waits, or its link was opened again for another; never a member's");
    if held {
        return Err(host.hold(&mut asks, &admission, req));
    }
    let command = svrngs_core::Redeem {
        invite: req.invite.clone(),
        person,
        key: req.key.clone(),
        cosig: req.cosig.clone(),
        device: req.device,
        link: req.link.clone(),
        issuer: actor_of(rail.signer()),
    };
    match rail
        .commit_said(group, &command)
        .map_err(NotAdmitted::Unjudged)?
    {
        Ok(recorded) if recorded.is_empty() => {
            tracing::debug!(target: "redeem", group, key = %req.key,
                "redeem: the key stands already — answered success, nothing written");
            Ok(Redeemed::AlreadyIn)
        }
        Ok(recorded) => {
            let admit = recorded.lines()[0].id.clone();
            tracing::debug!(target: "redeem", group, key = %req.key, admit = %admit, device = ?req.device,
                "redeem: admitted — the Admit is written, naming the device the request named");
            Ok(Redeemed::Admitted(admit))
        }
        Err(RedeemRefusal::Uncounted) => Err(host.hold(&mut asks, &admission, req)),
        Err(why) => Err(NotAdmitted::Decided(why)),
    }
}

/// Someone held at an ended link, for this computer's person to let in: the redemption, its link's end, and their yes.
#[derive(Debug)]
pub(crate) struct Ask {
    pub req: RedeemRequest,
    ended: i64,
    pub yes: bool,
}

/// The asks this computer holds, by the asker's key, in memory: a restart forgets them, and whoever waits is held again.
pub(crate) type Asks = BTreeMap<String, Ask>;

/// This computer's say on asks, for every group's invitations, chosen on its home page (home.rs `set_terms`).
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub(crate) struct AskTerms {
    /// Days an ended invitation takes asks (0: none): 7, the operator's (2026-12-06).
    pub days: u8,
    /// Asks an invitation holds at once: 5, the operator's (2026-12-06).
    pub at_once: u8,
}

impl AskTerms {
    const FILE: &str = "ask-terms";

    /// This computer's: its file's, else the defaults.
    pub(crate) fn read(root: &Path) -> Self {
        let kept = crate::group::kept(&root.join(Self::FILE)).ok().flatten();
        let set = kept.and_then(|k| serde_json::from_str(&k).ok());
        tracing::debug!(target: "redeem", ?set, "redeem: the asks' terms its file says, else the defaults");
        set.unwrap_or(Self {
            days: 7,
            at_once: 5,
        })
    }

    pub(crate) fn keep(self, root: &Path) -> std::io::Result<()> {
        std::fs::write(root.join(Self::FILE), serde_json::to_vec(&self)?)
    }
}

/// Six digits of `key`, in hex, for the asker and the inviter to match: display only, it lets nobody in.
pub(crate) fn code(key: &str) -> String {
    let n = u32::from_str_radix(key.get(..8).unwrap_or_default(), 16).unwrap_or_default();
    format!("{:03} {:03}", n / 1000 % 1000, n % 1000)
}

/// Asks past their days dropped: now and the days in seconds, or `None` when the clock reads before 1970.
pub(crate) fn lapse(asks: &mut Asks, root: &Path) -> Option<(i64, i64)> {
    let now = crate::door::unix_now()?;
    let days = i64::from(AskTerms::read(root).days) * 86_400;
    asks.retain(|_, a| days > 0 && now < a.ended + days);
    Some((now, days))
}

impl Host {
    /// `req`, its link ended, held as an ask with its code; refused as before with no clock, days past, asks full, a
    /// device link, or joining closed.
    fn hold(&self, asks: &mut Asks, at: &Admission, req: &RedeemRequest) -> NotAdmitted {
        let root = self.rail.root();
        let invite = at.newest_invite(&self.actor, &req.link).map(|(_, i)| i);
        let open = |((now, days), i): ((i64, i64), &Invited)| days > 0 && now < i.until + days;
        let ended = (lapse(asks, root).zip(invite))
            .filter(|&w| open(w))
            .map(|(_, i)| i);
        let ended = ended.filter(|i| i.device_of.is_none()).map(|i| i.until);
        let taken = asks.values().filter(|a| a.req.link == req.link).count();
        let room = taken < usize::from(AskTerms::read(root).at_once) || asks.contains_key(&req.key);
        let closed = crate::publication::closed(self, &req.group, &req.link);
        tracing::debug!(target: "redeem", key = %req.key, ?ended, room, closed,
            "redeem: an ended link's redemption held as an ask while it takes asks, else refused as any");
        let (Some(ended), true, false) = (ended, room, closed) else {
            return NotAdmitted::Decided(RedeemRefusal::Uncounted);
        };
        let (code, req, yes) = (code(&req.key), req.clone(), false);
        asks.insert(req.key.clone(), Ask { req, ended, yes });
        NotAdmitted::Asked(code)
    }
}

/// A redemption judged on what arrived alone: the dialer is the new key, the link's key signed, and the name parses.
/// Reads nothing, so opens no journal.
fn parse_redeem(dialer: Option<&str>, req: &RedeemRequest) -> Result<Person, NotAdmitted> {
    presented(dialer, &req.key, || req.signed_by_link())?;
    Name::kept(req.person.clone())
        .map(Person::from)
        .map_err(NotAdmitted::NotAName)
}

/// Why a joiner was not let in.
#[derive(Debug, thiserror::Error)]
pub enum RedeemError {
    /// The issuer's node answered, and refused, in its words: [`REFUSAL`]
    /// from a node of this build.
    #[error("refused: {0}")]
    Refused(String),
    /// The issuer's node answered that someone in the group already goes
    /// by the name: theirs, as the group names them.
    #[error("someone in the group already goes by {0}")]
    NameTaken(Name),
    /// The issuer's node answered that the group cut the key asking: its
    /// person left or was removed, so it does not join from that computer.
    #[error("the group cut this computer's key")]
    Cut,
    /// The issuer's node answered that it could not judge: [`UNJUDGED`].
    #[error("the issuer could not judge")]
    Unjudged,
    /// The issuer's node held the redemption as an ask to join, for its person to let in: the code it answered.
    #[error("held as an ask to join, code {0}")]
    Asked(String),
    /// No answer, or one this build cannot read.
    #[error("no answer: {0}")]
    NoAnswer(String),
}

/// Ask the issuer's node at `issuer` what `req`'s link is for, dialling
/// from `net` on [`Alpn::Redeem`].
pub async fn ask(
    net: &dyn Net,
    issuer: EndpointAddr,
    req: &AskRequest,
) -> Result<Asked, RedeemError> {
    call(net, issuer, ASK_ROUTE, req).await
}

/// Present `req` to the issuer's node at `issuer`, dialling from `net`
/// on [`Alpn::Redeem`].
pub async fn redeem(
    net: &dyn Net,
    issuer: EndpointAddr,
    req: &RedeemRequest,
) -> Result<Redeemed, RedeemError> {
    call(net, issuer, ROUTE, req).await
}

/// Posts `body` to `route` on the issuer's node over a fresh [`Alpn::Redeem`] connection, uncapped, the whole within
/// [`crate::iroh::ANSWERED_WITHIN`].
async fn call<T: DeserializeOwned>(
    net: &dyn Net,
    issuer: EndpointAddr,
    route: &str,
    body: &impl Serialize,
) -> Result<T, RedeemError> {
    use crate::iroh::whole;
    let no_answer = |e: String| RedeemError::NoAnswer(e);
    let body = serde_json::to_vec(body).map_err(|e| no_answer(e.to_string()))?;
    let ask = crate::iroh::posted(route, body).map(Into::into);
    tracing::debug!(target: "redeem", route, issuer = %issuer.id.fmt_short(), "redeem: dialling the issuer by key");
    let answered = whole(net.ask_once(issuer, Alpn::Redeem, ask));
    let answer = answered.await.map_err(|e| no_answer(e.to_string()))?;
    let status = answer.status();
    tracing::debug!(target: "redeem", route, status = status.as_u16(), "redeem: the issuer answered");
    let said = answer.body();
    match status {
        StatusCode::OK => serde_json::from_slice(said)
            .map_err(|e| RedeemError::NoAnswer(format!("an answer this build cannot read: {e}"))),
        StatusCode::FORBIDDEN => Err(RedeemError::Refused(String::from_utf8_lossy(said).into())),
        StatusCode::CONFLICT => {
            let said: serde_json::Value = serde_json::from_slice(said).unwrap_or_default();
            let holder = said["error"].as_str().unwrap_or_default().to_string();
            Err(Name::kept(holder).map_or_else(
                |e| RedeemError::NoAnswer(format!("a name this build cannot read: {e}")),
                RedeemError::NameTaken,
            ))
        }
        StatusCode::GONE => Err(RedeemError::Cut),
        StatusCode::LOCKED => Err(RedeemError::Asked(String::from_utf8_lossy(said).into())),
        StatusCode::SERVICE_UNAVAILABLE => Err(RedeemError::Unjudged),
        other => Err(RedeemError::NoAnswer(format!("HTTP {other}"))),
    }
}

#[cfg(test)]
mod tests;

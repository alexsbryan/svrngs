// SPDX-License-Identifier: AGPL-3.0-or-later
//! A governed operation's request (svrn-docs APP_CONTRACT.md v1): read exactly, judged by one house before its app sees it
//! and again at handoff.

use std::sync::atomic::{AtomicBool, Ordering};

use axum::body::Body;
use axum::extract::Request;
use axum::http::{header, HeaderMap, HeaderValue, Method};
use axum::response::Response;
pub(crate) use eudoxia_community::group::Who;
use eudoxia_community::group::{Active, Amount, Asked, Decision, GroupState, Reason, Seated, Use};
use serde::Serialize;
use serde_json::{Map, Value};

use super::house::{self, Shut, Whose};
use super::limit::House;
use super::words::{self, say};
use super::{guest_admitted, reached, refuse, Door, Kind};
use crate::lend::governed::Op;
use crate::lend::{Lend, RefusedPath};

/// The door's word on one governed request, on its answer or refusal: the outcome, the rule applied, what it sent.
pub const ATTEST_HEADER: &str = "x-svrngs-attest";

/// Where a governed lend's operations are asked: every path under it, however spelled, is read exactly or refused.
const GOVERNED: &str = "/ops";
/// The one spelling of an operation's path, its verb after it.
const ROUTE: &str = "/ops/v1/";
/// The most a governed body may hold: one key and one whole number fit many times over.
const BODY_MOST: usize = 1024;
/// The longest role name a change may say it is made under: longer than any a house writes on its page.
const ROLE_MOST: usize = 64;

/// A governed request read exactly: the operation its lend declares, and its amount if it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Checked {
    op: Op,
    amount: Option<i64>,
}

impl Checked {
    /// The body the app is sent, rebuilt from what was checked: `{"days":2}`, or `{}`.
    fn body(&self) -> String {
        let mut body = Map::new();
        if let (Some(key), Some(v)) = (&self.op.key, self.amount) {
            body.insert(key.name.as_str().to_string(), v.into());
        }
        Value::Object(body).to_string()
    }

    /// The operation's declared verb: `feature`.
    pub(crate) fn verb(&self) -> &str {
        self.op.verb.as_str()
    }

    /// The request as sent, for the attestation: `POST /ops/v1/feature {"days":2}`.
    fn sent(&self) -> String {
        format!("POST {ROUTE}{} {}", self.op.verb.as_str(), self.body())
    }

    /// The operation as the group reads it: exact, never lowered, its amount in its declared unit (APP_CONTRACT v1).
    fn asked(&self) -> Asked {
        let amount = (self.op.key.as_ref()).zip(self.amount);
        let amount = amount.map(|(k, value)| Amount {
            value,
            unit: k.unit.as_str().to_string(),
        });
        let op = self.op.verb.as_str().to_string();
        Asked { op, amount }
    }

    /// The highest amount on its declared step at or under `most`, if any is in range: what is offered, never sent.
    fn fitted(&self, most: i64) -> Option<i64> {
        let k = self.op.key.as_ref()?;
        (most >= k.min).then(|| most - (most - k.min) % i64::from(k.step.get()))
    }
}

/// Why a governed request can't be read exactly (APP_CONTRACT "What the door refuses"): nothing of it is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unread {
    Undeclared,
    NotPost,
    Query,
    Upgrade,
    Encoding,
    TooLarge,
    NotAnObject,
    Keys,
    NotWhole,
    Below,
    OffStep,
}

impl Unread {
    fn words(self, name: &str) -> String {
        let why = match self {
            Unread::Undeclared => "it isn't one of the changes it lets people make",
            Unread::NotPost => "a change is asked with POST",
            Unread::Query => "a change carries nothing after ? in its address",
            Unread::Upgrade => "a change is one plain request, not a connection held open",
            Unread::Encoding => "a change is sent as plain JSON",
            Unread::TooLarge => "the request is larger than any change it takes",
            Unread::NotAnObject => "a change is one JSON object",
            Unread::Keys => {
                "it names an amount it doesn't take, misses one it needs, or names one twice"
            }
            Unread::NotWhole => "its amount isn't a whole number it can hold",
            Unread::Below => "its amount is below what it takes",
            Unread::OffStep => "its amount is between the steps it takes",
        };
        format!("{name} can't take this change: {why}. Nothing was sent.")
    }
}

/// `req` to `lend` at `path`, read exactly when it asks a governed operation, its body rebuilt from what was checked;
/// `None` for any other request.
pub(crate) async fn read(
    lend: &Lend,
    path: &str,
    req: &mut Request,
) -> Result<Option<Checked>, Response> {
    let Some(governed) = lend.terms.governed.as_ref() else {
        return Ok(None);
    };
    let space = RefusedPath::parse(GOVERNED).expect("a path");
    if !space.covers(path) {
        return Ok(None);
    }
    let name = &lend.name;
    let body = std::mem::take(req.body_mut());
    let bytes = axum::body::to_bytes(body, BODY_MOST).await;
    let checked = match bytes {
        Ok(bytes) => {
            let declared = |verb: &str| governed.op(verb).cloned();
            let head = (req.method(), path, req.uri().query(), req.headers());
            exact(declared, head, &bytes)
        }
        Err(_) => Err(Unread::TooLarge),
    };
    tracing::debug!(target: "door", lend = %name, path, checked = ?checked.as_ref().map(|c| c.op.verb.as_str()), refused = ?checked.as_ref().err(),
        "door: a governed lend's operation, read exactly or refused before its app is asked");
    let checked = checked.map_err(|u| refuse(Kind::Path, u.words(name.as_str())))?;
    let rebuilt = checked.body();
    let h = req.headers_mut();
    h.remove(header::TRANSFER_ENCODING);
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    h.insert(header::CONTENT_LENGTH, HeaderValue::from(rebuilt.len()));
    *req.body_mut() = Body::from(rebuilt);
    Ok(Some(checked))
}

/// A request's head and body as one declared operation, exactly: its path byte for byte, POST, plain JSON, one object
/// of the declared key alone.
pub(crate) fn exact(
    declared: impl Fn(&str) -> Option<Op>,
    (method, path, query, headers): (&Method, &str, Option<&str>, &HeaderMap),
    body: &[u8],
) -> Result<Checked, Unread> {
    let op = (path.strip_prefix(ROUTE)).and_then(declared);
    let op = op.ok_or(Unread::Undeclared)?;
    let json = (headers.get(header::CONTENT_TYPE)).and_then(|v| v.to_str().ok());
    let encoded = headers.get(header::CONTENT_ENCODING).is_some();
    match () {
        () if method != Method::POST => return Err(Unread::NotPost),
        () if query.is_some() => return Err(Unread::Query),
        () if super::upgrade_of(headers).is_some() => return Err(Unread::Upgrade),
        () if encoded || !json.is_some_and(|j| j.eq_ignore_ascii_case("application/json")) => {
            return Err(Unread::Encoding);
        }
        () => {}
    }
    let mut read = serde_json::Deserializer::from_slice(body);
    let fields = serde::Deserializer::deserialize_map(&mut read, Fields)
        .and_then(|f| read.end().map(|()| f));
    let fields = fields.map_err(|_| Unread::NotAnObject)?;
    let amount = match (&op.key, &fields[..]) {
        (None, []) => None,
        (Some(k), [(name, v)]) if name == k.name.as_str() => {
            let v = v.as_i64().ok_or(Unread::NotWhole)?;
            match () {
                () if v < k.min => return Err(Unread::Below),
                () if (v - k.min) % i64::from(k.step.get()) != 0 => return Err(Unread::OffStep),
                () => Some(v),
            }
        }
        _ => return Err(Unread::Keys),
    };
    Ok(Checked { op, amount })
}

/// A JSON object's fields as written, each kept: a map would keep the last of two keys, so a duplicate reads as two.
struct Fields;

impl<'de> serde::de::Visitor<'de> for Fields {
    type Value = Vec<(String, Value)>;
    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("one JSON object")
    }
    fn visit_map<A: serde::de::MapAccess<'de>>(self, mut m: A) -> Result<Self::Value, A::Error> {
        let mut fields = Vec::new();
        while let Some(field) = m.next_entry()? {
            fields.push(field);
        }
        Ok(fields)
    }
}

/// How a governed request ended at the door, worded apart (APP_CONTRACT "Words three outcomes differently").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Fate {
    RefusedBeforeSent,
    HandedOff,
    OutcomeUnknown,
}

/// The group's rule as applied: verdict, reason, when judged and when it could next change, what was asked and read,
/// and each seat a permit stood on.
#[derive(Debug, Clone, Serialize)]
struct Rule {
    verdict: &'static str,
    reason: Option<Reason>,
    at: i64,
    recheck: Option<i64>,
    request: String,
    evidence: Option<String>,
    witness: Vec<Seated>,
}

impl Rule {
    fn of(decision: &Decision, state: Option<&GroupState>, (use_, lend): (&Use, &Lend)) -> Self {
        let (verdict, reason, witness) = match decision {
            Decision::Permit { witness, .. } => ("permitted", None, witness.clone()),
            Decision::Refused { reason, .. } => ("refused", Some(*reason), Vec::new()),
            Decision::Unknown { reason } => ("unknown", Some(*reason), Vec::new()),
        };
        let asked = serde_json::to_vec(&(use_, house::offer(lend))).expect("a use serializes");
        Rule {
            verdict,
            reason,
            at: super::unix_now().unwrap_or_default(),
            recheck: state.and_then(|s| s.recheck),
            request: canon_core::id::digest_hex(&asked),
            evidence: state.map(|s| s.evidence.clone()),
            witness,
        }
    }
}

/// What the door attests of one governed request: none `rule` for the owner's own use, which no group judges.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Attest {
    outcome: Fate,
    sent: Option<String>,
    group: Option<String>,
    thing: Option<String>,
    rule: Option<Rule>,
    #[serde(skip_serializing_if = "Option::is_none")]
    allowed: Option<Value>,
}

impl Attest {
    /// Set on `said`, the app's own header of that name displaced.
    pub(crate) fn on(self, mut said: Response) -> Response {
        let text = serde_json::to_string(&self).expect("an attestation serializes");
        tracing::info!(target: "door", attest = text, "door: a governed request, attested");
        if let Ok(v) = HeaderValue::from_str(&text) {
            said.headers_mut().insert(ATTEST_HEADER, v);
        }
        said
    }
}

/// Who asks a governed operation, through which one group, from which device or visit key; the owner's own use,
/// [`Who::Owner`], is judged by none.
#[derive(Debug, Clone)]
pub(crate) struct Asker {
    pub(crate) group: String,
    pub(crate) who: Who,
    pub(crate) device: String,
    /// The job the request says it is made under ([`super::ROLE_HEADER`]): a choice the group checks, never trusted.
    pub(crate) role: Option<String>,
}

/// The role a request says it is made under, read from [`super::ROLE_HEADER`]: none if absent, refused if unreadable.
pub(crate) fn role_named(headers: &HeaderMap) -> Result<Option<String>, Response> {
    let Some(v) = headers.get(super::ROLE_HEADER) else {
        return Ok(None);
    };
    let named =
        (v.to_str().ok()).filter(|r| !r.is_empty() && r.len() <= ROLE_MOST && r.trim() == *r);
    tracing::debug!(target: "door", named, "door: the role a change says it is made under, a choice the group checks");
    let words = || refuse(Kind::Path, say("change.role_unread", &[]));
    named.map(|r| Some(r.to_string())).ok_or_else(words)
}

/// The one group a change is judged through: the one named, or the asker's own; never chosen for a member of two who
/// named none, never retried.
pub(crate) fn one_group(
    lend: &Lend,
    groups: Vec<String>,
    (named, fixed): (bool, bool),
) -> Result<String, Response> {
    let name = lend.name.as_str();
    tracing::debug!(target: "door", lend = name, ?groups, named, fixed, "door: a governed change is judged through the one group it names, or the asker's only one");
    match (&groups[..], named || fixed) {
        ([], _) => Err(refuse(Kind::Closed, super::LENDS_NOTHING)),
        ([one], _) | ([one, ..], true) => Ok(one.clone()),
        (_, false) => Err(shut(None, say("change.unnamed", &[("name", name)]))),
    }
}

/// A pass's holder asks for no group, so none judges a change: refused, nothing sent.
pub(crate) fn unhoused(lend: &Lend) -> Response {
    tracing::debug!(target: "door", lend = %lend.name, "door: refused — a governed change through a pass, which no group judges");
    shut(None, say("change.pass", &[("name", lend.name.as_str())]))
}

/// Refused before sent through `group`, if one was asked, worded `words`.
fn shut(group: Option<&str>, words: String) -> Response {
    refused(group, None, None).on(refuse(Kind::Closed, words))
}

fn refused(group: Option<&str>, rule: Option<Rule>, allowed: Option<Value>) -> Attest {
    Attest {
        outcome: Fate::RefusedBeforeSent,
        sent: None,
        group: group.map(str::to_string),
        thing: None,
        rule,
        allowed,
    }
}

/// One governed request as its group admits it: the group and number it counts under (none for the owner's use), the
/// attestation, its seats.
pub(crate) type Judged = (Option<House>, Attest, Vec<Seated>);

/// `checked` judged once for `asker` on `lend` as it stands now, or the refusal sent instead: a value offered only if
/// known to be permitted.
pub(crate) async fn judge(
    door: &Door,
    lend: &Lend,
    asker: &Asker,
    checked: &Checked,
) -> Result<Judged, Response> {
    let name = lend.name.as_str();
    let thing = house::offer(lend).thing;
    let handed = |rule, group: Option<&str>| Attest {
        outcome: Fate::HandedOff,
        sent: Some(checked.sent()),
        group: group.map(str::to_string),
        thing: Some(thing.0.clone()),
        rule,
        allowed: None,
    };
    // The owner's own use is capped by no offer of theirs (mine.rs): the app keeps its own range.
    if asker.who == Who::Owner {
        tracing::debug!(target: "door", lend = name, "door: the owner's own change, which no group judges");
        return Ok((None, handed(None, None), Vec::new()));
    }
    let jobs = (asker.role.iter()).map(|r| Active {
        job: r.clone(),
        seat: None,
        accepted: None,
    });
    let use_ = Use {
        who: asker.who.clone(),
        thing: thing.clone(),
        jobs: jobs.collect(),
        op: Some(checked.asked()),
    };
    let group = asker.group.as_str();
    let (decision, state) = house::checked(door, lend, group, &use_).await;
    let rule = Rule::of(&decision, state.as_ref(), (&use_, lend));
    tracing::debug!(target: "door", lend = name, group, role = asker.role, ?decision, "door: the group judged this exact change, once");
    let (reason, instead) = match decision {
        Decision::Permit { layers, witness } => {
            let house = (group.to_string(), layers.group.at_once);
            return Ok((Some(house), handed(Some(rule), Some(group)), witness));
        }
        Decision::Refused { reason, instead } => (reason, instead),
        Decision::Unknown { reason } => (reason, None),
    };
    // The most permitted, on the declared step: every ceiling bounds from above, so a lower amount is too.
    let fitted = instead.as_ref().and_then(|i| checked.fitted(i.value));
    let key = checked.op.key.as_ref();
    let allowed = key
        .zip(fitted)
        .map(|(k, v)| serde_json::json!({ k.name.as_str(): v }));
    tracing::debug!(target: "door", lend = name, ?instead, ?fitted, "door: refused — a value offered only where the group named the most permitted");
    let role = keeper(state.as_ref(), &thing, checked.verb());
    let most = instead.map(|i| i.value);
    let words = refused_words((reason, most, role.as_deref()), (name, checked), fitted);
    let mut attest = refused(Some(group), Some(rule), allowed);
    attest.thing = Some(thing.0);
    Err(attest.on(refuse(Kind::Closed, words)))
}

/// The job a group keeps `verb` of `thing` for, as its settings in force say: named in a refusal.
fn keeper(
    state: Option<&GroupState>,
    thing: &eudoxia_community::group::ThingId,
    verb: &str,
) -> Option<String> {
    let settings = state?.views.first()?.settings.iter();
    let mut held = settings.filter(|h| h.standing == eudoxia_community::group::Standing::In);
    held.find_map(|h| match &h.value {
        Some(eudoxia_community::group::Value::Job(j))
            if j.may.contains(verb) && j.thing.as_ref().is_none_or(|t| t == thing) =>
        {
            Some(j.name.clone())
        }
        _ => None,
    })
}

/// What someone refused a change is told: svrngs's sentence for its reason, every fill asked, else why the group shuts
/// them (door/words.txt).
fn refused_words(
    (reason, most, role): (Reason, Option<i64>, Option<&str>),
    (name, checked): (&str, &Checked),
    fitted: Option<i64>,
) -> String {
    let role = role.unwrap_or("the role it needs");
    let unit = checked.op.key.as_ref().map_or("", |k| k.unit.as_str());
    let most = most.map(|m| m.to_string());
    let offer = fitted.map_or(String::new(), |v| {
        say("change.offer", &[("value", &v.to_string()), ("unit", unit)])
    });
    // A ceiling's sentence asks its most: without one, it is worded as any other refusal.
    let mut fills = vec![
        ("name", name),
        ("role", role),
        ("unit", unit),
        ("offer", &offer),
    ];
    fills.extend(most.as_deref().map(|m| ("most", m)));
    let own = words::said(&words::key("change", reason), &fills);
    tracing::debug!(target: "door", ?reason, own = own.is_some(), "door: a refused change worded by its reason");
    own.unwrap_or_else(|| {
        let shut = Shut(reason, Whose::Nobody).words(name);
        say("change.shut", &[("shut", &shut)])
    })
}

/// One governed request let in, judged again at handoff after every wait: the last word before it is sent.
pub(crate) struct Handoff {
    lend: Lend,
    asker: Asker,
    checked: Checked,
    /// Every seat the permit at admission stood on: the last check must stand on exactly them again.
    admitted: Vec<Seated>,
    handed: AtomicBool,
}

impl Handoff {
    /// `checked` for `asker` let in, its permit standing on `admitted`.
    pub(crate) fn new(
        lend: &Lend,
        asker: Asker,
        (checked, admitted): (Checked, Vec<Seated>),
    ) -> Self {
        let (lend, handed) = (lend.clone(), AtomicBool::new(false));
        Handoff {
            lend,
            asker,
            checked,
            admitted,
            handed,
        }
    }

    /// The lend, its declaration and target, the asker and the group's state read again and the change checked on an
    /// equal witness; or the refusal.
    pub(crate) async fn last(&self, door: &Door) -> Result<Attest, Response> {
        #[cfg(any(test, feature = "test-support"))]
        pause::at(&door.data_dir, self.lend.name.as_str()).await;
        let (name, a) = (&self.lend.name, &self.asker);
        let live = crate::lend::read(&door.data_dir, name).ok().flatten();
        let verb = self.checked.op.verb.as_str();
        let same = live.as_ref().is_some_and(|l| {
            let op = l.terms.governed.as_ref().and_then(|g| g.op(verb));
            let target =
                l.source == self.lend.source && l.terms.approved == self.lend.terms.approved;
            target && op == Some(&self.checked.op) && l.terms.thing == self.lend.terms.thing
        });
        let stands = |l: &Lend| match &a.who {
            Who::Owner => true,
            Who::Member(_) => (door
                .rail
                .standing_in(&a.device, |g| g == a.group && reached(&door.rail, l, g)))
            .is_some(),
            Who::Guest => guest_admitted(&door.rail, &a.device, l),
        };
        let live = live.filter(|l| same && stands(l));
        tracing::debug!(target: "door", lend = %name, same, standing = live.is_some(), "door: at handoff, the lend's declaration and target as admitted and the asker still let in");
        let Some(live) = live else {
            let words = say("change.waited", &[("name", name.as_str())]);
            return Err(shut(Some(&a.group), words));
        };
        let (_, attest, witness) = judge(door, &live, a, &self.checked).await?;
        let same = witness == self.admitted;
        tracing::debug!(target: "door", lend = %name, same, admitted = ?self.admitted, now = ?witness,
            "door: at handoff, the permit stands on exactly the seats admission's did, or nothing is sent");
        if !same {
            let role = a.role.as_deref().unwrap_or("the role it needs");
            let words = say("change.stale_activation", &[("role", role)]);
            return Err(shut(Some(&a.group), words));
        }
        Ok(attest)
    }

    /// Marked just before the request is written: from then on a lost answer is unknown, never "not sent".
    pub(crate) fn handing(&self) {
        self.handed.store(true, Ordering::SeqCst);
    }

    pub(crate) fn handed(&self) -> bool {
        self.handed.load(Ordering::SeqCst)
    }

    /// What a person is told when the request went and its answer was lost: unknown, never retried, never "not sent".
    pub(crate) fn unknown(&self, attest: Option<Attest>) -> Response {
        let name = &self.lend.name;
        tracing::warn!(target: "door", lend = %name, "door: a governed change handed off, its answer lost: its outcome is unknown, never retried");
        let words = format!(
            "{name} was sent your change, but its answer was lost, so whether it took effect is unknown. Check {name} before sending it again."
        );
        let mut attest = attest.unwrap_or_else(|| refused(Some(&self.asker.group), None, None));
        (attest.outcome, attest.sent) = (Fate::OutcomeUnknown, Some(self.checked.sent()));
        attest.on(refuse(Kind::Away, words))
    }
}

/// A test's pause of the next governed request to one lend, at its last check or after it.
#[cfg(any(test, feature = "test-support"))]
#[path = "governed/tests_support.rs"]
pub mod pause;

#[cfg(test)]
#[path = "governed_tests.rs"]
mod tests;

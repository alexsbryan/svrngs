// SPDX-License-Identifier: AGPL-3.0-or-later
use super::{
    plan, step, Availability, Done, Event, Method, Nature, Plan, Return, Runs, State, Terms,
};
use crate::{
    door::bound,
    job,
    lend::{self, Answer, Credentials, Lend, Source},
    share::{self, Granted, Pid, ShareRefusal},
    uid::{Answering, Unread},
};
use eudoxia_community::binding;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// An end as a review says it, in this computer's own time: "Fri 25 Dec at 9:00 PM".
const DAY: &str = "%a %-d %b at %-I:%M %p";

impl Terms {
    /// What a review says of `lend` as lent to `groups`: its limit, amounts and end as its declaration holds them.
    pub fn of(groups: BTreeMap<String, String>, lend: &Lend, availability: Availability) -> Self {
        let said = |a: &lend::Allowance| {
            let (unit, per) = a.measure.unit();
            format!("{} {unit}", a.per_person.get() as f64 / per as f64)
        };
        let set: Vec<_> = lend.terms.allowances.iter().map(said).collect();
        let each = match (lend.counts().is_empty(), set.is_empty()) {
            (true, _) => String::new(),
            (_, true) => ", with no limit on how much".into(),
            _ => format!(", {} each", set.join(" and ")),
        };
        let (limit, ends) = (lend.terms.limit, lend.terms.ends);
        let day =
            |at| chrono::DateTime::from_timestamp(at, 0).map(|d| d.with_timezone(&chrono::Local));
        let on = |at| day(at).map_or(format!("the second {at}"), |d| d.format(DAY).to_string());
        let until = ends.map_or("you stop it".into(), on);
        tracing::debug!(target: "plan", lend = %lend.name, ?limit, each, until, "plan: the bounds a review reads back, as the lend holds them: no amount said where its door counts nothing");
        Self {
            groups,
            limit,
            each,
            until,
            availability,
        }
    }
}

/// Replay first; only a current review may publish access.
pub fn confirm(
    token: &str,
    observed: &State,
    publish: impl FnOnce(&Plan<'_>) -> Done,
) -> Option<Done> {
    let ready = plan(observed)?;
    if ready.token != token {
        tracing::debug!(target: "plan", "plan: confirm requires a new review");
        return None;
    }
    Some(publish(&ready))
}

pub struct Share<'a> {
    pub dir: &'a Path,
    pub lend: &'a Lend,
    pub terms: Terms,
    pub pid: Option<Pid>,
    pub replace: bool,
    pub door: Return,
    /// When svrngs's own controller, not its manager at sign-in, brings its app back (svrngs-keeper keep.rs `Boot::WhenAsked`);
    /// `None` reads the manager.
    pub app: Option<Return>,
    pub contract: &'a str,
    /// Its lender's yes to a limit that pauses sharing while they use it.
    pub pauses: bool,
}

type Read = Result<Answering, Unread>;
pub struct Witness {
    granted: Granted,
    pub answers: Vec<Answer>,
    /// What its approval follows through restarts ([`Answering::follows`]),
    /// kept where its plan follows ([`super::Plan::follows`]) or a script shares it.
    follows: Option<lend::Follows>,
}

impl Share<'_> {
    pub fn observe(
        &self,
        read: impl FnOnce(Option<Pid>) -> Read,
    ) -> Result<(State, Witness), ShareRefusal> {
        let (dir, lend) = (self.dir, self.lend);
        let rev = lend::revision(dir, &lend.name)
            .map_err(|e| ShareRefusal::Unkept(lend.name.clone(), e.to_string()))?;
        share::renamed(dir, lend, self.replace)?;
        let port = lend.port().expect("a port share");
        let raw = match lend.source {
            Source::Raw(raw, _) => Some(raw),
            _ => None,
        };
        let read = read(self.pid);
        let select = self.terms.availability == Availability::Keep;
        let follows = read.as_ref().ok().and_then(|r| r.follows.clone());
        let seen = read.as_ref().map(|r| r.read.clone()).unwrap_or_default();
        let (approved, answers) = share::approve((port, lend.raw()), read, self.pid, None)?;
        let binding =
            serde_json::json!([share::token(&approved), lend.kind, self.contract]).to_string();
        let (runs, app, keep, pid) = if select {
            deployment(&answers, &seen)
        } else {
            (Runs::Transient, Return::Unknown, None, None)
        };
        let app = match (&runs, self.app) {
            (Runs::OwnService(_), Some(back)) => back,
            _ => app,
        };
        tracing::debug!(target: "plan", ?app, intent = ?self.app, "plan: when the app comes back, its manager's word or the node's own");
        #[cfg(target_os = "macos")]
        let (runs, app, keep) = match job::mac::kept(job::now, lend, &approved, select) {
            Some(grant) => (Runs::Kept(grant.clone()), Return::SignIn, Some(grant)),
            None => (runs, app, keep),
        };
        let events = [
            Event::Revision(rev),
            Event::Nature(Nature {
                name: lend.name.clone(),
                port,
                raw,
                runs,
                pid: self.pid.or(pid),
                binding,
            }),
            Event::Starts {
                app,
                door: self.door,
            },
            Event::Terms(self.terms.clone()),
        ];
        let witness = Witness {
            granted: (approved, keep),
            answers,
            follows,
        };
        Ok((events.into_iter().fold(State::default(), step), witness))
    }

    #[track_caller]
    pub fn execute(&self, ready: &Plan<'_>, witness: &Witness, secret: Credentials<'_>) -> Done {
        let (approved, keep) = &witness.granted;
        if keep.as_ref().is_some_and(|keep| {
            !bound::witnesses_job((ready.nature.port.get(), self.lend.raw()), approved, keep)
        }) {
            return Done::Unverified;
        }
        let mut lend = self.lend.clone();
        // A share from a script follows its program as a typed one does, by its own record from the start.
        let follows = ready.follows() || self.terms.availability == Availability::ThisRun;
        lend.terms.follows = witness.follows.clone().filter(|_| follows);
        let moved = moved(self.dir, &lend, &witness.answers);
        let done = publish(
            self.dir,
            ready,
            lend,
            witness.granted.clone(),
            (secret, self.pauses),
        );
        if moved && matches!(done, Done::Published { .. }) {
            let stopped = crate::source::disk::stop(self.dir, &ready.nature.name);
            tracing::debug!(target: "plan", lend = %ready.nature.name, ?stopped, "plan: what runs now runs from another folder, so the code shown before is shown no more");
        }
        done
    }
}

/// Whether `lend` shows code from a folder that what answers now doesn't run from: another program, its code
/// another yes's. Unknown is no.
fn moved(dir: &Path, lend: &Lend, answers: &[Answer]) -> bool {
    use crate::source::disk;
    let home = crate::folder::home();
    let now = disk::suggested(answers, home.as_deref());
    // The lend as re-shared carries no `source` yet (lend.rs `publish` brings it forward), so its yes is read whole.
    let yes = disk::kept(dir, &lend.name, true);
    let moved = match (yes, now) {
        (Some(yes), Some(now)) => {
            let whole = |p: &Path| std::fs::canonicalize(p).unwrap_or(p.to_path_buf());
            !whole(&now).starts_with(whole(&yes.folder))
        }
        _ => false,
    };
    tracing::debug!(target: "plan", lend = %lend.name, moved, "plan: whether what answers runs from outside the folder its code is shown from");
    moved
}

pub fn door_return(pid: Option<u32>) -> Return {
    #[cfg(target_os = "macos")]
    {
        job::mac::door_at_login(pid).map_or(Return::Unknown, |()| Return::SignIn)
    }
    #[cfg(not(target_os = "macos"))]
    match pid {
        None => service_return(job::LOGIN_UNIT),
        Some(pid) => match job::of(pid, crate::uid::mine().ok()) {
            Some(Answer::Job { unit, .. }) => service_return(&unit),
            _ => Return::Unknown,
        },
    }
}

pub fn service_return(unit: &str) -> Return {
    job::show(unit).map_or(Return::Unknown, |said| returns(&said))
}

/// A unit returns at sign-in when enabled or generated (Quadlet) and wanted by `default.target`; else unknown. Not
/// proof of unattended disk unlock.
fn returns(said: &job::Said) -> Return {
    let state = said.get("UnitFileState").map(String::as_str);
    let enabled = matches!(state, Some("enabled" | "generated"));
    let wanted = said
        .get("WantedBy")
        .is_some_and(|v| v.split_whitespace().any(|t| t == "default.target"));
    tracing::debug!(target: "plan", ?state, enabled, wanted, "plan: whether a unit runs again at sign-in");
    match (enabled, wanted) {
        (true, true) => Return::SignIn,
        _ => Return::Unknown,
    }
}

#[cfg(test)]
mod tests;

/// How the one program answering on `seen` runs: its own service only where that unit alone holds every socket there.
fn deployment(
    answers: &[Answer],
    seen: &binding::Read,
) -> (Runs, Return, Option<job::Keep>, Option<Pid>) {
    match answers {
        [Answer::Job { unit, .. }] => match job::now(unit) {
            Ok(job::Now { keep, scope, .. }) if job::alone(seen, &scope, crate::uid::descends) => (
                Runs::OwnService(keep.clone()),
                service_return(unit),
                Some(keep),
                None,
            ),
            _ => (Runs::Transient, Return::Unknown, None, None),
        },
        [Answer::Account { account }] => (
            Runs::OtherAccount(account.clone()),
            Return::Unknown,
            None,
            None,
        ),
        [Answer::Program { pid, start, .. }] => (
            Runs::ByHand,
            Return::ThisRun,
            None,
            Some(Pid {
                pid: *pid,
                start: *start,
            }),
        ),
        _ => (Runs::Transient, Return::Unknown, None, None),
    }
}

/// The access step of a confirmed plan, with the binding and grant just observed.
#[track_caller]
pub fn publish(
    dir: &Path,
    plan: &Plan<'_>,
    mut lend: Lend,
    (approved, keep): Granted,
    secret: (Credentials<'_>, bool),
) -> Done {
    let (nature, port) = (plan.nature, plan.nature.port);
    let ids: BTreeSet<_> = lend.terms.audience.ids().into_iter().flatten().collect();
    if !ids.into_iter().eq(plan.terms.groups.keys()) {
        tracing::debug!(target: "plan", lend = %nature.name, "plan: audience differs from the review");
        return Done::NotPublished {
            why: "the selected groups differ from the review".into(),
        };
    }
    lend.name = nature.name.clone();
    lend.source = nature
        .raw
        .map_or(Source::Port(port), |raw| Source::Raw(raw, port));
    lend.terms.approved = Some(approved);
    lend.terms.keep = keep.filter(|_| !matches!(plan.method, Method::ThisRun));
    lend.terms.limit = plan.terms.limit;
    let saved = lend::publish(dir, lend, plan.if_rev, secret);
    tracing::debug!(target: "plan", lend = %nature.name, ?saved, "plan: conditional share publication");
    match saved {
        Ok(rev) => Done::Published { rev },
        Err(e) => Done::NotPublished { why: e.to_string() },
    }
}

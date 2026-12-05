// SPDX-License-Identifier: AGPL-3.0-or-later
use super::words::{self, RUN_NOT_HERE, RUN_UNREAD};
use super::{
    plan, step, Availability, Done, Event, Method, Nature, Plan, Return, RunView, Runs, State,
    Terms,
};
use crate::{
    door::bound,
    events::By,
    job,
    lend::{self, Answer, Credentials, Lend, Raw, Source},
    share::{self, Granted, Pid, ShareRefusal},
    uid::{Answering, Unread},
};
use std::path::{Path, PathBuf};
use std::{collections::BTreeSet, process::Stdio, sync::LazyLock};

pub(crate) const KEEPER: &str = "svrngs-keeper";

/// The file a packaged svrngs runs from, by device and inode, as the disk
/// had it when svrngs started (update.rs `complete` reads it then); none
/// for a svrngs no package installed.
pub(crate) static RAN_FROM: LazyLock<Option<(PathBuf, (u64, u64))>> =
    LazyLock::new(|| ran_from(&std::env::current_exe().ok()?));

/// [`RAN_FROM`], of the program at `exe`.
pub fn ran_from(exe: &Path) -> Option<(PathBuf, (u64, u64))> {
    crate::update::packaged(exe)?;
    on_disk(exe).map(|file| (exe.to_path_buf(), file))
}

/// Whether another file is where the packaged svrngs of `ran` ran from, or
/// none: the running program holds its own file, so another at its path is
/// another svrngs, which the package put there. The svrngs started in its
/// place runs from the file there is, so it is never replaced by this.
/// None there is another svrngs's doing only on Linux, where a program runs
/// from its version's own file, which the package removes last; on macOS
/// it runs from the PATH's name, which is gone only for the moment an
/// upgrade moves it, or for good, and neither has a svrngs to start.
pub fn replaced(ran: &Option<(PathBuf, (u64, u64))>) -> bool {
    let now = ran.as_ref().map(|(exe, _)| on_disk(exe));
    tracing::debug!(target: "plan", ?ran, ?now, "plan: the file a packaged svrngs ran from, against the one there now");
    ran.as_ref().zip(now).is_some_and(|((_, was), now)| {
        now != Some(*was) && (now.is_some() || cfg!(target_os = "linux"))
    })
}

/// The file at `exe`, by device and inode; none on Windows, where no
/// package installs svrngs (update.rs `packaged`), so none is asked.
#[cfg(unix)]
fn on_disk(exe: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt as _;
    let file = std::fs::metadata(exe).ok()?;
    Some((file.dev(), file.ino()))
}
#[cfg(not(unix))]
fn on_disk(_: &Path) -> Option<(u64, u64)> {
    None
}

/// Run is local only; it takes no share witness or access terms. It keeps
/// nothing in a folder `data_dir` syncs; the keeper confirms a command a
/// terminal gave (after `--`) there before it keeps it. What it said
/// ([`words::started`]) and the job the keeper named keeping it; or why
/// not, the keeper's words.
pub async fn native<'a>(
    data_dir: &Path,
    name: &'a str,
    view: RunView,
    args: impl IntoIterator<Item = &'a str>,
) -> Result<(String, String), String> {
    let synced = crate::folder::synced(data_dir)?;
    let mut words = vec!["run", name, "--json"];
    words.extend(synced.iter().flat_map(|dir| ["--synced", dir]));
    words.extend(args.into_iter().map(|a| a as &str));
    let out = keeper(&view, words).await?;
    let started = serde_json::from_slice(&out).map_err(|_| RUN_UNREAD)?;
    tracing::debug!(target: "plan", ?started, ?view, "plan: Run verdict");
    match started {
        Started::Verified { unit, back } => Ok((words::started(name, &back), unit)),
        Started::Refused { why } => Err(why),
    }
}

/// What the keeper said of a Run (svrngs-keeper native_run.rs `Outcome`):
/// kept, verified, the job it keeps it as (a unit's name; on a Mac its
/// launch agent's label) and when it comes back; or why nothing was kept,
/// in the person's words.
#[derive(Debug, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Started {
    Verified { unit: String, back: String },
    Refused { why: String },
}

pub(crate) async fn keeper<'a>(
    view: &RunView,
    args: impl IntoIterator<Item = &'a str>,
) -> Result<Vec<u8>, String> {
    keeper_beside(std::env::current_exe(), view, args).await
}

/// At start, once: every program Keeper keeps here rendered again under
/// its rules (its `refresh`), so one an older build kept follows them with
/// no step for its person. `svrngs` is this program's own file, beside
/// which Keeper is. Nothing waits on the answer and nothing asks twice:
/// what Keeper said, or why it could not be asked (missing, another
/// build's, no answer in time), is traced, and the next start asks again.
pub async fn refresh(svrngs: std::io::Result<PathBuf>) -> Result<String, String> {
    let said = keeper_beside(svrngs, &RunView::Page, ["refresh", "--json"]).await;
    let said = said.map(|out| String::from_utf8_lossy(&out).trim().to_string());
    tracing::debug!(target: "plan", ?said, "plan: at start, Keeper asked to render what it keeps again under its rules");
    said
}

/// [`keeper`], for the Keeper beside the svrngs at `svrngs`.
async fn keeper_beside<'a>(
    svrngs: std::io::Result<PathBuf>,
    view: &RunView,
    args: impl IntoIterator<Item = &'a str>,
) -> Result<Vec<u8>, String> {
    if cfg!(windows) {
        tracing::debug!(target: "plan", ?view, "plan: no Keeper runs on Windows yet, so none is asked");
        return Err(RUN_NOT_HERE.into());
    }
    if !cfg!(any(target_os = "linux", target_os = "macos")) {
        return Err(RUN_UNREAD.into());
    }
    let at = svrngs.map_err(|_| RUN_UNREAD)?;
    let mut child = tokio::process::Command::new(at.with_file_name(KEEPER));
    let (stdin, stderr) = match view {
        RunView::Terminal => (Stdio::inherit(), Stdio::inherit()),
        RunView::Page => (Stdio::null(), Stdio::piped()),
    };
    child.stdin(stdin).stdout(Stdio::piped()).stderr(stderr);
    let commit = option_env!("SVRNGS_COMMIT").unwrap_or("dev");
    child
        .args(["--for-svrngs", commit])
        .args(args)
        .kill_on_drop(true);
    let answer = tokio::time::timeout(std::time::Duration::from_secs(90), async {
        child.spawn()?.wait_with_output().await
    })
    .await;
    tracing::debug!(target: "plan", ?view, status = ?answer.as_ref().map(|out| out.as_ref().map(|o| o.status)), "plan: keeper answered");
    // A package's own words for how it is installed again, else the line's.
    let line = "Run the verified svrngs installer again to install both programs.";
    let again = crate::update::packaged(&at).unwrap_or_else(|| line.into());
    let said = |what: &str| Err(format!("Keeper is {what}. {again}"));
    match answer {
        Ok(Ok(out)) if out.status.success() => Ok(out.stdout),
        // A package put a newer svrngs where this one ran from, its keeper
        // with it: this one stops, and what keeps svrngs at login starts
        // that one.
        _ if replaced(&RAN_FROM) => {
            tracing::info!(target: "plan", "plan: a package put another svrngs in place of this one, so this one stops for its login entry to start that one");
            std::process::exit(crate::update::REPLACED)
        }
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => said("missing"),
        Ok(Ok(out)) if out.status.code() == Some(78) => said("from a different build"),
        _ => Err(RUN_UNREAD.into()),
    }
}

/// The keeper's `rules <name>` with `flags`, each word as its person gave
/// it, which the keeper alone reads: what it answers, in its own words
/// (words.rs `ruled`). It is asked for JSON, so its refusal is its why;
/// where the flags ask for JSON themselves, a terminal is given that.
pub async fn rules(view: RunView, name: &str, flags: &[String]) -> Result<String, String> {
    let json = flags.iter().any(|flag| flag == "--json");
    let typed = flags.iter().map(String::as_str);
    let args = ["rules", name].into_iter().chain(typed);
    let out = keeper(&view, args.chain((!json).then_some("--json"))).await?;
    words::ruled(name, view, json, &out)
}

#[derive(serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Row {
    Kept(super::words::Kept),
    Unread { name: String },
    Removed,
}

pub(crate) async fn rows() -> Result<serde_json::Value, String> {
    let out = keeper(&RunView::Page, ["list", "--json"]).await?;
    let rows: Vec<Row> = serde_json::from_slice(&out).map_err(|_| RUN_UNREAD)?;
    let rows: Vec<_> = rows
        .into_iter()
        .filter_map(|row| match row {
            Row::Kept(kept) => Some(words::owned(kept)),
            Row::Unread { name } => Some(serde_json::json!({ "name": name, "text": RUN_UNREAD })),
            Row::Removed => None,
        })
        .collect();
    Ok(serde_json::json!({ "rows": rows }))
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
    /// Which way of sharing it this is, which its write keeps.
    pub by: By,
    pub lend: &'a Lend,
    pub terms: Terms,
    pub pid: Option<Pid>,
    pub replace: bool,
    pub door: Return,
    pub contract: &'a str,
    /// Its lender's yes to a limit that pauses sharing while they use it.
    pub pauses: bool,
}

type Read = Result<Answering, Unread>;
pub struct Witness {
    granted: Granted,
    pub answers: Vec<Answer>,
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
        let (approved, answers) =
            share::approve((port, lend.raw()), read(self.pid), self.pid, None)?;
        let binding =
            serde_json::json!([share::token(&approved), lend.kind, self.contract]).to_string();
        let select = self.terms.availability == Availability::Keep && lend.raw() != Raw::Udp;
        let (runs, app, keep, pid) = if select {
            deployment(&answers, &approved.cgroups)
        } else {
            (Runs::Transient, Return::Unknown, None, None)
        };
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
        };
        Ok((events.into_iter().fold(State::default(), step), witness))
    }

    pub fn execute(&self, ready: &Plan<'_>, witness: &Witness, secret: Credentials<'_>) -> Done {
        let (approved, keep) = &witness.granted;
        if keep
            .as_ref()
            .is_some_and(|keep| !bound::witnesses_job(ready.nature.port.get(), approved, keep))
        {
            return Done::Unverified;
        }
        publish(
            self.dir,
            self.by,
            ready,
            self.lend.clone(),
            witness.granted.clone(),
            (secret, self.pauses),
        )
    }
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
    // Unit enablement proves a sign-in path; it doesn't prove unattended disk unlock.
    let Ok(show) = job::show(unit) else {
        return Return::Unknown;
    };
    let enabled = show.get("UnitFileState").map(String::as_str) == Some("enabled");
    let wanted = show
        .get("WantedBy")
        .is_some_and(|v| v.split_whitespace().any(|t| t == "default.target"));
    match (enabled, wanted) {
        (true, true) => Return::SignIn,
        _ => Return::Unknown,
    }
}

fn deployment(
    answers: &[Answer],
    cgroups: &BTreeSet<u64>,
) -> (Runs, Return, Option<job::Keep>, Option<Pid>) {
    match answers {
        [Answer::Job { unit, .. }] => match job::now(unit) {
            Ok(job::Now {
                keep,
                scope: job::Scope::Cgroups(ids),
                ..
            }) if !cgroups.is_empty() && cgroups.is_subset(&ids) => (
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
pub fn publish(
    dir: &Path,
    by: By,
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
    let saved = lend::publish(dir, by, lend, plan.if_rev, secret);
    tracing::debug!(target: "plan", lend = %nature.name, ?saved, "plan: conditional share publication");
    match saved {
        Ok(rev) => Done::Published { rev },
        Err(e) => Done::NotPublished { why: e.to_string() },
    }
}

#[cfg(test)]
mod tests;

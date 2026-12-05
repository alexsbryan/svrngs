// SPDX-License-Identifier: AGPL-3.0-or-later
use super::{Done, Method, Plan, Reason, Return, Runs};
use crate::lend::LendName;
use serde::Serialize;
use std::num::NonZeroU16;

/// How a lend open to no one yet is opened to a group of its lender's: the
/// home page's control, then the command, said by the review and by
/// `share` once it is lent.
pub fn open_it(name: &LendName, port: NonZeroU16) -> String {
    format!("To open it to one of your groups, open {name} under What you lend on your home page, check the group, and press Save who can open this; or run `svrngs share {port} --group <group>`.")
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Review {
    pub promise: String,
    pub reason: Option<String>,
    pub impact: String,
    pub button: String,
}

pub const REVIEW_AGAIN: &str = "Something changed since you reviewed this.";
pub(crate) const RUN_UNREAD: &str =
    "svrngs couldn’t verify this. Check it from your terminal, then look again.";
pub(crate) const SHARED_WHILE: &str = "Shared while you run it.";
/// No Keeper runs on Windows yet (issue #6), so none is asked.
pub(crate) const RUN_NOT_HERE: &str =
    "Keep it running isn’t on Windows yet, so nothing was started: svrngs shares a program here while you run it.";

/// The port of a lend shared only while its program runs, which the home
/// page offers to have svrngs keep running (lent-row.js `Lent`): one
/// kept to no job's restarts, on a system whose keeper can run it.
pub(crate) fn shared_while(lend: &crate::lend::Lend) -> Option<std::num::NonZeroU16> {
    let crate::lend::Source::Port(port) = lend.source else {
        return None;
    };
    (cfg!(any(target_os = "linux", target_os = "macos")) && lend.terms.keep.is_none())
        .then_some(port)
}

#[derive(serde::Deserialize)]
pub(super) struct Kept {
    name: String,
    port: u16,
    status: Status,
    /// Each rule set for it, and the rules its person can set here: from
    /// a keeper that says neither, none.
    #[serde(default, rename = "typed")]
    rules: Rules,
    #[serde(default)]
    can: Vec<Rule>,
}

/// One of a kept program's three rules, as the keeper names it: a closed
/// set, and the keeper's flag for it less its dashes.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Rule {
    First,
    Cores,
    Memory,
}

/// A kept program's rules, each in the word the keeper's `rules` takes for
/// it: read from its `list` (only those set), shown by the page, and sent
/// back by it (`POST /run/rules`: only those to change, `none` for no
/// bound). svrngs decides none of the words: the keeper alone says what a
/// core count or a size is.
pub(crate) type Rules = std::collections::BTreeMap<Rule, String>;

#[derive(serde::Deserialize)]
struct Status {
    running: Running,
    stopped: Option<LastStop>,
}

/// Why it last stopped, where the keeper says: a closed set.
#[derive(serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum LastStop {
    Memory,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum Running {
    Since(Option<String>),
    Starting,
    Stopped,
    Failed(String),
}

/// systemd's word for a program it stopped starting again, as the keeper
/// passes it on: said to a person in words of their own, never as this.
const LEFT: &str = "start-limit-hit";
const FOR_MEMORY: &str = " Its last stop was for memory.";

/// A program svrngs runs, as a row of the page's Apps on this computer:
/// whether it runs, and whether memory was why it last stopped; then each
/// rule set for it. One left stopped for memory says which it was, more
/// than the size its person gave it or this computer short, and what to
/// do. `rules` and `can` are what the row's Rules is drawn from.
pub(super) fn owned(kept: Kept) -> serde_json::Value {
    use {Action::*, Running::*};
    let (name, rule) = (&kept.name, |rule| kept.rules.get(&rule));
    // The keeper's word for a program its person's own work does not come
    // first for.
    let off = rule(Rule::First).is_some_and(|word| word == "off");
    let memory = matches!(kept.status.stopped, Some(LastStop::Memory));
    let last = if memory { FOR_MEMORY } else { "" };
    let (text, action) = match kept.status.running {
        Since(Some(at)) => (format!("Run by svrngs, since {at}.{last}"), Stop),
        Since(None) => (format!("Run by svrngs.{last}"), Stop),
        Starting => (format!("Starting…{last}"), Stop),
        Stopped => ("Stopped.".into(), Start),
        Failed(why) if memory && why == LEFT => match (rule(Rule::Memory), off) {
            (Some(most), _) => (format!("{name} kept needing more than the {most} of memory you gave it, so it was left stopped. Allow it more under Rules, then press Start {name}."), Start),
            (None, false) => (format!("This computer ran short of memory, and what you keep for others goes first, so {name} was left stopped. Press Start {name} when there is room."), Start),
            (None, true) => (format!("This computer ran short of memory, so {name} was left stopped. Press Start {name} when there is room."), Start),
        },
        Failed(_) if memory => (format!("{name} was stopped for memory."), Start),
        Failed(why) if why == LEFT => (format!("{name} keeps stopping, so it was left stopped. Check it from your terminal, then press Start {name}."), Start),
        Failed(why) => (format!("{name} stopped ({why}). {RUN_UNREAD}"), Start),
    };
    let first = off.then(|| " It does not step back for your own work.".into());
    let cores = |n: &String| format!(" At most {n} core{}.", if n == "1" { "" } else { "s" });
    let most = |most: &String| format!(" At most {most} of memory.");
    let (cores, most) = (rule(Rule::Cores).map(cores), rule(Rule::Memory).map(most));
    let set = [Some(text), first, cores, most];
    let text: String = set.into_iter().flatten().collect();
    tracing::debug!(target: "plan", name, memory, text, "plan: a program svrngs runs, as its row says it");
    // Its button names its action, Start or Stop, and the program.
    let button = format!("{action:?} {name}");
    serde_json::json!({ "name": name, "port": kept.port, "text": text, "action": action, "button": button, "rules": kept.rules, "can": kept.can })
}

#[derive(Debug, serde::Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Action {
    Start,
    Stop,
}

impl Plan<'_> {
    fn audience(&self) -> String {
        let names: Vec<_> = self.terms.groups.values().map(String::as_str).collect();
        match names.is_empty() {
            true => "no group".into(),
            false => names.join(", "),
        }
    }

    fn promise(&self, audience: &str) -> String {
        if self.terms.groups.is_empty() {
            return format!(
                "Nobody can open it yet. {}",
                open_it(&self.nature.name, self.nature.port)
            );
        }
        let after = match self.when {
            Return::SignIn => "you sign in.",
            Return::ThisRun | Return::Unknown => {
                return format!("{audience} can use it while it’s running.")
            }
        };
        format!("{audience} can open it again after {after}")
    }

    pub fn words(&self) -> Review {
        let name = &self.nature.name;
        let promise = self.promise(&self.audience());
        let reason = self.reason.map(|reason| {
            let why = match reason {
                Reason::Udp => "this program shares a UDP port".into(),
                Reason::OtherAccount(account) => format!("{name} runs as the account {account}"),
                Reason::Transient => format!("{name} has no saved setup to start it again"),
                Reason::ByHand => format!("{name} was started by hand"),
                Reason::AppStart => format!("svrngs couldn’t verify when {name} will start again"),
                Reason::DoorStart => {
                    "svrngs couldn’t verify when sharing itself will start again".into()
                }
            };
            format!(
                "svrngs can’t verify that sharing will come back by itself with this setup: {why}."
            )
        });
        let (impact, button) = match self.method {
            Method::Reuse(job) => (
                format!("Trust your service {job} to answer after a restart. The share can follow it even if the program at the same path is replaced."),
                format!("Share {name}"),
            ),
            Method::ThisRun => (
                format!("svrngs won’t restart {name}."),
                "Share this run".into(),
            ),
        };
        Review {
            promise,
            reason,
            impact,
            button,
        }
    }

    pub fn report_words(&self, report: &Done) -> String {
        use Done::*;
        let name = &self.nature.name;
        let audience = self.audience();
        match report {
            Published { .. } => {
                let mut text = format!("Shared with {audience}. {}", self.promise(&audience));
                if matches!(self.nature.runs, Runs::ByHand) {
                    text += &format!("\n{SHARED_WHILE} To have svrngs keep it running, stop it, then put svrngs keep {} -- in front of the command you started it with.", self.nature.port);
                }
                text
            }
            NotPublished { why } if matches!(self.method, Method::Reuse(_)) => {
                format!("Running here; not shared. The share couldn’t be saved: {why}.")
            }
            NotPublished { why } => format!("The share couldn’t be saved: {why}."),
            Unverified => format!("Not shared; svrngs couldn't verify {name} is answering."),
        }
    }
}

/// What the keeper said of a Run: kept, verified, and when it comes back;
/// or why nothing was kept, in the person's words.
#[derive(Debug, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum Started {
    Verified { back: String },
    Refused { why: String },
}

/// What the keeper said of a program's rules (`rules --json`): them as its
/// command prints them and the line under them, or why nothing changed.
#[derive(Debug, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Ruled {
    #[serde(alias = "not_available")]
    Rules {
        said: String,
        after: String,
    },
    Refused {
        why: String,
    },
}

/// What `rules` says of the keeper's answer `out`: in a terminal the rules
/// as the keeper's command prints them, or the answer itself where `json`
/// was asked; on the page the line that says what a change did. A refusal
/// is its why, and an answer that is none of these is not read.
pub(super) fn ruled(name: &str, view: RunView, json: bool, out: &[u8]) -> Result<String, String> {
    let ruled = serde_json::from_slice(out).map_err(|_| RUN_UNREAD)?;
    tracing::debug!(target: "plan", name, ?ruled, ?view, json, "plan: what was answered of a program's rules");
    match (ruled, view) {
        (_, RunView::Terminal) if json => Ok(String::from_utf8_lossy(out).trim_end().into()),
        (Ruled::Refused { why }, _) => Err(why),
        (Ruled::Rules { said, after }, RunView::Terminal) => Ok(format!("{said}\n{after}")),
        (Ruled::Rules { after, .. }, RunView::Page) => Ok(after),
    }
}

#[derive(Debug)]
pub enum RunView {
    Page,
    Terminal,
}

pub(super) fn started(name: &str, view: RunView, started: Started) -> Result<String, String> {
    tracing::debug!(target: "plan", ?started, ?view, "plan: Run verdict");
    match started {
        Started::Verified { back } => Ok(format!("svrngs runs {name} now. It comes back {back}.")),
        Started::Refused { why } => Err(why),
    }
}

#[cfg(test)]
mod tests;

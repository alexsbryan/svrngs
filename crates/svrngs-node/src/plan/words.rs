// SPDX-License-Identifier: AGPL-3.0-or-later
use super::{Done, Method, Plan, Reason, Return, Runs};
use crate::lend::LendName;
use serde::Serialize;
use std::num::NonZeroU16;

/// How a lend open to no one yet is opened to a group: the home page's control, then the command; said by the review
/// and by `share`.
pub fn open_it(name: &LendName, port: NonZeroU16) -> String {
    format!("To open it to one of your groups, open {name} under What you lend on your home page, check the group, and press Save who can open this; or run `svrngs share {port} --group <group>`.")
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Review {
    /// Who can use it and when; then how many at once, how much each and until when, each said whether or not one
    /// was chosen (GIVE_BUT_BOUNDED D).
    pub promise: String,
    pub reason: Option<String>,
    pub impact: String,
    pub button: String,
}

pub const REVIEW_AGAIN: &str = "Something changed since you reviewed this.";
pub(crate) const SHARED_WHILE: &str = "Shared while you run it.";
/// No Keeper runs on Windows yet (issue #6), so none is asked.
#[cfg(windows)]
pub(crate) const RUN_NOT_HERE: &str =
    "Keep it running isn’t on Windows yet, so nothing was started: svrngs shares a program here while you run it.";
/// Elsewhere the command starts the controller beside the node, and says
/// in its log why one did not start (cli.rs, `Keep::start`).
#[cfg(not(windows))]
pub(crate) const RUN_NOT_HERE: &str =
    "Keep it running didn’t start with svrngs on this computer, so nothing was started: quit svrngs and open it again, and its log says why if it still won’t.";

/// The port of a lend shared only while its program runs, which the home page offers to keep running, on a system whose
/// keeper can run it.
pub(crate) fn shared_while(lend: &crate::lend::Lend) -> Option<std::num::NonZeroU16> {
    let crate::lend::Source::Port(port) = lend.source else {
        return None;
    };
    (cfg!(any(target_os = "linux", target_os = "macos")) && lend.terms.keep.is_none())
        .then_some(port)
}

/// One of a kept program's three rules, as the page and the command name
/// it: a closed set, the rules' own flag less its dashes.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    First,
    Cores,
    Memory,
}

/// A kept program's rules to change, each in the word its person typed (`off`, `0.5`, `64m`, `none`); read only by the
/// rules' parser (rules.rs `Change`).
pub type Rules = std::collections::BTreeMap<Rule, String>;

/// Where `svrngs run`/`keep` ask the node to keep a program ([`KeepAsk`]), and `svrngs rules` asks `[name, rules]`,
/// answered `[said, after]`.
pub const KEEP_ROUTE: &str = "/v1/keep";
pub const RULES_ROUTE: &str = "/v1/keep/rules";

/// A program its person asks svrngs to keep running, as the command sends
/// it to the node, which checks it as it checks the page's.
#[derive(Debug, serde::Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct KeepAsk {
    pub name: String,
    pub port: NonZeroU16,
    pub runs: KeepRuns,
    /// Its person's yes to starting it before anyone logs in (Linux).
    pub at_boot: bool,
}

/// What a program kept runs: the page's line, the words a terminal's
/// shell split and its folder, or a card of one service's text.
#[derive(Debug, serde::Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum KeepRuns {
    Line {
        command: String,
        folder: String,
    },
    Words {
        argv: Vec<String>,
        folder: std::path::PathBuf,
        argv0: Option<String>,
    },
    Card {
        text: String,
    },
}

impl Plan<'_> {
    /// Whether the share follows its program through restarts (door/bound.rs `adopted`): one started by hand, or
    /// another account's.
    pub fn follows(&self) -> bool {
        matches!(self.reason, Some(Reason::ByHand | Reason::OtherAccount(_)))
    }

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
        match self.when {
            Return::SignIn => format!("{audience} can open it again after you sign in."),
            Return::ThisRun | Return::Unknown => {
                format!("{audience} can use it while it’s running.")
            }
        }
    }

    pub fn words(&self) -> Review {
        let name = &self.nature.name;
        let reason = self.reason.map(|reason| {
            let why = match reason {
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
            Method::ThisRun if self.follows() => (
                format!("svrngs won’t restart {name}. Each time the same program starts again on its port, the share follows it."),
                format!("Share {name}"),
            ),
            Method::ThisRun => (
                format!("svrngs won’t restart {name}."),
                "Share this run".into(),
            ),
        };
        let many = (self.terms.limit).map_or("Any number".into(), |n| n.to_string());
        let promise = format!("{} {many} at a time{}, until {}. You can change any of this, or stop, whenever you like.", self.promise(&self.audience()), self.terms.each, self.terms.until);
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

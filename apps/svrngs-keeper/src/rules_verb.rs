//! `svrngs-keeper rules <name>`: read, or change, what a program's person
//! lets it take of this computer (the library's `rules`). The one path by
//! which a kept program changes after it is kept: `run` refuses a name
//! that has a setup, and this renders that setup again.
//!
//! With `--json` it answers as `run --json` does, its refusals too, and
//! with the words it prints without it (`said`, `after`), so `svrngs rules`
//! and the home page say what this says and word nothing of their own.

use anyhow::bail;
use serde::Serialize;
#[cfg(target_os = "macos")]
use svrngs_keeper::launchd;
#[cfg(not(target_os = "macos"))]
use svrngs_keeper::systemd::SystemdUser;
use svrngs_keeper::{
    kept::{self, Places, Ruled, Took},
    podman::Podman,
    rules::{Change, First, Rules, Under},
};

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Outcome {
    /// Its rules now, only those set; whether it was started again to
    /// take them; and its unit, when it is a program Keeper keeps.
    Rules {
        #[serde(skip_serializing_if = "Option::is_none")]
        unit: Option<String>,
        rules: Rules,
        restarted: bool,
        /// Only after a memory size was set for a running program that
        /// held more than it, or whose holding could not be read.
        #[serde(skip_serializing_if = "Option::is_none")]
        memory_held: Option<Held>,
        /// Each rule in a line a person reads, as printed without `--json`.
        said: String,
        /// The line printed after them: what the change did, or how to
        /// make one.
        after: String,
    },
    /// A program run directly on a Mac: there is no rule it can be held to.
    #[cfg(target_os = "macos")]
    NotAvailable {
        unit: String,
        why: &'static str,
        said: String,
        /// What its person can do in place of a rule (rules.rs `aside`).
        after: String,
    },
    /// Nothing changed, and why, in the person's words.
    Refused { why: String },
}

/// What a running program held beside a memory size just set, said only
/// when that is why something happened or could not: a closed set.
#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Held {
    /// More than the size: it was started again, under it.
    Over,
    /// It could not be read, so nothing was started again: the size holds
    /// fully only from the program's next start.
    Unknown,
}

/// What a program run directly on a Mac is told of each of its rules.
#[cfg(target_os = "macos")]
const NOT_ON_A_MAC: &str = "not available on a Mac for a program run directly";

/// What `rules` was asked: each rule's word as its person typed it.
#[derive(Default)]
struct Asked<'a> {
    first: Option<&'a str>,
    cores: Option<&'a str>,
    memory: Option<&'a str>,
    json: bool,
}

pub fn run(places: &Places, name: &str, args: &[&str]) -> anyhow::Result<()> {
    let (mut flags, mut asked) = (args, Asked::default());
    while !flags.is_empty() {
        flags = match flags {
            ["--first", value, rest @ ..] if asked.first.is_none() => {
                asked.first = Some(value);
                rest
            }
            ["--cores", value, rest @ ..] if asked.cores.is_none() => {
                asked.cores = Some(value);
                rest
            }
            ["--memory", value, rest @ ..] if asked.memory.is_none() => {
                asked.memory = Some(value);
                rest
            }
            ["--json", rest @ ..] if !asked.json => {
                asked.json = true;
                rest
            }
            [flag, ..] => bail!("unexpected rules option: {flag}"),
            [] => unreachable!(),
        };
    }
    let did = ruled(places, name, &asked);
    let did = did.unwrap_or_else(|why| {
        tracing::debug!(%why, "rules: refused, nothing changed");
        Outcome::Refused {
            why: format!("{why:#}"),
        }
    });
    match did {
        outcome if asked.json => super::json(&outcome),
        Outcome::Refused { why } => bail!("{why}"),
        #[cfg(target_os = "macos")]
        Outcome::NotAvailable { said, after, .. } => {
            println!("{said}\n{after}");
            Ok(())
        }
        Outcome::Rules { said, after, .. } => {
            println!("{said}\n{after}");
            Ok(())
        }
    }
}

/// The outcome, with its words: for a change, how it was taken.
fn ruled(places: &Places, name: &str, asked: &Asked) -> anyhow::Result<Outcome> {
    let change = Change::parse(asked.first, asked.cores, asked.memory)?;
    // A change is one of the card commands: none other runs beside it.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    let _lock = match svrngs_keeper::runtime::Name::new(name) {
        Ok(name) if !change.is_empty() => Some(super::lock(places, &format!("name-{}", name.as_str()))?),
        _ => None,
    };
    #[cfg(target_os = "macos")]
    let done = {
        let kept = svrngs_keeper::runtime::Name::new(name)
            .ok()
            .map(|name| places.agent(&name).map(|agent| (agent.installed(), name)))
            .transpose()?
            .filter(|(installed, _)| *installed);
        match kept {
            Some((_, kept)) => {
                tracing::debug!(name, "rules: a program run directly on a Mac has none");
                Rules::default().changed(&change, name, Under::Agent)?;
                let (unit, why) = (launchd::label(&kept), NOT_ON_A_MAC);
                return Ok(Outcome::NotAvailable {
                    unit,
                    why,
                    said: format!("Rules for {name}:\n  first: {why}\n  cores: {why}\n  memory: {why}"),
                    after: svrngs_keeper::rules::aside(name),
                });
            }
            None => kept::rules_given(&Podman::default(), places, name, &change, Under::MachinePod)?,
        }
    };
    #[cfg(not(target_os = "macos"))]
    let done = {
        let keeper = std::env::current_exe()?;
        match kept::rules_kept(&SystemdUser::system(), places, name, &change, &keeper)? {
            Some(done) => done,
            None => kept::rules_given(&Podman::default(), places, name, &change, Under::Pod)?,
        }
    };
    let Ruled { unit, rules, took, .. } = done;
    let (said, after) = said(name, &rules, took, unit.is_some());
    Ok(Outcome::Rules {
        unit,
        rules,
        restarted: matches!(took, Took::Restarted | Took::Over(_)),
        memory_held: match took {
            Took::Over(_) => Some(Held::Over),
            Took::Unmeasured(_) => Some(Held::Unknown),
            Took::Read | Took::Same | Took::Restarted | Took::Running | Took::NextStart => None,
        },
        said,
        after,
    })
}

/// A program's rules, each in a line a person reads, defaults said as
/// defaults; then the line after them: after a change, whether it was
/// started again. `kept` is whether Keeper keeps the program.
fn said(name: &str, rules: &Rules, took: Took, kept: bool) -> (String, String) {
    let first = match rules.first {
        First::On => {
            "on, the default. It steps back for your own work on this computer, and it is the first to stop if memory runs short."
        }
        First::Off => "off. It competes evenly with your own work on this computer, by your choice.",
    };
    let cores = match rules.cores {
        None => "none, the default. It may use every core nothing else is using.".into(),
        Some(cores) => format!("{cores}. It may use that many cores at most."),
    };
    let memory = match rules.memory {
        None => "none, the default. It may use what memory is free.".into(),
        Some(memory) => format!("{memory}. It is stopped if it takes more, and it uses no swap."),
    };
    let after = match (took, kept) {
        (Took::Read, _) => {
            format!("Change one with: svrngs-keeper rules {name} --first on|off --cores <n>|none --memory <size>|none")
        }
        (Took::Same, _) => format!("These were the rules for {name} already. Nothing was changed or restarted."),
        (Took::Restarted, _) => format!("{name} was restarted to take them."),
        (Took::Over(most), _) => {
            format!("{name} was using more than {most} of memory, so it was started again under that size.")
        }
        (Took::Running, _) => format!("{name} was not restarted: it took them as it runs."),
        (Took::Unmeasured(most), _) => format!(
            "{name} was not restarted. How much memory it is using could not be read: if that is more than {most}, \
             the size holds only from its next start. To be sure now: svrngs-keeper restart {name}"
        ),
        (Took::NextStart, true) => {
            format!("{name} is not running, so nothing was restarted: it takes them when it starts.")
        }
        (Took::NextStart, false) => {
            format!("Nothing was restarted: this takes effect the next time {name} starts.")
        }
    };
    (
        format!("Rules for {name}:\n  first: {first}\n  cores: {cores}\n  memory: {memory}"),
        after,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use svrngs_keeper::rules::Memory;

    /// A memory size set for a running program says what became of it: over
    /// the size, it was started again and why; within it, nothing; and not
    /// read, that the size holds only from its next start, and the command
    /// that makes it hold now.
    #[test]
    fn a_memory_size_says_whether_the_program_was_started_again_and_why() {
        let most = Memory::parse("32m").unwrap();
        let rules = Rules {
            memory: Some(most),
            ..Rules::default()
        };
        let last = |took| said("coder", &rules, took, true).1;
        assert_eq!(
            last(Took::Over(most)),
            "coder was using more than 32m of memory, so it was started again under that size."
        );
        assert_eq!(last(Took::Running), "coder was not restarted: it took them as it runs.");
        assert_eq!(
            last(Took::Unmeasured(most)),
            "coder was not restarted. How much memory it is using could not be read: if that is more than 32m, \
             the size holds only from its next start. To be sure now: svrngs-keeper restart coder"
        );
    }
}

// SPDX-License-Identifier: AGPL-3.0-or-later
//! The share question: whether a lend's code is shown to its groups, its list seen first; Enter alone keeps it private.

use std::path::{Path, PathBuf};

use svrngs_node::lend::{Answer, Lend, Source};
use svrngs_node::source::{self, disk, Refused, Yes};

use crate::cli::{unkept, Here};
use crate::group;
use crate::refusal::Refusal;

/// What the lender reads above each question, every time something is offered.
const PRIVACY: &str = "Look the list over: svrngs holds back files named like secrets, but it can't see a password written inside your code. They read it from this computer while it's on. Nothing is copied to them.";

/// Asks whether `lend`'s code is shown to its groups, suggesting the folder of what answers on its port (`answers`);
/// each answer said on the terminal.
pub fn asked(
    here: &impl Here,
    root: &Path,
    lend: &Lend,
    answers: &[Answer],
) -> Result<(), Refusal> {
    let (name, home) = (&lend.name, crate::cli::home());
    let port = matches!(lend.source, Source::Port(_) | Source::Raw(..));
    let shipped = svrngs_node::share::PROGRAMS
        .iter()
        .any(|(kind, _)| *kind == lend.kind.as_str());
    let groups = groups_of(root, lend);
    tracing::debug!(target: "cli", lend = %name, port, shipped, shown = lend.terms.source.is_some(), terminal = here.terminal(), "cli: share — whether its code is asked about: a port's, of a kind svrngs ships no terms for, at a terminal");
    if !port || shipped || groups.is_empty() {
        return Ok(());
    }
    if let Some(code) = lend.terms.source {
        return again(here, root, lend, code.since);
    }
    if !here.terminal() {
        eprintln!("{name}'s code isn't shown: that needs a yes at a terminal.");
        return Ok(());
    }
    let offer = format!("Show {name}'s code to {groups} too?");
    let why = format!("Programs and agents in {groups} could then read how to use {name} from its code, with nothing for you to write.");
    let ran = answers.iter().find_map(|a| match a {
        Answer::Program {
            folder: Some(f), ..
        } => Some(expanded(f, home.as_deref())),
        _ => None,
    });
    let whole = |p: &Path| std::fs::canonicalize(p).unwrap_or(p.to_path_buf());
    // A program run from a place directly in home, Documents or ~/.config, has no folder of its own to suggest.
    let ran = ran.filter(|f| !source::personal(&whole(f), home.as_deref().map(whole).as_deref()));
    let (mut next, mut suggested) = (ran.clone(), ran.is_some());
    for _ in 0..5 {
        let Some(at) = next.take() else {
            let words = format!("{offer} {why}\nPaste the folder that holds {name}'s code, or press Enter to keep it to yourself: ");
            match here
                .prompt(name, &words, true)?
                .filter(|s| !s.trim().is_empty())
            {
                Some(pasted) => next = Some(expanded(pasted.trim(), home.as_deref())),
                None => return private(lend),
            }
            continue;
        };
        let (at, id, walked) = match looked(root, &at, home.as_deref(), lend) {
            Ok(looked) => looked,
            // A folder suggested and refused is never suggested; one named is refused in words.
            Err(refused) => {
                if !suggested {
                    eprintln!("{}", refused.said(&shown(&at, home.as_deref()), name));
                }
                suggested = false;
                continue;
            }
        };
        let (place, choices) = match suggested {
            true => (format!(" It runs from {}.", shown(&at, home.as_deref())), "Type l to list every file it would show, y to show it, a folder's path to show that one instead, or press Enter to keep it to yourself: "),
            false => (String::new(), "Type l to list every file it would show, y to show it, or press Enter to keep it to yourself: "),
        };
        let mut words = format!(
            "{offer}{place}\n{why}\n\n{}\n\n{PRIVACY}\n{choices}",
            source::told(&walked, name)
        );
        let mut said = here.prompt(name, &words, true)?.unwrap_or_default();
        // Listing asks again, a bounded few times, so an answer typed over and over never loops.
        for _ in 0..5 {
            if !matches!(said.trim(), "l" | "L") {
                break;
            }
            tracing::debug!(target: "cli", lend = %name, "cli: share — every file it would show listed, and asked again");
            words = format!("{}\n\n{choices}", source::every(&walked));
            said = here.prompt(name, &words, true)?.unwrap_or_default();
        }
        tracing::debug!(target: "cli", lend = %name, yes = said.trim() == "y", "cli: share — its lender's answer to showing its code");
        match said.trim() {
            "y" | "Y" | "yes" => {
                let ids = lend.terms.audience.ids().unwrap_or_default();
                let yes = Yes::of(at, id, &walked, ids.iter().cloned().collect());
                disk::keep(
                    root,
                    name,
                    &yes,
                    svrngs_node::door::unix_now().unwrap_or_default(),
                )
                .map_err(unkept(name, "is shared, and its code isn't shown"))?;
                eprintln!("{groups} can read {name}'s code now. To stop, share {name} again here and type stop.");
                return Ok(());
            }
            "" => return private(lend),
            other if suggested => {
                (next, suggested) = (Some(expanded(other, home.as_deref())), false)
            }
            _ => return private(lend),
        }
    }
    private(lend)
}

/// Asked again of `lend`, its code read since `since`: files and groups added since, each waiting, shown on a y;
/// none on stop.
fn again(here: &impl Here, root: &Path, lend: &Lend, since: i64) -> Result<(), Refusal> {
    let (name, home) = (&lend.name, crate::cli::home());
    let yes = disk::kept(root, name, true);
    let ids = lend.terms.audience.ids().unwrap_or_default();
    let (asked, unasked): (Vec<&String>, Vec<&String>) =
        (ids.iter()).partition(|id| yes.as_ref().is_none_or(|y| y.groups.contains(*id)));
    let (groups, unasked) = (group::names(root, asked), group::names(root, unasked));
    let folder = yes
        .as_ref()
        .map_or("a folder svrngs can't read now".into(), |y| {
            shown(&y.folder, home.as_deref())
        });
    let walked = yes.as_ref().and_then(|y| {
        let (handle, _) = disk::root(&y.folder, Some((y.dev, y.ino))).ok()?;
        disk::walk(&y.folder, &handle, None).ok()
    });
    let fits = walked.as_ref().map(source::fits);
    let waiting = match (&yes, &walked, &fits) {
        (Some(yes), Some(walked), Some(Ok(()))) => yes.waiting(walked),
        _ => Vec::new(),
    };
    tracing::debug!(target: "cli", lend = %name, kept = yes.is_some(), read = walked.is_some(), ?fits, waiting = waiting.len(), unasked, "cli: share — code already shown: files and groups added since, each waiting for a yes, files offered within the limits");
    let day = chrono::DateTime::from_timestamp(since, 0)
        .map(|t| t.with_timezone(&chrono::Local).format("%-d %b").to_string());
    let readers = match groups.is_empty() {
        true => "None of its groups".to_string(),
        false => groups,
    };
    let mut words = format!(
        "{readers} can read {name}'s code, from {folder} (since {}).",
        day.unwrap_or_default()
    );
    match fits {
        None => words += &format!("\nsvrngs can't read that folder now, so nobody else can either: it may have moved. To show it from where it is now, type stop, then share {name} again."),
        Some(Err(refused)) => words += &format!("\nFiles added since aren't offered: {}", refused.said(&folder, name)),
        Some(Ok(())) => {}
    }
    let mut offered = Vec::new();
    if let n @ 1.. = waiting.len() {
        let named: Vec<String> = waiting
            .iter()
            .take(8)
            .map(|p| source::plain(p.as_str()))
            .collect();
        let more = if n > 8 {
            format!(", and {} more", n - 8)
        } else {
            String::new()
        };
        words += &format!(
            "\n{n} {} added since, not shown yet: {}{more}.",
            if n == 1 { "file was" } else { "files were" },
            named.join(", ")
        );
        offered.push("those files".to_string());
    }
    if !unasked.is_empty() {
        words += &format!(
            "\n{unasked} can't read it yet: you said yes before {name} was shared with {unasked}."
        );
        offered.push(format!("it to {unasked}"));
    }
    let choices = match offered.is_empty() {
        true => "Type stop to stop showing it, or press Enter to keep showing it: ".into(),
        false => format!("Type y to show {} too, stop to stop showing its code, or press Enter to keep showing what you said yes to: ", offered.join(" and ")),
    };
    if !here.terminal() {
        if !unasked.is_empty() {
            eprintln!(
                "{unasked} can't read {name}'s code: showing it to them needs a yes at a terminal."
            );
        }
        return Ok(());
    }
    let said = here
        .prompt(name, &format!("{words}\n{choices}"), true)?
        .unwrap_or_default();
    match (said.trim(), yes) {
        ("stop", _) => {
            disk::stop(root, name).map_err(unkept(name, "still shows its code"))?;
            eprintln!("{name}'s code isn't shown any more.");
        }
        ("y" | "Y" | "yes", Some(mut yes)) if !offered.is_empty() => {
            yes.files.extend(waiting.into_iter().cloned());
            yes.groups.extend(ids.iter().cloned());
            disk::keep(root, name, &yes, since)
                .map_err(unkept(name, "shows only what you said yes to before"))?;
            eprintln!(
                "{} can read all of {name}'s code you said yes to.",
                groups_of(root, lend)
            );
        }
        _ => {}
    }
    Ok(())
}

/// The lender told the code stays theirs.
fn private(lend: &Lend) -> Result<(), Refusal> {
    let name = &lend.name;
    eprintln!(
        "{name}'s code isn't shown. You can show it later: share {name} again at a terminal."
    );
    Ok(())
}

/// `folder` whole and as the one it is, and what a walk of it shows; or why it isn't shown.
fn looked(
    root: &Path,
    folder: &Path,
    home: Option<&Path>,
    lend: &Lend,
) -> Result<(PathBuf, (u64, u64), source::Walked), Refused> {
    let folder = std::fs::canonicalize(folder).map_err(|_| Refused::NotAFolder)?;
    let home = home.and_then(|h| std::fs::canonicalize(h).ok());
    let data = std::fs::canonicalize(root).unwrap_or(root.to_path_buf());
    let held = group::groups(root)
        .into_iter()
        .map(|s| (s.name().to_string(), s.id().to_string()));
    let groups: Vec<(String, PathBuf)> = held
        .flat_map(|(n, id)| {
            disk::folders(root, &id)
                .into_iter()
                .map(move |d| (n.clone(), d))
        })
        .collect();
    if let Some(refused) = source::refused(&folder, home.as_deref(), &data, &groups) {
        return Err(refused);
    }
    let (handle, id) = disk::root(&folder, None)?;
    let walked = disk::walk(&folder, &handle, None)?;
    source::fits(&walked)?;
    tracing::debug!(target: "cli", lend = %lend.name, folder = %folder.display(), shown = walked.shown().0.len(), "cli: share — a folder looked through for its code");
    Ok((folder, id, walked))
}

/// The names of the groups `lend` reaches, as its lender reads them: "House", "House and Lab".
pub fn groups_of(root: &Path, lend: &Lend) -> String {
    group::names(root, lend.terms.audience.ids().unwrap_or_default())
}

/// `folder` with `~` for the home folder, as its lender reads it.
fn shown(folder: &Path, home: Option<&Path>) -> String {
    let under = home.and_then(|h| folder.strip_prefix(h).ok());
    under.map_or(folder.display().to_string(), |p| {
        format!("~/{}", p.display())
    })
}

/// `typed` as a folder, its `~` the home folder.
fn expanded(typed: &str, home: Option<&Path>) -> PathBuf {
    match (
        typed.strip_prefix("~/").or((typed == "~").then_some("")),
        home,
    ) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(typed),
    }
}

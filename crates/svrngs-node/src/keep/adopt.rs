// SPDX-License-Identifier: AGPL-3.0-or-later
//! Adopts what an older release kept through svrngs-keeper into this controller's intent at start, so an update asks
//! nothing and stops nothing running.

use std::collections::BTreeMap;
use std::path::Path;

use svrngs_keeper::kept::{self, Places};

use super::os::{read, Os};
use super::{
    control, hash, intent, render, Applied, Boot, Card, Host, Images, Intent, Name, Native, Origin,
    Program, Rules, Seen, Source, State, Unit, Want,
};

/// One program as Keeper kept it: card and rules as this controller's, wanted stopped until the OS is read, and the
/// hashes its unit may hold as Keeper's.
pub struct Kept {
    pub program: Program,
    pub seals: Vec<String>,
}

/// What becomes of one program Keeper kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adopted {
    pub program: Program,
    /// The record of its file, where the file is this controller's to own.
    pub applied: Option<Applied>,
    /// Keeper's own unit for it is retired first: a program of images
    /// whose unit Keeper sealed.
    pub retire: bool,
}

/// `kept` as ours given `seen`, as its person left it; its file ours where Keeper's seal holds; a failed or hand-run
/// one waits ([`Boot::WhenAsked`]).
pub fn adopted(name: &Name, kept: Kept, seen: &Seen, host: &Host) -> Adopted {
    let (at_login, state) = match &seen.unit {
        Unit::Known {
            at_login, state, ..
        } => (*at_login, Some(state)),
        Unit::Unknown => (false, None),
    };
    let runs = matches!(state, Some(State::Running { .. } | State::Starting));
    let failed = matches!(state, Some(State::Failed(_)));
    let running = at_login || runs;
    let want = match (running, failed) {
        (true, false) => Want::Running { starts: 1 },
        (true, true) => Want::Running { starts: 0 },
        (false, _) => Want::Stopped,
    };
    let boot = match (at_login, runs) {
        (false, true) => Boot::WhenAsked,
        _ => kept.program.boot,
    };
    let sealed = seen
        .file
        .as_deref()
        .is_some_and(|file| kept.seals.contains(&hash(file)));
    let program = Program {
        want,
        boot,
        ..kept.program
    };
    let images = matches!(program.source, Source::Images { .. });
    let applied = match (&seen.file, images) {
        (None, _) | (Some(_), true) => None,
        (Some(file), false) => {
            let text = render::text(name, &program, host);
            // Its file as Keeper sealed it, or as this controller would write it, is this controller's; any other was
            // changed by another hand, recorded so and left.
            let text = match sealed || *file == text {
                true => hash(file),
                false => kept.seals.first().cloned().unwrap_or_else(|| hash(&text)),
            };
            Some(Applied {
                text,
                started: u32::from(running),
                ..Applied::default()
            })
        }
    };
    let retire = images && sealed;
    tracing::debug!(target: "keep", name = name.as_str(), running, failed, ?boot, sealed, images, retire, owned = applied.is_some(), "keep: a program Keeper kept, adopted: wanted running, failed and not started again, or by hand and not at login");
    Adopted {
        program,
        applied,
        retire,
    }
}

/// A card and its rules as a program of this controller's, wanted stopped.
pub fn program(card: Card, rules: Rules, boot: Boot, origin: &Origin) -> Result<Program, String> {
    let source = match card.native {
        Some(_) => Source::Native(Native::of(card).map_err(|e| e.to_string())?),
        // Keeper ran a card of images only with no asks, at its own door.
        None => Source::Images {
            images: Images::of(card.clone(), card.door.port, true).map_err(|e| e.to_string())?,
            from: None,
            when_stopped: None,
        },
    };
    Ok(Program {
        source,
        rules,
        boot,
        want: Want::Stopped,
        origin: origin.clone(),
    })
}

/// Every program Keeper kept at `places` not yet in `dir`, adopted, or said why and left for next start; never blocks
/// svrngs. Returns those moved.
pub fn keepers(os: &dyn Os, places: &Places, dir: &Path, boot: Boot, origin: &Origin) -> Vec<Name> {
    let names = match kept::names(places) {
        Ok(names) => names,
        Err(why) => {
            tracing::warn!(target: "keep", %why, "keep: what Keeper kept could not be read, so none of it is adopted");
            return Vec::new();
        }
    };
    // An intent that can't be read stops the loop's own start too.
    let Ok((intent, unread)) = intent::load(&dir.join("intent")) else {
        return Vec::new();
    };
    let mut found = BTreeMap::new();
    for name in names.iter().filter_map(|n| Name::new(n).ok()) {
        let held = intent.contains_key(&name) || unread.contains_key(&name);
        let kept = (!held).then(|| read_kept(places, &name, boot, origin));
        tracing::debug!(target: "keep", name = name.as_str(), held, read = ?kept.as_ref().map(|k| k.as_ref().err()), "keep: a program Keeper kept; one held already has its files of Keeper's removed");
        match kept {
            None => forget(places, &name),
            Some(Ok(kept)) => drop(found.insert(name, kept)),
            Some(Err(_)) => {}
        }
    }
    // A Mac's stop Keeper parked aside is read as this controller's stop.
    found.retain(|name, _| {
        let unparked = os.unpark(name);
        tracing::debug!(target: "keep", name = name.as_str(), ?unparked, "keep: Keeper's parked stop, taken up; one that could not be waits for the next start");
        unparked.is_ok()
    });
    // Observed as the programs they are, so each is read where it is.
    let asked: Intent = (found.iter())
        .map(|(name, kept)| (name.clone(), kept.program.clone()))
        .collect();
    let observed = match os.observe(&asked, &asked.keys().cloned().collect()) {
        Ok(observed) => observed,
        Err(why) => {
            tracing::warn!(target: "keep", %why, "keep: the OS could not be read, so Keeper's programs wait for the next start");
            return Vec::new();
        }
    };
    let mut moved = Vec::new();
    for (name, kept) in found {
        let seen = observed.programs.get(&name).unwrap_or(&Seen::NONE);
        let a = adopted(&name, kept, seen, &observed.host);
        let taken = (|| {
            if a.retire {
                os.retire(&name)?;
            }
            intent::save(&dir.join("intent"), &name, &a.program)?;
            let applied = a.applied.as_ref();
            applied.map_or(Ok(()), |a| {
                control::saved(&dir.join("applied"), &name, Some(a))
            })
        })();
        match taken {
            Ok(()) => forget(places, &name),
            Err(why) => {
                tracing::warn!(target: "keep", name = name.as_str(), %why, "keep: a program Keeper kept was not adopted; Keeper's files of it stay for the next start");
                continue;
            }
        }
        if a.retire {
            moved.push(name);
        }
    }
    moved
}

/// Each of `moved`, once svrngs runs it in Keeper's place, read as its job up to `looks` times, and its lends
/// [`carried`]; one never running is said.
pub fn carry(data_dir: &Path, moved: Vec<Name>, looks: u32) {
    for name in moved {
        let unit = crate::job::kept_as(&name);
        let mut now = crate::job::now(&unit);
        for _ in 0..looks {
            if now.is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
            now = crate::job::now(&unit);
        }
        match now {
            Ok(now) => carried(data_dir, &now.keep),
            Err(why) => {
                tracing::warn!(target: "keep", unit = unit.as_str(), why, "keep: a program moved off Keeper's unit never ran here, so its lends were not carried")
            }
        }
    }
}

/// Grants the job svrngs now runs a program Keeper kept as to each lend approved to it, by svrngs's own record of the
/// move, never what holds the port.
pub fn carried(data_dir: &Path, now: &crate::job::Keep) {
    let lends = crate::lend::all(data_dir).into_iter().flatten().flatten();
    for lend in lends {
        let was = lend.terms.keep.clone();
        // Approved to it: granted Keeper's unit, or following the program it is named for.
        let named =
            Name::new(lend.name.as_str()).is_ok_and(|n| crate::job::kept_as(&n) == now.unit);
        let follows = !matches!(
            lend.terms.follows,
            None | Some(crate::lend::Follows::Nothing)
        );
        let approved = lend.terms.approved.as_ref().is_some_and(|a| !a.held);
        let followed = was.is_none() && named && follows && approved;
        let keepers = followed || was.as_ref().is_some_and(|k| k.unit == now.unit && k != now);
        let written = keepers.then(|| {
            crate::lend::mutate(data_dir, &lend.name, |l| {
                if l.terms.keep == was {
                    l.terms.keep = Some(now.clone());
                }
            })
        });
        tracing::debug!(target: "keep", lend = %lend.name, unit = %now.unit, keepers, followed, ?written, "keep: a lend approved to a program Keeper kept granted the job svrngs runs it as, or left as it is");
    }
}

fn read_kept(places: &Places, name: &Name, boot: Boot, origin: &Origin) -> Result<Kept, String> {
    let text =
        read(&places.card_path(name))?.ok_or_else(|| format!("{} has no card", name.as_str()))?;
    let card = Card::parse(&text).map_err(|e| e.to_string())?;
    let rules = kept::rules_of(places, name).map_err(|e| e.to_string())?;
    let seals = read(&places.card_dir(name).join(kept::SEAL))?.unwrap_or_default();
    let seals = seals.split_whitespace().map(str::to_owned).collect();
    let program = program(card, rules, boot, origin)?;
    Ok(Kept { program, seals })
}

/// Keeper's files of `name` gone: its card, rules and seal. Its folder
/// stays, where a Mac's agent still writes what its program prints.
fn forget(places: &Places, name: &Name) {
    let seal = places.card_dir(name).join(kept::SEAL);
    for file in [places.card_path(name), places.rules_path(name), seal] {
        let gone = std::fs::remove_file(&file);
        tracing::debug!(target: "keep", path = %file.display(), ?gone, "keep: a file of Keeper's removed");
    }
}

#[cfg(test)]
#[path = "adopt/tests.rs"]
mod tests;

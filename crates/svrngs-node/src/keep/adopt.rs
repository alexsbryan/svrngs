// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a release before this one kept through Keeper (svrngs-keeper, the
//! program svrngs asked before it kept programs itself), taken into this
//! controller's intent and record as it starts, so an update asks its
//! person nothing and starts and stops nothing that was running, but for
//! a unit an older Keeper wrote (below).
//!
//! Keeper kept each program as its card, its rules and the seal of the
//! unit it wrote (`$XDG_DATA_HOME/svrngs-keeper/<name>/compose.yaml`,
//! `rules.json`, `unit.hash`; svrngs-keeper kept.rs `Places`). A native
//! program's unit is this controller's render byte for byte (render.rs),
//! at the same path, so one Keeper wrote is recorded as this controller's
//! and nothing is done to it. One a Keeper before 1.18.0 wrote has none
//! of the lines that put its person first (svrngs-keeper unit.rs
//! `settings`), so the loop writes them and, where it runs, starts it
//! once to take them, as 1.18.0's Keeper did (its kept.rs `refresh`): a
//! unit changes slices only at a start. A program of images ran through
//! Keeper's own program (`serve-card`), which a release no longer carries:
//! Keeper's unit is retired ([`Os::retire`]) and the program started as
//! this controller runs one, from the same volumes, once. On a Mac, an
//! agent Keeper stopped had its plist parked aside, which is first made
//! this controller's stop ([`Os::unpark`]) so it is read as stopped.
//!
//! Level, as the loop is: a name already in the intent is taken no more,
//! and Keeper's files of it go only once its intent is saved, so a start
//! interrupted between takes it up again where it stopped.

use std::collections::BTreeMap;
use std::path::Path;

use svrngs_keeper::kept::{self, Places};

use super::os::{read, Os};
use super::{
    control, hash, intent, render, Applied, Boot, Card, Host, Images, Intent, Name, Native, Origin,
    Program, Rules, Seen, Source, State, Unit, Want,
};

/// One program as Keeper kept it: its card and rules as a program of this
/// controller's, wanted stopped until the OS is read, and the hashes of
/// the texts its unit may hold and be Keeper's own.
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

/// `kept` as this controller's, given how the OS says it stands (`seen`):
/// wanted running where its unit starts at login or runs now, stopped
/// otherwise, as its person last left it; its file this controller's where
/// Keeper's seal holds it, or held as edited by another hand where not.
/// One its manager left failed is wanted running with no start of its
/// person's yet, so it is not started until they start it; one that runs
/// but not at login still starts only when they start it
/// ([`Boot::WhenAsked`]).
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
            // Its file as Keeper sealed it, or as this controller would
            // write it, is this controller's; any other was changed by
            // another hand, and is recorded so, to be left as it stands.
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

/// Every program Keeper kept at `places` and this controller does not yet
/// hold in `dir`, adopted there; each one that could not be is said why
/// and left to Keeper's files for the next start. Nothing here stops svrngs
/// starting. The programs of images moved off Keeper's unit, whose lends
/// are [`carried`] once each runs here.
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

/// Each of `moved`, once svrngs runs it in Keeper's place, read as its job
/// (job.rs `now`) a tenth of a second apart, `looks` times at most, and its
/// lends [`carried`] to it; one that never runs is said, its lends left.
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

/// Each lend its lender approved to a program Keeper kept, its grant
/// naming the unit `now` names, granted `now`: the job svrngs runs that
/// program as since it moved it off Keeper's unit (`keepers`), as svrngs's
/// own record of the move says, never what holds its port. A compare-and-
/// set through `lend::mutate`, kept in events.jsonl; every other lend
/// untouched. The door renews each from its grant at its next judgment
/// (door/bound.rs `renewed`).
pub fn carried(data_dir: &Path, now: &crate::job::Keep) {
    let lends = crate::lend::all(data_dir).into_iter().flatten().flatten();
    for lend in lends {
        let was = lend.terms.keep.clone();
        let keepers = was.as_ref().is_some_and(|k| k.unit == now.unit && k != now);
        let written = keepers.then(|| {
            crate::lend::mutate(data_dir, &lend.name, |l| {
                if l.terms.keep == was {
                    l.terms.keep = Some(now.clone());
                }
            })
        });
        tracing::debug!(target: "keep", lend = %lend.name, unit = %now.unit, keepers, ?written, "keep: a lend approved to a program Keeper kept granted the job svrngs runs it as, or left as it is");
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

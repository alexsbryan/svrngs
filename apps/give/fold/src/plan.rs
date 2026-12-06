//! What a computer that keeps apps does now, pure over each group's fold and what runs on it, by the page's one fold
//! (AGENTS.md 8). No clock, no I/O.

use std::collections::BTreeMap;
use std::num::NonZeroU64;
use std::time::Duration;

use serde_json::{Value, json};

use crate::{Keeping, Kept};

/// How often a kept app's state is copied into the group's folder:
/// [`crate::EVERY`], whose doc says why.
pub const EVERY: Duration = Duration::from_secs(crate::EVERY);

/// How long a start that failed waits before the same act is tried again.
pub const RETRY: Duration = Duration::from_secs(60);

/// An app that exits within this of its start did not start (GIVE.md §4); one that exits later ran, and its copies
/// stand.
pub const EARLY: Duration = Duration::from_secs(60);

/// Whether svrngs has heard from a group since it came up; until a round ends the record may predate this computer's
/// absence. Only [`plan`] acts on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heard {
    /// No round has ended since svrngs came up.
    NotYet,
    /// A round ended, and members answered this many exchanges since.
    From(NonZeroU64),
    /// A round ended and none answered. This computer is alone in its
    /// groups, or reaches nobody in them now.
    FromNone,
}

/// An app this computer keeps now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Running {
    pub group: String,
    /// The act it keeps it by.
    pub act: String,
    /// Where its door listens on this computer's loopback.
    pub at: u16,
    /// When its last snapshot was taken, in seconds.
    pub snapshot: u64,
    /// When it started, in seconds.
    pub began: u64,
    /// The copy it started from, if any.
    pub from: Option<String>,
}

/// The state an app's volumes hold here: the keeping and group it was kept by, and whether it is in the group's folder
/// as is, from a clean stop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    pub group: String,
    pub act: String,
    pub copied: bool,
}

/// One thing to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Say in `group` that this computer can keep.
    Ready {
        group: String,
    },
    Start {
        group: String,
        app: String,
        keeping: Keeping,
    },
    /// Start nothing yet: `act` names this computer to keep `app`, in a
    /// group svrngs has not heard from since it came up ([`Heard::NotYet`]).
    Wait {
        group: String,
        app: String,
        act: String,
    },
    Snapshot {
        app: String,
    },
    /// Whether an app started within [`EARLY`] still runs.
    Check {
        app: String,
    },
    /// Unlend it, snapshot it, write its move to the computer whose person
    /// said yes, and stop it.
    Move {
        app: String,
        keeping: Keeping,
    },
    /// Unlend it and stop it: with a copy of the state it had, kept apart,
    /// or, for a copy that did not start, none.
    Stop {
        app: String,
        why: String,
        copy: bool,
    },
    /// Copy the state held here, kept by `act`, which the record no longer
    /// names this computer for, as this computer had it.
    Had {
        group: String,
        app: String,
        act: String,
    },
    /// Carry out a person's stop with a copy: say it began, unlend it, stop it, copy its stopped state apart, say it
    /// stopped naming that copy.
    Halt {
        group: String,
        app: String,
        keeping: Keeping,
    },
    /// A keeping this computer will not take up, and why.
    Refuse {
        group: String,
        app: String,
        why: String,
    },
}

impl Step {
    /// The app this step starts or stops here, so not lent in that round (custody/run.rs `lend_kept`); `Check` and
    /// `Snapshot` leave it running.
    pub fn changes(&self) -> Option<&str> {
        match self {
            Step::Start { app, .. }
            | Step::Move { app, .. }
            | Step::Stop { app, .. }
            | Step::Had { app, .. }
            | Step::Halt { app, .. } => Some(app),
            Step::Ready { .. }
            | Step::Wait { .. }
            | Step::Snapshot { .. }
            | Step::Check { .. }
            | Step::Refuse { .. } => None,
        }
    }
}

/// Whether `me` must say its `ready` again: its latest among `acts` (none being nothing) differs from `cannot`, `stops`
/// or [`crate::RULES`].
pub fn resay(acts: &[Value], me: &str, cannot: &Value) -> bool {
    let said = (acts.iter().rev())
        .find(|op| op["actor"] == me && op["payload"]["kind"] == "ready")
        .map(|op| &op["payload"]);
    let none = json!({});
    let said = said.map(|p| {
        (
            if p["cannot"].is_null() { &none } else { &p["cannot"] },
            p["stops"] == true,
            p["rules"].as_u64(),
        )
    });
    said != Some((cannot, true, Some(crate::RULES)))
}

/// This computer's `ready`: what it can't run here, that it stops apps with a copy (docs/APP_ACCESS_AND_STOP.md §4),
/// and the rules its fold reads by.
pub fn readiness(cannot: Value) -> Value {
    json!({ "kind": "ready", "cannot": cannot, "stops": true, "rules": crate::RULES })
}

/// What this computer does now: stops and copies before starts; a start in a group not yet heard from waits
/// ([`Step::Wait`]), its record maybe stale.
pub fn plan(
    me: &str,
    folds: &[(String, Heard, Kept)],
    running: &BTreeMap<String, Running>,
    held: &BTreeMap<String, Held>,
    failed: &BTreeMap<String, (String, u64)>,
    now: u64,
    every: Duration,
) -> Vec<Step> {
    let (mut steps, mut starts, mut halts) = (Vec::new(), Vec::new(), Vec::new());
    let mut wanted: BTreeMap<&str, (&str, &Keeping)> = BTreeMap::new();
    // What a stop holds here, by app and group: never wanted running, given up, nor copied as another's
    // (docs/APP_ACCESS_AND_STOP.md §4).
    let mut still: BTreeMap<&str, &str> = BTreeMap::new();
    let waits = |app: &str, act: &str| {
        (failed.get(app)).is_some_and(|(a, at)| a == act && now.saturating_sub(*at) < RETRY.as_secs())
    };
    let unheard = |group: &str| (folds.iter()).any(|(g, heard, _)| g == group && *heard == Heard::NotYet);
    for (group, _, kept) in folds {
        if !kept.can_keep.contains_key(me) {
            steps.push(Step::Ready { group: group.clone() });
        }
        for (app, keeping) in kept.apps.iter().filter(|(_, k)| k.keeper == me) {
            match &keeping.state {
                crate::State::Running => {}
                crate::State::StopPending(stop) => {
                    still.insert(app, group);
                    if !waits(app, &stop.act) {
                        let (group, app, keeping) = (group.clone(), app.clone(), keeping.clone());
                        halts.push(Step::Halt { group, app, keeping });
                    }
                    continue;
                }
                crate::State::Stopped(..) => {
                    still.insert(app, group);
                    continue;
                }
            }
            // svrngs lends a port to every group its person is in, under one
            // name, so this computer keeps one app of a kind at a time.
            if let Some((other, _)) = wanted.get(app.as_str()) {
                let why = format!("this computer keeps {app} for {other} already");
                steps.push(Step::Refuse {
                    group: group.clone(),
                    app: app.clone(),
                    why,
                });
                continue;
            }
            wanted.insert(app, (group, keeping));
        }
    }
    for (app, r) in running {
        if still.get(app.as_str()) == Some(&r.group.as_str()) {
            continue;
        }
        match wanted.get(app.as_str()) {
            Some((g, k)) if *g == r.group && k.act == r.act && k.failed.is_some() => steps.push(Step::Stop {
                app: app.clone(),
                why: "the copy it started from did not start, so the group chooses another".into(),
                copy: false,
            }),
            Some((g, k)) if *g == r.group && k.act == r.act => {
                let yes = (k.offer.as_ref()).filter(|o| o.answer == crate::Answer::Yes);
                // A move stops the app, and a program stopping is no start
                // that failed: it is watched only while it is not moving.
                let moving = yes.is_some_and(|yes| !waits(app, &yes.act));
                if !moving && now.saturating_sub(r.began) < EARLY.as_secs() {
                    steps.push(Step::Check { app: app.clone() });
                }
                if moving {
                    let keeping = (*k).clone();
                    steps.push(Step::Move {
                        app: app.clone(),
                        keeping,
                    });
                } else if yes.is_none() && now.saturating_sub(r.snapshot) >= every.as_secs() {
                    steps.push(Step::Snapshot { app: app.clone() });
                }
            }
            Some(_) => steps.push(Step::Stop {
                app: app.clone(),
                why: "it is kept here by another act now, so it starts again from that".into(),
                copy: true,
            }),
            None => steps.push(Step::Stop {
                app: app.clone(),
                why: "the group's record names another computer to keep it, or none".into(),
                copy: true,
            }),
        }
    }
    let stopping = |app: &str, h: &Held| still.get(app) == Some(&h.group.as_str());
    let had = (held.iter()).filter(|(app, h)| !running.contains_key(*app) && !h.copied && !stopping(app, h));
    for (app, h) in had {
        let named = (wanted.get(app.as_str())).is_some_and(|(_, k)| k.act == h.act);
        if !named && !waits(app, &h.act) {
            steps.push(Step::Had {
                group: h.group.clone(),
                app: app.clone(),
                act: h.act.clone(),
            });
        }
    }
    for (app, (group, k)) in wanted {
        let same = (running.get(app)).is_some_and(|r| r.group == group && r.act == k.act);
        if same || waits(app, &k.act) {
            continue;
        }
        if k.failed.is_some() {
            let why = "the copy it started from did not start here; it waits for a person to choose another".into();
            steps.push(Step::Refuse {
                group: group.into(),
                app: app.into(),
                why,
            });
            continue;
        }
        starts.push(if unheard(group) {
            Step::Wait {
                group: group.into(),
                app: app.into(),
                act: k.act.clone(),
            }
        } else {
            Step::Start {
                group: group.into(),
                app: app.into(),
                keeping: k.clone(),
            }
        });
    }
    steps.extend(halts);
    steps.extend(starts);
    steps
}

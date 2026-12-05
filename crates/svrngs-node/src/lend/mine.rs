// SPDX-License-Identifier: AGPL-3.0-or-later
//! A lender using their own lend (DESIGN §3, "Yours first"): "I'm using it
//! now", kept beside the lend's declaration, never in it, so holding it
//! back and being done cannot lose its groups, keys or limit. Its end is
//! the lender's, picked at the moment ([`Back`]); once it passes the lend
//! reads as shared again, with nothing to undo, as the door reads this at
//! each request against the clock ([`mine`]). What a hold does to everyone
//! else is decided once, here, from the lend's limit ([`Held::of`]).
//! svrn-docs rings/current/LENDER_HOLD.md is its design.
//!
//! ```text
//!   <data dir>/mine/<lend>.json   {"from":1764529200,"back":{"at":1764532800}}  or  …"back":"done"}
//! ```

use std::num::NonZeroU16;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{changed, lends_dir, lock_lend, removed, unwritable, Credentials, LendError, LendName};

/// When a lend its lender is using is back for everyone else: the closed
/// set they pick from, an hour or a time both said as an instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Back {
    /// At this Unix second.
    At(i64),
    /// When its lender says they are done.
    Done,
}

/// A lender's hold, as kept: when it began, which its grace runs from and
/// a new end never moves, and when it is back. A field it does not know is
/// refused, never read as shared (ARCH 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mine {
    pub from: i64,
    pub back: Back,
}

/// What a hold does to everyone else, by the lend's limit now: one
/// decision, which the door, the lists, the pages and the CLI all read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Held {
    /// No limit, or a limit of 1: the lender's alone. Others wait, and
    /// what they had open is cut once its grace ends.
    Lock,
    /// A limit of N > 1: the lender keeps one place, and others share
    /// these N−1; nothing is cut.
    #[serde(rename = "place")]
    OnePlace(NonZeroU16),
}

impl Held {
    /// A lock with no limit or a limit of 1 (the operator's call: an unset
    /// limit is the lender's machine whole); one place of any more.
    pub fn of(limit: Option<NonZeroU16>) -> Self {
        let others = limit.and_then(|l| NonZeroU16::new(l.get() - 1));
        others.map_or(Held::Lock, Held::OnePlace)
    }
}

/// A hold as a list tells it ([`Offered::mine`](super::Offered)): when it
/// is back, `null` when that can't be read, which the door takes as a lock,
/// and what it does to others. Never when it began.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Using {
    pub back: Option<Back>,
    pub held: Held,
}

/// What its lender is asked before setting the lend `name`'s limit to
/// `limit` (LENDER_HOLD §3.10), as it reads now: before a command's plan,
/// whose write asks again under the lock ([`super::publish`]).
pub fn pauses(data_dir: &Path, name: &LendName, limit: Option<NonZeroU16>) -> Option<&'static str> {
    let had = super::read(data_dir, name).ok()??.terms.limit;
    turns(data_dir, name, had, limit)
}

/// Words when a limit from `had` to `limit` would turn the place the lend
/// `name`'s lender keeps while using it into a pause for everyone else;
/// none when it wouldn't, the other way round included, which just applies.
pub(super) fn turns(
    data_dir: &Path,
    name: &LendName,
    had: Option<NonZeroU16>,
    limit: Option<NonZeroU16>,
) -> Option<&'static str> {
    mine(data_dir, name, crate::door::unix_now()).ok()??;
    let turns = matches!(Held::of(had), Held::OnePlace(_)) && Held::of(limit) == Held::Lock;
    tracing::debug!(target: "lend", lend = %name, ?had, ?limit, turns, "lend: a limit change while its lender uses it, asked first when it would pause sharing");
    turns.then_some("This pauses sharing while you use it.")
}

/// How a change of limit met its lender's hold ([`limit`]): a closed set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limited {
    Set,
    Unlent,
    /// Nothing written: words that ask first, as it would pause sharing.
    Asks(&'static str),
}

/// The lend `name`'s limit set to `limit` under its lock, the question
/// [`turns`] asks read inside the same change as the write, so both see
/// one state (LENDER_HOLD §3.10): asked, nothing written, unless its
/// lender has said yes (`pauses`).
#[track_caller]
pub fn limit(
    data_dir: &Path,
    name: &LendName,
    limit: Option<NonZeroU16>,
    pauses: bool,
) -> Result<Limited, LendError> {
    let mut asked = Limited::Unlent;
    changed(data_dir, name, None, Credentials::Keep, |had, _| {
        let mut lend = had?;
        let asks = turns(data_dir, name, lend.terms.limit, limit).filter(|_| !pauses);
        asked = asks.map_or(Limited::Set, Limited::Asks);
        tracing::debug!(target: "lend", lend = %name, was = ?lend.terms.limit, now = ?limit, ?asked, "lend: its limit changed, or asked first");
        lend.terms.limit = limit;
        (asked == Limited::Set).then_some(lend)
    })?;
    Ok(asked)
}

/// Where the lend `name`'s lender keeps that they are using it.
pub fn mine_path(data_dir: &Path, name: &LendName) -> PathBuf {
    data_dir.join("mine").join(format!("{name}.json"))
}

/// The lend `name`'s hold while its lender is using it at `now`, in Unix
/// seconds: none when they are not, or the end they picked has passed.
/// With no clock (`None`), an end at a time is taken as not yet passed.
pub fn mine(data_dir: &Path, name: &LendName, now: Option<i64>) -> Result<Option<Mine>, LendError> {
    let path = mine_path(data_dir, name);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            tracing::debug!(target: "lend", lend = %name, "lend: no hold kept by its lender");
            return Ok(None);
        }
        Err(source) => return Err(LendError::Unreadable { path, source }),
    };
    let kept: Mine =
        serde_json::from_str(&text).map_err(|source| LendError::Malformed { path, source })?;
    let passed = matches!((kept.back, now), (Back::At(at), Some(now)) if at <= now);
    tracing::debug!(target: "lend", lend = %name, ?kept, now, passed, "lend: its lender using it, or the end they picked passed, so it is shared again");
    Ok(Some(kept).filter(|_| !passed))
}

/// Keep that the lend `name`'s lender is using it until `back`, from `now`
/// or from when a hold still kept began; or, with none, that they are done.
/// Under its lock like every change, and nothing of its declaration read
/// or written. `false` when this computer lends nothing by that name; an
/// end at or before `now` refused, which would read as shared at once.
pub fn keep_mine(
    data_dir: &Path,
    name: &LendName,
    back: Option<Back>,
    now: i64,
) -> Result<bool, LendError> {
    let _held = lock_lend(data_dir, name, true)?;
    if !lends_dir(data_dir).join(format!("{name}.json")).exists() {
        tracing::debug!(target: "lend", lend = %name, "lend: not kept as its lender's — none declared by that name");
        return Ok(false);
    }
    let Some(back) = back else {
        return forget_if(data_dir, name, true).map(|()| true);
    };
    if matches!(back, Back::At(at) if at <= now) {
        tracing::debug!(target: "lend", lend = %name, ?back, now, "lend: not kept as its lender's — the end picked has passed");
        return Err(LendError::Passed);
    }
    let kept = mine(data_dir, name, Some(now)).ok().flatten();
    let from = kept.map_or(now, |k| k.from);
    tracing::debug!(target: "lend", lend = %name, ?back, from, kept = kept.is_some(), "lend: its lender using it until then, its grace from when the hold began");
    let path = mine_path(data_dir, name);
    let dir = path.parent().expect("mine has a folder");
    std::fs::create_dir_all(dir).map_err(unwritable(dir))?;
    let text = serde_json::to_string(&Mine { from, back }).expect("a hold always serializes");
    crate::declared::write_whole(&path, text.as_bytes())
        .map_err(|(path, source)| LendError::Unwritable { path, source })?;
    Ok(true)
}

/// When `gone`, its lender done with the lend `name`, or a hold left from
/// a lend of that name before ([`super::declare`], `changed`): none kept,
/// its lock held by the caller.
pub(super) fn forget_if(data_dir: &Path, name: &LendName, gone: bool) -> Result<(), LendError> {
    let path = mine_path(data_dir, name);
    if !gone {
        return Ok(());
    }
    let had = removed(std::fs::remove_file(&path), &path)?;
    tracing::debug!(target: "lend", lend = %name, had, "lend: no hold kept by its lender");
    Ok(())
}

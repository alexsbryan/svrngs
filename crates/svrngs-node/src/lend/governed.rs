// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a lend's app lets its groups govern (svrn-docs APP_CONTRACT.md v1): `governed` in its head, one entry per
//! `POST /ops/v1/<verb>`.

use serde::{Deserialize, Serialize};

/// The one version of `governed` this build reads; any other refuses the whole lend, never read as none.
const VERSION: u64 = 1;

/// A lend's governed operations, read whole or refused: an unknown version, `null`, none, or a verb twice is never
/// read as ungoverned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Wire", into = "Wire")]
pub struct Governed(Vec<Op>);

/// `governed` as written, `{"v": 1, "ops": [...]}`: the contract's `Governed` (contract/svrngs.yaml), its words checked.
type Wire = svrngs_contract::Governed<u64, Vec<Op>>;

/// One governed operation: its verb, and the amount it carries, if any; absent, never `null`.
pub type Op = svrngs_contract::GovernedOp<Word, Amount>;

/// An operation's one amount: its body key, unit, the range the lender offers, step, and whether the app may run lower.
pub type Amount = svrngs_contract::GovernedAmount<Word, Word, i64, i64, std::num::NonZeroU32, bool>;

/// A verb, key or unit: 1 to 32 of `a-z`, `0-9` and `_`, a letter first, compared byte for byte; no alias reads as it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Word(String);

impl TryFrom<String> for Word {
    type Error = String;
    fn try_from(raw: String) -> Result<Self, String> {
        let first = raw.bytes().next().is_some_and(|b| b.is_ascii_lowercase());
        let rest = (raw.bytes()).all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
        match first && rest && raw.len() <= 32 {
            true => Ok(Self(raw)),
            false => Err(format!(
                "{raw:?} is not a governed word: a-z, 0-9 and _, a letter first"
            )),
        }
    }
}

impl From<Word> for String {
    fn from(w: Word) -> Self {
        w.0
    }
}

impl Word {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<Wire> for Governed {
    type Error = String;
    fn try_from(w: Wire) -> Result<Self, String> {
        let mut verbs: Vec<&Word> = w.ops.iter().map(|o| &o.verb).collect();
        verbs.sort();
        let twice = verbs
            .windows(2)
            .find(|p| p[0] == p[1])
            .map(|p| p[0].as_str());
        let bad = w
            .ops
            .iter()
            .filter_map(|o| o.key.as_ref())
            .find(|k| k.min > k.max);
        let refused = match (w.v, w.ops.is_empty(), twice, bad) {
            (v, ..) if v != VERSION => {
                Some(format!("governed version {v} is not one this svrngs reads"))
            }
            (_, true, ..) => Some("governed names no operation".to_string()),
            (_, _, Some(verb), _) => Some(format!("governed names {verb} twice")),
            (.., Some(k)) => Some(format!("{}'s range ends before it begins", k.name.as_str())),
            _ => None,
        };
        tracing::debug!(target: "lend", v = w.v, ops = w.ops.len(), ?refused, "lend: its governed operations, read whole or refused");
        refused.map_or(Ok(Self(w.ops)), Err)
    }
}

impl From<Governed> for Wire {
    fn from(g: Governed) -> Self {
        Wire {
            v: VERSION,
            ops: g.0,
        }
    }
}

impl Governed {
    /// The operation `verb` names, byte for byte.
    pub fn op(&self, verb: &str) -> Option<&Op> {
        self.0.iter().find(|o| o.verb.as_str() == verb)
    }

    /// Every operation declared, in order.
    pub fn ops(&self) -> &[Op] {
        &self.0
    }

    /// Whether `to` in `unit` is a most `verb` takes, by its declared range and step: why not if it isn't
    /// (CONCENTRIC_ACCESS.md, its lender's own layer).
    pub fn judged(&self, verb: &str, to: i64, unit: &str) -> Result<(), Unoffered> {
        let Some(op) = self.op(verb) else {
            let verbs = self.0.iter().map(|o| o.verb.as_str().to_string()).collect();
            return Err(Unoffered::Undeclared(verb.to_string(), verbs));
        };
        let said = |k: &Amount| (verb.to_string(), k.unit.as_str().to_string());
        let refused = match &op.key {
            None => Some(Unoffered::Uncounted(verb.to_string())),
            Some(k) if k.unit.as_str() != unit => Some(Unoffered::Unit(said(k), unit.to_string())),
            Some(k) if to > k.max => Some(Unoffered::Above(said(k), k.max)),
            Some(k) if to < k.min => Some(Unoffered::Below(said(k), k.min)),
            Some(k) if (to - k.min) % i64::from(k.step.get()) != 0 => {
                Some(Unoffered::OffStep(said(k), k.step.get(), k.min))
            }
            Some(_) => None,
        };
        tracing::debug!(target: "lend", verb, to, unit, ?refused, "lend: its lender's most for one change, within what it declares, or why not");
        refused.map_or(Ok(()), Err)
    }

    /// These operations as they bind now: each top the lower of the declared and the lender's `most`; a most in another
    /// unit reads as the least.
    pub fn applied(&self, most: &Mosts) -> Self {
        let mut ops = self.0.clone();
        for (op, kept) in ops
            .iter_mut()
            .filter_map(|o| Some((o.key.as_mut()?, most.get(&o.verb)?)))
        {
            let same = op.unit == kept.unit;
            tracing::debug!(target: "lend", unit = op.unit.as_str(), declared = op.max, kept = kept.value, same, "lend: a change's top, the declared or its lender's lower most");
            op.max = if same { op.max.min(kept.value) } else { op.min };
        }
        Self(ops)
    }
}

/// Its lender's most for one change, in the unit it was set in ([`Terms::most`](super::Terms::most)).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kept {
    pub value: i64,
    pub unit: Word,
}

/// Its lender's most for each change, by verb.
pub type Mosts = std::collections::BTreeMap<Word, Kept>;

/// Why its lender's most for one change isn't kept ([`Governed::judged`]): nothing is written. Each by its verb, and
/// its declared unit where it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unoffered {
    /// No change by that name is declared: refused, never ignored. The ones that are.
    Undeclared(String, Vec<String>),
    Uncounted(String),
    /// Asked in another unit than the one declared.
    Unit((String, String), String),
    Above((String, String), i64),
    Below((String, String), i64),
    /// Off its step, from its least.
    OffStep((String, String), u32, i64),
}

/// In its lender's words: "Feature goes up to 5 days at a time, no higher."
impl std::fmt::Display for Unoffered {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Undeclared(verb, takes) if takes.is_empty() => {
                write!(
                    f,
                    "It takes no change called “{verb}”, nor any with a most."
                )
            }
            Self::Undeclared(verb, takes) => {
                write!(
                    f,
                    "It takes no change called “{verb}”: it takes {}.",
                    takes.join(", ")
                )
            }
            Self::Uncounted(verb) => {
                write!(f, "{} takes no amount, so it has no most.", upper(verb))
            }
            Self::Unit((verb, unit), asked) => {
                write!(f, "{} is counted in {unit}, not {asked}.", upper(verb))
            }
            Self::Above((verb, unit), max) => {
                write!(
                    f,
                    "{} goes up to {max} {unit} at a time, no higher.",
                    upper(verb)
                )
            }
            Self::Below((verb, unit), min) => {
                write!(f, "{} takes at least {min} {unit} at a time.", upper(verb))
            }
            Self::OffStep((verb, unit), step, min) => {
                write!(
                    f,
                    "{} goes in steps of {step} {unit} from {min}.",
                    upper(verb)
                )
            }
        }
    }
}

/// A change's verb first in a sentence: "feature" as "Feature".
fn upper(verb: &str) -> String {
    let mut chars = verb.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// A change's most as its lender reads it: "Feature: up to 3 days at a time" (lent-row.js `Most` says it so too).
pub fn most_said(verb: &str, most: i64, unit: &str) -> String {
    format!("{}: up to {most} {unit} at a time", upper(verb))
}

/// How a change of its lender's most went ([`most`]): a closed set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Most {
    Set,
    /// This computer lends nothing by that name.
    Unlent,
    /// Nothing written, and why.
    Refused(Unoffered),
}

/// Sets lend `name`'s most for `verb` to `to` in `unit`, under its lock, within its declared range as it is now; the
/// door reads it next request.
#[track_caller]
pub fn most(
    data_dir: &std::path::Path,
    name: &super::LendName,
    (verb, to, unit): (&str, i64, &str),
) -> Result<Most, super::LendError> {
    let mut found = Most::Unlent;
    let keep = super::Credentials::Keep;
    super::changed(data_dir, name, None, keep, |had, _| {
        let mut lend = had?;
        let none = Governed(Vec::new());
        let judged = lend
            .terms
            .governed
            .as_ref()
            .unwrap_or(&none)
            .judged(verb, to, unit);
        tracing::debug!(target: "lend", lend = %name, verb, to, ok = judged.is_ok(), "lend: its lender's most for one change, kept or refused");
        found = judged
            .as_ref()
            .map_or_else(|e| Most::Refused(e.clone()), |()| Most::Set);
        judged.ok()?;
        let (verb, unit) = (
            Word::try_from(verb.to_string()).ok()?,
            Word::try_from(unit.to_string()).ok()?,
        );
        lend.terms.most.insert(verb, Kept { value: to, unit });
        Some(lend)
    })?;
    Ok(found)
}

/// Only `governed`, read from a declaration's text itself: a map read first keeps the last of two, so a duplicate key
/// at either depth is refused here.
#[derive(Deserialize)]
struct Strict {
    #[serde(default, deserialize_with = "svrngs_contract::present")]
    #[expect(dead_code, reason = "read only to refuse a duplicate key")]
    governed: Option<Governed>,
}

/// Refuses `text` if its `governed`, or a key within it, is written twice.
pub(crate) fn once(text: &str) -> Result<(), serde_json::Error> {
    serde_json::from_str::<Strict>(text).map(drop)
}

#[cfg(test)]
#[path = "governed_tests.rs"]
mod tests;

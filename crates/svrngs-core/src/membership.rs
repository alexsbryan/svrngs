// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai commonwealth/crates/commonwealth-rail-core/src/membership.rs@e1a43bcd2
//! Membership: one fold of a group's history, as `crate::authority` projects Eudoxia's facts (EUDOXIA_JUDGE.md §2a);
//! the interpreter alone decides.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;

use crate::{command::AHEAD_SECS, op::Op};

use crate::{Device, OpId, Person, RailAct, SignedOp, Visit};

/// How long a visit may be, from its act's own time: the interpreter's.
pub use eudoxia_community::{GUESTS_DEFAULT, VISIT_LONGEST};

/// When a person joined (bash-same-name): they started it, as a seed row's person, or at `At`, the seconds its
/// `Admit`'s signer stamped.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Joined {
    Started,
    At(i64),
}

/// One stretch a person stood (canon-spans): joining to last key's cut, `None` for seed or still standing. Act stamps,
/// not clocks, so every copy agrees.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub struct Span {
    pub person: Person,
    pub joined: Option<i64>,
    pub left: Option<i64>,
    pub person_key: String,
}

/// What one fold of a group's history concludes, as the interpreter's
/// facts project it (`authority/evidence.rs`).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Membership {
    /// key → person, from seed and each counting `Admit`. Cumulative: a cut key keeps its binding, so past acts keep
    /// their person; it just stops standing.
    pub bindings: BTreeMap<String, Person>,
    /// key → the person's first key, for each non-first key bound by a seed row or device link (bash-devices).
    /// Cumulative; ask [`Self::person_of`].
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub devices: BTreeMap<String, String>,
    /// first key → the time on the `Admit` that made it a person (bash-same-name); none for a seed row's. Cumulative;
    /// ask [`Self::joined`].
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub admitted_at: BTreeMap<String, i64>,
    /// Who holds standing NOW, as the interpreter resolves it.
    pub standing: BTreeSet<String>,
    /// Derived ids of the acts the interpreter establishes, less those a
    /// counting `Correct` voids. Everything else is held and reported,
    /// never counted.
    pub counted: BTreeSet<OpId>,
    /// The void set — the targets of counting corrections, never an act
    /// that moves membership.
    pub voided: BTreeSet<OpId>,
    /// Every `Invite` held, by derived id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub invites: BTreeMap<OpId, Invited>,
    /// Keys whose last binding counting `Admit` names a browser (u4-1). Cumulative; ask [`Self::device`], which answers
    /// only for a standing key.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub browsers: BTreeSet<String>,
    /// The group's keeper now (U7), while the office is held.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keeper: Option<String>,
    /// The office's state beside [`Self::keeper`], which names a key only
    /// while it is held. Skipped when held.
    #[serde(default, skip_serializing_if = "Office::held")]
    pub office: Office,
    /// The statements that do not count, each with the interpreter's
    /// reason: what a refused write says. Never serialized.
    #[serde(skip)]
    pub uncounted: BTreeMap<OpId, crate::authority::SourceFailure>,
    /// Each key out, with the cut or leave that took it (U7).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub cut: BTreeMap<String, Cut>,
    /// key → the relay its newest counting [`RailAct::Relay`] names, as written, absent if none (relay-in-record).
    /// Cumulative; ask [`Self::relay`].
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub relays: BTreeMap<String, String>,
    /// Each `Visit` that is one, by its id (guests-visit); ask each
    /// Eudoxia's `lend::live` of its [`Guest::span`] whether it is on. Skipped when empty.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub visits: BTreeMap<OpId, Guest>,
    /// The relays the keeper's newest counting [`RailAct::Meets`] names, as written (relay fallbacks); `None` until
    /// named. Ask [`Self::meets_at`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meets: Option<BTreeSet<String>>,
    /// The keeper's guest setting that stands, and how many it gives each
    /// computer; `None` while none is said. Skipped when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slots: Option<(OpId, u8)>,
}

/// Who holds a group's office (EUDOXIA_JUDGE §2c): held, frozen, handed on, vacated or resting on a line not held. Only
/// held names a keeper; no fallback.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Office {
    #[default]
    Held,
    Frozen,
    Pending {
        hand_on: OpId,
        by: String,
        to: String,
    },
    Vacant,
    Missing,
}

impl Office {
    fn held(&self) -> bool {
        *self == Self::Held
    }
}

/// How far ahead of a clock a visit's fill may be timed and be on: [`AHEAD_SECS`] and one second more, as since #214.
pub const VISIT_AHEAD: i64 = AHEAD_SECS + 1;

/// A guest, as a counting [`RailAct::Visit`] names them, hosted by the key
/// that signed it, from the act's time `at`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Guest {
    pub host: String,
    pub at: i64,
    pub visit: Visit,
    /// The time on the host's Stop, if they stopped it.
    pub stopped: Option<i64>,
}

impl Guest {
    /// The visit's times as Eudoxia's check of whether it is on reads them (`lend::live`, with [`VISIT_AHEAD`]).
    pub fn span(&self, cut: &BTreeMap<String, Cut>) -> eudoxia_community::lend::Span {
        eudoxia_community::lend::Span::new(
            self.at,
            self.visit.until,
            self.stopped,
            cut.get(&self.host).map(|c| c.at),
        )
    }
}

/// One counting cut: the `Remove` that took the key, when, and the acts it
/// names in `through` that this copy does not hold, so cannot yet cover.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Cut {
    pub by: OpId,
    /// The time on the act that cut it.
    pub at: i64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unheld: Vec<OpId>,
    /// Whether the cut was its person's own leave (groups-leave): decided
    /// once, by the interpreter, and read where a removal is said (#180).
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    pub left: bool,
}

/// An `Invite` as the register holds it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Invited {
    pub issuer: String,
    pub key: String,
    pub until: i64,
    /// A device link's person, by their first key (bash-devices).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_of: Option<String>,
}

impl Membership {
    /// Whether the act with this derived id counts.
    pub fn counts(&self, id: &OpId) -> bool {
        self.counted.contains(id)
    }

    /// The person `key`, an act's actor, resolves to through the record, cut
    /// or standing: their first key and their name (bash-devices).
    pub fn person_of<'a>(&'a self, key: &'a str) -> Option<(&'a str, &'a Person)> {
        let first = self.devices.get(key).map_or(key, String::as_str);
        Some((first, self.bindings.get(first)?))
    }

    /// The keys standing now as the person whose first key is `first`.
    pub fn devices_of<'a>(&'a self, first: &'a str) -> impl Iterator<Item = &'a String> {
        (self.standing.iter()).filter(move |k| self.person_of(k).is_some_and(|(f, _)| f == first))
    }

    /// When the person whose first key is `first` joined: at their `Admit`'s time, else they started the group, as a
    /// seed row's person.
    pub fn joined(&self, first: &str) -> Joined {
        (self.admitted_at.get(first)).map_or(Joined::Started, |t| Joined::At(*t))
    }

    /// Each person's stretch, by first key: from joining, and once none of their keys stands, to the latest cut, which,
    /// walked in time, cut their last.
    pub fn spans(&self) -> Vec<Span> {
        let people = (self.bindings.iter()).filter(|(k, _)| !self.devices.contains_key(*k));
        let stands = |first: &str| self.devices_of(first).next().is_some();
        let left = |first: &str| {
            let cuts = (self.cut.iter())
                .filter(|(k, _)| self.person_of(k).is_some_and(|(f, _)| f == first));
            (cuts.map(|(_, c)| c.at).max()).filter(|_| !stands(first))
        };
        let span = |(first, person): (&String, &Person)| Span {
            person: person.clone(),
            joined: self.admitted_at.get(first).copied(),
            left: left(first),
            person_key: first.clone(),
        };
        let spans = people.map(span).collect();
        tracing::debug!(target: "rail:membership", ?spans, "membership: each person's stretch, from when they joined to their last key's cut, or standing");
        spans
    }

    /// The one standing person under `name` who joined `when`, by first key; else each such person's join time,
    /// earliest first. No guessing (bash-same-name).
    pub fn one_named(&self, name: &Person, when: Option<Joined>) -> Result<&str, Vec<Joined>> {
        let all: BTreeSet<(Joined, &str)> = (self.standing.iter())
            .filter(|k| self.bindings.get(*k) == Some(name))
            .filter_map(|k| self.person_of(k))
            .map(|(first, _)| (self.joined(first), first))
            .collect();
        let of: Vec<&str> = (all.iter())
            .filter(|(j, _)| when.is_none_or(|w| *j == w))
            .map(|(_, first)| *first)
            .collect();
        tracing::debug!(target: "rail:membership", %name, ?when, people = all.len(), asked = of.len(),
            "membership: the one person a name and when they joined name, or when each joined");
        match of[..] {
            [first] => Ok(first),
            _ => Err(all.iter().map(|(j, _)| *j).collect()),
        }
    }

    /// The relay `key` is reached through, if it stands now and the
    /// record names one that reads as a URL; `None`, said, otherwise.
    pub fn relay(&self, key: &str) -> Option<crate::relay::Url> {
        let said = self.relays.get(key).filter(|_| self.standing.contains(key));
        tracing::debug!(target: "rail:membership", key, ?said, "membership: the relay the record names for a standing key");
        crate::relay::parse(said?).ok()
    }

    /// The relays the keeper says the group meets at, read dotless; one that is no URL is left out and said
    /// ([`crate::relay::parse`]). `None` until said.
    pub fn meets_at(&self) -> Option<BTreeSet<crate::relay::Url>> {
        let said = self.meets.as_ref();
        tracing::debug!(target: "rail:membership", ?said, "membership: the relays the keeper says the group meets at");
        said.map(|s| {
            s.iter()
                .filter_map(|r| crate::relay::parse(r).ok())
                .collect()
        })
    }

    /// What holds `key`, if it stands now; `None` if it does not.
    pub fn device(&self, key: &str) -> Option<Device> {
        let device = match self.browsers.contains(key) {
            true => Device::Browser,
            false => Device::Computer,
        };
        self.standing.contains(key).then_some(device)
    }
}

/// `ops` in the rail's order, `(ts_unix, actor, seq, id)`.
pub(crate) fn in_rail_order<'a>(
    ops: impl IntoIterator<Item = (&'a OpId, &'a Op<SignedOp>)>,
) -> Vec<(&'a OpId, &'a Op<SignedOp>)> {
    let mut ops: Vec<_> = ops.into_iter().collect();
    ops.sort_by_key(|(id, op)| (op.ts_unix, op.actor.clone(), op.kind.seq, *id));
    ops
}

/// Every `Invite` held, by derived id: what a link says, whatever counts.
pub(crate) fn invites(ops: &[(&OpId, &Op<SignedOp>)]) -> BTreeMap<OpId, Invited> {
    let invited = |(id, op): &(&OpId, &Op<SignedOp>)| match &op.kind.act {
        RailAct::Invite {
            key,
            until,
            device_of,
        } => Some((
            (*id).clone(),
            Invited {
                issuer: op.actor.clone(),
                key: key.clone(),
                until: *until,
                device_of: device_of.clone(),
            },
        )),
        _ => None,
    };
    ops.iter().filter_map(invited).collect()
}

/// Rule 3, the void set: targets of counting corrections, except acts that move membership, which nothing undoes;
/// voided acts leave `counted`.
pub(crate) fn voids(ops: &[(&OpId, &Op<SignedOp>)], m: &mut Membership) {
    let moves: BTreeSet<&OpId> = ops
        .iter()
        .filter(|(_, op)| op.kind.act.moves_membership())
        .map(|(id, _)| *id)
        .collect();
    for (id, op) in ops.iter().filter(|(id, _)| m.counted.contains(*id)) {
        if let RailAct::Correct { corrects, .. } = &op.kind.act {
            if moves.contains(corrects) {
                tracing::debug!(target: "rail:membership", id = %id, target = %corrects,
                    "membership: a Correct of an act that moves membership voids nothing");
                continue;
            }
            m.voided.insert(corrects.clone());
        }
    }
    m.counted.retain(|id| !m.voided.contains(id));
}

impl RailAct {
    /// The key a `Remove` names, asked or cut; `None` for any other act.
    pub fn names(&self) -> Option<&str> {
        match self {
            RailAct::Remove { key, .. } => Some(key),
            _ => None,
        }
    }

    /// Whether this act moves membership, carried in the register beside the keys; `Correct` does not (U7). No
    /// wildcard: a new act kind must be placed here.
    pub const fn moves_membership(&self) -> bool {
        match self {
            RailAct::Authority { .. }
            | RailAct::Accept { .. }
            | RailAct::Admit { .. }
            | RailAct::Remove { .. }
            | RailAct::HandOn { .. }
            | RailAct::Invite { .. }
            | RailAct::Relay { .. }
            | RailAct::Visit(_)
            | RailAct::Signers { .. }
            | RailAct::Holders { .. }
            | RailAct::Meets { .. }
            | RailAct::GuestSlots { .. } => true,
            RailAct::Record { .. }
            | RailAct::Correct { .. }
            | RailAct::Seal
            | RailAct::Synced { .. }
            | RailAct::Runs { .. } => false,
        }
    }
}

#[cfg(test)]
#[path = "membership_invite_tests.rs"]
mod invite_tests;

#[cfg(test)]
#[path = "visit_tests.rs"]
mod visit_tests;

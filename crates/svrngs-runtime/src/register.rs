// SPDX-License-Identifier: AGPL-3.0-or-later
//! The register (DESIGN §6): who stands in a group, from its seed and acts (`svrngs_core::admit`); the one answer
//! round, acceptor, sync and door ask.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::{
    actor_of, ring_dir, valid_namespace, Cut, Device, Guest, Joined, Membership, Op, OpId, Person, RailAct, RailError,
    RingJournal, RingRail, Roster, SignedOp,
};

/// Who stands in one group, on this node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// This node holds no such group: nobody stands in it here.
    NotHeld,
    /// The group is held with no seed, or one naming no key: nobody can be shown to stand, so everyone is refused (ARCH
    /// 6).
    NoSeed,
    /// An older svrngs made the group (`Roster::older`): it is held and
    /// read, and nobody stands in it, so no round, sync or lend reaches it.
    Older,
    /// The keys standing now, each with the person it is bound to and
    /// what holds it.
    Members(BTreeMap<String, Member>),
    /// This computer's own key was cut here (left or removed): the group stays held and readable, but nobody stands, so
    /// no round, sync or lend reaches it.
    Left(BTreeMap<String, Member>),
}

/// One fold of a group's register (U7): who stands, who was cut, the keeper, every removal and ask, and each visit with
/// its cuts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Register {
    pub members: BTreeMap<String, Member>,
    pub removed: BTreeMap<String, Person>,
    pub keeper: Option<String>,
    /// The office beside `keeper` (`Membership::office`): a hand-on
    /// waiting on its Accept, among others.
    pub office: svrngs_core::Office,
    pub removals: Vec<Removing>,
    pub visits: BTreeMap<OpId, Guest>,
    pub cut: BTreeMap<String, Cut>,
    /// The relays the keeper says the group meets at, `None` while the
    /// keeper has said none (relay fallbacks; `Membership::meets_at`).
    pub meets: Option<std::collections::BTreeSet<svrngs_core::relay::Url>>,
    /// The keeper's guests per computer; `None` while none is said.
    pub slots: Option<u8>,
}

/// One counting `Remove` as the group sees it (v1-keeper-office (b)): signer and named, each by name, first key and
/// join time; cut, leave or ask.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Removing {
    pub by: Person,
    pub by_key: String,
    pub by_joined: Joined,
    pub of: Person,
    pub of_key: String,
    pub of_joined: Joined,
    pub at: i64,
    pub said: RemovalSaid,
    #[serde(skip)]
    pub key: String,
}

/// What a counting `Remove` was (DESIGN §6, "Removal has one decider").
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RemovalSaid {
    /// The keeper's: the cut.
    Removed,
    /// The person's own: their leave, the cut by them alone (groups-leave).
    Left,
    /// Anyone else's, or one that cut nobody: an ask.
    Asked,
}

/// A visit as the door reads it ([`RingRail::visit_anywhere`]): its group,
/// that group's register and the visit.
pub type Visiting = (String, Register, Guest);

/// One key standing in a group: its person by name and first key, its [`Device`], when the person joined, and its
/// relay, as `membership` answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub person: Person,
    pub device: Device,
    /// The person's first key: the same for every device of theirs.
    pub person_key: String,
    pub joined: Joined,
    /// The relay the group's record names for this key; `None` when it
    /// names none.
    pub relay: Option<svrngs_core::relay::Url>,
}

impl Standing {
    /// `actor`'s row (a key's lowercase hex) if it stands in the group: the one place that says who stands (#146).
    pub fn member(&self, actor: &str) -> Option<&Member> {
        let Standing::Members(m) = self else { return None };
        m.get(actor)
    }

    /// Whether `actor` stands in the group, as [`Standing::member`] says.
    pub fn names(&self, actor: &str) -> bool {
        self.member(actor).is_some()
    }
}

/// Who stands in each held, seeded, readable group, read once ([`RingRail::standing_now`]) for every question one request
/// asks.
#[derive(Debug, Clone, Default)]
pub struct Stood(Vec<(String, Standing)>);

impl Stood {
    /// Whether `actor` stands in `namespace`, as [`Standing::names`] says; a group not read here, nobody.
    pub fn names(&self, namespace: &str, actor: &str) -> bool {
        self.0.iter().any(|(ns, s)| ns == namespace && s.names(actor))
    }

    /// The first group `eligible` accepts that `actor` stands in, as [`Stood::standings_in`] says.
    pub fn standing_in(&self, actor: &str, eligible: impl Fn(&str) -> bool) -> Option<(String, Member)> {
        self.standings_in(actor, eligible).into_iter().next()
    }

    /// Every group `eligible` accepts and `actor` stands in, in order, as which [`Member`]; none when two name the key
    /// as different people.
    pub fn standings_in(&self, actor: &str, eligible: impl Fn(&str) -> bool) -> Vec<(String, Member)> {
        let found: Vec<_> = (self.0.iter())
            .filter(|(ns, _)| eligible(ns))
            .filter_map(|(ns, s)| Some((ns.clone(), s.member(actor)?.clone())))
            .collect();
        let first = found.first().map(|(_, m)| &m.person_key);
        if let Some((ns, _)) = found.iter().find(|(_, o)| Some(&o.person_key) != first) {
            tracing::warn!(target: "register", actor, namespace = ns, "register: refused — two eligible groups name the key as different people");
            return Vec::new();
        }
        let groups: Vec<_> = found.iter().map(|(ns, _)| ns).collect();
        tracing::debug!(target: "register", actor, ?groups, first = ?found.first(), "register: the eligible groups held here the key stands in, and as whom, or none");
        found
    }
}

/// The register `m` says, removals read from `removes`: the one decider, which [`RingRail::standing`] and `register`
/// answer with via the kept fold.
pub(crate) fn register_of(m: &Membership, removes: &[Op<SignedOp>], namespace: &str) -> Register {
    let removed = m
        .cut
        .keys()
        .filter_map(|key| Some((key.clone(), m.bindings.get(key)?.clone())))
        .collect();
    Register {
        members: members_of(m),
        removed,
        removals: removals_in(removes, m, namespace),
        meets: m.meets_at(),
        slots: m.slots.as_ref().map(|(_, n)| *n),
        keeper: m.keeper.clone(),
        office: m.office.clone(),
        visits: m.visits.clone(),
        cut: m.cut.clone(),
    }
}

/// Who stands in the group `m` says, each key with its person and device: [`register_of`]'s, and the people shown
/// beside an app's log.
pub fn members_of(m: &Membership) -> BTreeMap<String, Member> {
    m.standing
        .iter()
        .filter_map(|key| {
            let (first, person) = m.person_of(key)?;
            let (person, person_key) = (person.clone(), first.to_string());
            Some((
                key.clone(),
                Member {
                    person,
                    device: m.device(key)?,
                    joined: m.joined(&person_key),
                    relay: m.relay(key),
                    person_key,
                },
            ))
        })
        .collect()
}

/// Every counting `Remove` in `ops`, by time: cut, leave (`Cut::left`, #180) or ask. One not counting or bound to
/// nobody is said at debug and left out.
fn removals_in(ops: &[Op<SignedOp>], m: &Membership, namespace: &str) -> Vec<Removing> {
    let mut out: Vec<Removing> = ops
        .iter()
        .filter_map(|op| {
            let RailAct::Remove { key, .. } = &op.kind.act else {
                return None;
            };
            let id = crate::derive_id(op, namespace);
            if !m.counts(&id) {
                tracing::debug!(target: "register", namespace, id = %id, key, "register: a removal the fold does not count is not shown");
                return None;
            }
            let (Some((by_key, by)), Some((of_key, of))) = (m.person_of(&op.actor), m.person_of(key)) else {
                tracing::debug!(target: "register", namespace, id = %id, actor = %op.actor, key, "register: a removal whose signer or named key is bound to nobody is not shown");
                return None;
            };
            let said = match m.cut.get(key).filter(|c| c.by == id) {
                Some(c) if c.left => RemovalSaid::Left,
                Some(_) => RemovalSaid::Removed,
                None => RemovalSaid::Asked,
            };
            tracing::debug!(target: "register", namespace, id = %id, by = %by, of = %of, ?said, "register: a removal shown to the group");
            let (by_joined, of_joined) = (m.joined(by_key), m.joined(of_key));
            let (by_key, of_key) = (by_key.into(), of_key.into());
            Some(Removing { by: by.clone(), by_key, by_joined, of: of.clone(), of_key, of_joined, at: op.ts_unix, said, key: key.clone() })
        })
        .collect();
    out.sort_by_key(|r| r.at);
    out
}

impl RingRail {
    /// Who stands in `namespace`: the one accessor round, acceptor and sync ask (ARCH 8). An unheld group leaves no
    /// trace; no seed is warned.
    pub fn standing(&self, namespace: &str) -> Result<Standing, RailError> {
        Ok(match self.seeded(namespace)? {
            Ok(held) => self.stood(namespace, self.folded(namespace, held)?),
            Err(nobody) => nobody,
        })
    }

    /// The register of `namespace` held with `seed`, from the kept fold or rebuilt: the one fold [`Self::standing`] and
    /// [`Self::registers`] read.
    fn folded(&self, namespace: &str, (journal, seed): (Arc<RingJournal>, Roster)) -> Result<Register, RailError> {
        // One read of the kept fold for both who stands and whether this
        // computer was cut (scale.rs `the_account_matches_a_hand_count`).
        let (register, kept) = journal.folded(&seed)?;
        let (seeded, standing) = (seed.members.values().flatten().count(), register.members.len());
        if kept {
            tracing::debug!(target: "register", namespace, seeded, standing,
                "register: standing answered from the kept fold, no act that moves it since");
        } else {
            tracing::debug!(target: "register", namespace, seeded, standing,
                "register: standing read from the seed and the group's acts");
        }
        Ok(register)
    }

    /// Who stands in `namespace`, as its `register` says: nobody here,
    /// when this computer's own key was cut there.
    fn stood(&self, namespace: &str, register: Register) -> Standing {
        if register.removed.contains_key(&actor_of(&self.signer)) {
            tracing::debug!(target: "register", namespace,
                "register: this computer's key was cut here, its person left or removed, so the group is held and read, and nobody stands in it here");
            return Standing::Left(register.members);
        }
        Standing::Members(register.members)
    }

    /// Each group held with its register, omitting older, seedless or unreadable ones (warned); `None`, warned, when
    /// the groups cannot be listed.
    pub fn registers(&self) -> Option<impl Iterator<Item = (String, Register)> + '_> {
        let held = self.namespaces().inspect_err(|e| tracing::warn!(target: "register", error = %e, "register: cannot list the groups held, so none vouches for anyone"));
        Some(held.ok()?.into_iter().filter_map(|ns| {
            let seeded = self.seeded(&ns).map(Result::ok);
            let read = seeded.and_then(|s| s.map(|held| self.folded(&ns, held)).transpose());
            let read = read.inspect_err(|e| tracing::warn!(target: "register", namespace = ns, error = %e, "register: a group's register is unreadable, so it vouches for nobody"));
            Some((ns, read.ok()??))
        }))
    }

    /// Every group held here in which somebody stands, with who stands; `None` when the groups held cannot be listed.
    pub fn standings(&self) -> Option<Vec<(String, BTreeMap<String, Member>)>> {
        let stood = |(ns, r): (String, Register)| match self.stood(&ns, r) {
            Standing::Members(m) => Some((ns, m)),
            _ => None,
        };
        Some(self.registers()?.filter_map(stood).collect())
    }

    /// The register of `namespace` (U7; DESIGN §6) from the kept fold; an unheld, seedless or older group is the empty
    /// register, said as `standing` says.
    pub fn register(&self, namespace: &str) -> Result<Register, RailError> {
        let Ok((journal, seed)) = self.seeded(namespace)? else {
            return Ok(Register::default());
        };
        let (register, _) = journal.folded(&seed)?;
        tracing::debug!(target: "register", namespace, standing = register.members.len(),
            removed = register.removed.len(), keeper = ?register.keeper, "register: the group's register");
        Ok(register)
    }

    /// The journal of `namespace` and its seed, or why nobody stands: the one check `standing` and `register` make.
    /// Unheld or older at debug; no seed, warn.
    fn seeded(&self, namespace: &str) -> Result<Result<(Arc<RingJournal>, Roster), Standing>, RailError> {
        if !valid_namespace(namespace) || !ring_dir(&self.root, namespace).is_dir() {
            tracing::debug!(
                target: "register",
                namespace,
                "register: this node holds no such group to offer, so nobody stands in it here"
            );
            return Ok(Err(Standing::NotHeld));
        }
        let journal = self.journal(namespace)?;
        let Some(seed) = journal.seed()?.filter(|s| !s.members.is_empty()) else {
            tracing::warn!(
                target: "register",
                namespace,
                seed = %journal.roster_path().display(),
                "register: this group has no seed, so nobody can be shown to stand in it and \
                 everyone is refused"
            );
            return Ok(Err(Standing::NoSeed));
        };
        if seed.older() {
            tracing::debug!(target: "register", namespace,
                "register: an older svrngs made this group, so it is held and read, and nobody stands in it");
            return Ok(Err(Standing::Older));
        }
        Ok(Ok((journal, seed)))
    }

    /// The first held group `actor` stands in, and as which [`Member`]; `None` if none. Asked by acceptor and member
    /// door; unreadable vouches for none.
    pub fn standing_anywhere(&self, actor: &str) -> Option<(String, Member)> {
        let found = self.registers()?.find_map(|(ns, r)| self.member_in(ns, r, actor));
        tracing::debug!(target: "register", actor, found = ?found, "register: the group held here the key stands in, and as whom, or none");
        found
    }

    /// The [`Member`] `actor` stands as in the group `ns`, as its register
    /// `r` says; `None` when they stand there not.
    fn member_in(&self, ns: String, r: Register, actor: &str) -> Option<(String, Member)> {
        let member = self.stood(&ns, r).member(actor).cloned()?;
        Some((ns, member))
    }

    /// The first held group `eligible` accepts and `actor` stands in (LENDING_SCOPE); a key named as two people across
    /// eligible groups is refused.
    pub fn standing_in(&self, actor: &str, eligible: impl Fn(&str) -> bool) -> Option<(String, Member)> {
        self.standings_in(actor, eligible).into_iter().next()
    }

    /// Every held group `eligible` accepts and `actor` stands in, in order, as which [`Member`]; none when two name the
    /// key as different people.
    pub fn standings_in(&self, actor: &str, eligible: impl Fn(&str) -> bool) -> Vec<(String, Member)> {
        self.standing_now().standings_in(actor, eligible)
    }

    /// Who stands in each group held here, read once: what one request asks of every question it has about standing.
    pub fn standing_now(&self) -> Stood {
        let held = self.registers().into_iter().flatten();
        Stood(held.map(|(ns, r)| (ns.clone(), self.stood(&ns, r))).collect())
    }

    /// The first held group with a visit for `key`: its register and the visit, live or not (guests-door;
    /// [`Guest::span`]). `None` if none.
    pub fn visit_anywhere(&self, key: &str) -> Option<Visiting> {
        let found = self.registers()?.find_map(|(ns, register)| {
            let guest = register.visits.values().find(|g| g.visit.key == key)?.clone();
            Some((ns, register, guest))
        });
        tracing::debug!(target: "register", key, group = ?found.as_ref().map(|f| &f.0), "register: whether a visit held here is the key's");
        found
    }

    /// The first held group whose keeper cut `actor`, or `None` (U7). Unlistable or unreadable groups show nobody
    /// removed, said at warn.
    pub fn removed_anywhere(&self, actor: &str) -> Option<String> {
        let mut held = self.registers()?;
        let found = held.find_map(|(ns, r)| r.removed.contains_key(actor).then_some(ns));
        tracing::debug!(target: "register", actor, group = ?found, "register: whether a group held here removed the key");
        found
    }
}

#[cfg(test)]
#[path = "register_tests.rs"]
mod tests;

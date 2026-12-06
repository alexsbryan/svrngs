// SPDX-License-Identifier: AGPL-3.0-or-later
//! The register's commands: invite, redeem, remove, hand on, naming people as the fold does, by name and join time
//! ([`crate::Membership::one_named`]).

use alloc::collections::BTreeSet;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::command::Command;
use core::convert::Infallible;

use crate::{Admission, Device, Joined, Office, OpId, Person, RailAct, Redemption};

/// The issuer's node asked to admit `key` as `person` via its Invite; decided at write, not in the fold, so no
/// backdated Admit evicts a name (CHARTER).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Redeem {
    pub invite: OpId,
    pub person: Person,
    pub key: String,
    /// The new key's consent, as the redeeming `Admit` carries it.
    pub cosig: String,
    /// What holds the new key, as the request named it (u4-1).
    pub device: Device,
    /// The link's public key, which the `Invite` must name.
    pub link: String,
    /// This node's key: only an `Invite`'s issuer redeems it.
    pub issuer: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RedeemRefusal {
    NoInvite,
    NotOwn,
    OtherLink,
    /// The group's interpreter would not count the `Admit`.
    Uncounted,
    /// A standing person has the name, in some case: a name binds once (bash-person), so no link admits anyone as
    /// someone already in. Holds who has it.
    NameTaken(Person),
    /// The key was cut here, left or removed, and a cut key never stands
    /// again (groups-leave): nobody is let back in quietly.
    Cut,
}

impl Command for Redeem {
    type Refusal = RedeemRefusal;

    fn decide(&self, before: &Admission) -> Result<Vec<RailAct>, RedeemRefusal> {
        let register = before.membership();
        let invite = (register.invites.get(&self.invite)).ok_or(RedeemRefusal::NoInvite)?;
        if invite.issuer != self.issuer {
            return Err(RedeemRefusal::NotOwn);
        }
        if invite.key != self.link {
            return Err(RedeemRefusal::OtherLink);
        }
        if register.standing.contains(&self.key) {
            tracing::debug!(target: "redeem", key = %self.key,
                "redeem: the key stands already, so nothing is written");
            return Ok(Vec::new());
        }
        if register.cut.contains_key(&self.key) {
            tracing::debug!(target: "redeem", key = %self.key,
                "redeem: refused — the key was cut here, left or removed, so nothing is written");
            return Err(RedeemRefusal::Cut);
        }
        if let Some(of) = &invite.device_of {
            tracing::debug!(target: "redeem", key = %self.key, device_of = %of,
                "redeem: a device link, so the key joins as its person and no name is weighed");
        }
        let folded = self.person.as_str().to_lowercase();
        let holder = (register.standing.iter())
            .filter(|_| invite.device_of.is_none())
            .filter_map(|k| Some(register.person_of(k)?.1))
            .find(|p| p.as_str().to_lowercase() == folded);
        if let Some(holder) = holder {
            tracing::debug!(target: "redeem", key = %self.key, person = %self.person, %holder,
                "redeem: refused — a standing person goes by the name, so nothing is written");
            return Err(RedeemRefusal::NameTaken(holder.clone()));
        }
        Ok(vec![RailAct::Admit {
            person: self.person.clone(),
            key: self.key.clone(),
            invite: Some(Redemption {
                id: self.invite.clone(),
                sig: self.cosig.clone(),
                device: self.device,
            }),
        }])
    }

    fn confirm(&self, after: &Admission, written: &[OpId]) -> Result<(), RedeemRefusal> {
        let register = after.membership();
        let counted = register.counts(&written[0]) && register.standing.contains(&self.key);
        counted.then_some(()).ok_or(RedeemRefusal::Uncounted)
    }
}

/// A member mints a link: an Invite of the link's key until `until`; a device link names its person by first key, who
/// must be the minter's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MintInvite {
    pub key: String,
    pub until: i64,
    pub device_of: Option<String>,
}

impl Command for MintInvite {
    type Refusal = Infallible;

    fn decide(&self, _before: &Admission) -> Result<Vec<RailAct>, Infallible> {
        Ok(vec![RailAct::Invite {
            key: self.key.clone(),
            until: self.until,
            device_of: self.device_of.clone(),
        }])
    }
}

/// A host computer writes a guest link's visit (guests-link) under its keeper's guest setting; the interpreter decides,
/// and no uncounted one is written.
impl Command for crate::Visit {
    type Refusal = Infallible;

    fn decide(&self, before: &Admission) -> Result<Vec<RailAct>, Infallible> {
        let under = before.membership().slots.as_ref().map(|(id, _)| id.clone());
        tracing::debug!(target: "register", ?under, "visit: written under the keeper's guest setting held here, else the default");
        Ok(vec![RailAct::Visit(crate::Visit {
            under,
            ..self.clone()
        })])
    }
}

/// The keeper sets per-computer guests to `0`: written only on a change, counted only as the keeper's; anyone else is
/// refused NotKeeper, writing nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotsAt(pub u8);

impl Command for SlotsAt {
    type Refusal = HandOnRefusal;

    fn decide(&self, before: &Admission) -> Result<Vec<RailAct>, HandOnRefusal> {
        let said = before.membership().slots.as_ref().map(|(_, n)| *n);
        let writes = said != Some(self.0);
        tracing::debug!(target: "register", ?said, asked = self.0, writes, "slots: the record's slots per computer against the keeper's");
        Ok(Vec::from_iter(writes.then_some(RailAct::GuestSlots {
            per_computer: self.0,
        })))
    }

    fn confirm(&self, after: &Admission, _written: &[OpId]) -> Result<(), HandOnRefusal> {
        let counted = after.membership().slots.as_ref().map(|(_, n)| *n) == Some(self.0);
        tracing::debug!(target: "register", counted, "slots: the fold's verdict, which counts only the keeper's");
        counted.then_some(()).ok_or(HandOnRefusal::NotKeeper)
    }
}

/// A member asks `person` leave (U7; DESIGN §6): a Remove of each of their keys, naming its newest held acts. The
/// keeper's is the cut; another's, an ask.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removal {
    pub person: Person,
    /// Which of two people of the name (bash-same-name); `None` names
    /// whoever stands under it, if one person does.
    pub joined: Option<Joined>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemovalRefusal {
    /// No key stands as that person.
    NotInGroup,
    /// The ask names no one person: several stand under the name, or none joined when said (bash-same-name). Holds when
    /// each joined, which names one.
    Which(Vec<Joined>),
    /// The person keeps the group, and the keeper cannot be removed: they
    /// hand it on first.
    Keeps,
    /// The person is the signer's own: a leave, which [`Leave`] writes in
    /// the order that cuts every key of theirs.
    Own,
}

impl Command for Removal {
    type Refusal = RemovalRefusal;

    fn decide(&self, before: &Admission) -> Result<Vec<RailAct>, RemovalRefusal> {
        let m = before.membership();
        let keys = (m.one_named(&self.person, self.joined))
            .map(|first| m.devices_of(first).collect::<Vec<&String>>());
        let verdict = match keys {
            Err(each) if each.is_empty() => Err(RemovalRefusal::NotInGroup),
            Err(each) => Err(RemovalRefusal::Which(each)),
            Ok(keys) if keys.iter().any(|k| m.keeper.as_ref() == Some(*k)) => {
                Err(RemovalRefusal::Keeps)
            }
            Ok(keys) => Ok(removes(before, keys.into_iter())),
        };
        tracing::debug!(target: "register", person = %self.person, joined = ?self.joined,
            keeper = ?m.keeper, ?verdict, "removal: decided");
        verdict
    }

    /// Refused when the fold read it as the signer's own leave: a key it
    /// cut is the one that wrote it, whose newest act is among `written`.
    fn confirm(&self, after: &Admission, written: &[OpId]) -> Result<(), RemovalRefusal> {
        let own = (after.membership().cut.iter()).any(|(k, c)| {
            written.contains(&c.by) && after.tips(k).iter().any(|t| written.contains(t))
        });
        tracing::debug!(target: "register", person = %self.person, own, "removal: whether the fold read it as a leave");
        (!own).then_some(()).ok_or(RemovalRefusal::Own)
    }
}

/// The key's person leaves (groups-leave; DESIGN §6): a Remove of each of their keys, this key's last, since its cut
/// needs its own Remove. Else `Keeps`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leave(pub String);

impl Command for Leave {
    type Refusal = RemovalRefusal;

    fn decide(&self, before: &Admission) -> Result<Vec<RailAct>, RemovalRefusal> {
        let m = before.membership();
        let first = m.person_of(&self.0).map_or(self.0.as_str(), |(f, _)| f);
        let others = m.devices_of(first).filter(|k| **k != self.0);
        Ok(removes(before, others.chain([&self.0])))
    }

    fn confirm(&self, after: &Admission, _written: &[OpId]) -> Result<(), RemovalRefusal> {
        let left = !after.membership().standing.contains(&self.0);
        tracing::debug!(target: "register", key = %self.0, left, "leave: the fold's verdict");
        left.then_some(()).ok_or(RemovalRefusal::Keeps)
    }
}

/// A `Remove` of each of `keys`, in order, naming its newest acts held.
fn removes<'a>(before: &Admission, keys: impl Iterator<Item = &'a String>) -> Vec<RailAct> {
    let acts: Vec<RailAct> = keys
        .map(|k| RailAct::Remove {
            key: k.clone(),
            through: before.tips(k).to_vec(),
        })
        .collect();
    tracing::debug!(target: "register", removes = acts.len(), "removal: a Remove of each key, in order");
    acts
}

/// The keeper hands the group's keeping to `person`'s computer (U7): of
/// the one person of that name who joined `joined`, when it is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandOnTo {
    pub person: Person,
    /// Which of two people of the name (bash-same-name), as [`Removal`]'s.
    pub joined: Option<Joined>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandOnRefusal {
    /// No computer's key stands as that person.
    NotInGroup,
    /// The ask names no one person, as [`RemovalRefusal::Which`]: when
    /// each person of the name joined.
    Which(Vec<Joined>),
    /// The signer does not keep the group, so the hand-on would move
    /// nothing.
    NotKeeper,
    /// No hand-on waits for the signer to take: none to it, and none of its
    /// own to take back.
    NotOffered,
}

impl HandOnTo {
    /// A computer of the one person the ask names.
    fn key<'a>(&self, m: &'a crate::Membership) -> Result<&'a String, HandOnRefusal> {
        match m.one_named(&self.person, self.joined) {
            Ok(first) => (m
                .devices_of(first)
                .find(|k| m.device(k) == Some(Device::Computer)))
            .ok_or(HandOnRefusal::NotInGroup),
            Err(each) if each.is_empty() => Err(HandOnRefusal::NotInGroup),
            Err(each) => Err(HandOnRefusal::Which(each)),
        }
    }
}

impl Command for HandOnTo {
    type Refusal = HandOnRefusal;

    fn decide(&self, before: &Admission) -> Result<Vec<RailAct>, HandOnRefusal> {
        let key = self.key(before.membership());
        tracing::debug!(target: "register", person = %self.person, ?key, "hand-on: the computer it goes to");
        Ok(vec![RailAct::HandOn { key: key?.clone() }])
    }

    /// Offered: it moves at their Accept; or moved already.
    fn confirm(&self, after: &Admission, _written: &[OpId]) -> Result<(), HandOnRefusal> {
        let m = after.membership();
        let offered = |k: &String| matches!(&m.office, Office::Pending { to, .. } if to == k);
        let moved = self
            .key(m)
            .is_ok_and(|k| m.keeper.as_ref() == Some(k) || offered(k));
        tracing::debug!(target: "register", person = %self.person, moved, office = ?m.office, "hand-on: the fold's verdict");
        moved.then_some(()).ok_or(HandOnRefusal::NotKeeper)
    }
}

/// This computer takes the office a hand-on left waiting (EUDOXIA_JUDGE §2c): its person's Accept, or its writer's
/// HandOn back; the interpreter decides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Take(pub String);

impl Command for Take {
    type Refusal = HandOnRefusal;

    fn decide(&self, before: &Admission) -> Result<Vec<RailAct>, HandOnRefusal> {
        let office = &before.membership().office;
        tracing::debug!(target: "register", key = %self.0, ?office, "take: an Accept of a hand-on to this key, or its holder's taking it back");
        match office {
            Office::Pending { hand_on, to, .. } if *to == self.0 => Ok(vec![RailAct::Accept {
                hand_on: hand_on.clone(),
            }]),
            Office::Pending { by, .. } if *by == self.0 => {
                Ok(vec![RailAct::HandOn { key: by.clone() }])
            }
            _ => Err(HandOnRefusal::NotOffered),
        }
    }

    fn confirm(&self, after: &Admission, _written: &[OpId]) -> Result<(), HandOnRefusal> {
        let keeps = after.membership().keeper.as_ref() == Some(&self.0);
        tracing::debug!(target: "register", key = %self.0, keeps, "take: the fold's verdict");
        keeps.then_some(()).ok_or(HandOnRefusal::NotKeeper)
    }
}

/// This computer, `key`, is reached via `url` or no relay (relay-in-record): written only on a change, so a round
/// asking each time writes once per move.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayAt {
    pub key: String,
    pub url: Option<crate::relay::Url>,
}

impl Command for RelayAt {
    type Refusal = Infallible;

    fn decide(&self, before: &Admission) -> Result<Vec<RailAct>, Infallible> {
        let said = before.membership().relay(&self.key);
        let writes = said != self.url;
        tracing::debug!(target: "register", key = %self.key, ?said, url = ?self.url, writes,
            "relay: the record's relay for this computer against the one it is reached through");
        let url = self.url.as_ref().map(ToString::to_string);
        Ok(Vec::from_iter(writes.then_some(RailAct::Relay { url })))
    }
}

/// The keeper says the group meets at these relays (GROUP_RELAYS.md §7): written only on a change; anyone else's is
/// refused NotKeeper, writing nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeetsAt(pub BTreeSet<crate::relay::Url>);

impl Command for MeetsAt {
    type Refusal = HandOnRefusal;

    fn decide(&self, before: &Admission) -> Result<Vec<RailAct>, HandOnRefusal> {
        let said = before.membership().meets_at();
        let writes = said.as_ref() != Some(&self.0);
        tracing::debug!(target: "register", ?said, asked = ?self.0, writes,
            "meets: the relays the record says the group meets at against the keeper's");
        let relays = self.0.iter().map(ToString::to_string).collect();
        Ok(Vec::from_iter(writes.then_some(RailAct::Meets { relays })))
    }

    fn confirm(&self, after: &Admission, _written: &[OpId]) -> Result<(), HandOnRefusal> {
        let counted = after.membership().meets_at().as_ref() == Some(&self.0);
        tracing::debug!(target: "register", counted, "meets: the fold's verdict, which counts only the keeper's");
        counted.then_some(()).ok_or(HandOnRefusal::NotKeeper)
    }
}

#[cfg(test)]
#[path = "register_tests.rs"]
mod tests;

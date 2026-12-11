// SPDX-License-Identifier: AGPL-3.0-or-later
//! A kept [`Admission`] extended by lines that move no earlier verdict (DESIGN §6, "The kept fold").

use alloc::vec;
use alloc::vec::Vec;

use crate::admit::AdmittedOp;
use crate::{derive_id, Admission, Op, RailAct, RingVerifier, SignedOp};

/// Why a line does not extend a kept fold, so the held set is folded whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Whole {
    /// An older svrngs made the group: no act counts.
    Older,
    /// The line's id is not what its content derives, or its signature does not verify.
    Unsound,
    /// It is a holder's, or names another person: the pass decides it.
    Granted,
    /// Its act moves membership, voids, or is read beside it.
    Kind,
    /// It is not its actor's next seq after its one newest line.
    Chain,
    /// Its signer is bound to nobody.
    Unbound,
    /// The interpreter's facts cannot take it.
    Facts(eudoxia_community::Whole),
    /// The interpreter would not count it, so it is a gap.
    Uncounted,
    /// It sorts before an act held, where the order decides: a relay, a yes, an app's files.
    Early,
}

impl Admission {
    /// This fold with `lines` held too, when every one extends it; `None` folds whole. By value, so nothing is copied.
    pub fn extended<'a>(
        mut self,
        lines: impl IntoIterator<Item = &'a Op<SignedOp>>,
        namespace: &str,
        verifier: &dyn RingVerifier,
    ) -> Option<Self> {
        let mut lines: Vec<&Op<SignedOp>> = lines.into_iter().collect();
        lines.sort_by_key(|l| (&l.actor, l.kind.seq));
        for line in lines {
            if let Err(why) = self.extend(line, namespace, verifier) {
                tracing::debug!(target: "rail:admit", namespace, id = %line.id, actor = %line.actor,
                    seq = line.kind.seq, ?why, "admit: a line that cannot extend the kept fold, so the held set folds whole");
                return None;
            }
            tracing::debug!(target: "rail:admit", namespace, id = %line.id, held = self.held,
                "admit: a line that moves no earlier verdict extends the kept fold");
        }
        Some(self)
    }

    /// `line` folded in, or why it cannot be; a refusal past the facts' leaves this fold part-changed, so
    /// [`Self::extended`] drops it.
    fn extend(
        &mut self,
        line: &Op<SignedOp>,
        namespace: &str,
        verifier: &dyn RingVerifier,
    ) -> Result<(), Whole> {
        let id = derive_id(line, namespace);
        if self.facts.is_none() {
            return Err(Whole::Older);
        }
        if id != line.id || !verifier.verify(&line.actor, &id, &line.kind.sig) {
            return Err(Whole::Unsound);
        }
        if line.kind.grant.is_some() || line.kind.on_behalf_of.is_some() {
            return Err(Whole::Granted);
        }
        // No wildcard: a new act kind must say whether it moves anything here.
        let relay = match &line.kind.act {
            RailAct::Record { .. }
            | RailAct::Seal
            | RailAct::Synced { .. }
            | RailAct::Runs { .. } => None,
            RailAct::Relay { url } => Some(url),
            RailAct::Authority { .. }
            | RailAct::Correct { .. }
            | RailAct::Admit { .. }
            | RailAct::Remove { .. }
            | RailAct::HandOn { .. }
            | RailAct::Invite { .. }
            | RailAct::Visit(_)
            | RailAct::Signers { .. }
            | RailAct::Holders { .. }
            | RailAct::Meets { .. }
            | RailAct::GuestSlots { .. }
            | RailAct::Accept { .. } => return Err(Whole::Kind),
        };
        let actor = line.actor.as_str();
        let (seq, prev) = (line.kind.seq, line.kind.prev.as_ref());
        let follows = match (seq.checked_sub(1), self.seqs.get(actor)) {
            (None, None) => prev.is_none(),
            (Some(before), Some((newest, at))) => {
                let tip =
                    prev.filter(|p| at == &[(*p).clone()] && self.tips(actor) == [(*p).clone()]);
                *newest == before && tip.is_some()
            }
            _ => false,
        };
        if !follows {
            return Err(Whole::Chain);
        }
        let m = &self.membership;
        let (first, person) = m.person_of(actor).ok_or(Whole::Unbound)?;
        let (first, person) = (alloc::string::String::from(first), person.clone());
        let place = (line.ts_unix, actor, seq, &id);
        let at = self
            .ops
            .partition_point(|o| (o.ts_unix, o.actor.as_str(), o.seq, &o.id) < place);
        let last = at == self.ops.len();
        if relay.is_some() && !last {
            return Err(Whole::Early);
        }
        let statement = crate::authority::statement(namespace, line);
        let facts = self.facts.as_mut().ok_or(Whole::Older)?;
        facts.extend(&id, &statement).map_err(Whole::Facts)?;
        if facts.verdicts().get(&id).is_none_or(Result::is_err) {
            return Err(Whole::Uncounted);
        }
        if !self.synced.extend((&first, &person), &id, line, last) {
            return Err(Whole::Early);
        }
        let m = &mut self.membership;
        m.counted.insert(id.clone());
        match relay {
            Some(Some(url)) => drop(m.relays.insert(actor.into(), url.clone())),
            Some(None) => drop(m.relays.remove(actor)),
            None => {}
        }
        self.tips.insert(actor.into(), vec![id.clone()]);
        self.seqs.insert(actor.into(), (seq, vec![id.clone()]));
        *self.stamps.entry(line.ts_unix).or_default() += 1;
        self.held += 1;
        let op = AdmittedOp {
            id,
            actor: actor.into(),
            person,
            person_key: Some(first),
            seq,
            ts_unix: line.ts_unix,
            corrects: None,
            voided: false,
            payload: line.kind.act.payload().cloned(),
            on_behalf_of: None,
        };
        self.ops.insert(at, op);
        crate::budget::extend(&mut self.dues, &self.ops, at);
        Ok(())
    }
}

#[cfg(test)]
#[path = "extend_tests.rs"]
mod tests;

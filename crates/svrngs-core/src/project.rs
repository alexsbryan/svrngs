// SPDX-License-Identifier: AGPL-3.0-or-later
//! The read side. A group's state leaves this crate only as a fold made
//! here, [`Admission::membership`] or an invitation it holds, where `no_std`
//! refuses a clock, a socket and `HashMap`'s per-process order, or as
//! [`Wire`], the admitted acts for an app to fold itself. The folds were a
//! sealed `Projection` trait until arch-core; the acts' privacy below already
//! keeps a fold from being made outside this crate, so the seal guarded
//! nothing more.

use crate::{Admission, AdmittedOp, Invited, OpId};

/// The admitted acts in their one order, voided ones marked, for the record
/// API, where an app folds them itself. It only serializes: an adapter
/// carries the acts and answers nothing from them.
///
/// ```
/// fn log(a: &svrngs_core::Admission) -> String {
///     serde_json::to_string(&a.wire()).unwrap()
/// }
/// ```
/// ```compile_fail
/// fn count(a: &svrngs_core::Admission) -> usize {
///     a.ops().len()
/// }
/// ```
#[derive(serde::Serialize)]
#[serde(transparent)]
pub struct Wire<'a>(&'a [AdmittedOp]);

impl Admission {
    /// The issuer's last counting invitation, even when it has expired.
    pub fn current_invite(&self, issuer: &str) -> Option<(OpId, Invited)> {
        let m = self.membership();
        let found = self.last_invite(|id, i| i.issuer == issuer && m.counts(id));
        tracing::debug!(target: "rail:membership", issuer, id = ?found.map(|i| i.0), "invites: last counting invitation");
        found.map(|(id, i)| (id.clone(), i.clone()))
    }

    /// The newest `Invite` `issuer` wrote naming `key`, counting or not:
    /// what a link the issuer made is redeemed against.
    pub fn newest_invite(&self, issuer: &str, key: &str) -> Option<(&OpId, &Invited)> {
        self.last_invite(|_, i| i.issuer == issuer && i.key == key)
    }

    /// The last `Invite` held, in the record's order, that `matches`: the
    /// one walk both questions about an issuer's invitations ask.
    fn last_invite(&self, matches: impl Fn(&OpId, &Invited) -> bool) -> Option<(&OpId, &Invited)> {
        let held = &self.membership().invites;
        self.ops().iter().rev().find_map(|op| {
            let invite = held.get(&op.id)?;
            matches(&op.id, invite).then_some((&op.id, invite))
        })
    }

    pub fn wire(&self) -> Wire<'_> {
        Wire(self.ops())
    }
}

#[cfg(test)]
#[path = "project_tests.rs"]
mod tests;

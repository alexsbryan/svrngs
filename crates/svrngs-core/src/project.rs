// SPDX-License-Identifier: AGPL-3.0-or-later
//! The read side: state leaves this crate only as a fold made here (no_std: no clock, socket or HashMap order) or as
//! [`Wire`], admitted acts for an app.

use alloc::{collections::BTreeSet, vec::Vec};
use serde_json::Value;

use crate::{Admission, AdmittedOp, Invited, OpId};

/// Admitted acts in order, voids marked: JSON for the record API, a slice for the door. Only `Admission::wire` vouches.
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
pub struct Wire<'a>(pub &'a [AdmittedOp]);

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

    /// The app's acts and corrections of them, in record order, with its prefix removed from its own kinds.
    pub fn app_wire(&self, app: &str) -> Result<Vec<Value>, serde_json::Error> {
        let ops = self.ops();
        let own = |op: &&AdmittedOp| op.app() == Some(app);
        let mine: BTreeSet<_> = ops.iter().filter(own).map(|op| &op.id).collect();
        let voids = |op: &AdmittedOp| op.corrects.as_ref().is_some_and(|id| mine.contains(id));
        let selected = ops.iter().filter(|op| own(op) || voids(op));
        tracing::debug!(target: "rail:admit", app, own = mine.len(), "record: an app's entries and their corrections");
        selected
            .map(|op| {
                let mut entry = serde_json::to_value(op)?;
                if own(&op) {
                    let payload = &mut entry["payload"];
                    if let Some((_, suffix)) = crate::Payload::parts(payload) {
                        payload["kind"] = Value::from(suffix);
                    }
                }
                Ok(entry)
            })
            .collect()
    }

    pub fn wire(&self) -> Wire<'_> {
        Wire(self.ops())
    }
}

#[cfg(test)]
#[path = "project_tests.rs"]
mod tests;

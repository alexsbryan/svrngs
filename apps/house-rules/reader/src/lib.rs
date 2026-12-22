// SPDX-License-Identifier: AGPL-3.0-or-later
//! A house's record as svrngs hands it to octavia, for the door and the page alike, and a lend's offer.

use octavia::group::{Declared, Entry, Offer, Reason, Record, ThingId};

/// The `app` a House rules entry's payload names: canon's acts.
const APP: &str = "canon";

/// Why a group's approvals can't be told now, in its people's words: the page's and the door's one home for them.
pub fn why(reason: Reason) -> &'static str {
    match reason {
        Reason::Incomplete => "part of its record hasn’t reached this computer yet",
        Reason::Unsure => "its record reads two ways, and they differ here",
        Reason::Limit => "its record reads too many ways to judge",
        Reason::Unreadable => "one of its rules can’t be read",
        Reason::Uncounted => "it limits how many may use this at once, which this computer can’t count right now",
        _ => "its record can’t be read as its rules",
    }
}

/// `group`'s record for Eudoxia: its House rules `entries` as svrngs admitted them and `spans`, each person's time in
/// it; another shape errs.
pub fn record(group: &str, entries: Vec<serde_json::Value>, spans: serde_json::Value) -> Result<Record, String> {
    let entries = (entries.into_iter().map(serde_json::from_value::<Entry>))
        .collect::<Result<_, _>>()
        .map_err(|e| format!("one of its entries can’t be read ({e})"))?;
    let spans = serde_json::from_value(spans).map_err(|e| format!("its people can’t be read ({e})"))?;
    // Its copy's known gaps are svrngs's to state; none are told to the door yet, as none were to this reader before.
    Ok(Record {
        group: group.into(),
        app: APP.into(),
        entries,
        spans,
        gaps: Vec::new(),
    })
}

/// The lender's offer of `resource` for Eudoxia: each of `ops` with its unit. At once and guests are the door's own
/// (svrngs-node door/limit.rs).
pub fn offer(resource: &str, ops: std::collections::BTreeMap<String, Declared>) -> Offer {
    Offer {
        thing: ThingId(resource.into()),
        at_once: None,
        guests: true,
        ops,
    }
}

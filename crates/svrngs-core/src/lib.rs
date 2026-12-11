// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai commonwealth/crates/commonwealth-rail-core/src/lib.rs@e1a43bcd2
//! The ring rail: an append-only log on each member's computer, gossiped, converging on one order with no server. Its
//! payload is opaque to it.

#![cfg_attr(not(test), no_std)]
#![deny(unsafe_code)]

extern crate alloc;

mod act_set;
mod admit;
pub mod alpn;
pub mod app;
pub mod authority;
pub mod borrow;
pub mod budget;
mod command;
mod extend;
pub mod grant;
mod hash;
pub mod joining;
pub mod link;
mod membership;
mod op;
pub mod pace;
pub mod pass;
mod payload;
mod project;
mod record;
mod register;
pub mod relay;
pub mod seed;
pub mod set;
mod sig;
mod sync;
mod synced;
pub mod token;
mod view;

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;

/// The key an act is signed with ([`sign_act`]): the one signer. A `RingSigner` trait until arch-core, dropped since
/// the rail holds the key anyway.
pub use ed25519_dalek::SigningKey;
use serde::{Deserialize, Serialize};

pub use act_set::ActSet;
pub use admit::{admit, body_json, Admission, AdmittedOp, GapClass, RailGap};
pub use authority::{approve_in_open, ApprovalFault};
pub use command::{
    commit, Author, Authored, Command, Held, Kept, Recorded, Refused, Store, Tip, Uncounted,
};
pub use membership::*;
pub use pace::{Bounds, Recent, Taking, DATA_AN_HOUR};
pub use payload::{Payload, PayloadError, MAX_PAYLOAD_BYTES};
pub use project::Wire;
pub use record::{Append, AppendRefusal};
pub use register::{
    HandOnRefusal, HandOnTo, Leave, MeetsAt, MintInvite, Redeem, RedeemRefusal, RelayAt, Removal,
    RemovalRefusal, SlotsAt, Take,
};
pub use sig::{
    act_id, actor_of, derive_id, field, ring_op_message, sign_act, sign_message, sign_ring_op,
    source_redemption_message, unsigned_act, verify_hex, visit_consent_message,
};
pub use sync::{ops_missing_from_within, DigestFold, Same, NO_BUDGET};
pub use synced::{folded, Change, Entry, Files, NotASyncPath, Placed, Runs, SyncFolder, SyncPath};
pub use view::{Digest, View, DIGEST_V};

/// The journal envelope, re-exported so the rail is one crate to name: `Op<SignedOp>` crosses the ring-sync wire, and a
/// separate `oplog` could drift.
pub use hash::ContentHash;
pub use op::{Journaled, Op, OpId, SkippedLine};

// Re-exported so a caller signs with the one ed25519-dalek `sign_act` takes; another's key is a type error far from its
// cause (found in cw-lift).

// ── People ───────────────────────────────────────────────────

/// A name kept as text: `as_str`, `Display` and `String::from` give its bytes. For a newtype over `String` or one of
/// these; never a secret.
#[macro_export]
macro_rules! text_newtype {
    ($($name:ty),+) => {$(
        impl $name {
            pub fn as_str(&self) -> &str {
                self.0.as_str()
            }
        }
        impl core::fmt::Display for $name {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                f.write_str(self.as_str())
            }
        }
        impl From<$name> for String {
            fn from(text: $name) -> String {
                text.0.into()
            }
        }
    )+};
}
crate::text_newtype!(Name, Person);

/// A header name, as a lend's is (svrngs-node `LendName`): RFC 9110 token chars the wire carries and no path escapes.
/// Rejects, never sanitizes.
pub fn header_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// A name a person reads, a group's or person's: trimmed, 1..=64 bytes, no control characters (REVIEW_FINDINGS #23).
/// [`Self::parse`] is the rule.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Name(String);

/// Why some text is not a [`Name`]. Its words are a person's (DESIGN §1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NotAName {
    #[error("a name cannot be empty")]
    Empty,
    #[error("a name is at most 64 bytes")]
    TooLong,
    #[error("a name cannot carry control characters")]
    Control,
    /// Kept text is read as written, never trimmed: trimming it would
    /// change bytes a signature covers.
    #[error("a name kept on this computer cannot start or end with a space")]
    Untrimmed,
}

/// Read as [`Name::kept`], wherever one is deserialised.
impl TryFrom<String> for Name {
    type Error = NotAName;
    fn try_from(raw: String) -> Result<Self, NotAName> {
        Self::kept(raw)
    }
}

impl Name {
    /// A name from what a person typed, trimmed.
    pub fn parse(raw: &str) -> Result<Self, NotAName> {
        let name = raw.trim();
        let why = match () {
            _ if name.is_empty() => NotAName::Empty,
            _ if name.len() > 64 => NotAName::TooLong,
            _ if name.chars().any(char::is_control) => NotAName::Control,
            _ => return Ok(Self(name.to_string())),
        };
        tracing::debug!(target: "name", raw, why = ?why, "name: not a name");
        Err(why)
    }

    /// A name from text this computer keeps — a record's line, a request
    /// on the wire — which must already be as [`Self::parse`] makes it.
    pub fn kept(raw: String) -> Result<Self, NotAName> {
        let name = Self::parse(&raw)?;
        if name.0 != raw {
            tracing::debug!(target: "name", raw, "name: not a name — spaces at its ends");
            return Err(NotAName::Untrimmed);
        }
        Ok(name)
    }
}

/// A ring member by the house's name, not a key; the [`Roster`] binds keys. Parsed via [`Name::kept`], so a bad name is
/// a MalformedLine, not an act.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Person(Name);

impl Person {
    /// A person from what someone typed: [`Name::parse`].
    pub fn parse(raw: &str) -> Result<Self, NotAName> {
        Name::parse(raw).map(Self)
    }

    pub fn name(&self) -> &Name {
        &self.0
    }
}

impl From<Name> for Person {
    fn from(name: Name) -> Self {
        Self(name)
    }
}

/// Who is in the ring and their keys: a parameter of [`admit`], never admitted state nor handed to an app, so app
/// arithmetic never re-divides past costs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Roster {
    /// Person → the hex node public keys that person signs with. Two laptops
    /// is two keys in one row.
    pub members: BTreeMap<Person, Vec<String>>,
    /// The seed's policy: sources-v1, read by Eudoxia's interpreter; or
    /// none, a group an older svrngs made ([`Self::older`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy: Option<authority::GroupPolicy>,
}

impl Roster {
    /// A sources-v1 seed: every roster svrngs makes now. An older svrngs's
    /// comes only from its file.
    pub fn new(members: BTreeMap<Person, Vec<String>>) -> Self {
        Self {
            members,
            policy: Some(authority::GroupPolicy::SourcesV1),
        }
    }

    /// Whether an older svrngs made this group, its seed naming no policy (EUDOXIA_JUDGE.md §2a); held and read, with
    /// nothing written or synced.
    pub fn older(&self) -> bool {
        self.policy.is_none()
    }
}

/// The one sentence the home page, a link, the command and a refused write say of a group an older svrngs made; `group`
/// is its name.
pub fn made_older(group: &str) -> String {
    alloc::format!("{group} was made by an older svrngs, so nothing in it changes now. To carry on, make it again and invite people by link.")
}

// ── What a line says ─────────────────────────────────────────

/// What one journal line asserts; the rail reads no payload. A replacement is a [`Payload`], so a correction of a
/// correction is unrepresentable (§7.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum RailAct {
    /// Source-aware constitutional/control meaning, introduced as one cohort.
    Authority { change: authority::AuthorityChange },
    /// The app said something.
    Record { payload: Payload },
    /// An earlier op was wrong: voided permanently and visibly, maybe re-stated by `replacement`. Nothing comes back;
    /// to restore an act, write it again.
    Correct {
        corrects: OpId,
        replacement: Option<Payload>,
    },
    /// An older build's seal, doing nothing here (arch-seal; A_RECORD_FOR_YEARS.md §2, §6 q2): held as an act, never
    /// written; kept so old journals parse.
    Seal,
    /// A member says this person and key are in the ring (RING_APPLICATIONS.md). The binding rides in the record; only
    /// the keeper's Remove undoes it.
    Admit {
        person: Person,
        /// The key being admitted, as actor hex — the same spelling every
        /// signature on the wire already uses.
        key: String,
        /// The [`Self::Invite`] this `Admit` redeems, with the new key's consent (U2; DESIGN §6); counts only under its
        /// signer's standing Invite. Optional.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        invite: Option<Redemption>,
    },
    /// A member says this key is out (U7; DESIGN §6): the keeper's is a cut, others' an ask. Only `through` and its
    /// `prev` ancestors count; no undoing.
    Remove {
        key: String,
        /// The removed key's newest acts the remover held: each act of the
        /// key that no other held act of the key names as its previous act.
        through: Vec<OpId>,
    },
    /// The keeper says this standing key is keeper now (U7; DESIGN §6). Seeded as the maker's; only the keeper's own
    /// `HandOn` moves it: one key always.
    HandOn { key: String },
    /// A member says whoever holds this link's key may join until `until` (U2; DESIGN §6). The secret half is only in
    /// the link; the next `Invite` closes it.
    Invite {
        key: String,
        /// Unix seconds; a redeeming `Admit` counts only when timed before it.
        until: i64,
        /// A device link's person, by first key (bash-devices; DESIGN §6): counts only when its signer stands as them.
        /// Absent, other links keep their bytes.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        device_of: Option<String>,
    },
    /// A member says: these files of my synced `folder` changed, each naming the entry it replaces (sy-1, [`synced`]).
    /// No [`Payload`]; no app reads it.
    Synced {
        folder: String,
        changes: Vec<Change>,
    },
    /// A person says the app `app` runs as them at these files, by hash (canon-pin; DESIGN §3); until then, as brought
    /// ([`Runs`]). Carries no [`Payload`].
    Runs { app: String, files: Files },
    /// A computer says reach me via this relay, or none (relay-in-record; DESIGN §6). Signed by that key; newest
    /// counting wins ([`Membership::relay`]).
    Relay {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        url: Option<String>,
    },
    /// A member's computer says this person is its guest until then (guests-visit), in the host's slots
    /// ([`Guest::live`]); the host's Correct stops it.
    Visit(Visit),
    /// The keeper's cutover (capability-signed; DESIGN §1): a line naming a person not its signer counts only where
    /// this covers it by ancestry. Keeper only.
    Signers { through: Vec<OpId> },
    /// The keeper freezes legacy holder entries by ancestry; new entries bind
    /// their person's approval of exact content, not a writer-chosen clock.
    Holders { through: Vec<OpId> },
    /// The keeper says the group meets at these relays (GROUP_RELAYS.md §7); keeper's only, newest wins
    /// ([`Membership::meets_at`]). Carries no [`Payload`].
    Meets { relays: BTreeSet<String> },
    /// The keeper sets guests per computer, at most [`eudoxia_community::GUESTS_MOST`], two unsaid; a lower number
    /// refuses new visits and ends none.
    GuestSlots { per_computer: u8 },
    /// The recipient of a [`Self::HandOn`] takes the office: on its own chain,
    /// naming the hand-on by its id. The office passes when both lines exist.
    Accept { hand_on: OpId },
}

/// What a [`RailAct::Visit`] says: the guest's name, the key they made for
/// this visit, the lends it opens and until when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Visit {
    pub guest: Person,
    pub key: String,
    /// Each lender's key and the lends of theirs the visit opens: the host's own, or a lend whose lender welcomes
    /// guests (GUESTS §8).
    pub opens: BTreeMap<String, BTreeSet<String>>,
    /// Unix seconds, within [`VISIT_LONGEST`] of the act's own time.
    pub until: i64,
    /// The guest key's signature over [`visit_consent_message`] naming the
    /// computer that signs this act; a visit without it counts nowhere.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub consent: String,
    /// The keeper's [`RailAct::GuestSlots`] standing when the host wrote it,
    /// which the visit is judged under; none, the default. Skipped when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub under: Option<OpId>,
}

/// What a redeeming Admit carries: the Invite redeemed and the new key's co-signature, so no issuer redeems its own
/// link for a key that never opened it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Redemption {
    /// The id the `Invite`'s content derives ([`derive_id`]).
    pub id: OpId,
    /// Hex Ed25519 signature by the admitted key.
    pub sig: String,
    /// What holds the new key. Absent before [`BROWSER_LINE_VERSION`] reads as a computer; skipped for one, so its
    /// bytes, id and signature stay.
    #[serde(default, skip_serializing_if = "Device::dialled")]
    pub device: Device,
}

/// What holds a standing key (u4-1; DESIGN §3 "Joining", call 2), per [`Membership::device`]; whether it is dialled is
/// [`Device::dialled`]'s alone.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Device {
    /// A computer: holds a copy of the record and is dialled. The default, as before redemptions named a device only a
    /// computer could join.
    #[default]
    Computer,
    /// A browser: it dials and is never dialled. Its endpoint lives only
    /// while its page runs, so a round dialling it would wait out a dial
    /// timeout each time.
    Browser,
}

impl Device {
    /// Whether rounds, live fan-out and the lend list dial a key on this device: a computer's, which a redemption's
    /// line leaves unwritten.
    pub const fn dialled(&self) -> bool {
        matches!(self, Device::Computer)
    }

    /// The word a request signs (`svrngs_node::redeem`): serde's spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            Device::Computer => "computer",
            Device::Browser => "browser",
        }
    }
}

impl Redemption {
    /// `joining`, on `device`, consents to join `namespace` as `person` under Invite `invite`, device included: the
    /// joiner says if its key may hold office.
    pub fn sign(
        joining: &SigningKey,
        namespace: &str,
        invite: &OpId,
        person: &Person,
        device: Device,
    ) -> Self {
        let key = actor_of(joining);
        let msg = sig::source_redemption_message(namespace, invite, person, &key, device);
        Self {
            id: invite.clone(),
            sig: sig::sign_message(joining, &msg),
            device,
        }
    }
}

impl RailAct {
    /// Whether this act moves no verdict but its own: a data line, which pace counts and the fold extends by (DESIGN §6).
    // No wildcard: a new kind says. An authority act, Signers and Holders included, is never data.
    pub fn inert(&self) -> bool {
        match self {
            RailAct::Record { .. }
            | RailAct::Seal
            | RailAct::Synced { .. }
            | RailAct::Runs { .. }
            | RailAct::Relay { .. } => true,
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
            | RailAct::Accept { .. } => false,
        }
    }

    /// The app's act it states: a record's, or a correction's replacement.
    pub fn payload(&self) -> Option<&Payload> {
        match self {
            RailAct::Record { payload } => Some(payload),
            RailAct::Correct { replacement, .. } => replacement.as_ref(),
            _ => None,
        }
    }

    /// Read an act from an app's request body, unwrapping serde so a refusal is the type's own sentence; one entry, so
    /// app and terminal agree (ARCH §10.6).
    pub fn from_json(value: serde_json::Value) -> Result<Self, RailError> {
        serde_json::from_value(value).map_err(|e| {
            let raw = e.to_string();
            // serde appends " at line 0 column 0" to a `from_value` failure,
            // which is a position in a document that does not exist.
            let cleaned = String::from(raw.split(" at line ").next().unwrap_or(&raw).trim());
            RailError::Rejected(if cleaned.is_empty() { raw } else { cleaned })
        })
    }
}

/// The line's body: the act plus `seq`, which tells "nothing happened" from "never arrived", keeps the sync digest
/// small and splits same-second twins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedOp {
    /// This actor's own counter within this namespace, starting at 0 and
    /// contiguous. A hole means an op has not reached us.
    pub seq: u64,
    /// This author's act at `seq − 1`, none at seq 0: in the id and signature, like a git parent; a wrong one is a gap
    /// (U2; DESIGN §6). Skipped when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prev: Option<OpId>,
    /// Hex Ed25519 signature over the act's id ([`sig::ring_op_message`]); outside the id, so one act with two valid
    /// signatures is one act.
    pub sig: String,
    #[serde(flatten)]
    pub act: RailAct,
    /// Whose words this act was when the signer's key is not theirs: a name meaning "this door says so", never looked
    /// up or refused on. Last; skipped absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_behalf_of: Option<String>,
    /// The writer's signed view of the ring; no commit has stamped one since arch-view. Kept so acts with one still
    /// verify; last and skipped when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<crate::Digest>,
    /// The pass letting this holder act as its signer's person (capability-signed; DESIGN §1); signed, so no carrier
    /// moves it. Last, skipped when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grant: Option<crate::pass::Pass>,
}

/// The line version of the membership acts (Admit, [`RailAct::Remove`]); the original three kinds stay at
/// `Journaled::VERSION` (1).
pub const MEMBERSHIP_LINE_VERSION: u32 = 2;

/// The line version of links (U2): Invite and a redeeming Admit. An older build would derive another id, so it names
/// the line `NewerVersionLine`.
pub const LINK_LINE_VERSION: u32 = 3;

/// The line version of a browser's redemption (u4-1), naming [`Device::Browser`]; an older build would misread it, so
/// it names it `NewerVersionLine`.
pub const BROWSER_LINE_VERSION: u32 = 4;

/// The line version of a synced folder's change (sy-1). 5 was a one-way folder's (gf-1), dropped before any real record
/// held one: no build reads it.
pub const SYNCED_LINE_VERSION: u32 = 6;

/// The line version of removal (U7): Remove naming acts by id, and HandOn. An older build read Remove by seq, so it
/// names it `NewerVersionLine`.
pub const REMOVAL_LINE_VERSION: u32 = 7;

/// The line version of a device link (bash-devices). An older build would read it as any link, so names it
/// `NewerVersionLine`; no Admit counts under it.
pub const DEVICE_LINE_VERSION: u32 = 8;

/// The line version of a computer's relay (relay-in-record); an older build names it `NewerVersionLine` and dials that
/// computer as before.
pub const RELAY_LINE_VERSION: u32 = 9;

/// The line version of a yes to a carried app's version (canon-pin); an older build names it `NewerVersionLine` and
/// serves the app as brought.
pub const RUNS_LINE_VERSION: u32 = 10;

/// The line version of a guest's visit (guests-visit); an older build names it `NewerVersionLine`, holding no visit and
/// letting no guest in.
pub const VISIT_LINE_VERSION: u32 = 11;

/// The line version of a holder's line and the keeper's Signers (capability-signed); an older build counts it as
/// nobody's, saying it covers a subset.
pub const AUTHORSHIP_LINE_VERSION: u32 = 12;
pub const APPROVAL_LINE_VERSION: u32 = 13;

/// The line version of the group's relays (Meets); an older build names it `NewerVersionLine` and meets where it did,
/// at its group file's relay.
pub const MEETS_LINE_VERSION: u32 = 14;
pub const AUTHORITY_LINE_VERSION: u32 = 15;
/// The keeper's guest setting, and a visit naming one.
pub const GUESTS_LINE_VERSION: u32 = 16;

impl Journaled for SignedOp {
    const FILE: &'static str = "ring_oplog.jsonl";
    const ID_PREFIX: &'static str = "ring";
    const LABEL: &'static str = "ring_rail";
    /// This build reads every line version up to the guests' (see [`Self::line_version`]).
    const UNDERSTANDS: u32 = GUESTS_LINE_VERSION;
    /// Membership acts ship at a bumped version; the original three keep their bytes, so an older node names exactly
    /// what it cannot read `NewerVersionLine`.
    fn line_version(&self) -> u32 {
        match &self.act {
            RailAct::Authority { .. } | RailAct::Accept { .. } => AUTHORITY_LINE_VERSION,
            RailAct::GuestSlots { .. } | RailAct::Visit(Visit { under: Some(_), .. }) => {
                GUESTS_LINE_VERSION
            }
            RailAct::Meets { .. } => MEETS_LINE_VERSION,
            _ if self.grant.as_ref().is_some_and(|p| p.op.is_some()) => APPROVAL_LINE_VERSION,
            RailAct::Holders { .. } => APPROVAL_LINE_VERSION,
            _ if self.grant.is_some() => AUTHORSHIP_LINE_VERSION,
            RailAct::Admit { invite, .. }
                if invite.as_ref().is_some_and(|r| r.device == Device::Browser) =>
            {
                BROWSER_LINE_VERSION
            }
            RailAct::Invite { device_of, .. } if device_of.is_some() => DEVICE_LINE_VERSION,
            RailAct::Admit { invite, .. } if invite.is_some() => LINK_LINE_VERSION,
            RailAct::Invite { .. } => LINK_LINE_VERSION,
            RailAct::Admit { .. } => MEMBERSHIP_LINE_VERSION,
            RailAct::Remove { .. } | RailAct::HandOn { .. } => REMOVAL_LINE_VERSION,
            RailAct::Synced { .. } => SYNCED_LINE_VERSION,
            RailAct::Relay { .. } => RELAY_LINE_VERSION,
            RailAct::Runs { .. } => RUNS_LINE_VERSION,
            RailAct::Visit(_) => VISIT_LINE_VERSION,
            RailAct::Signers { .. } => AUTHORSHIP_LINE_VERSION,
            _ => Self::VERSION,
        }
    }
}

// ── Errors ───────────────────────────────────────────────────

/// Not `LedgerError`: `sovereign-pipeline` owns that for a cost ledger, and this layer stopped being a ledger when the
/// payload became opaque.
#[derive(Debug, thiserror::Error)]
pub enum RailError {
    /// A namespace is a directory name; anything not plainly one is refused, not sanitised, so no caller reaches
    /// outside its namespace by a path (ARCH §7.1).
    #[error("'{0}' is not a ring namespace — use 1..=64 characters from a-z, 0-9, '-' and '_'")]
    BadNamespace(String),
    /// The wall clock is unreadable: refusing to sign is the only honest answer, never a line stamped 0
    /// (ROOT_CAUSE_FIXES C4).
    #[error("the wall clock is unreadable — refusing to sign a line stamped 0")]
    Clock,
    #[error("ring rail io: {0}")]
    Io(String),
    /// An older svrngs made the group ([`Roster::older`]): nothing in it
    /// changes.
    #[error("{}", made_older("This group"))]
    Older,
    /// The door refused to author this act. The string is a sentence, because
    /// it is the 422 body an app shows a person.
    #[error("refused: {0}")]
    Rejected(String),
    /// This computer has written its data lines for the hour ([`Refused::Paced`]): nothing was written; it may write
    /// again in `retry_after` seconds.
    #[error("this computer is writing a lot, so it waits {retry_after} seconds before its next change goes")]
    Paced { retry_after: u64 },
    /// Authoring under a key with no standing in this namespace. A variant, not a Rejected sentence, so renderers match
    /// the type, never the 422 prose (§2.1).
    #[error(
        "this node signs as {}… and that key holds no standing in `{namespace}` — \
         neither its seed nor an `Admit` of it names the key — so every op it \
         writes would be unreadable to the ring; a member must admit it first",
        actor_prefix(.actor)
    )]
    NotInRoster { actor: String, namespace: String },
}

/// Enough of an actor key to recognise, short enough to read in a sentence.
fn actor_prefix(actor: &str) -> String {
    actor.chars().take(12).collect()
}

// Rendering an op id to a person: every surface cuts it the same way, so a refusal never spells an id unlike the log
// line above it (ARCH §10.6).

/// Enough of an op id to recognise, short enough to read in a sentence.
pub fn short_id(id: &str) -> String {
    let head = actor_prefix(id);
    match head.len() < id.len() {
        true => format!("{head}…"),
        false => head,
    }
}

/// How admission asks whether a key signed an act's id. Refusal is the only safe answer: `false` becomes a BadSignature
/// gap (ARCH §18.3). Not a roster.
pub trait RingVerifier: Send + Sync {
    /// The scheme's name, in the admission trace: an admit-all verifier is invisible unless the log says which verifier
    /// ran (ARCH §9.1).
    fn name(&self) -> &'static str;
    /// Whether `sig_hex` is `actor`'s signature over [`sig::ring_op_message`] of the caller-derived `id`; `false` on
    /// anything it cannot judge.
    fn verify(&self, actor: &str, id: &OpId, sig_hex: &str) -> bool;
}

/// The shipped verifier: Ed25519 over the bytes [`sign_act`] signs. `sig::verify_ring_op` is private so no hardcode
/// sits beside the seam (ARCH §7).
pub struct Ed25519Verifier;

impl RingVerifier for Ed25519Verifier {
    fn name(&self) -> &'static str {
        "ed25519"
    }
    fn verify(&self, actor: &str, id: &OpId, sig_hex: &str) -> bool {
        sig::verify_ring_op(actor, id, sig_hex)
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod tests_sealing;

#[cfg(test)]
mod act_set_tests;

#[cfg(test)]
mod tests_authority;
#[cfg(test)]
mod tests_grant;
#[cfg(test)]
mod tests_source_graph;
#[cfg(test)]
mod tests_source_recovery;
#[cfg(test)]
mod tests_sources_live;

/// The rail's one set of op fixtures, public under `test-support` so the journal and fold tests share one signed op
/// (ARCH §10.6).
#[cfg(any(test, feature = "test-support"))]
// Lib code under the feature, not `cfg(test)`, so clippy's unwrap-in-tests exemption misses it and the panic ratchet
// would misread a builder.
#[allow(clippy::unwrap_used, clippy::expect_used)]
pub mod tests_support;

//! Made by `cargo xtask contract` from contract/svrngs.yaml 0.1: edit that, never this.

pub const CONTRACT: &str = "0.1";

pub mod header {
    pub const PREFIX: &str = "x-svrngs-";
    pub const PERSON: &str = "x-svrngs-person";
    pub const KEY: &str = "x-svrngs-key";
    pub const DEVICE: &str = "x-svrngs-device";
    pub const USER: &str = "x-svrngs-user";
    pub const APP: &str = "x-svrngs-app";
    pub const LABEL: &str = "x-svrngs-label";
    pub const CONTRACT: &str = "x-svrngs-contract";
    pub const PAGES: &str = "x-svrngs-pages";
    pub const DECLARED_SHARE_BPS: &str = "x-svrngs-declared-share-bps";
    pub const VOUCHED: &str = "x-svrngs-vouched";
    pub const ASK: &str = "x-svrngs-ask";
    pub const REFUSED: &str = "x-svrngs-refused";
    pub const APPEND: &str = "x-svrngs-append";
}

pub mod route {
    pub const LEND_HEAD: &str = "/svrngs-lend";
    pub const LEND: &str = "/svrngs-lend/{label}/{path}";
    pub const READS: &str = "/svrngs-reads";
    pub const READS_STOP_HEAD: &str = "/svrngs-reads";
    pub const READS_STOP_TAIL: &str = "/svrngs-stop";
    pub const READS_STOP: &str = "/svrngs-reads/{label}/svrngs-stop";
    pub const TO: &str = "/svrngs-to";
    pub const ACTS: &str = "/svrngs/acts";
    pub const SQL: &str = "/svrngs/sql";
    pub const CONTRACT: &str = "/v1/contract";
    pub const GROUPS: &str = "/v1/groups";
    pub const LENDS: &str = "/v1/lends";
    pub const LENDS_EACH: &str = "/v1/lends/each";
    pub const PROOF: &str = "/v1/proof";
    pub const RAIL_PEOPLE: &str = "/v1/rail/people";
    pub const SOURCE: &str = "/v1/source";
}

pub const PATHS: [&str; 13] = [
    "/svrngs-lend/{label}/{path}",
    "/svrngs-reads",
    "/svrngs-reads/{label}/svrngs-stop",
    "/svrngs-to",
    "/svrngs/acts",
    "/svrngs/sql",
    "/v1/contract",
    "/v1/groups",
    "/v1/lends",
    "/v1/lends/each",
    "/v1/proof",
    "/v1/rail/people",
    "/v1/source",
];

pub const LEND_DATA: [&str; 5] = [
    "application/json",
    "image/jpeg",
    "image/png",
    "image/webp",
    "text/plain",
];

pub const LEND_INERT: [(&str, &str); 3] = [
    ("cache-control", "no-store"),
    ("content-security-policy", "sandbox"),
    ("x-content-type-options", "nosniff"),
];

/// Why svrngs answered in an app's or a service's place. An app meeting a word it doesn't know reads it as a refusal and shows its `error`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The lender's computer, or the lend's service on it, did not answer.
    Away,
    /// The pass does not open the lend now: ask the page for another. Its signer is no listed key, so for a borrow link its library stopped it.
    Pass,
    /// A listed key signed the pass, refused for the pass itself (its time against this clock, its app, a removal); the key is still listed.
    Unvouched,
    /// Not open to this asker, or not from where it asks.
    Closed,
    /// Nothing is lent here by that name.
    Unlent,
    /// A request svrngs cannot read, or a path no lend can be asked.
    Path,
    /// As many people as the lend's limit are using it.
    Full,
    /// The computer that lends it cannot read its own state.
    Fault,
    /// The lend asks, and its person said no yes to the app asking.
    Unasked,
    /// The lend asks, and its person stopped the app asking.
    Stopped,
    /// The asker was removed from the group.
    Removed,
    /// The asker's visit has ended: at its time, by its host's Stop, or as its host left.
    Ended,
    /// An app hit its write budget, or its read rate on a lend.
    Limit,
    /// The lender's computer has spent its share of a shared relay, so a large answer over it waits.
    Share,
    /// Its lender is using it whole for now.
    Using,
    /// A path the lend keeps back, or a file of its code its lender does not show.
    Kept,
    /// What was asked is gone for good: a group an older svrngs made, or a file past its time.
    Gone,
    /// A program asked the loopback API without the code made for its connection.
    Unproven,
    /// The app's database here is as large as an app's may be on this computer.
    Room,
}

impl Kind {
    pub const ALL: [Self; 19] = [
        Self::Away,
        Self::Pass,
        Self::Unvouched,
        Self::Closed,
        Self::Unlent,
        Self::Path,
        Self::Full,
        Self::Fault,
        Self::Unasked,
        Self::Stopped,
        Self::Removed,
        Self::Ended,
        Self::Limit,
        Self::Share,
        Self::Using,
        Self::Kept,
        Self::Gone,
        Self::Unproven,
        Self::Room,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Away => "away",
            Self::Pass => "pass",
            Self::Unvouched => "unvouched",
            Self::Closed => "closed",
            Self::Unlent => "unlent",
            Self::Path => "path",
            Self::Full => "full",
            Self::Fault => "fault",
            Self::Unasked => "unasked",
            Self::Stopped => "stopped",
            Self::Removed => "removed",
            Self::Ended => "ended",
            Self::Limit => "limit",
            Self::Share => "share",
            Self::Using => "using",
            Self::Kept => "kept",
            Self::Gone => "gone",
            Self::Unproven => "unproven",
            Self::Room => "room",
        }
    }

    pub const fn status(self) -> u16 {
        match self {
            Self::Away => 502,
            Self::Pass => 403,
            Self::Unvouched => 403,
            Self::Closed => 403,
            Self::Unlent => 404,
            Self::Path => 400,
            Self::Full => 503,
            Self::Fault => 500,
            Self::Unasked => 403,
            Self::Stopped => 403,
            Self::Removed => 403,
            Self::Ended => 403,
            Self::Limit => 429,
            Self::Share => 429,
            Self::Using => 503,
            Self::Kept => 403,
            Self::Gone => 410,
            Self::Unproven => 401,
            Self::Room => 507,
        }
    }

    pub fn read(word: &[u8]) -> Option<Self> {
        Self::ALL.into_iter().find(|w| w.as_str().as_bytes() == word)
    }
}

impl serde::Serialize for Kind {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(self.as_str())
    }
}

/// The record's finer word for a refusal, in its `refused`, beside its `Kind`, which has the status. An app meeting one it doesn't know reads the `Kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordWord {
    /// The group named is no group's id.
    BadNamespace,
    /// This computer holds no such group.
    NotHeld,
    /// An older svrngs made the group, so nobody stands in it.
    Older,
    /// The group is held here with no seed, so nobody can be shown to be in it.
    NoSeed,
    /// `on_behalf_of` is not a person's name.
    NotAName,
    /// This computer writes only as its own person.
    NotYours,
    /// Admitting, removing, inviting and sealing are not an app's to write.
    NotAnAppAct,
    /// This computer does not stand in the group.
    NotInRoster,
    /// A line nobody in the group signed.
    NotSigned,
    /// A change to a shared folder, which only the computer holding its files sends.
    NotCarried,
    /// An app's new entry its person did not approve.
    NotApproved,
    /// A program's entry in a folder app's part, which only its page writes, or a yes to an app's files, said on its person's home page.
    NotItsPart,
}

impl RecordWord {
    pub const ALL: [Self; 12] = [
        Self::BadNamespace,
        Self::NotHeld,
        Self::Older,
        Self::NoSeed,
        Self::NotAName,
        Self::NotYours,
        Self::NotAnAppAct,
        Self::NotInRoster,
        Self::NotSigned,
        Self::NotCarried,
        Self::NotApproved,
        Self::NotItsPart,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BadNamespace => "bad_namespace",
            Self::NotHeld => "not_held",
            Self::Older => "older",
            Self::NoSeed => "no_seed",
            Self::NotAName => "not_a_name",
            Self::NotYours => "not_yours",
            Self::NotAnAppAct => "not_an_app_act",
            Self::NotInRoster => "not_in_roster",
            Self::NotSigned => "not_signed",
            Self::NotCarried => "not_carried",
            Self::NotApproved => "not_approved",
            Self::NotItsPart => "not_its_part",
        }
    }

    pub const fn kind(self) -> Kind {
        match self {
            Self::BadNamespace => Kind::Path,
            Self::NotHeld => Kind::Unlent,
            Self::Older => Kind::Gone,
            Self::NoSeed => Kind::Fault,
            Self::NotAName => Kind::Path,
            Self::NotYours => Kind::Closed,
            Self::NotAnAppAct => Kind::Closed,
            Self::NotInRoster => Kind::Closed,
            Self::NotSigned => Kind::Closed,
            Self::NotCarried => Kind::Closed,
            Self::NotApproved => Kind::Closed,
            Self::NotItsPart => Kind::Closed,
        }
    }

    pub fn read(word: &[u8]) -> Option<Self> {
        Self::ALL.into_iter().find(|w| w.as_str().as_bytes() == word)
    }
}

impl serde::Serialize for RecordWord {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(self.as_str())
    }
}

/// The loopback API's gate's finer word for a refusal, in its `refused`, beside its `Kind`, which has the status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateWord {
    /// The caller is not on this computer, or its address is unknown.
    NotLoopback,
    /// A page in a browser asked; the loopback API answers this computer's programs.
    FromAPage,
    /// svrngs's token itself was sent, where a program asks with a code made for its connection.
    NoBearer,
    /// No code was shown, or one made for another connection or before its last proof.
    NoCode,
    /// A proof was asked with no challenge, 32 bytes as 64 lowercase hex characters.
    NoChallenge,
}

impl GateWord {
    pub const ALL: [Self; 5] = [
        Self::NotLoopback,
        Self::FromAPage,
        Self::NoBearer,
        Self::NoCode,
        Self::NoChallenge,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotLoopback => "not_loopback",
            Self::FromAPage => "from_a_page",
            Self::NoBearer => "no_bearer",
            Self::NoCode => "no_code",
            Self::NoChallenge => "no_challenge",
        }
    }

    pub const fn kind(self) -> Kind {
        match self {
            Self::NotLoopback => Kind::Closed,
            Self::FromAPage => Kind::Closed,
            Self::NoBearer => Kind::Unproven,
            Self::NoCode => Kind::Unproven,
            Self::NoChallenge => Kind::Path,
        }
    }

    pub fn read(word: &[u8]) -> Option<Self> {
        Self::ALL.into_iter().find(|w| w.as_str().as_bytes() == word)
    }
}

impl serde::Serialize for GateWord {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(self.as_str())
    }
}

/// /v1/blob's finer word for a refused get, in its `refused`, beside its `Kind`, which has the status, and `asked`, what each computer asked said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlobWord {
    /// Its time ran out, on a computer asked or this one.
    Lapsed,
    /// Every computer asked says it never held it.
    NeverHeld,
    /// No computer that holds it answered.
    Unanswered,
}

impl BlobWord {
    pub const ALL: [Self; 3] = [Self::Lapsed, Self::NeverHeld, Self::Unanswered];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Lapsed => "lapsed",
            Self::NeverHeld => "never_held",
            Self::Unanswered => "unanswered",
        }
    }

    pub const fn kind(self) -> Kind {
        match self {
            Self::Lapsed => Kind::Gone,
            Self::NeverHeld => Kind::Unlent,
            Self::Unanswered => Kind::Away,
        }
    }

    pub fn read(word: &[u8]) -> Option<Self> {
        Self::ALL.into_iter().find(|w| w.as_str().as_bytes() == word)
    }
}

impl serde::Serialize for BlobWord {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(self.as_str())
    }
}

/// An app's database's finer word for a refusal at `svrngs/sql`, in its `refused`, beside its `Kind`, which has the status, and `words`, as `error`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SqlWord {
    /// A statement sent as SQL that writes, where a write names its rows by key.
    NotARead,
    /// A body or an op the form does not take.
    Form,
    /// The SQL reaches past the app's own tables, so SQLite refused it.
    NotAllowed,
    /// The query ran past the most it may and was stopped.
    TooLong,
    /// SQLite could not run it.
    Sql,
    /// This computer's svrngs was built without cr-sqlite, so it keeps no app's database.
    Unbuilt,
    /// This computer could not.
    Fault,
    /// This computer keeps no database of this app in this group.
    NotHere,
    /// A value or a table the database does not keep.
    Unkept,
    /// The app's schema.sql makes no database.
    Schema,
    /// A write that changes or deletes another person's own row.
    NotYours,
    /// The app's database here is as large as an app's may be on this computer.
    Full,
    /// A write past the most svrngs/sql takes at once.
    TooLarge,
    /// An app that reads friends' lends writes nothing in the group's database.
    Reads,
    /// A write from a device other than this computer.
    Elsewhere,
    /// The app read or wrote faster than an app may here.
    Limit,
    /// The phone's signer for the group did not sign the write.
    Unsigned,
}

impl SqlWord {
    pub const ALL: [Self; 17] = [
        Self::NotARead,
        Self::Form,
        Self::NotAllowed,
        Self::TooLong,
        Self::Sql,
        Self::Unbuilt,
        Self::Fault,
        Self::NotHere,
        Self::Unkept,
        Self::Schema,
        Self::NotYours,
        Self::Full,
        Self::TooLarge,
        Self::Reads,
        Self::Elsewhere,
        Self::Limit,
        Self::Unsigned,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotARead => "not-a-read",
            Self::Form => "form",
            Self::NotAllowed => "not-allowed",
            Self::TooLong => "too-long",
            Self::Sql => "sql",
            Self::Unbuilt => "unbuilt",
            Self::Fault => "fault",
            Self::NotHere => "not-here",
            Self::Unkept => "unkept",
            Self::Schema => "schema",
            Self::NotYours => "not-yours",
            Self::Full => "full",
            Self::TooLarge => "too-large",
            Self::Reads => "reads",
            Self::Elsewhere => "elsewhere",
            Self::Limit => "limit",
            Self::Unsigned => "unsigned",
        }
    }

    pub const fn kind(self) -> Kind {
        match self {
            Self::NotARead => Kind::Path,
            Self::Form => Kind::Path,
            Self::NotAllowed => Kind::Closed,
            Self::TooLong => Kind::Path,
            Self::Sql => Kind::Path,
            Self::Unbuilt => Kind::Fault,
            Self::Fault => Kind::Fault,
            Self::NotHere => Kind::Unlent,
            Self::Unkept => Kind::Path,
            Self::Schema => Kind::Fault,
            Self::NotYours => Kind::Closed,
            Self::Full => Kind::Room,
            Self::TooLarge => Kind::Path,
            Self::Reads => Kind::Closed,
            Self::Elsewhere => Kind::Closed,
            Self::Limit => Kind::Limit,
            Self::Unsigned => Kind::Closed,
        }
    }

    pub fn read(word: &[u8]) -> Option<Self> {
        Self::ALL.into_iter().find(|w| w.as_str().as_bytes() == word)
    }
}

impl serde::Serialize for SqlWord {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(self.as_str())
    }
}

/// Each piece marked deprecated, `<METHOD> <path>` or a header: since when, and how to move off it.
pub const DEPRECATED: [(&str, &str, &str); 2] = [
    (
        "GET /v1/folders",
        "2026-10-10",
        "Read each group's folders from `GET /v1/groups`, its `folders`. The files' hashes and the endpoint that served them went with streaming, and nothing serves them now.",
    ),
    (
        "x-svrngs-stand-in",
        "2026-10-21",
        "Nothing sends it, and the door swaps no stand-in for a secret: the sign-in hook it served is gone. Sign people in with svrngs instead, by OpenID Connect, or key what is theirs by `x-svrngs-key`, the same on each of their devices.",
    ),
];

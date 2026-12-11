//! Made by `cargo xtask contract` from contract/svrngs.yaml 0.1: edit that, never this.

pub mod header {
    pub const PREFIX: &str = "x-svrngs-";
    pub const PERSON: &str = "x-svrngs-person";
    pub const KEY: &str = "x-svrngs-key";
    pub const DEVICE: &str = "x-svrngs-device";
    pub const USER: &str = "x-svrngs-user";
    pub const APP: &str = "x-svrngs-app";
    pub const LABEL: &str = "x-svrngs-label";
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
    pub const GROUPS: &str = "/v1/groups";
    pub const LENDS: &str = "/v1/lends";
    pub const LENDS_EACH: &str = "/v1/lends/each";
    pub const RAIL_PEOPLE: &str = "/v1/rail/people";
    pub const SOURCE: &str = "/v1/source";
}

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
}

impl Kind {
    pub const ALL: [Self; 16] = [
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

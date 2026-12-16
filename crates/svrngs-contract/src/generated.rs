//! Made by `cargo xtask contract` from contract/svrngs.yaml 1.2: edit that, never this.

pub const CONTRACT: &str = "1.2";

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
    pub const HOLDER: &str = "x-svrngs-holder";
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
    pub const ACTIVITY: &str = "/v1/activity";
    pub const CONTRACT: &str = "/v1/contract";
    pub const GROUPS: &str = "/v1/groups";
    pub const LENDS: &str = "/v1/lends";
    pub const LENDS_EACH: &str = "/v1/lends/each";
    pub const PROOF: &str = "/v1/proof";
    pub const RAIL_APPEND: &str = "/v1/rail/append";
    pub const RAIL_LIVE: &str = "/v1/rail/live";
    pub const RAIL_LOG: &str = "/v1/rail/log";
    pub const RAIL_PEOPLE: &str = "/v1/rail/people";
    pub const SIGN: &str = "/v1/sign";
    pub const SOURCE: &str = "/v1/source";
}

pub const PATHS: [&str; 18] = [
    "/svrngs-lend/{label}/{path}",
    "/svrngs-reads",
    "/svrngs-reads/{label}/svrngs-stop",
    "/svrngs-to",
    "/svrngs/acts",
    "/svrngs/sql",
    "/v1/activity",
    "/v1/contract",
    "/v1/groups",
    "/v1/lends",
    "/v1/lends/each",
    "/v1/proof",
    "/v1/rail/append",
    "/v1/rail/live",
    "/v1/rail/log",
    "/v1/rail/people",
    "/v1/sign",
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

#[macro_export]
macro_rules! loopback {
    ($( $group:ident($state:ty) { $($id:ident => $handler:path),+ $(,)? } )+) => {
        const _: () = {
            #[allow(non_snake_case)]
            struct Required {
                activity: (),
                contract: (),
                groups: (),
                lends: (),
                lendsEach: (),
                proof: (),
                append: (),
                liveDrain: (),
                livePush: (),
                log: (),
                people: (),
                sign: (),
                source: (),
            }
            let _ = Required { $($($id: (),)+)+ };
        };
        $(pub(crate) fn $group(state: $state) -> axum::Router {
            macro_rules! bind {
                (activity, $r:ident, $f:path) => { $r.route("/v1/activity", axum::routing::get($f)) };
                (contract, $r:ident, $f:path) => { $r.route("/v1/contract", axum::routing::get($f)) };
                (groups, $r:ident, $f:path) => { $r.route("/v1/groups", axum::routing::get($f)) };
                (lends, $r:ident, $f:path) => { $r.route("/v1/lends", axum::routing::get($f)) };
                (lendsEach, $r:ident, $f:path) => { $r.route("/v1/lends/each", axum::routing::get($f)) };
                (proof, $r:ident, $f:path) => { $r.route("/v1/proof", axum::routing::post($f)) };
                (append, $r:ident, $f:path) => { $r.route("/v1/rail/append", axum::routing::post($f)) };
                (liveDrain, $r:ident, $f:path) => { $r.route("/v1/rail/live", axum::routing::get($f)) };
                (livePush, $r:ident, $f:path) => { $r.route("/v1/rail/live", axum::routing::post($f)) };
                (log, $r:ident, $f:path) => { $r.route("/v1/rail/log", axum::routing::get($f)) };
                (people, $r:ident, $f:path) => { $r.route("/v1/rail/people", axum::routing::get($f)) };
                (sign, $r:ident, $f:path) => { $r.route("/v1/sign", axum::routing::post($f)) };
                (source, $r:ident, $f:path) => { $r.route("/v1/source", axum::routing::get($f)) };
            }
            let router = axum::Router::new();
            $(let router = bind!($id, router, $handler);)+
            router.with_state(state)
        })+
    };
}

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
    /// A phone holds no pass for the lend now, as after its worker restarted: open it again from the group's page.
    Unheld,
    /// The lend's computer runs an older svrngs, which takes no line a phone signed: the write is kept until a computer on the new svrngs is on.
    Older,
    /// A phone has not saved a file of the app and could not fetch it: open the app once while online.
    Unsaved,
}

impl Kind {
    pub const ALL: [Self; 22] = [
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
        Self::Unheld,
        Self::Older,
        Self::Unsaved,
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
            Self::Unheld => "unheld",
            Self::Older => "older",
            Self::Unsaved => "unsaved",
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
            Self::Unheld => 503,
            Self::Older => 503,
            Self::Unsaved => 503,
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

/// `Refusal`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Refusal<ErrorT, KindT, RefusedT, WordsT, NamespaceT, ActorT, AskedT, UsingT, LimitT, BackT, LenderT> {
    pub error: ErrorT,
    pub kind: KindT,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused: Option<RefusedT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub words: Option<WordsT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub namespace: Option<NamespaceT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actor: Option<ActorT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asked: Option<AskedT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub using: Option<UsingT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<LimitT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub back: Option<BackT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lender: Option<LenderT>,
}

/// `Proof`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Proof<ProofT, NonceT, BuildT, ContractT> {
    pub proof: ProofT,
    pub nonce: NonceT,
    pub build: BuildT,
    pub contract: ContractT,
}

/// `Groups`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Groups<GroupsT, KeyT, ShareT, AnsweredT> {
    pub groups: GroupsT,
    pub key: KeyT,
    pub share: ShareT,
    pub answered: AnsweredT,
}

/// `Group`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Group<
    IdT,
    NameT,
    PersonT,
    RemovedT,
    RemovalsT,
    LeftT,
    KeepsT,
    MadeT,
    FoldersT,
    WaitingT,
    VanishedT,
    WaitsT,
    PacedT,
    ConflictsT,
    VisitingT,
    SlotsT,
    FallbackT,
    VacatesT,
    OfferedT,
    OlderT,
> {
    pub id: IdT,
    pub name: NameT,
    pub person: PersonT,
    pub removed: RemovedT,
    pub removals: RemovalsT,
    pub left: LeftT,
    pub keeps: KeepsT,
    pub made: MadeT,
    pub folders: FoldersT,
    pub waiting: WaitingT,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vanished: Option<VanishedT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waits: Option<WaitsT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paced: Option<PacedT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conflicts: Option<ConflictsT>,
    pub visiting: VisitingT,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slots: Option<SlotsT>,
    pub fallback: FallbackT,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vacates: Option<VacatesT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offered: Option<OfferedT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub older: Option<OlderT>,
}

/// `Conflict`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Conflict<DirT, PathT, CopiesT> {
    pub dir: DirT,
    pub path: PathT,
    pub copies: CopiesT,
}

/// `Visitor`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Visitor<GuestT, HostT, HostKeyT, UntilT> {
    pub guest: GuestT,
    pub host: HostT,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host_key: Option<HostKeyT>,
    pub until: UntilT,
}

/// `Visit`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Visit<IdT, GuestT, HostT, HostKeyT, UntilT, YoursT> {
    pub id: IdT,
    pub guest: GuestT,
    pub host: HostT,
    pub host_key: HostKeyT,
    pub until: UntilT,
    pub yours: YoursT,
}

/// `Named`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Named<PersonT, PersonKeyT, JoinedT> {
    pub person: PersonT,
    pub person_key: PersonKeyT,
    pub joined: JoinedT,
}

/// `PeopleRow`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct PeopleRow<PersonT, KeyT, PersonKeyT, JoinedT, DeviceT> {
    pub person: PersonT,
    pub key: KeyT,
    pub person_key: PersonKeyT,
    pub joined: JoinedT,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device: Option<DeviceT>,
}

/// `People`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct People<NamespaceT, PeopleT> {
    pub namespace: NamespaceT,
    pub people: PeopleT,
}

/// `Removal`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Removal<SaidT, ByT, ByKeyT, ByJoinedT, OfT, OfKeyT, OfJoinedT, AtT> {
    pub said: SaidT,
    pub by: ByT,
    pub by_key: ByKeyT,
    pub by_joined: ByJoinedT,
    pub of: OfT,
    pub of_key: OfKeyT,
    pub of_joined: OfJoinedT,
    pub at: AtT,
}

/// `Lends`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Lends<NamespaceT, LentT, UnansweredT, UnheardT, RefusedT, OlderT, ShelfT, ChangedT> {
    pub namespace: NamespaceT,
    pub lent: LentT,
    pub unanswered: UnansweredT,
    pub unheard: UnheardT,
    pub refused: RefusedT,
    pub older: OlderT,
    pub shelf: ShelfT,
    pub changed: ChangedT,
}

/// `Lent`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Lent<LendT, OriginT, ReadingT, CheckT, TitleT, AboutT, BroughtT> {
    #[serde(flatten)]
    pub lend: LendT,
    pub origin: OriginT,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reading: Option<ReadingT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub check: Option<CheckT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<TitleT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub about: Option<AboutT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brought: Option<BroughtT>,
}

/// `Brought`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Brought<ByKeyT, AtT> {
    pub by_key: ByKeyT,
    pub at: AtT,
}

/// `Lend`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Lend<
    KeyT,
    RelayT,
    NameT,
    KindT,
    PersonT,
    GroupT,
    AsksT,
    ReadsT,
    VersionT,
    LimitT,
    UsingT,
    AnsweringT,
    UnreadyT,
    SourceT,
    SinceT,
    ForProgramsT,
    RawT,
    MineT,
    PartOfT,
    UsualT,
    GovernedT,
    MostT,
> {
    pub key: KeyT,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relay: Option<RelayT>,
    pub name: NameT,
    pub kind: KindT,
    pub person: PersonT,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<GroupT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asks: Option<AsksT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reads: Option<ReadsT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<VersionT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<LimitT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub using: Option<UsingT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answering: Option<AnsweringT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unready: Option<UnreadyT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<SourceT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since: Option<SinceT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub for_programs: Option<ForProgramsT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw: Option<RawT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mine: Option<MineT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part_of: Option<PartOfT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usual: Option<UsualT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub governed: Option<GovernedT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub most: Option<MostT>,
}

/// `ReadLend`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ReadLend<LabelT, PersonT, NameT, KindT, TickedT, NewT, SendsT, SendingT> {
    pub label: LabelT,
    pub person: PersonT,
    pub name: NameT,
    pub kind: KindT,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ticked: Option<TickedT>,
    pub new: NewT,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sends: Option<SendsT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sending: Option<SendingT>,
}

/// `Shelved`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Shelved<NameT, WordsT, TitleT> {
    pub name: NameT,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub words: Option<WordsT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<TitleT>,
}

/// `Change`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Change<GroupT, AppT, ByT, ByKeyT, AtT> {
    pub group: GroupT,
    pub app: AppT,
    pub by: ByT,
    pub by_key: ByKeyT,
    pub at: AtT,
}

/// `Entry`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Entry<IdT, ActorT, PersonT, PersonKeyT, SeqT, TsUnixT, CorrectsT, VoidedT, PayloadT, OnBehalfOfT> {
    pub id: IdT,
    pub actor: ActorT,
    pub person: PersonT,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub person_key: Option<PersonKeyT>,
    pub seq: SeqT,
    pub ts_unix: TsUnixT,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub corrects: Option<CorrectsT>,
    pub voided: VoidedT,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<PayloadT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on_behalf_of: Option<OnBehalfOfT>,
}

/// `Span`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Span<PersonT, JoinedT, LeftT, PersonKeyT> {
    pub person: PersonT,
    pub joined: JoinedT,
    pub left: LeftT,
    pub person_key: PersonKeyT,
}

/// `Acts`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Acts<YouT, YouKeyT, GroupT, PageT, LinkT, PeopleT, SpansT, SharedT, OpsT> {
    pub you: YouT,
    pub you_key: YouKeyT,
    pub group: GroupT,
    pub page: PageT,
    pub link: LinkT,
    pub people: PeopleT,
    pub spans: SpansT,
    pub shared: SharedT,
    pub ops: OpsT,
}

/// `Shared`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Shared<LendsT, UnlistedT> {
    pub lends: LendsT,
    pub unlisted: UnlistedT,
}

/// `SharedLend`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct SharedLend<NameT, ThingT, LabelT, LenderT, LenderKeyT, AtOnceT, GuestsT, GovernedT> {
    pub name: NameT,
    pub thing: ThingT,
    pub label: LabelT,
    pub lender: LenderT,
    pub lender_key: LenderKeyT,
    pub at_once: AtOnceT,
    pub guests: GuestsT,
    pub governed: GovernedT,
}

/// `Governs`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Governs<VerbT, UnitT, MostT> {
    pub verb: VerbT,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<UnitT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub most: Option<MostT>,
}

/// `Governed`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Governed<VT, OpsT> {
    pub v: VT,
    pub ops: OpsT,
}

/// `GovernedOp`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GovernedOp<VerbT, KeyT> {
    pub verb: VerbT,
    #[serde(default = "Option::default", deserialize_with = "crate::present")]
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(bound(deserialize = "KeyT: serde::Deserialize<'de>"))]
    pub key: Option<KeyT>,
}

/// `GovernedAmount`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GovernedAmount<NameT, UnitT, MinT, MaxT, StepT, MayLowerT> {
    pub name: NameT,
    pub unit: UnitT,
    pub min: MinT,
    pub max: MaxT,
    pub step: StepT,
    pub may_lower: MayLowerT,
}

/// `Written`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Written<IdT, SeqT, ActorT, TsUnixT, NamespaceT, OpT> {
    pub id: IdT,
    pub seq: SeqT,
    pub actor: ActorT,
    pub ts_unix: TsUnixT,
    pub namespace: NamespaceT,
    pub op: OpT,
}

/// `Log`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Log<NamespaceT, OpsT, GapsT, HeldT, CompleteT, PeopleT> {
    pub namespace: NamespaceT,
    pub ops: OpsT,
    pub gaps: GapsT,
    pub held: HeldT,
    pub complete: CompleteT,
    pub people: PeopleT,
}

/// `SqlRead`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct SqlRead<RowsT, MoreT, SyncingT> {
    pub rows: RowsT,
    pub more: MoreT,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub syncing: Option<SyncingT>,
}

/// `SqlWritten`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct SqlWritten<CountT> {
    pub count: CountT,
}

/// `Reads`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Reads<LendsT, NewT, UnansweredT> {
    pub lends: LendsT,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub new: Option<NewT>,
    pub unanswered: UnansweredT,
}

/// `Unread`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Unread<KindT, NameT, LenderT> {
    pub kind: KindT,
    pub name: NameT,
    pub lender: LenderT,
}

/// `Readable`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Readable<KindT, NameT, LenderT, AddressT, ToT, AsksT, AskT, StopT> {
    pub kind: KindT,
    pub name: NameT,
    pub lender: LenderT,
    pub address: AddressT,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<ToT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asks: Option<AsksT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ask: Option<AskT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop: Option<StopT>,
}

/// `Event`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Event<
    IdT,
    AtT,
    DirectionT,
    PersonT,
    GroupT,
    LendT,
    StateT,
    OutcomeT,
    StatusT,
    RefusalT,
    WhyT,
    InT,
    OutT,
    MsT,
    PathT,
> {
    pub id: IdT,
    pub at: AtT,
    pub direction: DirectionT,
    pub person: PersonT,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<GroupT>,
    pub lend: LendT,
    pub state: StateT,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outcome: Option<OutcomeT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<StatusT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refusal: Option<RefusalT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<WhyT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#in: Option<InT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub out: Option<OutT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ms: Option<MsT>,
    pub path: PathT,
}

/// `LiveSent`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct LiveSent<BytesT, PeersT, DeliveredT> {
    pub bytes: BytesT,
    pub peers: PeersT,
    pub delivered: DeliveredT,
}

/// `LiveHeard`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct LiveHeard<PayloadsT, DroppedT> {
    pub payloads: PayloadsT,
    pub dropped: DroppedT,
}

/// `Signed`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Signed<KeyT, SigT> {
    pub key: KeyT,
    pub sig: SigT,
}

/// `Source`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Source<PersonT, NameT, ReadAtT, FilesT, WaitingT> {
    pub person: PersonT,
    pub name: NameT,
    pub read_at: ReadAtT,
    pub files: FilesT,
    pub waiting: WaitingT,
}

/// `SourceFile`, as contract/svrngs.yaml says it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct SourceFile<PathT, BytesT, ChangedT, ShownT, WhyT, ReadT> {
    pub path: PathT,
    pub bytes: BytesT,
    pub changed: ChangedT,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shown: Option<ShownT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<WhyT>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read: Option<ReadT>,
}

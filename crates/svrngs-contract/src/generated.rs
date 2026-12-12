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
    pub const GROUPS: &str = "/v1/groups";
    pub const LENDS: &str = "/v1/lends";
    pub const LENDS_EACH: &str = "/v1/lends/each";
    pub const RAIL_APPEND: &str = "/v1/rail/append";
    pub const RAIL_LOG: &str = "/v1/rail/log";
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
}

impl RecordWord {
    pub const ALL: [Self; 11] = [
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

/// The groups this computer holds, its key, and its declared share.
#[derive(Debug, serde::Serialize)]
pub struct Groups<GroupsT, KeyT, ShareT> {
    /// `Array<Group>`
    pub groups: GroupsT,
    /// `string`
    pub key: KeyT,
    /// `number | null`
    pub share: ShareT,
}

/// A group this computer holds. Each `null` is what this computer cannot read of it, never none.
#[derive(Debug, serde::Serialize)]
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
    ConflictsT,
    VisitingT,
    SlotsT,
    FallbackT,
    VacatesT,
    OfferedT,
    OlderT,
> {
    /// `string`
    pub id: IdT,
    /// `string | null`
    pub name: NameT,
    /// `string | null`
    pub person: PersonT,
    /// `boolean | null`
    pub removed: RemovedT,
    /// `Array<Removal> | null`
    pub removals: RemovalsT,
    /// `boolean | null`
    pub left: LeftT,
    /// `boolean | null`
    pub keeps: KeepsT,
    /// `{ name: string, maker: string | null, since: number | null } | null`
    pub made: MadeT,
    /// `Array<string> | null`
    pub folders: FoldersT,
    /// `Array<[string | null, number]> | null`
    pub waiting: WaitingT,
    /// `Array<string>`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vanished: Option<VanishedT>,
    /// `Array<Conflict> | null`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conflicts: Option<ConflictsT>,
    /// `Array<Visit> | null`
    pub visiting: VisitingT,
    /// `number | null`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slots: Option<SlotsT>,
    /// `"fallback" | "unanswered" | "emergency" | null`
    pub fallback: FallbackT,
    /// `true`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vacates: Option<VacatesT>,
    /// `{ to_you: boolean, person: string | null }`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offered: Option<OfferedT>,
    /// `string`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub older: Option<OlderT>,
}

/// A file with several versions, its folder here, its path, and each version's place, the one at the path first.
#[derive(Debug, serde::Serialize)]
pub struct Conflict<DirT, PathT, CopiesT> {
    /// `string`
    pub dir: DirT,
    /// `string`
    pub path: PathT,
    /// `Array<string>`
    pub copies: CopiesT,
}

/// A guest visiting now, whose guest, by name and first key, and until when, in seconds.
#[derive(Debug, serde::Serialize)]
pub struct Visitor<GuestT, HostT, HostKeyT, UntilT> {
    /// `string`
    pub guest: GuestT,
    /// `string`
    pub host: HostT,
    /// `string`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host_key: Option<HostKeyT>,
    /// `number`
    pub until: UntilT,
}

/// A person, by their name, their first key, and when they joined.
#[derive(Debug, serde::Serialize)]
pub struct Named<PersonT, PersonKeyT, JoinedT> {
    /// `string`
    pub person: PersonT,
    /// `string`
    pub person_key: PersonKeyT,
    /// `Joined`
    pub joined: JoinedT,
}

/// A group's people, a row for each key.
#[derive(Debug, serde::Serialize)]
pub struct People<NamespaceT, PeopleT> {
    /// `string`
    pub namespace: NamespaceT,
    /// `Array<PeopleRow>`
    pub people: PeopleT,
}

/// A removal, a leave or an ask to remove, by whom and of whom, each by name, key and when they joined, and when, in seconds.
#[derive(Debug, serde::Serialize)]
pub struct Removal<SaidT, ByT, ByKeyT, ByJoinedT, OfT, OfKeyT, OfJoinedT, AtT> {
    /// `string`
    pub said: SaidT,
    /// `string`
    pub by: ByT,
    /// `string`
    pub by_key: ByKeyT,
    /// `Joined`
    pub by_joined: ByJoinedT,
    /// `string`
    pub of: OfT,
    /// `string`
    pub of_key: OfKeyT,
    /// `Joined`
    pub of_joined: OfJoinedT,
    /// `number`
    pub at: AtT,
}

/// What a group's people lend, the computers that did not say, by how, the group's shelf, and the apps whose files changed, `null` when that cannot be read.
#[derive(Debug, serde::Serialize)]
pub struct Lends<LentT, UnansweredT, UnheardT, RefusedT, OlderT, ShelfT, ChangedT> {
    /// `Array<Lent>`
    pub lent: LentT,
    /// `Array<Named>`
    pub unanswered: UnansweredT,
    /// `Array<Named>`
    pub unheard: UnheardT,
    /// `Array<Named>`
    pub refused: RefusedT,
    /// `Array<Named>`
    pub older: OlderT,
    /// `Array<Shelved>`
    pub shelf: ShelfT,
    /// `Array<Change> | null`
    pub changed: ChangedT,
}

/// A lend, whose computer lends it, its name and kind, and what it declares. `group` is the group's id, for an app the group carries.
#[derive(Debug, serde::Serialize)]
pub struct Lend<
    KeyT,
    RelayT,
    NameT,
    KindT,
    PersonT,
    GroupT,
    AsksT,
    ReadsT,
    ReadingT,
    VersionT,
    LimitT,
    UsingT,
    AnsweringT,
    UnreadyT,
    CheckT,
    TitleT,
    AboutT,
    BroughtT,
    SourceT,
    SinceT,
    ForProgramsT,
    RawT,
    MineT,
    PartOfT,
    UsualT,
> {
    /// `string`
    pub key: KeyT,
    /// `string | null`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relay: Option<RelayT>,
    /// `string`
    pub name: NameT,
    /// `string`
    pub kind: KindT,
    /// `string`
    pub person: PersonT,
    /// `string | null`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<GroupT>,
    /// `string`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asks: Option<AsksT>,
    /// `Array<string>`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reads: Option<ReadsT>,
    /// `Array<ReadLend>`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reading: Option<ReadingT>,
    /// `number | null`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<VersionT>,
    /// `number`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<LimitT>,
    /// `number`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub using: Option<UsingT>,
    /// `boolean`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answering: Option<AnsweringT>,
    /// `number`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unready: Option<UnreadyT>,
    /// `string | null`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub check: Option<CheckT>,
    /// `string | null`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<TitleT>,
    /// `string | null`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub about: Option<AboutT>,
    /// `{ by_key: string, at: number } | null`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brought: Option<BroughtT>,
    /// `{ since: number, files: string } | null`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<SourceT>,
    /// `number`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since: Option<SinceT>,
    /// `boolean`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub for_programs: Option<ForProgramsT>,
    /// `"udp" | "tcp" | null`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw: Option<RawT>,
    /// `{ back: { at: number } | "done" | null, held: Held }`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mine: Option<MineT>,
    /// `string`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part_of: Option<PartOfT>,
    /// `number`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usual: Option<UsualT>,
}

/// A lend its open names, `sends`, the rows it may send to, ticked apart, `sending` when the last yes named it.
#[derive(Debug, serde::Serialize)]
pub struct ReadLend<LabelT, PersonT, NameT, KindT, TickedT, NewT, SendsT, SendingT> {
    /// `string`
    pub label: LabelT,
    /// `string`
    pub person: PersonT,
    /// `string`
    pub name: NameT,
    /// `string`
    pub kind: KindT,
    /// `boolean`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ticked: Option<TickedT>,
    /// `boolean`
    pub new: NewT,
    /// `Array<string>`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sends: Option<SendsT>,
    /// `boolean`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sending: Option<SendingT>,
}

/// An app on the group's shelf, by its kind, and its own page's line, null where its page says none.
#[derive(Debug, serde::Serialize)]
pub struct Shelved<NameT, WordsT> {
    /// `string`
    pub name: NameT,
    /// `string | null`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub words: Option<WordsT>,
}

/// An app whose files changed in a group, who changed them, by name and first key, and when, in seconds.
#[derive(Debug, serde::Serialize)]
pub struct Change<GroupT, AppT, ByT, ByKeyT, AtT> {
    /// `string`
    pub group: GroupT,
    /// `string`
    pub app: AppT,
    /// `string`
    pub by: ByT,
    /// `string`
    pub by_key: ByKeyT,
    /// `number`
    pub at: AtT,
}

/// An entry in a group's record, as an app reads it: who signed it and when, in its signer's own order, and what it says.
#[derive(Debug, serde::Serialize)]
pub struct Entry<IdT, ActorT, PersonT, PersonKeyT, SeqT, TsUnixT, CorrectsT, VoidedT, PayloadT, OnBehalfOfT> {
    /// `string`
    pub id: IdT,
    /// `string`
    pub actor: ActorT,
    /// `string`
    pub person: PersonT,
    /// `string`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub person_key: Option<PersonKeyT>,
    /// `number`
    pub seq: SeqT,
    /// `number`
    pub ts_unix: TsUnixT,
    /// `string`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub corrects: Option<CorrectsT>,
    /// `boolean`
    pub voided: VoidedT,
    /// `Record<string, unknown>`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<PayloadT>,
    /// `string`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on_behalf_of: Option<OnBehalfOfT>,
}

/// One person's time in the group, by name and first key, each end in seconds or `null`.
#[derive(Debug, serde::Serialize)]
pub struct Span<PersonT, JoinedT, LeftT, PersonKeyT> {
    /// `string`
    pub person: PersonT,
    /// `number | null`
    pub joined: JoinedT,
    /// `number | null`
    pub left: LeftT,
    /// `string`
    pub person_key: PersonKeyT,
}

/// A folder app's own entries, each `kind` without the app's name, and who reads them: the person asking, the group, its people's names and their times in it, and the group's page and the app's link there, each a string, `null` where none, or `{unread}` with why.
#[derive(Debug, serde::Serialize)]
pub struct Acts<YouT, YouKeyT, GroupT, PageT, LinkT, PeopleT, SpansT, OpsT> {
    /// `string`
    pub you: YouT,
    /// `string`
    pub you_key: YouKeyT,
    /// `string`
    pub group: GroupT,
    /// `unknown`
    pub page: PageT,
    /// `unknown`
    pub link: LinkT,
    /// `Array<string>`
    pub people: PeopleT,
    /// `Array<Span> | null`
    pub spans: SpansT,
    /// `Array<Entry>`
    pub ops: OpsT,
}

/// An entry just written, as its line was signed, `op` whole.
#[derive(Debug, serde::Serialize)]
pub struct Written<IdT, SeqT, ActorT, TsUnixT, NamespaceT, OpT> {
    /// `string`
    pub id: IdT,
    /// `number`
    pub seq: SeqT,
    /// `string`
    pub actor: ActorT,
    /// `number`
    pub ts_unix: TsUnixT,
    /// `string`
    pub namespace: NamespaceT,
    /// `Record<string, unknown>`
    pub op: OpT,
}

/// A group's record as this computer holds it: every entry, the group's own with no `payload` and voided ones with `voided: true`; what it lacks, each with its `message`; how many lines it holds, whether it holds them all, and its people.
#[derive(Debug, serde::Serialize)]
pub struct Log<NamespaceT, OpsT, GapsT, HeldT, CompleteT, PeopleT> {
    /// `string`
    pub namespace: NamespaceT,
    /// `Array<Entry>`
    pub ops: OpsT,
    /// `Array<{ message: string }>`
    pub gaps: GapsT,
    /// `number`
    pub held: HeldT,
    /// `boolean`
    pub complete: CompleteT,
    /// `Array<PeopleRow>`
    pub people: PeopleT,
}

/// A read's rows, at most its bounds; `more` when there were more; `syncing` while this computer's copy hasn't caught up with the group's.
#[derive(Debug, serde::Serialize)]
pub struct SqlRead<RowsT, MoreT, SyncingT> {
    /// `Array<Record<string, unknown>>`
    pub rows: RowsT,
    /// `boolean`
    pub more: MoreT,
    /// `true`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub syncing: Option<SyncingT>,
}

/// The rows a write changed.
#[derive(Debug, serde::Serialize)]
pub struct SqlWritten<CountT> {
    /// `number`
    pub count: CountT,
}

/// The lends a page reads that its person said yes to; those new since, with no address; and the lenders whose computers did not answer, by name. `new` is there only when one is.
#[derive(Debug, serde::Serialize)]
pub struct Reads<LendsT, NewT, UnansweredT> {
    /// `Array<Readable>`
    pub lends: LendsT,
    /// `Array<Unread>`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub new: Option<NewT>,
    /// `Array<string>`
    pub unanswered: UnansweredT,
}

/// A lend a page reads that its person hasn't said yes to yet.
#[derive(Debug, serde::Serialize)]
pub struct Unread<KindT, NameT, LenderT> {
    /// `string`
    pub kind: KindT,
    /// `string`
    pub name: NameT,
    /// `string`
    pub lender: LenderT,
}

/// An ask through this computer's door, as it began or ended: never what was asked. `group` is the group's id, absent with `person` `null` where svrngs can't say who asked.
#[derive(Debug, serde::Serialize)]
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
    /// `number`
    pub id: IdT,
    /// `string`
    pub at: AtT,
    /// `"asked-of-you" | "you-asked"`
    pub direction: DirectionT,
    /// `{ name: string, key: string } | null`
    pub person: PersonT,
    /// `string`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<GroupT>,
    /// `string`
    pub lend: LendT,
    /// `"began" | "ended"`
    pub state: StateT,
    /// `"answered" | "refused" | "cut" | "unreached"`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outcome: Option<OutcomeT>,
    /// `number`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<StatusT>,
    /// `Kind`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refusal: Option<RefusalT>,
    /// `"no-path" | "not-admitted" | "asleep" | "late" | "failed"`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<WhyT>,
    /// `number`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#in: Option<InT>,
    /// `number`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub out: Option<OutT>,
    /// `number`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ms: Option<MsT>,
    /// `"direct" | "relayed" | "unknown"`
    pub path: PathT,
}

/// A lend's code, whose it is, the files, and how many wait for its lender's yes.
#[derive(Debug, serde::Serialize)]
pub struct Source<PersonT, NameT, ReadAtT, FilesT, WaitingT> {
    /// `string`
    pub person: PersonT,
    /// `string`
    pub name: NameT,
    /// `number`
    pub read_at: ReadAtT,
    /// `Array<SourceFile>`
    pub files: FilesT,
    /// `number`
    pub waiting: WaitingT,
}

/// A file of a lend's code, shown, with the route it is read at, or not, and why.
#[derive(Debug, serde::Serialize)]
pub struct SourceFile<PathT, BytesT, ChangedT, ShownT, WhyT, ReadT> {
    /// `string`
    pub path: PathT,
    /// `number`
    pub bytes: BytesT,
    /// `number`
    pub changed: ChangedT,
    /// `boolean`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shown: Option<ShownT>,
    /// `"binary" | "too-big" | "link" | "other-name"`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<WhyT>,
    /// `string`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read: Option<ReadT>,
}

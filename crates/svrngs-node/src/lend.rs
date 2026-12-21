// SPDX-License-Identifier: AGPL-3.0-or-later
//! A lend (DESIGN §3): a localhost service lent to every group this computer holds, a declaration file the door rereads
//! on each request.

use std::num::{NonZeroU16, NonZeroU32, NonZeroU64};
use std::path::{Path, PathBuf};

use eudoxia_community::lend as rules;
use serde::{Deserialize, Serialize};
use svrngs_core::pass::Label;

use crate::declared::present;
use crate::events::{Change, Event, Svrngs};
use crate::origin::OWN_PASS_FOR;

pub use eudoxia_community::binding::Approved;
pub use mine::{keep_mine, limit, mine, mine_path, pauses, Back, Held, Limited, Mine, Using};

mod mine;
#[cfg(any(test, feature = "test-support"))]
mod tests_support;
#[cfg(any(test, feature = "test-support"))]
pub use tests_support::declare;

/// A lend's name, its file and `/lend/<name>/` segment: ASCII letters, digits, `-`, `_`, 1..=64 bytes (upstream
/// `valid_app_name`); refused, not repaired.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct LendName(String);

/// Which program a lend is, for apps reading the list (DESIGN §3): an opaque name svrngs carries, never reads, and owns
/// nothing by. On the wire: `kind`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Program(String);

/// Which app: its folder under `apps/` and its part of the record, `<name>/…`.
///
/// ```
/// use svrngs_node::lend::AppName;
/// let money = AppName::parse("Money").unwrap();
/// assert_eq!(money.act(br#"{"op":{"kind":"note"}}"#).unwrap()["payload"]["kind"], "Money/note");
/// ```
///
/// A [`Program`] never writes a part:
///
/// ```compile_fail
/// use svrngs_node::lend::{AppName, Program};
/// let lent = Program::parse("Money").unwrap();
/// AppName::act(&lent, br#"{"op":{"kind":"note"}}"#);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct AppName(String);

/// Text held whole once `$fits` says it fits, parsed once, each refused by its own name; names become file names and
/// wire tokens alike.
macro_rules! header_named {
    ($($name:ident: $fits:path, $refused:ident, $not:literal);+) => {$(
        impl $name {
            pub fn parse(raw: &str) -> Result<Self, LendError> {
                if $fits(raw) {
                    Ok(Self(raw.to_string()))
                } else {
                    tracing::debug!(target: "lend", raw, $not);
                    Err(LendError::$refused(raw.to_string()))
                }
            }
        }
        impl TryFrom<String> for $name {
            type Error = LendError;
            fn try_from(raw: String) -> Result<Self, LendError> {
                Self::parse(&raw)
            }
        }
        svrngs_core::text_newtype!($name);
    )+};
}
header_named!(
    LendName: crate::declared::valid_header_name, NotAName, "lend: not a lend's name";
    Program: crate::declared::valid_header_name, NotAProgram, "lend: not a program's name";
    AppName: crate::declared::valid_header_name, NotAProgram, "lend: not an app's name";
    SendRow: SendRow::fits, NotASend, "lend: not a sends: row";
    DropHeader: DropHeader::fits, NotADrop, "lend: not a drops: header";
    Signer: Signer::fits, NotAKey, "lend: not a key"
);

impl AppName {
    /// The act this app's page asks for, `body` under `<name>/`
    /// ([`svrngs_core::grant::app_act`]): the one way a word reaches a part.
    pub fn act(&self, body: &[u8]) -> Option<serde_json::Value> {
        svrngs_core::grant::app_act(self.as_str(), body)
    }
}

/// A path the door refuses for one lend, and every path under it at a
/// segment boundary. Kept as the lender wrote it, compared as
/// [`Self::covers`] says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefusedPath(String);
svrngs_core::text_newtype!(RefusedPath);

impl RefusedPath {
    pub fn parse(raw: &str) -> Result<Self, LendError> {
        if raw.starts_with('/') && !raw.chars().any(char::is_control) {
            Ok(Self(raw.to_string()))
        } else {
            Err(LendError::NotAPath(raw.to_string()))
        }
    }

    /// Whether `path` is this path or under it (`/admin` covers `/admin/x`, not `/administer`): decoded, case-blind,
    /// slashes merged, so no spelling dodges.
    pub fn covers(&self, path: &str) -> bool {
        let prefix = comparable(&self.0);
        let path = comparable(path);
        path == prefix
            || (path.starts_with(&prefix)
                && (prefix.ends_with('/') || path.as_bytes().get(prefix.len()) == Some(&b'/')))
    }
}

/// A path as [`RefusedPath::covers`] compares it: percent-decoded, lowercase,
/// each run of slashes one.
fn comparable(path: &str) -> String {
    let bytes = path.as_bytes();
    let hex = |b: u8| char::from(b).to_digit(16);
    let escaped = |i: usize| -> Option<u8> {
        let (h, l) = (hex(*bytes.get(i + 1)?)?, hex(*bytes.get(i + 2)?)?);
        u8::try_from(h * 16 + l).ok()
    };
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let (byte, read) = match (bytes[i], escaped(i)) {
            (b'%', Some(b)) => (b, 3),
            (b, _) => (b, 1),
        };
        decoded.push(byte);
        i += read;
    }
    let lower = String::from_utf8_lossy(&decoded).to_ascii_lowercase();
    let mut out: Vec<char> = lower.chars().collect();
    out.dedup_by(|a, b| *a == '/' && *b == '/');
    out.into_iter().collect()
}

/// A `sends:` row (CONTRACTS.md §2, §7): one writing method, one exact path with no encodings, compared byte for byte;
/// a decoder would widen the allow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct SendRow(String);

impl SendRow {
    /// Whether `raw` is a sends: row: a write's method, then a path of
    /// unreserved segments.
    fn fits(raw: &str) -> bool {
        let (method, path) = raw.split_once(' ').unwrap_or_default();
        let segment = |s: &str| !matches!(s, "" | "." | "..") && s.bytes().all(unreserved);
        let at = path
            .strip_prefix('/')
            .is_some_and(|p| p.split('/').all(segment));
        let fits = at && ["POST", "PUT", "PATCH", "DELETE"].contains(&method);
        tracing::debug!(target: "lend", raw, fits, "lend: a sends: row, read or refused");
        fits
    }

    /// Whether a request of `method` at `path`, its spelling as it came and
    /// before any query, is this row, byte for byte.
    pub fn is(&self, method: &str, path: &str) -> bool {
        self.0.split_once(' ') == Some((method, path))
    }

    /// Its path, as a person is told where an app sends.
    pub fn path(&self) -> &str {
        self.0.split_once(' ').map_or("", |(_, path)| path)
    }
}

/// A header a lend's `drops:` row strips from every request (CONTRACTS §2); lower case, never one svrngs sets or relies
/// on (`share::key_header_fits`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct DropHeader(String);

impl DropHeader {
    fn fits(raw: &str) -> bool {
        let lower = !raw.bytes().any(|b| b.is_ascii_uppercase());
        let fits = lower && crate::share::key_header_fits(raw);
        tracing::debug!(target: "lend", raw, fits, "lend: a drops: header, read or refused");
        fits
    }
}

/// An amount of one measure each person may use of a lend, until its lender resets it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Allowance {
    pub measure: Measure,
    pub per_person: NonZeroU64,
    pub reset: Reset,
    /// How many times its lender has reset it: each a new balance for everyone, the old one kept as it was.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub period: u32,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// What is counted: the body bytes of the answers the door sends a person, or a unit the lend's service counts itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Measure {
    HttpBodyOut,
    /// Declared by its lender at share ([`Declares`]); the door tells the service each allowance and it holds them.
    Service(Program),
}

/// What a lend's service counts and reads, declared at share: the page offers terms on these; the door tells them it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Declares {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub measures: Vec<Program>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub readings: Vec<Reading>,
    /// How each reading reads to its lender, as its service declared it ([`SaysItself`]); none from `--readings`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shown: Vec<Shown>,
}

/// A declared reading in its service's words: the unit typed, and how many of its own make one ([`Measure::unit`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shown {
    pub reading: Reading,
    pub says: Says,
    pub unit: Says,
    pub per: NonZeroU64,
}

/// A service's words for its lender: 1 to 64 characters, none a control.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct Says(String);

impl TryFrom<String> for Says {
    type Error = &'static str;
    fn try_from(words: String) -> Result<Self, Self::Error> {
        let fits =
            (1..=64).contains(&words.chars().count()) && !words.chars().any(char::is_control);
        fits.then_some(Says(words))
            .ok_or("a service's words: 1 to 64 characters, none a control")
    }
}

/// What a service says of itself for its lender's review (described.rs `says_itself`): counts, readings, commands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaysItself {
    pub v: Version,
    #[serde(default)]
    pub counts: Vec<Program>,
    #[serde(default)]
    pub readings: Vec<Shown>,
    #[serde(default, deserialize_with = "governed_there")]
    pub governed: Option<Governed>,
}

impl SaysItself {
    /// Onto `terms`: what it counts and reads, and its commands; its lender's own terms kept.
    pub fn onto(self, terms: &mut Terms) {
        let readings = self.readings.iter().map(|s| s.reading.clone()).collect();
        terms.declares = Declares {
            measures: self.counts,
            readings,
            shown: self.readings,
        };
        terms.governed = self.governed;
    }
}

impl Declares {
    fn is_empty(&self) -> bool {
        self.measures.is_empty() && self.readings.is_empty()
    }
}

/// A reading a service takes for itself, by its own name: letters, digits, `.`, `-` and `_`, at most 64.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct Reading(String);

impl TryFrom<String> for Reading {
    type Error = &'static str;
    fn try_from(name: String) -> Result<Self, Self::Error> {
        let ok = |c: char| c.is_ascii_alphanumeric() || ".-_".contains(c);
        let fits = (1..=64).contains(&name.len()) && name.chars().all(ok);
        fits.then_some(Reading(name))
            .ok_or("a reading's name: letters, digits, ., - and _, at most 64")
    }
}

/// The exact commands and reads a lend's door lets through, nothing else; in its Head, so an old svrngs refuses the lend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Governed {
    pub v: Version,
    pub resource: Program,
    pub commands: Vec<Command>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reads: Vec<RefusedPath>,
    /// The groups whose adopted approval each command needs as well as its lender's (door/governed/house.rs).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<Program>,
}

/// A `governed` that is there, read whole: absent is none, but `null` is refused, never read as ungoverned.
fn governed_there<'de, D: serde::Deserializer<'de>>(read: D) -> Result<Option<Governed>, D::Error> {
    Governed::deserialize(read).map(Some)
}

/// The one version of [`Governed`] this svrngs reads: any other, null or absent is refused, never read as none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct Version;

impl TryFrom<u8> for Version {
    type Error = &'static str;
    fn try_from(v: u8) -> Result<Self, Self::Error> {
        (v == 1)
            .then_some(Version)
            .ok_or("governed version 1 is the one this svrngs reads")
    }
}

impl From<Version> for u8 {
    fn from(_: Version) -> u8 {
        1
    }
}

/// One command: `POST /ops/v1/<verb>` with `{}` or its one integer key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Command {
    pub verb: Program,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<Input>,
}

/// A command's one integer input: its name, unit, range, step, and whether a lower value may be suggested.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub name: Program,
    pub unit: Program,
    pub min: i64,
    pub max: i64,
    pub step: NonZeroU64,
    pub may_lower: bool,
}

/// A lender's condition on a reading its service takes: a start goes ahead only while it holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Condition {
    pub reading: Reading,
    pub bound: Bound,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bound {
    AtLeast(u64),
    MoreThan(u64),
}

impl Measure {
    /// How a person reads an amount of it: the unit a lender types, and how many it counts (decimal, as the demos state).
    pub fn unit(&self) -> (String, u64) {
        match self {
            Measure::HttpBodyOut => ("GB".into(), 1_000_000_000),
            Measure::Service(unit) => (unit.to_string(), 1),
        }
    }

    /// An amount as its lender types it on the command line, "10GB" or "500tokens": a number, then that unit.
    pub fn typed(amount: &str) -> Option<(Measure, NonZeroU64)> {
        let (number, unit) = amount.split_at(amount.find(|c: char| c.is_alphabetic())?);
        let measure = match unit {
            "GB" => Measure::HttpBodyOut,
            unit => Measure::Service(Program::parse(unit).ok()?),
        };
        let counted = number.parse::<f64>().ok()? * measure.unit().1 as f64;
        NonZeroU64::new(counted as u64).map(|n| (measure, n))
    }
}

/// When a balance starts again: only when its lender says so, never at an edit or a restart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reset {
    Explicit,
}

/// The upload a lend's lender says it may use, bits a second: declared, never measured (DESIGN §3), so the share told
/// each request says it is declared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Upload(NonZeroU64);

impl Upload {
    /// `mbit` megabits a second, as a speed test states an upload.
    pub fn from_mbit(mbit: NonZeroU32) -> Self {
        Self(NonZeroU64::from(mbit).saturating_mul(NonZeroU64::new(1_000_000).expect("not 0")))
    }

    pub fn bps(self) -> u64 {
        self.0.get()
    }
}

impl std::fmt::Display for Upload {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.bps() % 1_000_000 {
            0 => write!(f, "{} Mbit/s", self.bps() / 1_000_000),
            _ => write!(f, "{} bit/s", self.bps()),
        }
    }
}

/// Where a lend's answers come from (COMMUNITY_APPS §3): a program here, going with its lender, or an app folder the
/// group carries, staying with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// The service's port on 127.0.0.1.
    Port(NonZeroU16),
    /// `apps/<name>/` in a synced folder of the group with that id, served by each computer holding it from its store:
    /// lent to that group alone.
    Carried(AppName, String),
    /// A port on 127.0.0.1 carried as raw bytes (`svrngs share <port> --udp` or `--tcp`): the door's
    /// [`crate::alpn::Alpn::Port`], never its HTTP.
    Raw(Raw, NonZeroU16),
    /// A device that runs iroh, a page reached over QUIC by its proven key, never through the port: that is the pipe the
    /// node holds for it, for local use.
    Device(NonZeroU16, crate::device::Device),
}

/// How a raw lend's bytes travel, as its declaration says: `"raw": "udp"` or `"raw": "tcp"`; Keeper's, one type with a
/// card's door.
pub use svrngs_keeper::card::Transport as Raw;

/// Which groups a lend is lent to (LENDING_SCOPE): chosen stable group IDs, or a legacy declaration naming none. Closed
/// (AGENTS 9): none isn't a choice.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(from = "Option<Vec<String>>", into = "Option<Vec<String>>")]
pub enum Audience {
    /// A declaration from before selection, or never stamped: reaches no group until the person chooses. Never all
    /// groups (ARCH 6): old broad ones pause.
    #[default]
    Legacy,
    /// The groups the lender chose, by stable ID. Empty with no key in [`Terms::keys`] is paused; a carried app's own
    /// group is never stored here.
    Selected(Vec<String>),
}

impl From<Option<Vec<String>>> for Audience {
    fn from(ids: Option<Vec<String>>) -> Self {
        ids.map_or(Audience::Legacy, Audience::Selected)
    }
}

impl From<Audience> for Option<Vec<String>> {
    fn from(audience: Audience) -> Self {
        audience.ids().map(<[String]>::to_vec)
    }
}

impl Audience {
    /// This audience as Eudoxia's `lend::reaches` reads it: only a selected ID reaches, never the legacy declaration.
    pub fn reaches(&self, group: &str) -> bool {
        let chosen = match self {
            Audience::Legacy => rules::Audience::Legacy,
            Audience::Selected(ids) => rules::Audience::Selected(ids),
        };
        rules::reaches(chosen, group)
    }

    /// The IDs as the wire and the page read them: `None` for legacy (needs
    /// selection), the list — possibly empty, paused — for a selection.
    pub fn ids(&self) -> Option<&[String]> {
        match self {
            Audience::Legacy => None,
            Audience::Selected(ids) => Some(ids),
        }
    }
}

/// A key as a pass names its signer: 64 lowercase hex, parsed on read, so entries match by exact text and another
/// spelling is refused, not unmatched.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Signer(String);

impl Signer {
    fn fits(raw: &str) -> bool {
        raw.len() == 64 && raw.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    }
}

/// A key trusted to open a lend (DESIGN §3): passes it signed, ending within `longest` s; `since`, set by [`trust`],
/// makes a re-added key a new entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub key: Signer,
    /// Its lender's own words for whose key it is.
    pub name: String,
    pub longest: NonZeroU32,
    since: u64,
    /// How many computers holding its passes may have an answer open at once (B4): none unless its lender set it, and
    /// then absent from the file, as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_once: Option<NonZeroU16>,
}

impl Key {
    pub fn since(&self) -> u64 {
        self.since
    }
}

/// A lend as its declaration says, or as its group's folder carries it:
/// where it is answered from, what it is, and the terms it is lent on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lend {
    pub name: LendName,
    pub source: Source,
    pub kind: Program,
    pub terms: Terms,
}

/// A lend's terms as its lender declared them; an unknown field is refused, never ignored (ARCH 6). An absent limit
/// means everyone; absent upload, none.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Terms {
    /// The groups its lender chose, by stable ID (LENDING_SCOPE); absent is legacy, paused, never all (ARCH 6). Always
    /// written, so old binaries refuse it.
    #[serde(default, rename = "groups")]
    pub audience: Audience,
    /// The keys its lender trusts: none written when empty, so the file matches older builds, which refuse one holding
    /// a key. Added only by [`trust`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<Key>,
    /// How many people may use it at once (DESIGN §3, "Too many at once"): none when its lender names no number, then
    /// all its selected groups (bash-limit).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<NonZeroU16>,
    /// Each read as [`RefusedPath::parse`] reads it ([`read`]).
    #[serde(default)]
    pub refused: Vec<RefusedPath>,
    /// None when its lender declares none: then no request through the
    /// door is told a share, rather than one of a figure nobody stated.
    #[serde(
        default,
        rename = "upload_bps",
        skip_serializing_if = "Option::is_none"
    )]
    pub upload: Option<Upload>,
    /// What each person may use of it, across devices, edits and restarts, until its lender resets it. Older svrngs refuses.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowances: Vec<Allowance>,
    /// What its service counts and reads, as its lender declared at share. Older svrngs refuses.
    #[serde(default, skip_serializing_if = "Declares::is_empty")]
    pub declares: Declares,
    /// Its lender's conditions on those readings, told its service with each request. Older svrngs refuses.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<Condition>,
    /// When it ends, a Unix second: from then nobody opens it, by any way in (door/mine.rs `ended`); none, until its
    /// lender stops it. Older svrngs refuses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends: Option<i64>,
    /// The lend kinds its pages read (u5-2, `share --reads`): a phone's page passes its opener to the group's lends of
    /// each, as that person (DESIGN §3).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reads: Vec<Program>,
    /// Its sign-in with svrngs, when on (SIGN_IN_WITH_SVRNGS §5): the client id and secret its lender copies into the
    /// app; the provider's one source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_in_with_svrngs: Option<SignInWithSvrngs>,
    /// What an app receives of it, in its lender's words (`share --ask`): a lend that asks lets an app in only on its
    /// person's yes. svrngs never reads them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asks: Option<String>,
    /// Its `sends:` rows, its lender's yes (CONTRACTS §2): where a carried app may send to it; none for a carried app's
    /// own. Older svrngs refuses the file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sends: Vec<SendRow>,
    /// Its `drops:` headers from its groups' terms, copied as lent; the shipped table's are read per request. Older
    /// svrngs refuses a file holding one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drops: Vec<DropHeader>,
    /// What its lender approved on its port (SHARE_BINDING §5.1), the door's only target. None for a carried app, or an
    /// old lend till svrngs adopts it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approved: Option<Approved>,
    /// The unit its lender approved, renewed through its restarts (KEEP_SHARING_ON_RESTART §2); none when no unit of
    /// theirs runs it. Old svrngs refuses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep: Option<crate::job::Keep>,
    /// The program its approval follows through restarts (door/bound.rs `adopted`); none where it couldn't be told. An
    /// svrngs from before refuses it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows: Option<Follows>,
    /// When first lent, Unix seconds, for a group's page ("Lent on 3 Oct"): kept through changes, so an older lend says
    /// none, not today. Old svrngs refuses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<i64>,
    /// Its lender's choice that it is for programs, not a tab: what it can do, never its kind, so its cell leads with
    /// Play. Older svrngs refuses it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub for_programs: bool,
    /// The lender's display text. The original name still decides the origin, account, permissions and bundle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<svrngs_core::Name>,
    /// `share --tells-origin`: its service is told the browser's origin, as one signing in with svrngs is, for an app's
    /// own callback.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tells_origin: bool,
    /// Its service's links, read at its person's yes and dated ([`crate::described::keep`]): pointers, never a
    /// description. Older svrngs refuses.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::described::lenient"
    )]
    pub links: Option<crate::described::Links>,
    /// Since when its code is shown, by its lender's yes ([`crate::source::disk::keep`]); the list is kept beside. Older
    /// svrngs refuses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<crate::source::Code>,
    /// The main lend whose set it goes with (GIVE §6.1): [`read`] takes its [`SHARED`] terms from there. Older svrngs
    /// refuses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part_of: Option<LendName>,
    /// Its program's own port, kept only where it differs from the port lent ([`Lend::usual`]): a friend's set keeps
    /// the spacing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usual: Option<NonZeroU16>,
    /// A disk snapshot for renewal, absent in a draft or during a concurrent edit.
    #[serde(skip)]
    pub revision: Option<u64>,
    /// Its exact commands, read from and written to its Head ([`Governed`]), never its terms.
    #[serde(skip)]
    pub governed: Option<Governed>,
}

/// Beside [`Terms`], first in file: its port, `raw` absent for a page's, `device` for a device's; its program, never defaulted.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Head {
    port: NonZeroU16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    raw: Option<Raw>,
    kind: Program,
    /// Its exact commands ([`Governed`]); an svrngs from before refuses the lend.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "governed_there"
    )]
    governed: Option<Governed>,
    /// Older svrngs reads it as an unknown term and refuses the lend, lending the rest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    device: Option<crate::device::Device>,
}

/// A set's terms, as its main's file names them: a companion's file holds none, so a set cannot drift (GIVE §6.1 #2).
const SHARED: [&str; 7] = [
    "ends",
    "groups",
    "limit",
    "upload_bps",
    "for_programs",
    "links",
    "source",
];

/// What V1.12.0-V1.12.2 kept of a lend's program: never read, so such a lend is held until approved (SHARE_BINDING
/// §5.5), and kept as it was on rewrite.
const BEFORE: [&str; 3] = ["owner", "sandbox", "command"];

/// A declaration as written: its [`Head`], its [`Terms`], then the keys kept from before approvals ([`BEFORE`]), each
/// key where it always was.
#[derive(Serialize)]
struct Declared<'a> {
    #[serde(flatten)]
    head: Head,
    #[serde(flatten)]
    terms: &'a Terms,
    #[serde(flatten)]
    before: serde_json::Map<String, serde_json::Value>,
}

impl Lend {
    /// What is counted here ([`Lend::counts`]) in its unit, the readings declared, and the terms set: the page's controls.
    pub fn measured(&self) -> serde_json::Value {
        let unit = |m: &Measure| serde_json::json!({ "measure": m, "unit": m.unit().0, "per": m.unit().1 });
        let can: Vec<_> = self.counts().iter().map(unit).collect();
        let shown = |r: &Reading| {
            let s = self.terms.declares.shown.iter().find(|s| s.reading == *r);
            let (says, unit, per) = s.map_or((r.0.as_str(), "", 1), |s| {
                (s.says.0.as_str(), s.unit.0.as_str(), s.per.get())
            });
            serde_json::json!({ "reading": r, "says": says, "unit": unit, "per": per })
        };
        let readings: Vec<_> = self.terms.declares.readings.iter().map(shown).collect();
        let set = &self.terms.allowances;
        serde_json::json!({ "can": can, "set": set, "readings": readings, "conditions": self.terms.conditions })
    }

    /// What can be counted of each person here: answer bytes on an HTTP port, and what its service declares it counts.
    pub fn counts(&self) -> Vec<Measure> {
        let door = matches!(self.source, Source::Port(_)).then_some(Measure::HttpBodyOut);
        let service = self
            .terms
            .declares
            .measures
            .iter()
            .cloned()
            .map(Measure::Service);
        door.into_iter().chain(service).collect()
    }

    /// Its lender's amounts and conditions, kept only where it counts each amount and takes each reading: else
    /// nothing is changed.
    pub fn bound(&mut self, each: Vec<(Measure, NonZeroU64)>, conditions: Vec<Condition>) -> bool {
        let counted = self.counts();
        let unread = |c: &Condition| !self.terms.declares.readings.contains(&c.reading);
        if each.iter().any(|(m, _)| !counted.contains(m)) || conditions.iter().any(unread) {
            return false;
        }
        let (reset, period) = (Reset::Explicit, 0);
        let each = each.into_iter().map(|(measure, per_person)| Allowance {
            measure,
            per_person,
            reset,
            period,
        });
        self.terms.allowances = each.collect();
        self.terms.conditions = conditions;
        true
    }

    /// This lend's label on `lender`'s computer: a carried app's is its group's one, whoever carries it; a declared
    /// lend's, its lender's. The one decider.
    pub fn label(&self, lender: &[u8; 32]) -> Label {
        let carried = match &self.source {
            Source::Carried(app, group) => Some((app.as_str(), group.as_str())),
            Source::Port(_) | Source::Raw(..) | Source::Device(..) => None,
        };
        Label::lent(lender, self.name.as_str(), carried)
    }

    /// Whether `group` may reach this lend: a carried app only its own
    /// group, a declared lend only a group its lender chose (LENDING_SCOPE).
    pub fn reaches(&self, group: &str) -> bool {
        match &self.source {
            Source::Carried(_, own) => rules::reaches(rules::Audience::Carried(own), group),
            Source::Port(_) | Source::Raw(..) | Source::Device(..) => {
                self.terms.audience.reaches(group)
            }
        }
    }

    /// The app `kind` carried in `group`, its label unique per group (COMMUNITY_APPS §7); `None` for a folder name
    /// that's no kind, traced as left out (#167).
    pub fn carried(kind: &str, group: &str) -> Option<Self> {
        let name = svrngs_core::pass::carried_name(kind, group);
        let (Ok(name), Ok(app)) = (LendName::parse(&name), AppName::parse(kind)) else {
            tracing::debug!(target: "folder", kind, group, "carried: left out, a folder under apps/ whose name no app can have");
            return None;
        };
        Some(Self {
            name,
            // Listed under its own name: what a reader of it names.
            kind: Program(app.0.clone()),
            source: Source::Carried(app, group.into()),
            // A carried app's reach is its own group, by `Source::Carried`; this audience is never consulted. Its reads
            // come from its files as each person runs it.
            terms: Terms {
                audience: Audience::Selected(Vec::new()),
                ..Terms::default()
            },
        })
    }

    /// Its port on this computer; none for a carried app.
    pub fn port(&self) -> Option<NonZeroU16> {
        self.program_port()
            .or_else(|| self.device().map(|(pipe, _)| pipe))
    }

    /// The port whose program the door judges ([`crate::door::bound`]): none for a carried app or a device, whose key is
    /// its check.
    pub fn program_port(&self) -> Option<NonZeroU16> {
        match self.source {
            Source::Port(port) | Source::Raw(_, port) => Some(port),
            Source::Carried(..) | Source::Device(..) => None,
        }
    }

    /// Its pipe's port and the device, for a device lend.
    pub fn device(&self) -> Option<(NonZeroU16, &crate::device::Device)> {
        match &self.source {
            Source::Device(port, device) => Some((*port, device)),
            Source::Carried(..) | Source::Port(_) | Source::Raw(..) => None,
        }
    }

    /// How its port's bytes travel: a UDP share's as datagrams, any other's
    /// on TCP.
    pub fn raw(&self) -> Raw {
        match self.source {
            Source::Raw(raw, _) => raw,
            Source::Carried(..) | Source::Device(..) | Source::Port(_) => Raw::Tcp,
        }
    }

    /// The name its set is counted and held by (GIVE §6.1 #3): its main's for a companion, else its own.
    pub fn counted_as(&self) -> &LendName {
        self.terms.part_of.as_ref().unwrap_or(&self.name)
    }

    /// Its program's own port, which a friend's computer spaces a set by; a carried app has none.
    pub fn usual(&self) -> Option<NonZeroU16> {
        self.terms.usual.or(self.port())
    }

    /// The refused path covering `path`, if one does.
    pub fn refusing(&self, path: &str) -> Option<&RefusedPath> {
        self.terms.refused.iter().find(|r| r.covers(path))
    }
}

/// The characters a sign-in client's id and secret may use (SIGN_IN_WITH_SVRNGS §5a): RFC 3986 unreserved only, as
/// clients encode Basic differently.
pub fn client_alphabet(raw: &str) -> bool {
    !raw.is_empty() && raw.bytes().all(unreserved)
}

/// RFC 3986's unreserved bytes: what a sign-in client and a `sends:` row's
/// path segment are each made of.
fn unreserved(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"-._~".contains(&b)
}

/// A lend's OpenID Connect client as declared (SIGN_IN_WITH_SVRNGS §5): id and secret for the app's form; no secret is
/// a public client. Unknowns refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignInWithSvrngs {
    pub client_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_secret: Option<String>,
}

impl SignInWithSvrngs {
    /// The client, when its id and secret use only [`client_alphabet`]: a declaration hand-edited to another spelling
    /// is refused, never repaired.
    pub fn checked(self) -> Result<Self, LendError> {
        let ok = client_alphabet(&self.client_id)
            && self.client_secret.as_deref().is_none_or(client_alphabet);
        if ok {
            Ok(self)
        } else {
            tracing::debug!(target: "lend", "lend: refused — a sign-in client is not made from letters, digits, - . _ and ~");
            Err(LendError::NotAClient)
        }
    }
}

/// An allowance as the person given it is told: `left` of `limit`, `per` of them to a `unit` ([`Measure::unit`]); no
/// `left` where the service counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Given {
    pub unit: String,
    pub per: u64,
    pub limit: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<u64>,
}

/// A lend as its lender's computer answers a member asking what it lends: its public part and users now (DESIGN §3).
/// Parsed by the asker, never trusted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offered {
    pub name: LendName,
    pub kind: Program,
    /// None when its lender names no number: everyone at once. On the wire
    /// `null` then, and required on read, as `upload_bps` is.
    #[serde(deserialize_with = "Option::deserialize")]
    pub limit: Option<NonZeroU16>,
    /// The people the door counts on it now (`door::limit`): a request in
    /// flight, or one within its window.
    pub using: u32,
    /// The upload its lender declares (u5-1), wire `upload_bps`, `null` for none; required on read: an answer omitting
    /// it is no answer, never read as none.
    #[serde(rename = "upload_bps", deserialize_with = "Option::deserialize")]
    pub upload: Option<Upload>,
    /// The kinds of lend it reads (u5-2).
    pub reads: Vec<Program>,
    /// Its lender's words for what an app receives, when it asks (sup-2):
    /// absent when it asks nobody.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asks: Option<String>,
    /// The group that carries it, when its group's folder does: lent to that group alone, one copy shown whichever
    /// computer answers. Absent for a port's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// Its groups by stable ID (LENDING_SCOPE): `null` legacy, needing selection; `[]` paused; absent reads as `null`,
    /// listed to nobody, never all groups.
    #[serde(default, deserialize_with = "Option::deserialize")]
    pub groups: Option<Vec<String>>,
    /// How its bytes travel when it is a port's own, not a page's (give-play): what the home page offers Play for.
    /// Absent for a page and older svrngs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw: Option<Raw>,
    /// Its `sends:` rows, so a person's computer shows where an app would send before they say yes. Absent for none;
    /// older svrngs passes over it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sends: Vec<SendRow>,
    /// When it was first lent ([`Terms::since`]), absent where its lender's
    /// declaration says none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<i64>,
    /// Its lender's choice that it is for programs ([`Terms::for_programs`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub for_programs: bool,
    /// The lender's display text. The original name still decides the origin, account, permissions and bundle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<svrngs_core::Name>,
    /// Whether its service took a connection as it was listed: `false` means its program isn't running, told before
    /// opening, not by a 502. Absent if unread.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answering: Option<bool>,
    /// Since when its page has answered a person's `GET /` with 503 (door.rs `unready`). Absent until one does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unready: Option<i64>,
    /// Why nobody can open it (SHARE_BINDING §5.2, §5.5), in its lender's own list; absent when nothing holds it.
    /// Members get [`Offered::closed`] instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held: Option<Hold>,
    /// Why nobody can open it and when first judged so, in every list; absent if not held. Not `held`, which older
    /// svrngs (V1.14.0) fails a whole list on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed: Option<Closed>,
    /// The svrngs release its lender runs, as `svrngs version` says; never `version`, which [`crate::node::Lending`]
    /// flattens beside its protocol `version`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
    /// What answers on its port now, for approval (SHARE_BINDING §5.4): in its lender's own list only; absent where
    /// unread or unreadable, so `[]` is nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers: Option<Vec<Answer>>,
    /// Why what answers on its port couldn't be read, a closed set ([`crate::uid::Unread`]), never said as nothing;
    /// written only by its lender's computer.
    #[serde(default, skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub unread: Option<crate::uid::Unread>,
    /// An opaque name for what `answers` shows, sent back on approval so later changes are refused, not approved
    /// unseen; given only where approval is taken.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    /// Its lender's words for each key it trusts, so its row says who can open it: in its lender's own list only, never
    /// a member's; absent for none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trusts: Vec<String>,
    /// What its door can count of each person, in the unit its lender types, and the allowances set: its lender's list only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measured: Option<serde_json::Value>,
    /// What its asker has left of each allowance, in the answer to them alone; absent for none. Older svrngs passes over it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub given: Vec<Given>,
    /// When it ends ([`Terms::ends`]), and whether its door reads that as past now. Older svrngs passes over both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends: Option<i64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ended: bool,
    /// Its lender using it themselves ([`Using`]), absent when they aren't:
    /// what a page says of it, decided by the node, never by the page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mine: Option<Using>,
    /// What "I'm using it" would do now ([`Held::of`]), so its row says so
    /// before it is pressed: in its lender's own list alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holds: Option<Held>,
    /// Its service's links as its lender's svrngs read them at its yes, and when; absent where none was read, or from
    /// older svrngs, which passes over it.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::described::lenient"
    )]
    pub links: Option<crate::described::Links>,
    /// Since when its code is shown ([`Terms::source`]); absent where it isn't, or from older svrngs, which passes over
    /// it.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::source::lenient"
    )]
    pub source: Option<crate::source::Code>,
    /// Its main's name when it goes with one (GIVE §6.1): a friend's row draws it under its main. Older svrngs passes
    /// over it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part_of: Option<LendName>,
    /// Its program's own port, on every lend in a set ([`Lend::usual`]), so a friend's Connect keeps the spacing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usual: Option<NonZeroU16>,
}

/// Why nobody can open a lend, and when its lender's door first judged it
/// so ([`Offered::closed`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Closed {
    pub held: Hold,
    /// When its lender's door first judged it held ([`crate::events`]): judged only when listed or asked, so maybe
    /// later, never earlier. `null` if none kept.
    pub first_judged: Option<i64>,
}

/// Why nobody can open a lend (SHARE_BINDING §5.2, §5.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Hold {
    /// Something its lender didn't approve answers on its port.
    Another,
    /// What answers on its port can't be read.
    Unjudged,
    /// Its lender approved nothing on its port yet.
    Unapproved,
    /// The unit its lender kept it to restarted with its files changed.
    Changed,
}

/// What holds a lend's port, read to show its lender, never compared (SHARE_BINDING §5.1, I5): a process of svrngs's
/// account, or another account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Answer {
    Program {
        pid: u32,
        /// Its start, as `--pid <pid>@<start>` takes it.
        start: u64,
        /// Its executable's file name.
        program: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        folder: Option<String>,
    },
    Account {
        account: String,
    },
    /// A unit of this account's user manager ([`crate::job`]).
    Job {
        unit: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        description: Option<String>,
    },
}

/// Who answers on a lend's port, as an approval follows it: one executable, account and command line, or another
/// account and its service. Never shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
pub enum Follows {
    Program {
        account: u32,
        path: PathBuf,
        command: String,
    },
    Account {
        account: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unit: Option<String>,
    },
    Nothing,
}

impl std::fmt::Display for Answer {
    /// "python3 in ~/dev/garden", "a program of the account _resolve", or
    /// "the service svrngs-keeper-coder.service (coder, kept by svrngs-keeper)".
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Answer::Program {
                program,
                folder: Some(folder),
                ..
            } => write!(f, "{program} in {folder}"),
            Answer::Program { program, .. } => f.write_str(program),
            Answer::Account { account } => write!(f, "a program of the account {account}"),
            Answer::Job { unit, description } => {
                let about = description
                    .as_ref()
                    .map_or(String::new(), |d| format!(" ({d})"));
                write!(f, "the service {unit}{about}")
            }
        }
    }
}

impl Offered {
    /// This lend's label as `lender` lists it at `version`; a carried app's below 6 is its copy's own
    /// (`version::carried_once`); `None` for a bad key.
    pub(crate) fn label(&self, lender: &str, version: u32) -> Option<Label> {
        let key: [u8; 32] = hex::decode(lender).ok()?.try_into().ok()?;
        let once = crate::version::carried_once(Some(version));
        let group = self.group.as_deref().filter(|_| once);
        let carried = group.map(|g| (self.kind.as_str(), g));
        Some(Label::lent(&key, self.name.as_str(), carried))
    }

    /// Whether this lend is listed to an asker whose groups `stands` admits (LENDING_SCOPE): legacy and paused never
    /// are; `groups` pared to those shared.
    pub(crate) fn listed(&mut self, stands: impl Fn(&str) -> bool) -> bool {
        if let Some(ids) = &mut self.groups {
            ids.retain(|id| stands(id));
        }
        match &self.group {
            Some(own) => stands(own),
            None => self.groups.as_ref().is_some_and(|ids| !ids.is_empty()),
        }
    }
}

/// Why a lend could not be read.
#[derive(Debug, thiserror::Error)]
pub enum LendError {
    #[error("{0} was lent until {1}, which is past")]
    Ended(LendName, i64),
    #[error(
        "{0} declares exact commands on a raw port or a device, whose bytes the door never reads"
    )]
    Governed(LendName),
    #[error("{0:?} is not a lend's name (letters, digits, - and _ only)")]
    NotAName(String),
    #[error("{0:?} is not a program's name (letters, digits, - and _ only)")]
    NotAProgram(String),
    #[error("{0:?} is not a path: a refused path starts with / and holds no control character")]
    NotAPath(String),
    #[error("{0:?} is not a send: POST, PUT, PATCH or DELETE, a space, then a path such as /v1/embeddings, of letters, digits, . _ ~ and - between its slashes")]
    NotASend(String),
    #[error("{0:?} is not a header to drop: one header's name in lower case, such as x-conversation-id, and none svrngs sets or relies on (x-svrngs-…, host, cookie, content-length, connection and the like)")]
    NotADrop(String),
    #[error("{0:?} is not a key: a key is 64 characters of 0-9 and a-f, as svrngs prints one")]
    NotAKey(String),
    #[error("{path} cannot be read: {source}")]
    Unreadable {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{path} is not a lend's declaration: {source}")]
    Malformed {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error("{0} is carried in its group's folder, never declared")]
    Carried(LendName),
    #[error("a sign-in client's id and secret are made of letters, digits, - . _ and ~ only")]
    NotAClient,
    #[error("a lend declares its own password or a sign-in with svrngs, never both")]
    TwoSecrets,
    #[error("{path} cannot be written: {source}")]
    Unwritable {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{path} is held by another change: {source}")]
    Busy {
        path: PathBuf,
        source: std::io::Error,
    },
    /// Not withdrawn, as the room could not be told to turn it off first
    /// ([`crate::room::withdraw`]): why.
    #[error("{0} is still lent: this computer could not close it to its WiFi first ({1})")]
    Unclosed(LendName, String),
    #[error("{0} changed since you reviewed it")]
    RevisionChanged(LendName),
    #[error("That time has already passed. Pick a later one.")]
    Passed,
    #[error("This pauses sharing while you use it, and you didn’t say to pause it.")]
    Pauses,
    #[error("{0} is not a readable share revision: {1}")]
    BadRevision(PathBuf, String),
    #[error("{0} can't be read, so what your last lend of it kept back is unknown: {1}. Delete it, then lend it again.")]
    LastUnread(PathBuf, String),
}

/// Where a computer keeps its lends' declarations.
pub fn lends_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("lends")
}

/// Where this computer keeps the paths its last page lend of `kind` kept back: written with each declaration, left
/// when one is withdrawn.
pub fn last_path(data_dir: &Path, kind: &Program) -> PathBuf {
    data_dir.join("last").join(format!("{kind}.json"))
}

/// The paths this person's last lend of `kind` kept back ([`last_path`], the one home), none for no lend of it yet.
pub fn last_kept(data_dir: &Path, kind: &Program) -> Result<Vec<RefusedPath>, LendError> {
    let path = last_path(data_dir, kind);
    let read = crate::declared::read_json::<Vec<String>>(&path);
    let read = read.map_err(|why| LendError::LastUnread(path.clone(), why))?;
    let kept: Vec<RefusedPath> = (read.unwrap_or_default().iter())
        .map(|p| RefusedPath::parse(p))
        .collect::<Result<_, _>>()?;
    tracing::debug!(target: "lend", %kind, kept = kept.len(), "lend: the paths the last lend of the program kept back, read");
    Ok(kept)
}

/// Where the lend `name`'s door keeps each person's choices
/// ([`crate::door::choices`]), beside its declaration.
pub fn choices_path(data_dir: &Path, name: &LendName) -> PathBuf {
    data_dir.join("choices").join(format!("{name}.json"))
}

/// Where the lend `name` keeps its secret: [`crate::declared`]'s store, one
/// directory per lend, apart from the declaration.
pub fn secret_dir(data_dir: &Path, name: &LendName) -> PathBuf {
    data_dir.join("secrets").join("lends").join(name.as_str())
}

/// Where lend `name` keeps the account other apps read it as, sent only on their GET or HEAD; inside its secret, so
/// unsharing ends it.
pub fn readers_dir(data_dir: &Path, name: &LendName) -> PathBuf {
    secret_dir(data_dir, name).join("readers")
}

/// The header a lend's password is sent in: the one HTTP gives a
/// credential (RFC 9110 §11.6.2).
pub const SECRET_HEADER: &str = "authorization";

/// Keep `(header, value)` as what apps reading the lend `name` are let in
/// with ([`readers_dir`]), held as every change to the lend is.
pub fn keep_readers(data_dir: &Path, name: &LendName, pair: (&str, &str)) -> Result<(), LendError> {
    keep(data_dir, name, readers_dir(data_dir, name), pair)
}

/// Keep `(header, value)` in `path`, under the lend's lock: readers', or a secret header the door adds in place of one
/// so named; an empty value stops it.
pub(crate) fn keep(
    data_dir: &Path,
    name: &LendName,
    path: PathBuf,
    (header, value): (&str, &str),
) -> Result<(), LendError> {
    let _held = lock_lend(data_dir, name, true)?;
    let slot = lock_path(data_dir, name, "rev");
    advance(&slot, revision_at(&slot)?)?;
    crate::declared::write_declared_in(&path, header, value)
        .map_err(|source| LendError::Unwritable { path, source })
}

/// The lend `name` as declared, or `None`; with its revision where the door may approve it afresh or record what it
/// follows (door/bound.rs `written`).
pub fn read(data_dir: &Path, name: &LendName) -> Result<Option<Lend>, LendError> {
    let seen = stored(data_dir, name, None)?;
    let renews = |t: &Terms| t.keep.is_some() || t.follows != Some(Follows::Nothing);
    let seen = match seen {
        Some(l) if renews(&l.terms) => {
            // Revision read without the lock, so the door's per-datagram reads never block a person's change;
            // door/bound.rs `written` checks it under the lock.
            let rev = revision_at(&lock_path(data_dir, name, "rev"))?;
            stored(data_dir, name, Some(rev))?
        }
        seen => seen,
    };
    Ok(seen.map(|lend| through(data_dir, lend)))
}

/// A companion with its main's [`SHARED`] terms now; with no main to read, or a chain, it reaches nobody and stays
/// listed to its lender.
pub(crate) fn through(data_dir: &Path, mut lend: Lend) -> Lend {
    let Some(main) = lend.terms.part_of.clone() else {
        return lend;
    };
    let read = stored(data_dir, &main, None).inspect_err(|e| tracing::debug!(target: "lend", lend = %lend.name, %main, error = %e, "lend: its main can't be read"));
    let shared = read.ok().flatten().filter(|m| m.terms.part_of.is_none());
    tracing::debug!(target: "lend", lend = %lend.name, %main, found = shared.is_some(), "lend: a companion's groups, limit, upload, links and code read through its main; none there, it reaches nobody");
    let nobody = Terms {
        audience: Audience::Selected(Vec::new()),
        ..Terms::default()
    };
    let shared = shared.map_or(nobody, |m| m.terms);
    let t = &mut lend.terms;
    (t.audience, t.limit, t.upload) = (shared.audience, shared.limit, shared.upload);
    (t.for_programs, t.links, t.source) = (shared.for_programs, shared.links, shared.source);
    lend
}

/// The lend whose file holds `name`'s [`SHARED`] terms: its main for a companion, else itself; a change to them goes
/// there (GIVE §6.1 #2).
pub fn deciding(data_dir: &Path, name: &LendName) -> Result<LendName, LendError> {
    let main = stored(data_dir, name, None)?.and_then(|l| l.terms.part_of);
    tracing::debug!(target: "lend", lend = %name, ?main, "lend: where a change to its groups, limit or hold is written");
    Ok(main.unwrap_or_else(|| name.clone()))
}

/// `name` joined to `main`'s set, or out of its own with a copy of its main's terms, so nobody gains or loses it then
/// (GIVE §6.1 #7).
pub fn regroup(dir: &Path, name: &LendName, main: Option<LendName>) -> Result<bool, LendError> {
    mutate(dir, name, |lend| {
        tracing::debug!(target: "lend", lend = %name, was = ?lend.terms.part_of, now = ?main, "lend: the set it goes with changed; leaving, its main's terms copied");
        if main.is_none() {
            *lend = through(dir, lend.clone());
        }
        lend.terms.part_of = main;
    })
}

/// The lends going with `main` (GIVE §6.1), by name; none for a lend alone or a companion.
pub fn companions(data_dir: &Path, main: &LendName) -> Result<Vec<LendName>, LendError> {
    let going = all(data_dir)?.into_iter().flatten();
    let going = going.filter(|l| l.terms.part_of.as_ref() == Some(main));
    Ok(going.map(|l| l.name).collect())
}

fn stored(
    data_dir: &Path,
    name: &LendName,
    revision: Option<u64>,
) -> Result<Option<Lend>, LendError> {
    let path = lends_dir(data_dir).join(format!("{name}.json"));
    let read = present(std::fs::read_to_string(&path)).map_err(unreadable(&path))?;
    let Some(text) = read else {
        tracing::debug!(target: "lend", lend = %name, "lend: none declared by that name");
        return Ok(None);
    };
    let parsed = parse(&text).map_err(|source| LendError::Malformed { path, source });
    let (head, mut terms, _) = parsed?;
    for refused in &terms.refused {
        RefusedPath::parse(refused.as_str())?;
    }
    let client = terms.sign_in_with_svrngs.map(SignInWithSvrngs::checked);
    terms.sign_in_with_svrngs = client.transpose()?;
    terms.revision = revision;
    terms.governed = head.governed;
    // Exact commands are HTTP's: a raw port or a device carries bytes the door never reads, so it can't hold them.
    if terms.governed.is_some() && (head.raw.is_some() || head.device.is_some()) {
        return Err(LendError::Governed(name.clone()));
    }
    Ok(Some(Lend {
        name: name.clone(),
        source: match (head.raw, head.device) {
            (_, Some(device)) => Source::Device(head.port, device),
            (Some(raw), None) => Source::Raw(raw, head.port),
            (None, None) => Source::Port(head.port),
        },
        kind: head.kind,
        terms,
    }))
}

/// A declaration's text as its [`Head`], its [`Terms`], and the keys it
/// kept from before approvals ([`BEFORE`]), each refused as its type says.
fn parse(
    text: &str,
) -> Result<(Head, Terms, serde_json::Map<String, serde_json::Value>), serde_json::Error> {
    let mut file: serde_json::Map<String, serde_json::Value> = serde_json::from_str(text)?;
    let mut take = |keys: &[&str]| {
        let taken = keys
            .iter()
            .filter_map(|k| Some((k.to_string(), file.remove(*k)?)));
        serde_json::Map::from_iter(taken)
    };
    let head = take(&["port", "raw", "kind", "governed", "device"]);
    let before = take(&BEFORE);
    let head: Head = serde_json::from_value(head.into())?;
    if head.raw.is_some() && head.device.is_some() {
        return Err(serde::de::Error::custom(
            "a device is lent as a page, never with `raw`",
        ));
    }
    Ok((head, serde_json::from_value(file.into())?, before))
}

/// Lends each legacy declaration to `groups` held now, under its lock: a snapshot, never later groups (LENDING_SCOPE);
/// none to name leaves `null`.
pub fn stamp(data_dir: &Path, groups: &[String]) {
    let listed = all(data_dir).inspect_err(|e| tracing::warn!(target: "lend", error = %e, "lend: refused — the declarations cannot be listed, so none is stamped; each stays as it is, lent to no group"));
    for read in listed.into_iter().flatten() {
        let Ok(lend) = read.inspect_err(|e| tracing::warn!(target: "lend", error = %e, "lend: refused — a declaration cannot be read, so it is not stamped; read refuses it too, so nothing is lent from it")) else {
            continue;
        };
        // A companion's groups are its main's, stamped there.
        if lend.terms.audience != Audience::Legacy || lend.terms.part_of.is_some() {
            continue;
        }
        let name = lend.name;
        let lent = mutate(data_dir, &name, |lend| {
            tracing::info!(target: "lend", lend = %name, groups = groups.len(), "lend: a declaration from before groups goes to the groups this computer stands in now; in none, it needs selection");
            if lend.terms.audience == Audience::Legacy && !groups.is_empty() {
                lend.terms.audience = Audience::Selected(groups.to_vec());
            }
        });
        if let Err(e) = lent {
            tracing::warn!(target: "lend", lend = %name, error = %e, "lend: refused — a legacy declaration cannot be stamped, so it stays legacy, lent to no group");
        }
    }
}

/// Every lend this computer declares, by name: a file under `lends/` not named as a lend is passed over at debug, an
/// unreadable entry at warn.
pub fn all(data_dir: &Path) -> Result<Vec<Result<Lend, LendError>>, LendError> {
    let dir = lends_dir(data_dir);
    let entries = present(std::fs::read_dir(&dir)).map_err(unreadable(&dir))?;
    let mut names: Vec<LendName> = Vec::new();
    let listed = entries.into_iter().flatten().filter_map(|e| {
        e.inspect_err(|e| tracing::warn!(target: "lend", dir = %dir.display(), error = %e, "lend: a declaration cannot be listed, so it is passed over")).ok()
    });
    for entry in listed {
        let file = entry.file_name().to_string_lossy().into_owned();
        match file.strip_suffix(".json").map(LendName::parse) {
            Some(Ok(name)) => names.push(name),
            _ => tracing::debug!(target: "lend", file, "lend: not a declaration, passed over"),
        }
    }
    names.sort();
    Ok(names
        .iter()
        .filter_map(|name| read(data_dir, name).transpose())
        .collect())
}

type Header<'a> = (&'a str, &'a str);

fn replace_secret(dir: &Path, lend: &Lend, secret: Option<Header<'_>>) -> Result<(), LendError> {
    if secret.is_some() && lend.terms.sign_in_with_svrngs.is_some() {
        tracing::debug!(target: "lend", lend = %lend.name,
            "lend: refused — a lend declares its own password or a sign-in with svrngs, never both");
        return Err(LendError::TwoSecrets);
    }
    let secrets = secret_dir(dir, &lend.name);
    if secrets.exists() {
        std::fs::remove_dir_all(&secrets).map_err(unwritable(&secrets))?;
    }
    if let Some((header, value)) = secret {
        crate::declared::write_declared_in(&secrets, header, value)
            .map_err(unwritable(&secrets))?;
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub enum Credentials<'a> {
    Keep,
    Replace(Option<Header<'a>>),
}

/// Change lend `name` in place, read-modify-write under one per-lend lock so no change is lost (LENDING_SCOPE). `false`
/// if none by that name; busy errs.
#[track_caller]
pub fn mutate(
    data_dir: &Path,
    name: &LendName,
    edit: impl FnOnce(&mut Lend),
) -> Result<bool, LendError> {
    changed(data_dir, name, None, Credentials::Keep, |had, _| {
        had.map(|mut lend| {
            edit(&mut lend);
            lend
        })
    })
    .map(|rev| rev.is_some())
}

/// Publish the whole declaration at the reviewed revision, credentials and choices aside; a limit pausing the lender's
/// use needs `pauses` (LENDER_HOLD).
#[track_caller]
pub(crate) fn publish(
    dir: &Path,
    lend: Lend,
    if_rev: u64,
    (secret, pauses): (Credentials<'_>, bool),
) -> Result<u64, LendError> {
    let mut lend = lend;
    changed(dir, &lend.name.clone(), Some(if_rev), secret, |had, _| {
        let had_limit = had.as_ref().map(|h| h.terms.limit);
        let turns = |l| mine::turns(dir, &lend.name, l, lend.terms.limit);
        if had_limit.and_then(turns).is_some() && !pauses {
            return None;
        }
        // A key, and a yes to show its code, are given and taken away by their own asks, never by a declaration
        // published again.
        let had = had.map(|had| had.terms);
        lend.terms.display = had.as_ref().and_then(|had| had.display.clone());
        lend.terms.source = had.as_ref().and_then(|had| had.source.clone());
        lend.terms.keys = had.map(|had| had.keys).unwrap_or_default();
        Some(lend)
    })?
    .ok_or(LendError::Pauses)
}

/// What [`trust`] found, judged inside the change adding the key, so concurrent adds never list a key twice or two keys
/// by one name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trusting {
    Added,
    /// This computer lends nothing by that name.
    Unlent,
    /// The lend lists that key, or a key by those words, already.
    Listed,
    /// Not a page's port: a request a key lets in is carried as a page's.
    NotAPage,
}

/// Add `key` to lend `name`'s trusted keys, in `words`, for passes ending within [`OWN_PASS_FOR`], stamped with this
/// revision. Only `Added` writes.
#[track_caller]
pub fn trust(
    data_dir: &Path,
    name: &LendName,
    key: Signer,
    words: String,
) -> Result<Trusting, LendError> {
    trust_for(data_dir, name, key, words, OWN_PASS_FOR)
}

/// [`trust`], for passes ending within `longest`.
#[track_caller]
pub fn trust_for(
    data_dir: &Path,
    name: &LendName,
    key: Signer,
    words: String,
    longest: NonZeroU32,
) -> Result<Trusting, LendError> {
    let mut found = Trusting::Unlent;
    changed(data_dir, name, None, Credentials::Keep, |had, taking| {
        let mut lend = had?;
        let listed = (lend.terms.keys.iter()).any(|k| k.key == key || k.name == words);
        found = match (&lend.source, listed) {
            (Source::Port(_), false) => Trusting::Added,
            (Source::Port(_), true) => Trusting::Listed,
            _ => Trusting::NotAPage,
        };
        tracing::debug!(target: "lend", lend = %name, %key, longest, since = taking, ?found, "lend: a key it trusts added, or why not");
        let key = Key {
            key,
            name: words,
            longest,
            since: taking,
            at_once: None,
        };
        (found == Trusting::Added).then(|| lend.terms.keys.push(key))?;
        Some(lend)
    })?;
    Ok(found)
}

/// The one change of a lend's declaration, at revision `if_rev` when asked, its secret kept or replaced;
/// `#[track_caller]` throughout keeps the asker.
#[track_caller]
fn changed(
    dir: &Path,
    name: &LendName,
    if_rev: Option<u64>,
    secret: Credentials<'_>,
    edit: impl FnOnce(Option<Lend>, u64) -> Option<Lend>,
) -> Result<Option<u64>, LendError> {
    let _held = lock_lend(dir, name, true)?;
    let slot = lock_path(dir, name, "rev");
    let rev = revision_at(&slot)?;
    if if_rev.is_some_and(|expected| expected != rev) {
        tracing::debug!(target: "lend", %name, ?if_rev, rev, "lend: publication refused at a stale revision");
        return Err(LendError::RevisionChanged(name.clone()));
    }
    let had = stored(dir, name, Some(rev))?;
    let since = (had.as_ref()).map_or_else(crate::door::unix_now, |l| l.terms.since);
    mine::forget_if(dir, name, had.is_none())?;
    // The revision this change takes, which `advance` writes below; at the
    // counter's end `advance` refuses, so nothing is written with it.
    let Some(mut lend) = edit(had, rev.saturating_add(1)) else {
        return Ok(None);
    };
    tracing::debug!(target: "lend", %name, ?since, "lend: when it was first lent, kept, or now for a new one");
    lend.terms.since = since;
    let rev = advance(&slot, rev)?;
    if let Credentials::Replace(secret) = secret {
        replace_secret(dir, &lend, secret)?;
    }
    write(dir, &lend)?;
    Ok(Some(rev))
}

/// The current revision of this name, even when it was withdrawn. Observe
/// this before reading other preview facts; a subsequent edit invalidates it.
pub fn revision(dir: &Path, name: &LendName) -> Result<u64, LendError> {
    let Some(_held) = lock_lend(dir, name, false)? else {
        return Ok(0);
    };
    revision_at(&lock_path(dir, name, "rev"))
}

fn lock_path(dir: &Path, name: &LendName, ext: &str) -> PathBuf {
    dir.join("locks").join(format!("{name}.{ext}"))
}

fn revision_at(path: &Path) -> Result<u64, LendError> {
    crate::declared::read_json(path)
        .map(|rev| rev.unwrap_or(0))
        .map_err(|why| LendError::BadRevision(path.into(), why))
}

// Invalidate previews before touching access. If the subsequent write fails,
// the revision is spent, but the declaration is still the old one or absent.
fn advance(path: &Path, rev: u64) -> Result<u64, LendError> {
    let next = rev
        .checked_add(1)
        .ok_or_else(|| LendError::BadRevision(path.into(), "counter exhausted".into()))?;
    crate::declared::write_secret(path, next.to_string().as_bytes())
        .map_err(|(path, source)| LendError::Unwritable { path, source })?;
    // A withdrawal must not outlast its new counter after a power loss.
    #[cfg(unix)]
    for dir in path.ancestors().skip(1).take(2) {
        std::fs::File::open(dir)
            .and_then(|f| f.sync_all())
            .map_err(unwritable(dir))?;
    }
    tracing::debug!(target: "lend", file = %path.display(), rev = next, "lend: revision advanced");
    Ok(next)
}

/// Holds `name`'s lend lock through a read-modify-write until [`Locked`] drops (LENDING_SCOPE): held is a visible busy,
/// never a lost update.
fn lock_lend(data_dir: &Path, name: &LendName, writing: bool) -> Result<Option<Locked>, LendError> {
    let path = lock_path(data_dir, name, "lock");
    let file = if writing {
        let dir = path.parent().expect("lock has a folder");
        std::fs::create_dir_all(dir).map_err(unwritable(dir))?;
        std::fs::File::create(&path).map_err(unwritable(&path))?
    } else {
        let Some(file) = present(std::fs::File::open(&path)).map_err(unreadable(&path))? else {
            return Ok(None);
        };
        file
    };
    match if writing {
        file.try_lock()
    } else {
        file.try_lock_shared()
    } {
        Ok(()) => Ok(Some(Locked(file))),
        Err(source) => {
            let source = match source {
                std::fs::TryLockError::WouldBlock => {
                    std::io::Error::new(std::io::ErrorKind::WouldBlock, "held")
                }
                std::fs::TryLockError::Error(e) => e,
            };
            tracing::debug!(target: "lend", lend = %name, lock = %path.display(), error = %source,
                "lend: refused — another change holds its lock");
            Err(LendError::Busy { path, source })
        }
    }
}

/// A lend's lock, unlocked before its file closes: a program started meanwhile shares the open file, so a close alone
/// held the lock (lend/tests.rs).
struct Locked(std::fs::File);

impl Drop for Locked {
    fn drop(&mut self) {
        let unlocked = self.0.unlock();
        tracing::debug!(target: "lend", ?unlocked, "lend: its lock let go");
    }
}

/// Set lend `name`'s groups, keeping its secret, sign-in client and choices (LENDING_SCOPE); serialized like every
/// change. `false` if none by that name.
#[track_caller]
pub fn set_audience(
    data_dir: &Path,
    name: &LendName,
    groups: Vec<String>,
) -> Result<bool, LendError> {
    let name = &deciding(data_dir, name)?;
    mutate(data_dir, name, |lend| {
        tracing::debug!(target: "lend", lend = %name, was = ?lend.terms.audience, now = groups.len(),
            "lend: the groups it is lent to changed");
        lend.terms.audience = Audience::Selected(groups);
    })
}

/// `lend`'s declaration, via a file renamed into place, kept with its asker's place (`#[track_caller]`) and its
/// approval's fate ([`crate::events`]).
#[track_caller]
fn write(data_dir: &Path, lend: &Lend) -> Result<(), LendError> {
    let code = std::panic::Location::caller().to_string();
    let (port, raw, device) = match &lend.source {
        Source::Port(port) => (*port, None, None),
        Source::Raw(raw, port) => (*port, Some(*raw), None),
        Source::Device(port, device) => (*port, None, Some(device.clone())),
        Source::Carried(..) => return Err(LendError::Carried(lend.name.clone())),
    };
    let dir = lends_dir(data_dir);
    std::fs::create_dir_all(&dir).map_err(unwritable(&dir))?;
    let path = dir.join(format!("{}.json", lend.name));
    let had = std::fs::read_to_string(&path).ok();
    let (had, before) = had
        .and_then(|had| parse(&had).ok())
        .map(|(_, had, before)| (had.approved, before))
        .unzip();
    let head = Head {
        port,
        raw,
        kind: lend.kind.clone(),
        governed: lend.terms.governed.clone(),
        device,
    };
    let mut terms = lend.terms.clone();
    terms.usual = terms.usual.filter(|u| Some(*u) != lend.port());
    let file = Declared {
        head,
        terms: &terms,
        before: before.unwrap_or_default(),
    };
    // A lend alone is written from the struct, its keys in the order they always were.
    let text = match &terms.part_of {
        None => serde_json::to_string_pretty(&file),
        Some(main) => {
            tracing::debug!(target: "lend", lend = %lend.name, %main, "lend: a companion written without the terms its main decides");
            let mut kept = serde_json::to_value(&file).expect("a declaration always serializes");
            let fields = kept.as_object_mut().expect("a declaration is an object");
            SHARED.iter().for_each(|k| drop(fields.remove(*k)));
            serde_json::to_string_pretty(&kept)
        }
    };
    let text = text.expect("a declaration always serializes");
    // A declaration holding the client secret is written as this node writes secrets: 0600 and whole
    // (SIGN_IN_WITH_SVRNGS §5); else the usual whole write.
    let write = if lend.terms.sign_in_with_svrngs.is_some() {
        crate::declared::write_secret(&path, text.as_bytes())
    } else {
        crate::declared::write_whole(&path, text.as_bytes())
    };
    write.map_err(|(path, source)| LendError::Unwritable { path, source })?;
    if raw.is_none() {
        let last = last_path(data_dir, &lend.kind);
        let paths = serde_json::to_vec(&lend.terms.refused).expect("paths always serialize");
        let dir = last.parent().expect("a file in last/");
        std::fs::create_dir_all(dir).map_err(unwritable(dir))?;
        let kept = crate::declared::write_whole(&last, &paths);
        kept.map_err(|(path, source)| LendError::Unwritable { path, source })?;
        tracing::debug!(target: "lend", kind = %lend.kind, kept = lend.terms.refused.len(), "lend: the paths its lender's last lend of the program keeps back");
    }
    let approved = Change::of(had.flatten().as_ref(), lend.terms.approved.as_ref());
    let lend = lend.name.clone();
    tracing::debug!(target: "lend", %lend, code, ?approved, "lend: written, kept with the code that asked for it");
    let svrngs = Svrngs::here();
    let written = Event::LendWritten {
        lend,
        code,
        svrngs,
        approved,
    };
    crate::events::keep(data_dir, &written);
    Ok(())
}

/// Take back lend `name`, its yes to show code and anything proposed too, under its lock so no stale change revives it.
/// `false` if none.
pub fn withdraw(data_dir: &Path, name: &LendName) -> Result<bool, LendError> {
    let _held = lock_lend(data_dir, name, true)?;
    let slot = lock_path(data_dir, name, "rev");
    advance(&slot, revision_at(&slot)?)?;
    let path = lends_dir(data_dir).join(format!("{name}.json"));
    let declared = removed(std::fs::remove_file(&path), &path)?;
    let choices = choices_path(data_dir, name);
    removed(std::fs::remove_file(&choices), &choices)?;
    let secrets = secret_dir(data_dir, name);
    removed(std::fs::remove_dir_all(&secrets), &secrets)?;
    let code = crate::source::disk::yes_path(data_dir, name);
    removed(std::fs::remove_file(&code), &code)?;
    crate::source::disk::unpropose(data_dir, name)?;
    mine::forget_if(data_dir, name, true)?;
    tracing::debug!(target: "lend", lend = %name, declared, "lend: withdrawn, and kept as taken back where a declaration was there to take");
    if declared {
        let (lend, svrngs) = (name.clone(), Svrngs::here());
        crate::events::keep(data_dir, &Event::LendWithdrawn { lend, svrngs });
    }
    Ok(declared)
}

/// Whether `path` was there for `removed`, its removal, to take: none
/// there is no error, any other is [`unwritable`].
fn removed(removed: std::io::Result<()>, path: &Path) -> Result<bool, LendError> {
    present(removed)
        .map(|had| had.is_some())
        .map_err(unwritable(path))
}

/// A change's refusal where `path` could not be written or removed.
fn unwritable(path: &Path) -> impl FnOnce(std::io::Error) -> LendError {
    let path = path.to_path_buf();
    move |source| LendError::Unwritable { path, source }
}

/// A read's refusal where `path` is there and could not be read.
fn unreadable(path: &Path) -> impl FnOnce(std::io::Error) -> LendError {
    let path = path.to_path_buf();
    move |source| LendError::Unreadable { path, source }
}

// Its tests, and `tests::fields`, which any test of this crate may use.
#[cfg(test)]
pub(crate) mod tests;

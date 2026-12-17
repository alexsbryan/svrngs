// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai sovereign/crates/sovereign-cli-mesh/src/mesh_media/offer.rs@e1a43bcd2
//! What a lend is decided from (DESIGN §3, "Lent apps"): the port probe, the well-known [`PROGRAMS`] table, and
//! [`lend_of`]'s decision.

use std::num::NonZeroU16;
use std::path::Path;
use std::time::Duration;

use axum::http::request::Builder;
use hyper::client::conn::http1::SendRequest;

/// What a service answered an ask, its status and body; none when it didn't.
type Answered = Option<(u16, Vec<u8>)>;

/// HTTP/1 on one connection, each request sent on it in turn ([`sent`]).
pub(crate) type On = SendRequest<String>;

use crate::door::bound::{Bound, Unsent};
use crate::job::Keep;
use crate::lend::{
    self, Answer, Approved, Audience, DropHeader, Follows, Lend, LendError, LendName, Program, Raw,
    RefusedPath, SendRow, Source, Upload,
};
use crate::uid::{Answering, Unread};
use eudoxia_community::binding::{self, Chosen, Held, Refused, Took};

/// Terms per program, one `src/programs/<word>.txt` each, read in file-name order; a row is `<port> <word>` then a
/// clause. Data, not code (DESIGN §5).
pub const PROGRAMS: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/programs.rs"));

/// How a [`PROGRAMS`] kind signs each person in; either way lent with no password, since one sent on each request makes
/// everyone one person to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Signs<'a> {
    /// It keeps its own accounts: how its lender makes a person one.
    Accounts(&'a str),
    /// It takes the person from the door's `x-svrngs-user`: what its
    /// lender sets in it.
    Header(&'a str),
}

/// What [`PROGRAMS`]'s first column says (REVIEW_FINDINGS #169): a kind at its well-known port, or one known by its
/// lender's word alone (`-`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum At {
    Port(NonZeroU16),
    Named,
}

/// [`PROGRAMS`]'s rows, parsed once (REVIEW_FINDINGS #64, #169): column, kind, rest of line. A row whose port or kind
/// does not parse is none.
pub fn rows() -> impl Iterator<Item = (At, Program, &'static str)> {
    PROGRAMS.iter().flat_map(|&(_, f)| rows_in(f).flatten())
}

/// The rows of a program's file, `text`, as [`rows`] reads [`PROGRAMS`]'s
/// and [`fits`] a group's: each parsed ([`row`]), or the line that is not one.
pub fn rows_in(text: &str) -> impl Iterator<Item = Result<(At, Program, &str), &str>> {
    let lines = text.lines().map(|l| l.split('#').next().unwrap_or(""));
    let lines = lines.map(str::trim).filter(|l| !l.is_empty());
    lines.map(|l| row(l).ok_or(l))
}

/// A row's first column, its kind and the rest, if its port or `-` and its
/// kind parse.
fn row(l: &str) -> Option<(At, Program, &str)> {
    let (port, rest) = l.split_once(char::is_whitespace)?;
    let rest = rest.trim_start();
    let (kind, how) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    let at = match port {
        "-" => At::Named,
        p => At::Port(p.parse().ok()?),
    };
    Some((at, Program::parse(kind).ok()?, how.trim()))
}

/// The clauses a program's file may hold (CONTRACTS §2), the one list: a
/// set closed, so a term svrngs can't enforce can't be written ([`fits`]).
const CLAUSES: [&str; 7] = [
    "keeps", "readers", "carries", "accounts", "header", "sends", "drops",
];

/// A group's own `programs/<word>.txt` that [`fits`], empty for none: kept
/// as long as the terms svrngs ships, by the one `share` that reads it.
pub type Terms = &'static str;

/// The header a readers' key goes in, how, `{}` the key, and the path it
/// is tried at as it is pasted, empty for none ([`key_of`], [`tried`]).
pub type Key<'a> = Option<(&'a str, &'a str, &'a str)>;

/// Whether a group's `programs/<word>.txt` holds as terms for `word` (CONTRACTS §2, §6.2, §6.3), or what does not; for
/// a shipped word it only adds.
pub fn fits(word: &Program, text: &str) -> Result<(), String> {
    let shipped = rows().any(|(_, k, _)| k == *word);
    let mut said = Vec::new();
    for row in rows_in(text) {
        let shape = |l| format!("`{l}` is not a row: write one as `- {word} keeps: /path`");
        let (_, kind, how) = row.map_err(shape)?;
        let (clause, what) = how.split_once(':').unwrap_or((how, ""));
        let what = what.trim();
        let why = match clause {
            _ if kind != *word => "is another program's",
            c if !CLAUSES.contains(&c) => "is no term svrngs holds anyone to: those are keeps:, readers:, sends:, drops:, carries:, accounts: and header:",
            c if shipped && !["keeps", "sends", "drops"].contains(&c) => "changes the terms svrngs ships for it: a group's file may only add keeps: paths, sends: rows and drops: headers",
            _ if what.is_empty() => "says nothing after its colon",
            "keeps" if what.split_whitespace().any(|p| RefusedPath::parse(p).is_err()) => "keeps something that is not a path: each starts with /",
            "readers" if key_in(what).is_none() && readers_in(what).is_none() => "is neither `key <header>` nor a sign-in on its own service: a path starting with /, and {} where its token goes",
            "carries" if !matches!(what, "tcp" | "udp") => "carries tcp or udp, nothing else",
            "sends" if SendRow::parse(what).is_err() => "sends one method that writes, POST, PUT, PATCH or DELETE, to one exact path: `sends: POST /v1/embeddings`",
            "drops" if DropHeader::parse(what).is_err() => "drops one header by its name in lower case, `drops: x-conversation-id`, and never one svrngs sets or relies on: x-svrngs-…, host, cookie, content-length, connection and the like",
            _ => {
                said.push(clause);
                continue;
            }
        };
        tracing::debug!(target: "share", %word, row = how, why, "share: a group's programs file refused, its row named");
        return Err(format!("`{kind} {how}` {why}"));
    }
    let door = ["keeps", "readers", "sends", "drops"];
    let bytes = said.contains(&"carries") && said.iter().any(|c| door.contains(c));
    let kept = kept_of(word, text);
    let covered = |s: &SendRow| kept.iter().any(|k| k.covers(s.path()));
    let hidden = sends_of(word, text).into_iter().find(covered);
    tracing::debug!(target: "share", %word, ?said, bytes, ?hidden, "share: a group's programs file, each row in the closed set, or carries: beside a door's term, or a send to a path it keeps");
    if let Some(row) = hidden {
        return Err(format!(
            "`{word} sends: {row}` sends to a path its keeps: holds back from everyone"
        ));
    }
    let mixed = format!(
        "`carries:` lends {word} as bytes, with no door for keeps:, readers:, sends: or drops:"
    );
    (!bytes).then_some(()).ok_or(mixed)
}

/// What `svrngs share` was told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Share {
    pub port: NonZeroU16,
    pub name: Option<LendName>,
    pub kind: Option<Program>,
    pub limit: Option<NonZeroU16>,
    pub refused: Vec<RefusedPath>,
    /// This computer's upload, as its lender states it; none stated, none
    /// declared (u3-6).
    pub upload: Option<Upload>,
    /// The kinds of lend its pages read (u5-2).
    pub reads: Vec<Program>,
    /// `--counts` and `--readings`: what its service counts and reads for its lender's terms ([`lend::Declares`]).
    pub declares: crate::lend::Declares,
    /// What an app receives of it, in its lender's words (sup-2).
    pub asks: Option<String>,
    /// `--sign-in-with-svrngs`: it signs each person in as themselves, with
    /// nothing typed (SIGN_IN_WITH_SVRNGS §5 "Turning it on").
    pub sign_in: bool,
    /// `--readers`: the account apps reading it are let in as, asked for
    /// and kept (`lend::readers_dir`).
    pub readers: bool,
    /// `--udp` or `--tcp`: lent as its own datagrams or bytes, not as a
    /// page (give-udp, give-tcp).
    pub raw: Option<Raw>,
    /// The groups it is lent to (LENDING_SCOPE): stable IDs its lender chose, or [`Audience::Legacy`], paused until
    /// selection, never all groups.
    pub audience: Audience,
    /// `--pid <pid>@<start>`: the process its lender chose on the port,
    /// which must hold every socket there, itself or a child ([`approve`]).
    pub pid: Option<Pid>,
    /// `--replace`: its name moves here from another port (SHARE_BINDING
    /// §5.8); without it a name shared from another port is refused.
    pub replace: bool,
    /// `--tells-origin`: its service is told the browser's origin ([`lend::Terms::tells_origin`]).
    pub tells_origin: bool,
}

/// A process its lender chose, `--pid <pid>@<start>`: the start is Linux's /proc stat field 22, a Mac's in
/// microseconds, or Windows's creation time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pid {
    pub pid: u32,
    pub start: u64,
}

impl Pid {
    /// `<pid>@<start>`, both numbers, or none.
    pub fn parse(raw: &str) -> Option<Self> {
        let (pid, start) = raw.split_once('@')?;
        Some(Self {
            pid: pid.parse().ok()?,
            start: start.parse().ok()?,
        })
    }
}

/// Why a lend could not be decided, in a person's words.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ShareRefusal {
    #[error("nothing answers on port {0} on this computer: start it, then share it")]
    NothingListens(NonZeroU16),
    #[error("say which program is on port {0}: `svrngs share {0} --program <name>`, its own name if it is one svrngs knows: {kinds}", kinds = PROGRAMS.iter().map(|(word, _)| *word).collect::<Vec<_>>().join(", "))]
    NoKind(NonZeroU16),
    #[error("your group's programs/{0}.txt says {0} is lent as {1}, not as a page: `svrngs share <port> --{1} --program {0} --group <group>`")]
    Carries(Program, &'static str),
    #[error("svrngs can't share port {0}: the program there doesn't run as you, and on a Mac svrngs can keep a share only to programs that run as you. Run it as you, then share it again.")]
    NotYours(NonZeroU16),
    #[error("svrngs can't share port {0} on this system: it can't read which program answers there, so it can't keep the share to it.")]
    NoReader(NonZeroU16),
    #[error("svrngs can't share port {0}: it can't read what answers there ({1}). Try again.")]
    Unread(NonZeroU16, &'static str),
    #[error("svrngs can't share port {0}: that program stopped; choose it again.")]
    Stopped(NonZeroU16),
    #[error("svrngs can't share port {0}: another program also listens on port {0}. Stop it, or choose that one, then share it again.")]
    AlsoListens(NonZeroU16),
    #[error("svrngs can't share port {0}: the program there listens only on {1}, and svrngs reaches a share at this computer's own address. Have it listen on 127.0.0.1, ::1 or every address, then share it again.")]
    Elsewhere(NonZeroU16, std::net::IpAddr),
    #[error("svrngs can't share UDP port {0}: svrngs sends a UDP share's datagrams to 127.0.0.1, and the program there doesn't listen on it. Have it listen on 127.0.0.1, or on every address, then share it again.")]
    UdpOnIpv6(NonZeroU16),
    #[error("svrngs can't share UDP port {0}: the program there listens on every address and lets other programs listen on the port beside it, so on a Mac svrngs can't keep the share to it alone. Have it listen on 127.0.0.1 for svrngs, then share it again.")]
    UdpBeside(NonZeroU16),
    #[error("svrngs can't share port {0}: what answers on port {0} changed; choose it again.")]
    Changed(NonZeroU16),
    #[error("svrngs doesn't run what answers on {0}'s port, so it wasn't approved. Check what answers there, then approve it.")]
    NotKept(LendName),
    #[error("{0} is already shared from {1}: give this one another name, or add --replace to share {0} from here instead.")]
    Taken(LendName, String),
    #[error("nothing is shared from a port here by the name {0}")]
    NotShared(LendName),
    #[error("{0} can't be changed on this computer: {1}")]
    Unkept(LendName, String),
    #[error(transparent)]
    Set(#[from] SetRefusal),
    #[error(
        "{0}-{1} is longer than a lend's name may be (64 letters): give this one a shorter --name"
    )]
    LongName(LendName, NonZeroU16),
    #[error("{0} is bundled with {1}, which decides its groups and limit: change them on {1}, or unbundle {0} with --with none")]
    Follows(LendName, LendName),
}

/// Why a lend can't join or leave a set ([`set_of`]): said here in the CLI's flags, on the home page in its buttons
/// (home.rs `set_said`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SetRefusal {
    #[error("nothing is lent here by the name {0}, so nothing can bundle with it: lend it first, then run this again")]
    NoMain(LendName),
    #[error("{0} is in {1}'s bundle itself, and a bundle has one lead: add --with {1} instead")]
    MainGoesWith(LendName, LendName),
    #[error("{0} has {1} bundled with it, and a bundle has one lead: unbundle each with `svrngs share <its port> --with none` first")]
    HasCompanions(LendName, String),
    #[error("a lend can't bundle with itself: --with names another lend")]
    Itself(LendName),
    #[error("{0} isn't bundled with another lend, so there is nothing to unbundle")]
    Alone(LendName),
    #[error("{0} can't be changed on this computer: {1}")]
    Unkept(LendName, String),
}

/// Which set a share puts its lend in (GIVE §6.1 #7): `--with <main>` joins one, `--with none` leaves its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum With {
    Main(LendName),
    Alone,
}

/// A companion's name when none is given, `<main>-<port>`: what a friend on an older svrngs sees (GIVE §6.1).
pub fn companion_name(main: &LendName, port: NonZeroU16) -> Result<LendName, ShareRefusal> {
    LendName::parse(&format!("{main}-{port}"))
        .map_err(|_| ShareRefusal::LongName(main.clone(), port))
}

/// The main lend `name` goes with after this share, read now, or none: `with` said, else the set `had` is in. Refused
/// with the fix, never chained.
pub fn set_of(
    data_dir: &Path,
    (name, had): (&LendName, Option<&Lend>),
    with: Option<&With>,
) -> Result<Option<Lend>, SetRefusal> {
    let main = match (with, had.and_then(|h| h.terms.part_of.as_ref())) {
        (Some(With::Alone), None) => return Err(SetRefusal::Alone(name.clone())),
        (Some(With::Alone), Some(_)) | (None, None) => return Ok(None),
        (Some(With::Main(main)), _) | (None, Some(main)) => main,
    };
    let read = crate::lend::read(data_dir, main)
        .map_err(|e| SetRefusal::Unkept(main.clone(), e.to_string()))?;
    let going = crate::lend::companions(data_dir, name)
        .map_err(|e| SetRefusal::Unkept(name.clone(), e.to_string()))?;
    let going: Vec<_> = going.iter().map(LendName::as_str).collect();
    let its = read.as_ref().and_then(|m| m.terms.part_of.clone());
    tracing::debug!(target: "share", lend = %name, %main, found = read.is_some(), ?going, "share: the set it goes in, refused where the main is missing, a companion or itself, or it has companions");
    match (read, its) {
        (None, _) => Err(SetRefusal::NoMain(main.clone())),
        (Some(_), _) if main == name => Err(SetRefusal::Itself(name.clone())),
        // Its companions first: a main asked to go with its own is told to take them out, never to go with itself.
        _ if !going.is_empty() => Err(SetRefusal::HasCompanions(name.clone(), going.join(", "))),
        (Some(_), Some(its)) => Err(SetRefusal::MainGoesWith(main.clone(), its)),
        (m, None) => Ok(m),
    }
}

/// What joining or leaving a set changes, said before its yes (GIVE §6.1 #7): who could open `name`, who can `now`, and
/// the limit.
pub fn set_changed(
    root: &Path,
    (name, now): (&LendName, &Audience),
    had: Option<&Lend>,
    main: Option<&Lend>,
) -> String {
    let was_in = had.and_then(|h| h.terms.part_of.as_ref());
    let now_in = main.map(|m| &m.name);
    tracing::debug!(target: "share", lend = %name, ?was_in, ?now_in, "share: the set it was in and the one it goes in");
    if was_in == now_in {
        return String::new();
    }
    let held = crate::group::groups(root);
    let named = |audience: &Audience| {
        let ids = audience.ids().unwrap_or_default();
        let name = |id: &String| {
            held.iter()
                .find(|s| s.id() == *id)
                .map_or(id.clone(), |s| s.name().to_string())
        };
        let names: Vec<_> = ids.iter().map(name).collect();
        if names.is_empty() {
            "nobody yet".to_string()
        } else {
            names.join(", ")
        }
    };
    let now = named(now);
    match (main, was_in) {
        (Some(main), _) => {
            let was = had.map_or("nobody yet".to_string(), |h| named(&h.terms.audience));
            let (limit, main) = (main.terms.limit, &main.name);
            let limit = limit.map_or(String::new(), |l| format!(", {l} at once"));
            format!("{name} was for {was}; bundled with {main}, it is for {now}{limit}.\n")
        }
        (None, Some(old)) => format!("{name} leaves {old}'s bundle, still for {now}.\n"),
        (None, None) => String::new(),
    }
}

/// An approval, and the grant it makes ([`kept`]).
pub type Granted = (Approved, Option<Keep>);

/// An approval, and what answers as it says it ([`approve`]), from which
/// the grant it makes is decided ([`granted`]).
pub type Approval<'a> = (&'a Approved, &'a [Answer]);

/// The lend `name` declared in `data_dir`, and its port, as an approval
/// asks them (SHARE_BINDING §5.4); none for a carried app's.
pub fn shared(data_dir: &Path, name: &LendName) -> Result<(Lend, NonZeroU16), ShareRefusal> {
    let read = crate::lend::read(data_dir, name);
    let read = read.map_err(|e| ShareRefusal::Unkept(name.clone(), e.to_string()))?;
    let port = read.as_ref().and_then(Lend::program_port);
    read.zip(port)
        .ok_or_else(|| ShareRefusal::NotShared(name.clone()))
}

/// `approved` kept as lend `name`'s, with its grant `keep` ([`kept`]) and the program it `follows`, nothing else
/// changed (SHARE_BINDING §5.4).
#[track_caller]
pub fn reapproved(
    dir: &Path,
    name: &LendName,
    (a, keep): Granted,
    follows: Option<Follows>,
) -> Result<(), ShareRefusal> {
    let kept = lend::mutate(dir, name, |l| {
        (l.terms.approved, l.terms.keep, l.terms.follows) = (Some(a), keep, follows)
    });
    tracing::debug!(target: "share", lend = %name, ?kept, "share: what answers on its port approved, only its approval, its grant and what it follows changed");
    match kept {
        Ok(true) => Ok(()),
        Ok(false) => Err(ShareRefusal::NotShared(name.clone())),
        Err(e) => Err(ShareRefusal::Unkept(name.clone(), e.to_string())),
    }
}

/// The one decider of whether an approval is taken (SHARE_BINDING §5.1): what `read` approves with `pid`, only what was
/// `shown`, or why not.
pub fn approve(
    (port, raw): (NonZeroU16, Raw),
    read: Result<Answering, Unread>,
    pid: Option<Pid>,
    shown: Option<&str>,
) -> Result<(Approved, Vec<Answer>), ShareRefusal> {
    let read = read.map_err(|why| match why {
        Unread::NoReader => ShareRefusal::NoReader(port),
        Unread::Failed(why) => ShareRefusal::Unread(port, why),
    })?;
    let chosen = pid.map(|p| Chosen::Process {
        pid: p.pid,
        start: p.start,
        now: read.start,
        parents: read.parents.clone(),
    });
    // Shown of each covered socket, judged alone; none when one shows nothing (a Mac's exited holder, an unreadable
    // Linux one): it would be approved unseen.
    let covered = |a: &Approved| {
        let judged = |s: &binding::Socket| {
            let mut alone = read.read.clone();
            alone.sockets = vec![s.clone()];
            let on = binding::check(Some(a), &alone, &Took::Datagram) != Err(Held::Empty);
            on.then_some(s.id)
        };
        let ids: Vec<u64> = read.read.sockets.iter().filter_map(judged).collect();
        let of = read.shown.iter().filter(|(id, _)| ids.contains(id));
        let mut said: Vec<Answer> = of.clone().map(|(_, a)| a.clone()).collect();
        said.dedup();
        let seen = ids.iter().all(|id| of.clone().any(|(i, _)| i == id));
        seen.then_some(said)
    };
    let approved = match binding::approve(&read.read, chosen.as_ref()) {
        Err(Refused::Nothing) => Err(ShareRefusal::NothingListens(port)),
        Err(Refused::NotYours) => Err(ShareRefusal::NotYours(port)),
        Err(Refused::Stopped) => Err(ShareRefusal::Stopped(port)),
        Err(Refused::Another) => Err(ShareRefusal::AlsoListens(port)),
        Err(Refused::Elsewhere(at)) => Err(ShareRefusal::Elsewhere(port, at)),
        Ok(a) if raw == Raw::Udp && a.at.is_ipv6() => Err(ShareRefusal::UdpOnIpv6(port)),
        Ok(_) if !alone(raw, &read) => Err(ShareRefusal::UdpBeside(port)),
        Ok(a) if shown.is_some_and(|t| t != token(&a)) => Err(ShareRefusal::Changed(port)),
        Ok(a) => covered(&a)
            .map(|said| (a, said))
            .ok_or(ShareRefusal::Unread(port, "its program can't be read")),
    };
    tracing::debug!(target: "share", port, ?raw, ?pid, ?shown, read = ?read.read, answers = ?read.shown, ?approved, "share: what answers on the port, approved with what each socket it covers is shown as, or why not");
    approved
}

/// Whether no other account could listen beside what answers unseen: Share's refusal and a kept lend's renewal
/// ([`crate::door::bound`]) both ask it.
pub(crate) fn alone(raw: Raw, read: &Answering) -> bool {
    raw != Raw::Udp || !read.beside
}

/// The grant an approval of `lend` makes (KEEP_SHARING_ON_RESTART §2): the unit whose job answers, not transient, with
/// a file; else none.
#[cfg(not(target_os = "macos"))]
pub fn kept(_: &Lend, (_, answers): Approval) -> Option<Keep> {
    let keep = match answers {
        [Answer::Job { unit, .. }] => Some(crate::job::now(unit).map(|now| now.keep)),
        _ => None,
    };
    tracing::debug!(target: "share", ?answers, ?keep, "share: the grant an approval makes, one unit's job renewed through its restarts, or none");
    keep.and_then(Result::ok)
}

/// A Mac's grant: the svrngs-keeper launch agent, when every approved process is its ([`crate::job::mac::kept`]); else
/// none.
#[cfg(target_os = "macos")]
pub fn kept(lend: &Lend, (approved, _): Approval) -> Option<Keep> {
    crate::job::mac::kept(crate::job::now, lend, approved, true)
}

/// What an approval asks of the grant it makes ([`granted`]).
#[derive(Debug, PartialEq, Eq)]
pub enum Keeping<'a> {
    /// What answers was shown to its lender (Keep sharing it, `svrngs
    /// approve`): [`kept`]'s grant, or none.
    Shown,
    /// Answers not shown to its lender (`"keep": true`, `svrngs keep`): only the grant of the job svrngs keeps the lend
    /// running as, or the keeper's.
    Kept(Option<&'a str>),
}

/// The grant an approval of `lend` makes, the one decider for approve and keep: unseen answers need [`Keeping::Kept`]'s
/// job grant, else refused.
pub fn granted(lend: &Lend, read: Approval, asked: Keeping) -> Result<Option<Keep>, ShareRefusal> {
    let keep = kept(lend, read);
    tracing::debug!(target: "share", lend = %lend.name, ?asked, ?keep, "share: the grant an approval makes; one its lender wasn't shown taken only with the grant of the job svrngs keeps, and of the one the keeper named, else refused");
    match (asked, keep) {
        (Keeping::Shown, keep) => Ok(keep),
        (Keeping::Kept(named), Some(k)) if named.is_none_or(|n| k.unit == n) => Ok(Some(k)),
        (Keeping::Kept(_), _) => Err(ShareRefusal::NotKept(lend.name.clone())),
    }
}

/// An opaque name for what `approved` approves, changing when the sockets do, so approving what changed since is
/// refused (SHARE_BINDING_REVIEWS §6 #6).
pub fn token(approved: &Approved) -> String {
    let mut shown = approved.clone();
    shown.held = false;
    let bytes = serde_json::to_vec(&shown).expect("an approval serializes");
    hex::encode(ring::digest::digest(&ring::digest::SHA256, &bytes))
}

/// Whether `lend` may take its name in `data_dir` (SHARE_BINDING §5.8): if none, same port and protocol, or `replace`;
/// else refused.
pub fn renamed(data_dir: &Path, lend: &Lend, replace: bool) -> Result<(), ShareRefusal> {
    let had = crate::lend::read(data_dir, &lend.name);
    let had = had.map_err(|e| ShareRefusal::Unkept(lend.name.clone(), e.to_string()))?;
    let at = |l: &Lend| match l.source {
        Source::Port(port) => Some(format!("port {port}")),
        Source::Raw(raw, port) => Some(format!("{} port {port}", raw.said())),
        Source::Device(..) => Some("a device".into()),
        Source::Carried(..) => None,
    };
    let elsewhere = (had.as_ref().and_then(at)).filter(|had| Some(had) != at(lend).as_ref());
    tracing::debug!(target: "share", lend = %lend.name, ?elsewhere, replace, "share: a name already shared from another port, moved only when asked");
    match elsewhere {
        Some(at) if !replace => Err(ShareRefusal::Taken(lend.name.clone(), at)),
        _ => Ok(()),
    }
}

/// What a lender is told when svrngs sends `name` nothing of theirs, a key
/// or an account, because of `unsent` ([`crate::door::bound`]).
pub fn unsent_words(name: &LendName, unsent: Unsent) -> String {
    let why = match unsent {
        Unsent::Away | Unsent::Device(_) => "nothing answers on its port",
        Unsent::Held(_) => {
            "what answers on its port isn’t what you approved: Keep sharing it first"
        }
    };
    format!("svrngs sent nothing to {name}: {why}.")
}

/// The kind [`PROGRAMS`] names for `port`, if any.
pub fn well_known_kind(port: NonZeroU16) -> Option<Program> {
    rows().find_map(|(at, kind, _)| (at == At::Port(port)).then_some(kind))
}

/// What its lender is told of a kind [`PROGRAMS`] has no row for (`None` if it has one): said at share time, never
/// refused, naming a near-miss row.
pub fn unrecognized(kind: &Program) -> Option<String> {
    if rows().any(|(_, known, _)| known == *kind) {
        return None;
    }
    let near = rows().find(|(_, known, _)| slipped(known.as_str(), kind.as_str()));
    tracing::debug!(target: "share", kind = %kind, near = ?near.as_ref().map(|(_, k, _)| k.as_str()), "share: a program the table does not know, its lender told");
    let mean = near.map_or(String::new(), |(_, k, _)| format!(" Did you mean {k}?"));
    Some(format!(
        "svrngs doesn't know {kind}, so your friends can reach every part of it that its own sign-in allows.{mean}"
    ))
}

/// Whether lending `kind` asks its lender which paths to keep back (can-73253e18435e): a page of a program svrngs ships
/// no terms for.
pub fn asks_paths(kind: &Program, raw: Option<Raw>) -> bool {
    let asks = raw.is_none() && !rows().any(|(_, known, _)| known == *kind);
    tracing::debug!(target: "share", %kind, ?raw, asks, "share: whether its lender is asked which paths to keep back");
    asks
}

/// What a lend keeps back unless its lender says otherwise: `given`, and what `last`, their last lend of it, kept that
/// `given` leaves open.
pub fn stronger(
    given: &[RefusedPath],
    last: &[RefusedPath],
) -> (Vec<RefusedPath>, Vec<RefusedPath>) {
    let open = |p: &&RefusedPath| !given.iter().any(|g| g.covers(p.as_str()));
    let reopened: Vec<RefusedPath> = last.iter().filter(open).cloned().collect();
    let kept = given.iter().chain(&reopened).cloned().collect();
    tracing::debug!(target: "share", given = given.len(), last = last.len(), reopened = reopened.len(), "share: the stronger of a lend's paths and its last lend's");
    (kept, reopened)
}

/// Paths as a person reads them, a space between each.
pub fn spaced(paths: &[RefusedPath]) -> String {
    let paths: Vec<&str> = paths.iter().map(RefusedPath::as_str).collect();
    paths.join(" ")
}

/// The one question lending `kind` asks (can-73253e18435e), `kept` what it keeps back unless its lender says otherwise.
pub fn keep_back_question(kind: &Program, kept: &[RefusedPath]) -> String {
    let but = match kept {
        [] => String::new(),
        _ => format!(" except {}", spaced(kept)),
    };
    format!("Friends can reach every part of {kind}{but}. Keep any paths back? e.g. /api/delete")
}

/// What its lender is told of `reopened`, paths their last lend of `kind` kept that its terms leave open, `by` whom.
pub fn reopened_words(kind: &Program, reopened: &[RefusedPath], by: &str) -> Option<String> {
    let it = match reopened {
        [] => return None,
        [_] => "it",
        _ => "them",
    };
    let whose = Some(by).filter(|b| !b.is_empty());
    let whose = whose.map_or(String::new(), |by| {
        format!(", which your groups' terms leave open{by}")
    });
    let paths = spaced(reopened);
    Some(format!("Your last lend of {kind} kept back {paths}{whose}. svrngs keeps {it} back unless you say otherwise."))
}

/// A lender's answer to [`keep_back_question`]: nothing typed keeps `kept`, `-` keeps nothing back, else the paths
/// typed.
pub fn kept_answer(answer: &str, kept: Vec<RefusedPath>) -> Result<Vec<RefusedPath>, LendError> {
    let typed = answer.split(|c: char| c.is_whitespace() || c == ',');
    let typed: Vec<&str> = typed.filter(|p| !p.is_empty()).collect();
    tracing::debug!(target: "share", typed = typed.len(), "share: its lender's answer to which paths to keep back");
    match typed.as_slice() {
        [] => Ok(kept),
        ["-"] => Ok(Vec::new()),
        _ => typed.iter().map(|p| RefusedPath::parse(p)).collect(),
    }
}

/// Whether `kept` differs from what `terms`, a group's file, keeps back of `kind`: only then is it offered as theirs.
pub fn offers(kind: &Program, kept: &[RefusedPath], terms: &str) -> bool {
    let suggested = kept_of(kind, terms);
    kept.iter().any(|p| !suggested.contains(p)) || suggested.iter().any(|p| !kept.contains(p))
}

/// `terms`, a group's file for `kind` that fits, with its `keeps:` rows made `kept`: the text saved as the group's
/// terms.
pub fn with_kept(kind: &Program, terms: &str, kept: &[RefusedPath]) -> String {
    let keeps = |l: &&str| {
        let parsed = row(l.split('#').next().unwrap_or("").trim());
        parsed.is_some_and(|(_, k, how)| k == *kind && how.split(':').next() == Some("keeps"))
    };
    let rest = terms.lines().filter(|l| !keeps(l));
    let mut text: String = rest.map(|l| format!("{l}\n")).collect();
    if !kept.is_empty() {
        text += &format!("- {kind} keeps: {}\n", spaced(kept));
    }
    text
}

/// Whether `said` is `known` with the case changed or a letter or two
/// slipped: what the two share, each end, leaves at most two letters over.
fn slipped(known: &str, said: &str) -> bool {
    let (known, said) = (known.to_ascii_lowercase(), said.to_ascii_lowercase());
    let (a, b) = (known.as_bytes(), said.as_bytes());
    let head = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev());
    a.len().max(b.len()) - head - tail.take_while(|(x, y)| x == y).count() <= 2
}

/// What [`PROGRAMS`]'s rows for `kind`, then `terms`, say in clause `word`, shipped first: the one reader of a clause.
/// A kind may have a row per clause.
fn says<'a>(kind: &Program, word: &'a str, terms: &'a str) -> impl Iterator<Item = &'a str> + 'a {
    let shipped = PROGRAMS.iter().map(|&(_, f)| -> &'a str { f });
    let rows = shipped.chain([terms]).flat_map(|f| rows_in(f).flatten());
    let kind = kind.clone();
    rows.filter_map(move |(_, k, how)| {
        let (what, rest) = how.split_once(':')?;
        (k == kind && what == word).then_some(rest.trim())
    })
}

/// The path [`PROGRAMS`] advises for `kind` in clause `word` (`service-desc:` …): shipped alone, as an older svrngs
/// refuses a group's file holding one.
pub fn advice(kind: &Program, word: &'static str) -> Option<&'static str> {
    says(kind, word, "").next()
}

/// Paths [`PROGRAMS`] and `terms` keep back of every lend of `kind`, its lender typing none; empty without `keeps:`.
/// Why is beside each row.
pub fn kept_of(kind: &Program, terms: &str) -> Vec<RefusedPath> {
    let paths = says(kind, "keeps", terms).flat_map(str::split_whitespace);
    let parsed = |p: &str| RefusedPath::parse(p).expect("a file's paths start with /, as it fits");
    let kept: Vec<RefusedPath> = paths.map(parsed).collect();
    tracing::debug!(target: "share", kind = %kind, kept = kept.len(), group = !terms.is_empty(), "share: the paths the files keep back of the kind");
    kept
}

/// The `sends:` rows for `kind`: where an app may send to a lend of it once its lender says yes.
pub fn sends_of(kind: &Program, terms: &str) -> Vec<SendRow> {
    let rows = says(kind, "sends", terms);
    rows.filter_map(|s| SendRow::parse(s).ok()).collect()
}

/// Headers the door strips from any request to a lend of `kind`, its lender's too; read per request, so an older lend
/// is held to a new row.
pub fn dropped_of(kind: &Program, terms: &str) -> Vec<DropHeader> {
    let drops = says(kind, "drops", terms).filter_map(|h| DropHeader::parse(h).ok());
    let drops: Vec<DropHeader> = drops.collect();
    tracing::debug!(target: "share", kind = %kind, drops = drops.len(), group = !terms.is_empty(), "share: the headers the files drop of the kind");
    drops
}

/// Shipped sends for `lend`'s kind its lender has not allowed; until allowed, an app a member opens sends nothing there
/// (door.rs `carry_vouched`).
pub fn unsent(lend: &Lend) -> Vec<SendRow> {
    let mut rows = sends_of(&lend.kind, "");
    rows.retain(|r| matches!(lend.source, Source::Port(_)) && !lend.terms.sends.contains(r));
    rows
}

/// How a `kind` service signs each person in, if [`PROGRAMS`] or `terms` say: own accounts, or the door's header. Lent
/// with no password either way.
pub fn accounts_of<'a>(kind: &Program, terms: &'a str) -> Option<Signs<'a>> {
    let accounts = says(kind, "accounts", terms).next().map(Signs::Accounts);
    let signs = accounts.or_else(|| says(kind, "header", terms).next().map(Signs::Header));
    tracing::debug!(target: "share", kind = %kind, ?signs, "share: how the kind signs each person in, if its files say");
    signs
}

/// Whether its lender may add headers to `lend`'s requests: not if it signs people in itself or via svrngs (one header
/// makes all one person), nor raw.
pub fn adds_headers(lend: &Lend, terms: &str) -> bool {
    let signs = lend.terms.sign_in_with_svrngs.is_some() || matches!(lend.source, Source::Raw(..));
    let signs = signs || accounts_of(&lend.kind, terms).is_some();
    tracing::debug!(target: "share", lend = %lend.name, signs, "share: headers its door adds asked of its lender, unless it signs people in or is raw");
    !signs
}

/// How [`PROGRAMS`] says a service trades its lender's readers account for what an app reading it is let in with
/// (`svrngs share --readers`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadersSignIn<'a> {
    pub path: &'a str,
    pub name: &'a str,
    pub password: &'a str,
    pub token: &'a str,
    pub sent: &'a str,
    pub asked: Option<&'a str>,
}

/// [`ReadersSignIn`] for `kind`, if its files' row says one that
/// [`readers_in`] reads.
pub fn readers_of<'a>(kind: &Program, terms: &'a str) -> Option<ReadersSignIn<'a>> {
    says(kind, "readers", terms).next().and_then(readers_in)
}

/// [`ReadersSignIn`] from a `readers:` row, if it parses, holds `{}` and signs in on a path of the lender's own
/// service, so no password goes elsewhere.
fn readers_in(row: &str) -> Option<ReadersSignIn<'_>> {
    let asked = row.split_once(" | ");
    let (row, asked) = asked.map_or((row, None), |(r, a)| (r, Some(a)));
    let words: Vec<&str> = row.splitn(5, ' ').collect();
    let [path, name, password, token, sent] = words.try_into().ok()?;
    let fits = path.starts_with('/') && sent.contains("{}");
    tracing::debug!(target: "share", path, fits, "share: a readers' sign-in row, read or refused");
    fits.then_some(ReadersSignIn {
        path,
        name,
        password,
        token,
        sent,
        asked,
    })
}

/// Whether a `readers: key` row may name `header`: never the door's own (RFC 9110 §7.6.1 hop-by-hop), the cookie, the
/// address or the length.
pub fn key_header_fits(header: &str) -> bool {
    let name = header.to_ascii_lowercase();
    let door = name.starts_with(crate::door::IDENTITY_PREFIX)
        || crate::door::HOP_BY_HOP.contains(&name.as_str());
    let never = matches!(name.as_str(), "cookie" | "host" | "content-length");
    crate::declared::valid_header_name(&name) && !door && !never
}

/// The header a key its lender pastes goes in, and how (`{}` the key), if
/// `kind`'s files' `readers:` row is a `key` row [`key_in`] reads.
pub fn key_of<'a>(kind: &Program, terms: &'a str) -> Key<'a> {
    says(kind, "readers", terms).next().and_then(key_in)
}

/// The one reader of a `key <header> [<sent>] [<path>]` row, if it [`key_header_fits`]; a trailing `/` word is where
/// [`tried`] tests a key.
fn key_in(row: &str) -> Option<(&str, &str, &str)> {
    let row = row.strip_prefix("key ")?.trim();
    let at = |(_, p): &(&str, &str)| p.starts_with('/');
    let (row, path) = row.rsplit_once(' ').filter(at).unwrap_or((row, ""));
    let (header, sent) = row.split_once(' ').unwrap_or((row, "{}"));
    let fits = key_header_fits(header) && sent.contains("{}");
    tracing::debug!(target: "share", header, fits, "share: a readers' key row, read or refused");
    fits.then_some((header, sent, path))
}

/// Keeps `key` for apps reading lend `name`, sent as `how` says; false when it names no key or `key` is empty, so a
/// blank paste can't delete one.
pub fn keep_key(dir: &Path, name: &LendName, how: Key<'_>, key: &str) -> Result<bool, LendError> {
    let Some((header, sent, _)) = how.filter(|_| !key.is_empty()) else {
        return Ok(false);
    };
    crate::lend::keep_readers(dir, name, (header, &sent.replace("{}", key))).map(|()| true)
}

/// The status the share's service answers `key` with on `to`, at its path, followed nowhere else; none when nothing
/// answers. Asked once, at paste.
pub async fn tried(to: Bound, port: NonZeroU16, how: Key<'_>, key: &str) -> Option<u16> {
    let (header, sent, path) = how.filter(|(.., path)| !path.is_empty())?;
    let asked = axum::http::Request::get(path).header(header, sent.replace("{}", key));
    let answered = asked_on(to, port, asked, String::new()).await;
    let status = answered.map(|(s, _)| s);
    tracing::debug!(target: "share", port, path, ?status, "share: a pasted key tried once on its own service, or none answered");
    status
}

/// `asked`, with `body`, sent on `to` as HTTP/1 to the service at `port`:
/// its answer's status and body; none when it doesn't answer.
async fn asked_on(to: Bound, port: NonZeroU16, asked: Builder, body: String) -> Answered {
    sent::<ANSWERED_WITHIN>(&mut http_on(to.stream()).await?, port.get(), asked, body).await
}

/// HTTP/1 on the one connection `to`, each request [`sent`] on it in turn; svrngs's own API's ask follows its proof on
/// the same connection.
pub(crate) async fn http_on(to: impl crate::iroh::Duplex + 'static) -> Option<On> {
    let io = hyper_util::rt::TokioIo::new(to);
    let (sender, conn) = hyper::client::conn::http1::handshake(io).await.ok()?;
    tokio::spawn(conn);
    Some(sender)
}

/// `asked` sent on `on` to `port`: status and body, or none. A body past `MOST`, or dropped, gives status alone;
/// unbounded `MOST` gives none, never cut.
pub(crate) async fn sent<const MOST: usize>(
    on: &mut On,
    port: u16,
    asked: Builder,
    body: String,
) -> Answered {
    let host = format!("127.0.0.1:{port}");
    let asked = asked.header("host", host).body(body).ok()?;
    let answer = on.send_request(asked).await.ok()?;
    let status = answer.status().as_u16();
    let body = http_body_util::Limited::new(answer.into_body(), MOST);
    let body = http_body_util::BodyExt::collect(body).await;
    let body = body.ok().map(|b| b.to_bytes().to_vec());
    let body = body.or((MOST < usize::MAX).then(Default::default))?;
    Some((status, body))
}

/// The most of an unproven answer [`sent`] reads: past any honest one, short of filling memory (1.13.3 proof review,
/// finding 7). Past it, status alone.
pub(crate) const ANSWERED_WITHIN: usize = 1 << 20;

/// What a lender is told of the key `status` answered ([`tried`]), and whether it is kept: not on 401 or 403, so a
/// mistyped paste never replaces one.
pub fn key_said(name: &Program, status: Option<u16>) -> Result<String, String> {
    match status {
        Some(s @ (401 | 403)) => Err(format!("{name} refused this key: it answered {s}. Make a new API key in {name}, then paste that.")),
        Some(s) if s < 300 => Ok(format!("{name} took this key.")),
        Some(s) => Ok(format!("{name} answered {s} to this key, so svrngs keeps it, not knowing it works.")),
        None => Ok(format!("{name} didn't answer, so svrngs keeps the key, not knowing it works.")),
    }
}

/// Signs in to the share's service as `name` on `to`, as `how` says, and says what an app reading it is let in with; or
/// why not, never with the password.
pub async fn sign_in_readers(
    to: Bound,
    port: NonZeroU16,
    how: ReadersSignIn<'_>,
    name: &str,
    password: &str,
) -> Result<String, String> {
    let body = serde_json::json!({ how.name: name, how.password: password });
    let mut ask = axum::http::Request::post(how.path).header("content-type", "application/json");
    if let Some(asked) = how.asked {
        ask = ask.header("authorization", asked);
    }
    let answered = asked_on(to, port, ask, body.to_string()).await;
    let (status, answer) = answered.ok_or_else(|| "it did not answer".to_string())?;
    tracing::debug!(target: "share", port, path = how.path, status, "share: the readers' account asked to sign in");
    if !(200..300).contains(&status) {
        return Err(format!(
            "it did not take that name and password (it answered {status})"
        ));
    }
    let answer: serde_json::Value = serde_json::from_slice(&answer).unwrap_or_default();
    let token = answer[how.token].as_str();
    tracing::debug!(target: "share", port, path = how.path, given = token.is_some(),
        "share: the readers' account signed in, its token in the answer or not");
    let token = token.ok_or_else(|| format!("its answer has no {}", how.token))?;
    Ok(how.sent.replace("{}", token))
}

/// Whether something on this computer accepts a TCP connection on `port`:
/// upstream's `probe_origin`, over each port [`listening`] asks.
#[expect(clippy::disallowed_methods, reason = "dial: unwritten probe")]
pub fn answers(port: &NonZeroU16) -> bool {
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port.get()));
    std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(500)).is_ok()
}

/// The ports Lend apps offers: past system services, short of IANA's dynamic range (RFC 6335 §6), so what is offered
/// is what a person started.
pub const OFFERED: std::ops::RangeInclusive<u16> = 1024..=49151;

/// Ports listening here, of those [`OFFERED`], or of `only`.
pub fn listening(only: Option<NonZeroU16>) -> Vec<NonZeroU16> {
    let range = OFFERED;
    // Windows answers a closed port only after retrying (500 ms each; tests/home.rs, run 46458319055): probe only what
    // its table lists, or every port, said.
    #[cfg(windows)]
    let range: Vec<u16> = match crate::uid::listening() {
        Ok(listed) => listed.into_iter().filter(|p| range.contains(p)).collect(),
        Err(why) => {
            tracing::warn!(target: "share", why, "share: the listening table can't be read, so every port is probed");
            range.collect()
        }
    };
    let ports: Vec<NonZeroU16> = range.into_iter().filter_map(NonZeroU16::new).collect();
    let ports = only.map_or(ports, |port| vec![port]);
    let found: Vec<NonZeroU16> = std::thread::scope(|s| {
        let asked: Vec<_> = (ports.chunks(1000))
            .map(|c| s.spawn(|| c.iter().copied().filter(answers).collect::<Vec<_>>()))
            .collect();
        (asked.into_iter())
            .flat_map(|h| h.join().expect("a probe does not panic"))
            .collect()
    });
    tracing::debug!(target: "share", probed = ports.len(), ?found, "share: what listens on this computer");
    found
}

/// The kind a lend of `share` is of: the kind given, else the one its port
/// is well known for, `well_known`, a page's alone.
pub fn kind_of(share: &Share, well_known: Option<Program>) -> Option<Program> {
    let page = well_known.filter(|_| share.raw.is_none());
    share.kind.clone().or(page)
}

/// The lend `share` declares before approval ([`approve`]): kind, name, limit (none means everyone), refused paths
/// copied in (CONTRACTS §6.1) and sends.
pub fn lend_of(
    share: &Share,
    well_known: Option<Program>,
    terms: &str,
) -> Result<Lend, ShareRefusal> {
    // The table's ports are a page's.
    let raw = share.raw;
    let Some(kind) = kind_of(share, well_known) else {
        tracing::debug!(target: "share", port = share.port, "share: refused — no kind given, and the port is not a well-known one");
        return Err(ShareRefusal::NoKind(share.port));
    };
    let name = (share.name.clone()).unwrap_or_else(|| {
        LendName::parse(kind.as_str()).expect("a kind is a lend's name, by one rule")
    });
    // The word as `fits` holds it, one of these two, kept as long as the refusal.
    let said = |w: &&str| says(&kind, "carries", terms).any(|c| c == *w);
    let carries = ["tcp", "udp"].into_iter().find(said);
    if carries.is_some_and(|c| raw.is_none_or(|r| !r.said().eq_ignore_ascii_case(c))) {
        tracing::debug!(target: "share", kind = %kind, carries, "share: refused — its terms carry it as bytes, and it is lent otherwise");
        return Err(ShareRefusal::Carries(kind, carries.unwrap_or_default()));
    }
    let mut refused = share.refused.clone();
    for path in kept_of(&kind, terms).into_iter().filter(|_| raw.is_none()) {
        if !refused.contains(&path) {
            refused.push(path);
        }
    }
    let sends = sends_of(&kind, terms).into_iter().filter(|_| raw.is_none());
    let sends: Vec<SendRow> = sends.collect();
    let (shipped, drops) = (dropped_of(&kind, ""), dropped_of(&kind, terms));
    let drops: Vec<DropHeader> = (drops.into_iter())
        .filter(|h| raw.is_none() && !shipped.contains(h))
        .collect();
    tracing::debug!(target: "share", lend = %name, kind = %kind, port = share.port, limit = ?share.limit, refused = refused.len(),
        named = share.name.is_some(), kind_given = share.kind.is_some(), limit_given = share.limit.is_some(), sends = sends.len(),
        drops = drops.len(), "share: the lend decided");
    Ok(Lend {
        name,
        source: raw.map_or(Source::Port(share.port), |r| Source::Raw(r, share.port)),
        kind,
        terms: lend::Terms {
            audience: share.audience.clone(),
            limit: share.limit,
            refused,
            upload: share.upload,
            reads: share.reads.clone(),
            asks: share.asks.clone(),
            sends,
            drops,
            tells_origin: share.tells_origin,
            declares: share.declares.clone(),
            ..lend::Terms::default()
        },
    })
}

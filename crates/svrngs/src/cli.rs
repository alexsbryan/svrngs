// SPDX-License-Identifier: AGPL-3.0-or-later
//! The command surface (DESIGN §5): verbs parsed by hand; a wrong argument is an error, never a guess; exit codes 0, 1
//! and 3, and `check <port>`'s 4.

use std::fs::File;
use std::future::Future;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use svrngs_node::declared::present;

use std::num::{NonZeroU16, NonZeroU64};
#[cfg(unix)]
use std::os::unix::process::CommandExt as _;

use svrngs_node::api::{build, ApiError, Withheld, API_FILE, PROVE_WITHIN, TOKEN_FILE};
use svrngs_node::device;
use svrngs_node::door::bound::{Bound, Unsent};
use svrngs_node::folder::{FolderAsk, FolderStop, PROGRAMS_ROUTE};
use svrngs_node::home::{LinkMade, Linking, LINKS_ROUTE, WHEN};
use svrngs_node::iroh::{RelayConfig, RelayUrl};
use svrngs_node::job::{self, LOGIN_AGENT, LOGIN_UNIT};
use svrngs_node::join::{JoinAsk, NotJoined, Outcome as JoinOutcome, JOINS_ROUTE};
use svrngs_node::lend::Answer;
use svrngs_node::lend::{
    self, Audience, Lend, LendName, Program, Raw, RefusedPath, SignInWithSvrngs, Source, Upload,
};
use svrngs_node::node::{KeepStarter, Lends, Node, NodeError};
use svrngs_node::relay::n0_relays;
use svrngs_node::removal::{
    LeaveAsk, Outcome, RemovalAsk, ACCEPTS_ROUTE, HANDOVERS_ROUTE, LEAVES_ROUTE, REMOVALS_ROUTE,
};
use svrngs_node::room;
use svrngs_node::surface::STOP_ROUTE;
use svrngs_node::uid::{Answering, Unread};
use svrngs_node::update;
use svrngs_node::{Joined, Person};

use crate::group::{self, Name, Seed};
use crate::identity;
use crate::login::{self, Entry, Installed, Step};
use crate::relay::{self, Relay};
use crate::share::{self, Keeping, Share, Terms, With};
use svrngs_node::link::{client_link, https_link, Link, Origin};
use svrngs_node::plan::{self, run, Availability, Done, KeepAsk, KeepRuns};

#[cfg(windows)]
#[path = "windows.rs"]
mod windows;

pub use crate::refusal::{Refusal, Refused, Unjudged, Unmoved};

pub const USAGE: &str = include_str!("help.txt");

/// svrngs's own relay, for groups keeping none of their own under [`MeetAt::Svrngs`], no address lookup (PLAN §3). It
/// answers before any build ships.
pub const DEFAULT_RELAY: &str = "https://relay.svrnme.sh/";

/// Where a computer meets each group it holds that keeps no relay of its own: the operator's production switch (PLAN
/// §2, §3, 2026-10-13).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeetAt {
    /// n0's relays, its address lookup beside them.
    N0,
    /// svrngs's own, [`DEFAULT_RELAY`], and no lookup.
    Svrngs,
}

/// Where this build meets its groups: svrngs's (HUMAN-switch; PLAN §2), n0's only while it does not answer.
/// `scripts/release.sh` reads this line.
pub const SHIPPED: MeetAt = MeetAt::Svrngs;

/// What was typed.
#[derive(Debug, PartialEq, Eq)]
pub enum Verb {
    Run,
    RunApp(String, Vec<String>),
    /// `keep <port> -- <command>`: the port as typed, and what follows.
    Keep(String, Vec<String>),
    /// `rules <name> [flags]`: a program svrngs runs, and the keeper's
    /// flags as typed.
    Rules(String, Vec<String>),
    New {
        name: Name,
        person: Option<Name>,
        /// `None` prints the client's link alone.
        origin: Option<Origin>,
        /// `--relay`, once for each: where this group meets, beside where
        /// the build meets every group ([`SHIPPED`]; relay fallbacks).
        relays: Vec<RelayUrl>,
    },
    Join {
        link: Box<Link>,
        person: Option<Name>,
        /// `--no-run` makes it false: stop once in, for svrngs kept
        /// running at login (install.sh; DESIGN §7).
        run: bool,
    },
    Link {
        group: String,
        /// `None` keeps the group's kept origin, if any.
        origin: Option<Origin>,
        /// `--device`: a device link, for another device of this
        /// computer's person (bash-devices).
        device: bool,
        /// `--relay`, once for each: where the group meets from now on,
        /// when its keeper changes it; empty leaves it.
        relays: Vec<RelayUrl>,
    },
    /// No secret: read from a prompt. Each `--group` as typed, `--plan`, `--pause` ([`lend::pauses`]), `--with`,
    /// and its end, amounts and conditions.
    Share(
        Share,
        Vec<String>,
        bool,
        bool,
        Option<With>,
        (
            Option<ForSpan>,
            Vec<(lend::Measure, NonZeroU64)>,
            Vec<lend::Condition>,
        ),
    ),
    /// `share <ticket> --alpn <alpn>`: a device that runs iroh, asked of the running node, its `--group`s as typed.
    ShareDevice(device::Asked, Vec<String>),
    /// `mine`: its lender using it for so long, until they say (`None`),
    /// or done (`--done`).
    Mine(LendName, Option<Option<ForSpan>>),
    /// Each `--group` as typed, taken from its audience; else each `--key` (a key or its name), taken from its keys;
    /// with neither, it is withdrawn.
    Unshare(LendName, Vec<String>, Vec<String>),
    /// `trust`: a key the lend opens to, and its lender's words for it.
    Trust(LendName, lend::Signer, String),
    /// `trust --from`: a link that lends it to a group, the group's name
    /// and the library's (svrngs_node::borrow).
    LendTo(LendName, String, String),
    /// `borrow`: a borrow link kept on this computer (svrngs_node::borrow).
    Borrow(Box<svrngs_node::borrow::Borrow>),
    /// `approve`: the lend's port approved, `--pid` the lender's chosen process (SHARE_BINDING §5.4), and `--token` as
    /// listed.
    Approve(LendName, Option<share::Pid>, Option<String>),
    /// `share --folder --group`, asked of svrngs running here: the
    /// directory, absolute, and the group as typed.
    Folder {
        dir: PathBuf,
        group: String,
    },
    /// `share --folder --stop`, asked of svrngs running here: the directory, absolute.
    StopFolder(PathBuf),
    /// The lends named, served to this computer's network.
    Room(Vec<LendName>),
    /// `remove` or `handover` (U7), asked of svrngs running here: which, the person, the group as typed, and when the
    /// one meant joined (bash-same-name).
    Remove {
        kind: RemoveKind,
        person: Name,
        group: String,
        joined: Option<Joined>,
    },
    /// `leave` (groups-leave), asked of svrngs running here: the group
    /// as typed.
    Leave(String),
    /// `accept`, asked of svrngs running here: the group as typed, whose
    /// waiting hand-on this computer takes.
    Accept(String),
    /// `open` (give-session): the home page, in this computer's browser,
    /// or with `--print` shown for another.
    Open(Option<String>, bool),
    #[cfg(windows)]
    Setup(windows::Setup),
    /// `update`: the newest svrngs from the page this computer came from.
    Update,
    /// `version`: this build's release, and the commit it was built from.
    Version,
    /// `restart`: svrngs stopped and started by what keeps it running.
    Restart,
    /// `port`: the port svrngs listens at from now on, as typed.
    Port(u16),
    Relay(Relay),
    Help,
    /// `guide`: the guide to building an app, as this build holds it.
    Guide,
    /// `check`: what in the app at that folder the policy refuses, and its
    /// `schema.sql`, beside the folder of the version it follows, if named.
    Check(PathBuf, Option<PathBuf>),
    /// `card`: the card in that folder put on Give's shelf in the group,
    /// by its name or the start of its id, as typed.
    Card(PathBuf, String),
    /// `ask` (Never send the key, V1.13.3): svrngs's answer to a route, posting the JSON given else a get, asked as the
    /// person, so any language can ask.
    Ask(String, Option<String>),
}

/// What `--program` (and its older spelling, `--kind`) and `--reads` want,
/// said alike.
const A_PROGRAM: &str = "a program's name: letters, digits, - and _ only";

/// Which of a keeper's two asks of a person in a group (U7): a closed set
/// (AGENTS 9), each posted to its own route on svrngs running here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoveKind {
    /// `remove`: the person out of the group.
    Remove,
    /// `handover`: the keeper's office to the person.
    Handover,
}

/// Parse `std::env::args()`. A wrong argument is an error string the caller
/// prints, never a guess at what was meant.
pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Verb, String> {
    let mut it = args.into_iter().skip(1);
    let Some(verb) = it.next() else {
        return Ok(Verb::Run);
    };
    if verb == "run" {
        let name = it
            .next()
            .ok_or("run wants a name: `svrngs run <name> --port <port> -- <command>` (or `--card <compose.yaml>`)")?;
        return Ok(Verb::RunApp(name, it.collect()));
    }
    if verb == "keep" {
        return Ok(Verb::Keep(it.next().unwrap_or_default(), it.collect()));
    }
    if verb == "rules" {
        let name = it.next().ok_or("rules wants a name: `svrngs rules <name> [--first on|off] [--cores <n>|none] [--memory <size>|none]`")?;
        return Ok(Verb::Rules(name, it.collect()));
    }
    #[cfg(windows)]
    if verb == "setup" {
        return windows::Setup::parse(it).map(Verb::Setup);
    }
    let mut positional: Option<String> = None;
    let mut person = None;
    let (mut origin, mut relays) = (None, Vec::new());
    let (mut name, mut kind, mut limit, mut refused) = (None, None, None, Vec::new());
    let mut upload = None;
    let mut reads = Vec::new();
    let mut declares = svrngs_node::lend::Declares::default();
    let (mut folder, mut groups, mut keys) = (None, Vec::new(), Vec::new());
    let (mut words, mut from) = (None, None);
    let mut asks = None;
    let (mut pid, mut token) = (None, None);
    let mut replace = false;
    let mut sign_in = false;
    let mut tells_origin = false;
    let mut readers = false;
    let mut carries = None;
    let mut alpn = None;
    let mut pair = None;
    let mut run = true;
    let mut device = false;
    let mut print = false;
    let mut preview = false;
    let (mut open, mut staging, mut here) = (false, false, None);
    let mut joined = None;
    let mut more = Vec::new();
    let (mut minutes, mut done, mut pause, mut stop) = (None, false, false, false);
    let (mut each, mut conditions) = (Vec::new(), Vec::new());
    let mut with = None;
    while let Some(arg) = it.next() {
        // Every valued flag is read here and refused one way, `not`; `--relay` and `--joined` only where they are
        // flags. A pattern, never split text (#147).
        let valued = match arg.as_str() {
            "--relay" => matches!(verb.as_str(), "new" | "link"),
            "--at" => verb == "relay",
            "--joined" => matches!(verb.as_str(), "remove" | "handover"),
            "--token" => verb == "approve",
            "--key" => verb == "unshare",
            "--from" => verb == "trust",
            "--for" => matches!(verb.as_str(), "mine" | "share"),
            "--with" => verb == "share",
            "--alpn" | "--pair" => verb == "share",
            "--as" | "--origin" | "--name" | "--program" | "--kind" | "--pid" | "--limit"
            | "--refuse" | "--upload" | "--reads" | "--sign-in" | "--folder" | "--group"
            | "--ask" | "--counts" | "--readings" | "--each" | "--at-least" | "--more-than" => true,
            _ => false,
        };
        let raw = match valued {
            true => it.next().ok_or_else(|| format!("{arg} wants a value"))?,
            false => String::new(),
        };
        let not = |what: &str| format!("{arg} `{raw}` is not {what}");
        match arg.as_str() {
            "--as" => {
                person = Some(Name::parse(&raw).map_err(|why| not(&format!("a name: {why}")))?)
            }
            "--origin" => {
                origin = Some(
                    Origin::parse(&raw).ok_or_else(|| not("an http(s) address without a '#'"))?,
                )
            }
            "--relay" if valued => {
                let url = format!("{}{raw}", if raw.contains("://") { "" } else { "https://" });
                relays.push(svrngs_node::relay::parse(&url).map_err(|_| not("a relay's address"))?);
            }
            "--name" if verb == "trust" => words = Some(raw),
            "--from" if valued => from = Some(raw),
            "--pair" if valued => pair = Some(device::PairCode::try_from(raw).map_err(|why| format!("--pair {why}"))?),
            "--alpn" if valued => alpn = Some(device::DeviceAlpn::try_from(raw).map_err(|why| format!("--alpn {why}"))?),
            "--name" => name = Some(lend_name(&raw).map_err(|why| format!("--name {why}"))?),
            "--program" | "--kind" => kind = Some(Program::parse(&raw).map_err(|_| not(A_PROGRAM))?),
            "--pid" => {
                let what = "a process and its start: <pid>@<start>";
                pid = Some(share::Pid::parse(&raw).ok_or_else(|| not(what))?);
            }
            "--limit" => {
                let what = "a number of people: 1 or more";
                limit = Some(raw.parse::<NonZeroU16>().map_err(|_| not(what))?);
            }
            "--refuse" => {
                refused.push(RefusedPath::parse(&raw).map_err(|_| not("a path: it starts with /"))?)
            }
            "--upload" => {
                let what = "an upload: a whole number of Mbit/s, 1 or more";
                upload = Some(Upload::from_mbit(raw.parse().map_err(|_| not(what))?));
            }
            "--reads" => reads.push(Program::parse(&raw).map_err(|_| not(A_PROGRAM))?),
            "--counts" => declares.measures.push(Program::parse(&raw).map_err(|_| not(A_PROGRAM))?),
            "--readings" => {
                let each = raw.split(',').map(|r| svrngs_node::lend::Reading::try_from(r.trim().to_string()));
                declares.readings.extend(each.collect::<Result<Vec<_>, _>>().map_err(|e| format!("--readings: {e}"))?);
            }
            "--each" => each.push(lend::Measure::typed(&raw).ok_or_else(|| not("an amount of what it counts: 10GB, or a number and its unit"))?),
            "--at-least" | "--more-than" => {
                let read = |(r, n): (&str, &str)| Some((lend::Reading::try_from(r.to_string()).ok()?, n.parse().ok()?));
                let read = raw.split_once('=').and_then(read);
                let (reading, n) = read.ok_or_else(|| not("a reading and a whole number: battery=20"))?;
                let bound = if arg == "--at-least" { lend::Bound::AtLeast(n) } else { lend::Bound::MoreThan(n) };
                conditions.push(lend::Condition { reading, bound });
            }
            "--sign-in" => {
                return Err("--sign-in is gone: svrngs no longer runs a program of yours to sign people in; sign-in with svrngs is the door's own".into())
            }
            "--folder" => folder = Some(raw),
            "--group" => groups.push(raw),
            "--key" if valued => keys.push(raw),
            "--ask" => {
                if raw.trim().is_empty() || raw.chars().any(char::is_control) {
                    return Err("--ask wants words: what an app receives from it".into());
                }
                asks = Some(raw);
            }
            "--joined" if valued => joined = Some(joined_of(&raw)?),
            "--token" if valued => token = Some(raw),
            "--for" if valued => {
                let span = ForSpan::parse(&raw).ok_or_else(|| not("a time: 7d, 1h, or 90m, up to a year"));
                minutes = Some(span?);
            }
            "--with" if valued => {
                let main = (raw != "none").then(|| lend_name(&raw).map_err(|why| format!("--with {why}")));
                with = Some(main.transpose()?.map_or(share::With::Alone, share::With::Main));
            }
            "--done" if verb == "mine" => done = true,
            "--pause" if verb == "share" => pause = true,
            "--stop" if verb == "share" => stop = true,
            "--no-run" if verb == "join" => run = false,
            "--device" if verb == "link" => device = true,
            "--print" if verb == "open" => print = true,
            "--plan" if verb == "share" => preview = true,
            "--sign-in-with-svrngs" if verb == "share" => sign_in = true,
            "--tells-origin" if verb == "share" => tells_origin = true,
            "--readers" if verb == "share" => readers = true,
            "--replace" if verb == "share" => replace = true,
            "--udp" | "--tcp" if verb == "share" => {
                let said = if arg == "--udp" { lend::Raw::Udp } else { lend::Raw::Tcp };
                if carries.replace(said).is_some() {
                    return Err("a port is lent as UDP or as TCP: give one of --udp and --tcp".into());
                }
            }
            "--open" if verb == "relay" => open = true,
            "--staging" if verb == "relay" => staging = true,
            // Unlisted in USAGE: plain HTTP, no certificate, for a relay on a local network with no internet, where
            // Let's Encrypt can't reach a name.
            "--at" if valued => {
                let what = "an address and port of this computer's, as 10.42.3.20:3340";
                here = Some(raw.parse::<SocketAddr>().map_err(|_| not(what))?);
            }
            "-h" | "--help" => return Ok(Verb::Help),
            other if other.starts_with('-') => return Err(format!("unknown argument `{other}`")),
            other if positional.is_none() => positional = Some(other.to_string()),
            other if matches!(verb.as_str(), "room" | "ask" | "check" | "trust") => more.push(other.to_string()),
            other => return Err(format!("unexpected argument `{other}`")),
        }
    }
    let group = groups.last().cloned();
    if person.is_some() && !matches!(verb.as_str(), "new" | "join") {
        return Err("--as is a `new` and `join` flag".into());
    }
    if origin.is_some() && !matches!(verb.as_str(), "new" | "link") {
        return Err("--origin is a `new` and `link` flag".into());
    }
    // What only a page takes, which --udp and --tcp refuse below.
    let page = !refused.is_empty() || upload.is_some() || !reads.is_empty();
    if (page
        || name.is_some()
        || kind.is_some()
        || limit.is_some()
        || asks.is_some()
        || (pid.is_some() && verb != "approve")
        || sign_in)
        && verb != "share"
    {
        return Err(
            "--name, --program, --pid, --limit, --refuse, --upload, --reads, --ask and --sign-in-with-svrngs are `share` flags"
                .into(),
        );
    }
    if matches!(verb.as_str(), "remove" | "handover") && folder.is_none() {
        let usage = format!("`svrngs {verb} <name> --group <group>`");
        let raw = positional.ok_or(format!("{verb} wants a name: {usage}"))?;
        let person = Name::parse(&raw).map_err(|why| format!("`{raw}` is not a name: {why}"))?;
        let group = group.ok_or(format!("{verb} wants --group: {usage}"))?;
        let kind = match verb.as_str() {
            "remove" => RemoveKind::Remove,
            _ => RemoveKind::Handover,
        };
        return Ok(Verb::Remove {
            kind,
            person,
            group,
            joined,
        });
    }
    if verb == "card" && folder.is_none() {
        let usage = "card wants a card's folder, then the group whose shelf it goes on: `svrngs card <folder> --group <group>`";
        let dir = positional.ok_or(usage)?;
        return Ok(Verb::Card(dir.into(), group.ok_or(usage)?));
    }
    match (verb.as_str(), folder, group) {
        ("share", Some(_), _) if preview => return Err("--plan reviews a port, not a folder".into()),
        ("share", Some(dir), _) if stop => {
            let dir = std::path::absolute(&dir).map_err(|e| format!("--folder `{dir}`: {e}"))?;
            return Ok(Verb::StopFolder(dir));
        }
        ("share", None, _) if stop => return Err("--stop stops sharing a folder: `svrngs share --folder <dir> --stop`".into()),
        ("share", Some(dir), Some(group)) => {
            let dir = std::path::absolute(&dir).map_err(|e| format!("--folder `{dir}`: {e}"))?;
            return Ok(Verb::Folder { dir, group });
        }
        ("share", Some(_), None) => {
            return Err("--folder takes --group: a folder is one group's".into())
        }
        ("share" | "unshare", None, _) | (_, None, None) => {}
        _ => return Err("--folder is a `share` flag, and --group a `share`, `unshare`, `remove` and `handover` one".into()),
    }
    // The lend a verb names first, as `svrngs <verb> <name>`.
    let lent = |verb: &str| {
        let usage = format!("{verb} wants a name: `svrngs {verb} <name>`");
        lend_name(positional.as_deref().ok_or(usage)?)
    };
    match verb.as_str() {
        "new" => {
            let raw = positional.ok_or("new wants a name: `svrngs new <name>`")?;
            let name = Name::parse(&raw).map_err(|why| format!("`{raw}` is not a name: {why}"))?;
            Ok(Verb::New {
                name,
                person,
                origin,
                relays,
            })
        }
        "join" => {
            let raw = positional.ok_or("join wants a link: `svrngs join <link>`")?;
            let whole = format!("`{raw}` is not a whole link; copy all of it, to the end");
            let link = svrngs_node::borrow::joining(&raw).map_err(|why| why.unwrap_or(whole))?;
            Ok(Verb::Join {
                link: Box::new(link),
                person,
                run,
            })
        }
        "link" => Ok(Verb::Link {
            group: positional.ok_or("link wants a group: `svrngs link <group>`")?,
            origin,
            device,
            relays,
        }),
        "share" if alpn.is_some() => {
            let others = carries.is_some() || page || asks.is_some() || sign_in || tells_origin;
            let lends_more = limit.is_some() || pid.is_some() || with.is_some() || !each.is_empty();
            let ends = minutes.is_some() || !conditions.is_empty();
            if others || lends_more || preview || readers || replace || pause || ends {
                return Err("a device is shared by its ticket with --alpn, --pair, --program, --name and --group alone".into());
            }
            let usage = "share wants the device's ticket: `svrngs share <ticket> --alpn <alpn> --group <group>`";
            let ticket = device::Ticket::try_from(positional.ok_or(usage)?)?;
            let kind = kind.unwrap_or(Program::parse("device").expect("a program's word"));
            let name = name.map_or_else(|| lend_name(kind.as_str()), Ok)?;
            let alpn = alpn.expect("an ALPN");
            let device = device::Device { ticket, alpn };
            Ok(Verb::ShareDevice(
                device::Asked {
                    device,
                    kind,
                    name,
                    groups: Vec::new(),
                    pair,
                },
                groups,
            ))
        }
        "share" if pair.is_some() => {
            Err("--pair pairs a device shared by its ticket: give --alpn too".into())
        }
        "share" => {
            if carries.is_some() && (page || asks.is_some() || sign_in || tells_origin) {
                return Err("--udp and --tcp lend a port as it is, with no paths, upload, reads, ask, sign-in or origin told: those are a page's".into());
            }
            let port = positional.ok_or("share wants a port: `svrngs share <port>`")?;
            Ok(Verb::Share(
                Share {
                    port: share::resolve_target(&port)?,
                    name,
                    kind,
                    limit,
                    refused,
                    upload,
                    reads,
                    declares,
                    asks,
                    sign_in,
                    readers,
                    raw: carries,
                    // Drawn from each `--group` in [`answer`]'s Share arm.
                    audience: Audience::Legacy,
                    pid,
                    replace,
                    tells_origin,
                },
                groups,
                preview,
                pause,
                with,
                (minutes, each, conditions),
            ))
        }
        "mine" if done && minutes.is_some() => Err("--for and --done: give one".into()),
        "mine" => Ok(Verb::Mine(lent("mine")?, (!done).then_some(minutes))),
        "leave" => Ok(Verb::Leave(
            positional.ok_or("leave wants a group: `svrngs leave <group>`")?,
        )),
        "accept" => Ok(Verb::Accept(
            positional.ok_or("accept wants a group: `svrngs accept <group>`")?,
        )),
        "unshare" if !(groups.is_empty() || keys.is_empty()) => Err(
            "--group takes groups away, and --key keys: run `svrngs unshare` once for each".into(),
        ),
        "unshare" => Ok(Verb::Unshare(lent("unshare")?, groups, keys)),
        "trust" => {
            let want = |what| {
                format!("trust wants {what}: `svrngs trust <lend> --name <group> --from <library>`, or `svrngs trust <lend> <key> --name <words>`")
            };
            let said = |w: &String| svrngs_node::borrow::said(w);
            let words = words
                .filter(said)
                .ok_or_else(|| want("--name, whose it is"));
            match (&positional, &more[..], from.filter(said)) {
                (Some(_), [key], None) => {
                    let key = lend::Signer::parse(key).map_err(|e| e.to_string())?;
                    Ok(Verb::Trust(lent("trust")?, key, words?))
                }
                (Some(_), [], Some(from)) => Ok(Verb::LendTo(lent("trust")?, words?, from)),
                _ => Err(want("a lend, then the key it opens to, or --from")),
            }
        }
        "borrow" => {
            let raw = positional
                .ok_or("borrow wants the link a library sent your group: `svrngs borrow <link>`")?;
            // Never printed back: what was given may be most of a secret.
            let not = "That is not a whole borrow link; copy all of it, to the end. A group's link joins with `svrngs join <link>`";
            Ok(Verb::Borrow(Box::new(
                svrngs_node::borrow::Borrow::parse(&raw).ok_or(not)?,
            )))
        }
        "approve" => Ok(Verb::Approve(lent("approve")?, pid, token)),
        "room" => {
            let first = positional.ok_or("room wants what to serve: `svrngs room <name>...`")?;
            let names = std::iter::once(first)
                .chain(more)
                .map(|raw| lend_name(&raw));
            Ok(Verb::Room(names.collect::<Result<_, _>>()?))
        }
        "relay" => {
            let at = match (here, positional) {
                (Some(_), _) if staging => return Err("--staging asks Let's Encrypt for a name's certificate, and a relay --at an address has none".into()),
                (Some(_), Some(raw)) => return Err(format!("a relay is at a name or --at an address, not both: `{raw}`")),
                (Some(addr), None) => relay::At::Here(addr),
                (None, raw) => {
                    let raw = raw.ok_or("relay wants the name it is reached at: `svrngs relay <name>`")?;
                    relay::At::Name { name: relay::name(&raw)?, staging }
                }
            };
            Ok(Verb::Relay(Relay { at, open }))
        }
        "open" => Ok(Verb::Open(positional, print)),
        "update" => Ok(Verb::Update),
        "version" | "--version" => Ok(Verb::Version),
        "restart" => Ok(Verb::Restart),
        "port" => {
            let raw = positional.ok_or("port wants a port: `svrngs port 7876`")?;
            let not = format!("`{raw}` is not a port: a number from 1024 to 65535");
            Ok(Verb::Port(raw.parse().map_err(|_| not)?))
        }
        "guide" => Ok(Verb::Guide),
        "check" => {
            let usage = "check wants an app's folder, then the folder of the version it follows, if any: `svrngs check <folder> [<earlier>]`; or the port a service of yours answers on: `svrngs check <port>`";
            let dir = positional.filter(|_| more.len() < 2).ok_or(usage)?;
            Ok(Verb::Check(dir.into(), more.pop().map(PathBuf::from)))
        }
        "ask" => {
            let usage = "ask wants a route on svrngs, then one JSON body or none: `svrngs ask /v1/groups`, or `svrngs ask <route> '<json>'` to post it there";
            let route = positional.filter(|r| r.starts_with('/')).ok_or(usage)?;
            // As http parses the request `api::asked` sends, so a route it
            // can't send is said here, never as svrngs not running.
            let unsent = "svrngs can't send this route as it's written: write each space in it as %20, and any other character a web address can't hold as % and its hex code, as in `svrngs ask '/v1/rail/log?namespace=my%20group'`";
            route.parse::<http::Uri>().map_err(|_| unsent)?;
            let json = |b: &String| serde_json::from_str::<serde_json::Value>(b).is_ok();
            match &more[..] {
                [] => Ok(Verb::Ask(route, None)),
                [body] if json(body) => Ok(Verb::Ask(route, Some(body.clone()))),
                _ => Err(usage.into()),
            }
        }
        "help" | "-h" | "--help" => Ok(Verb::Help),
        other => Err(format!("unknown command `{other}`")),
    }
}

/// `raw` as a lend's name, or the one refusal every verb that takes one
/// gives (`--name`, `unshare`, `room`).
fn lend_name(raw: &str) -> Result<LendName, String> {
    LendName::parse(raw)
        .map_err(|_| format!("`{raw}` is not a name: letters, digits, - and _ only"))
}

/// What `update` says of what it did, or `None` once the new svrngs is in place and restarts onto itself: the one
/// decider of both (tests/words.rs).
pub fn updated(outcome: update::Outcome) -> Option<String> {
    match outcome {
        update::Outcome::Current => Some("This computer has the latest svrngs.\n".into()),
        update::Outcome::Updated => None,
        update::Outcome::Packaged(words) => Some(format!("{words}\n")),
    }
}

/// The data dir: `$SVRNGS_DIR`, else `~/.svrngs`.
pub fn data_dir() -> Result<PathBuf, Refusal> {
    if let Some(dir) = std::env::var_os("SVRNGS_DIR").filter(|d| !d.is_empty()) {
        tracing::debug!(target: "cli", dir = ?dir, "cli: data dir from $SVRNGS_DIR");
        return Ok(PathBuf::from(dir));
    }
    let home = home().ok_or(Unjudged::NoDataDir)?;
    tracing::debug!(target: "cli", home = ?home, "cli: data dir ~/.svrngs");
    Ok(home.join(".svrngs"))
}

pub(crate) use svrngs_node::folder::home;

/// Hold `<root>/lock` for as long as the file lives: one svrngs per data
/// dir, so each group's record has one writer (RUST_ARCH 3).
pub fn claim(root: &Path) -> Result<File, Refusal> {
    svrngs_node::declared::secret_dir(root)
        .map_err(|e| Unjudged::DataDir(root.to_path_buf(), e))?;
    let path = root.join("lock");
    let file = File::create(&path).map_err(|e| Unjudged::DataDir(path.clone(), e))?;
    claim_file(path, file, || std::thread::sleep(A_MOMENT))
}

/// As long as a command's look at the lock lasts (`Here::ask`).
const A_MOMENT: Duration = Duration::from_millis(50);

/// The lock taken, retried once after `between` if held: a command peeks by taking it briefly, so a start finding it
/// held waits that out ([`A_MOMENT`]).
pub fn claim_file(path: PathBuf, file: File, between: impl FnOnce()) -> Result<File, Refusal> {
    let taken = file.try_lock().or_else(|_| {
        between();
        file.try_lock()
    });
    match taken {
        Ok(()) => {
            tracing::debug!(target: "cli", lock = %path.display(), "cli: data dir claimed");
            Ok(file)
        }
        Err(std::fs::TryLockError::WouldBlock) => {
            tracing::debug!(target: "cli", lock = %path.display(), "cli: refused — another svrngs holds the data dir");
            Err(Refused::Busy(path).into())
        }
        Err(std::fs::TryLockError::Error(e)) => Err(Unjudged::DataDir(path, e).into()),
    }
}

/// How this computer reaches the network (GROUP_RELAYS.md §7): [`MeetAt::N0`] n0's relays and lookup;
/// [`MeetAt::Svrngs`] [`DEFAULT_RELAY`], no lookup.
pub fn reach(at: MeetAt) -> RelayConfig {
    let relay_urls = match at {
        MeetAt::N0 => (n0_relays().urls::<Vec<RelayUrl>>().iter())
            .map(ToString::to_string)
            .collect(),
        MeetAt::Svrngs => vec![DEFAULT_RELAY.to_string()],
    };
    tracing::debug!(target: "cli", ?at, ?relay_urls, "cli: the build's relays, where this computer meets every group beside the group's own");
    RelayConfig {
        relay_urls,
        n0_services: at == MeetAt::N0,
        loopback_only: false,
    }
}

/// The whole program but `Help`: claim the data dir, load the key, start the node, do the verb, run until Ctrl-C;
/// `share` runs only if none is running.
pub async fn run(command: Verb, root: PathBuf, relay: &RelayConfig) -> Result<(), Refusal> {
    print!("{}", answer(command, &root, relay).await?);
    Ok(())
}

/// What [`run`] says of `verb` over `here`'s data dir, each ask answered as `here` answers, so a test asks a node's
/// routes in-process (CHECKS.md unit 7).
pub async fn answer(verb: Verb, here: &impl Here, relay: &RelayConfig) -> Result<String, Refusal> {
    // Install ring's crypto provider: built with aws-lc too, rustls picks neither and the ACME acceptor panics
    // (rustls-0.23.46 crypto/mod.rs:243-257).
    let _ = rustls::crypto::ring::default_provider().install_default();
    let root = here.root().to_path_buf();
    let said = match verb {
        Verb::Help => format!("{USAGE}\n"),
        Verb::Version => format!("svrngs {}\n", build()),
        Verb::Guide => svrngs_node::surface::GUIDE.to_string(),
        Verb::Check(dir, was) => {
            let port = dir.to_str().and_then(|p| share::target(p, |_| false).ok());
            let port = port.filter(|_| was.is_none() && !dir.exists());
            tracing::debug!(target: "cli", ?port, "cli: check — a port when no folder of that name is here, its service judged; else the folder");
            let mut report = match port {
                Some(port) => crate::check::check(port).await,
                None => return checked(&dir, was.as_deref()),
            };
            let lends = lend::all(&root).unwrap_or_default().into_iter().flatten();
            let shown = lends.filter(|l| l.terms.source.is_some() && l.port() == port);
            if let Some(lend) = shown.into_iter().next() {
                report.shown(&format!(
                    "{}'s code is shown to {}",
                    lend.name,
                    share::code::groups_of(&root, &lend)
                ));
            }
            match report.verdict() {
                crate::check::Verdict::Passed => report.to_string(),
                _ => return Err(Refusal::Check(report)),
            }
        }
        Verb::Card(dir, group) => card(&root, &dir, &group)?,
        Verb::Relay(asked) => relay::run(asked, &root).await.map(|()| String::new())?,
        Verb::Unshare(name, _, keys) if !keys.is_empty() => {
            untrust(&root, &name, &keys)?.to_string()
        }
        Verb::Unshare(name, groups, _) => unshare(here, &name, &groups).await?.to_string(),
        Verb::Trust(name, key, words) => trust(&root, &name, key, words)?.to_string(),
        Verb::Mine(name, minutes) => mine(&root, &name, minutes)?,
        Verb::LendTo(name, to, from) => lend_to(&root, relay, &name, to, from)?.to_string(),
        Verb::Borrow(link) => {
            let new = svrngs_node::borrow::keep(&root, &link);
            let new = new.map_err(|e| Unjudged::DataDir(root.join("borrowed"), e))?;
            let stopped = link.stopped(&root).then(|| link.said_stopped() + "\n");
            stopped.unwrap_or_else(|| Said::Borrowed(link, new).to_string())
        }
        Verb::Approve(name, pid, token) => approve_set(here, &name, (pid, token))?,
        Verb::Open(at, print) => open(here, at.as_deref(), print).await?,
        #[cfg(windows)]
        Verb::Setup(setup) => setup.install(&root).await?,
        Verb::Ask(route, body) => {
            let (status, text) = here.asked(&route, body).await?;
            tracing::debug!(target: "cli", route, status, "cli: ask — svrngs's answer printed, or its refusal said");
            if !(200..300).contains(&status) {
                let said: Option<serde_json::Value> = serde_json::from_str(&text).ok();
                let said = said.and_then(|s| Some(s["error"].as_str()?.to_string()));
                return Err(Refused::Asked(route, status, said.unwrap_or(text)).into());
            }
            let end = if text.ends_with('\n') { "" } else { "\n" };
            text + end
        }
        // Updated, the new svrngs restarts svrngs onto itself and says
        // so, as `svrngs restart`: this program, read before it is replaced.
        Verb::Update => match (program(&root), updated(update::apply(&root).await?)) {
            (_, Some(said)) => said,
            (new, None) => {
                let mut new = new?;
                // Windows replaces no running program: the new one's restart
                // is waited on. Unreached until it has a release (`platform_of`).
                #[cfg(unix)]
                let ran = new.arg("restart").exec();
                #[cfg(not(unix))]
                let ran = match new.arg("restart").status() {
                    Ok(status) if status.success() => return Ok(String::new()),
                    Ok(status) => std::io::Error::other(status.to_string()),
                    Err(error) => error,
                };
                Err(Refused::Stuck(ran.to_string()))?
            }
        },
        Verb::Restart => {
            let started = restart(&root, true).await?;
            came_up(here, started).await?
        }
        Verb::Port(asked) => port(here, asked).await?,
        Verb::RunApp(name, args) => run_app(here, name, &args).await? + "\n",
        Verb::Keep(port, args) => keep(here, &port, &args).await?,
        Verb::Rules(name, flags) => rules(here, name, &flags).await? + "\n",
        Verb::Folder { dir, group } => format!("{}\n", folder(here, dir, &group).await?),
        Verb::StopFolder(dir) => stop_folder(here, dir).await?,
        Verb::Remove {
            kind,
            person,
            group,
            joined,
        } => {
            let route = match kind {
                RemoveKind::Remove => REMOVALS_ROUTE,
                RemoveKind::Handover => HANDOVERS_ROUTE,
            };
            // Asked of svrngs running here at `route`, for the group named
            // as `link` names it: what happened, in a person's words.
            let seed = group_named(&root, &group)?;
            let asked = RemovalAsk {
                group: seed.id(),
                person: person.as_str().to_string(),
                joined,
            };
            let answer = here.ask(route, &asked).await?;
            let group = seed.name().clone();
            said(&seed, answer, |outcome| Said::Removal {
                group,
                person,
                outcome,
            })?
            .to_string()
        }
        Verb::Leave(ref group) | Verb::Accept(ref group) => {
            let route = match verb {
                Verb::Accept(_) => ACCEPTS_ROUTE,
                _ => LEAVES_ROUTE,
            };
            let seed = group_named(&root, group)?;
            let answer = here.ask(route, &LeaveAsk { group: seed.id() }).await?;
            let group = seed.name().clone();
            said(&seed, answer, |outcome| Said::Left { group, outcome })?.to_string()
        }
        Verb::ShareDevice(mut asked, groups) => {
            let (audience, names) = audience_of(&root, &groups)?;
            asked.groups = audience.ids().unwrap_or_default().to_vec();
            let answer = here.ask(device::ROUTE, &asked).await?;
            tracing::debug!(target: "cli", ok = answer.0, text = answer.1, "cli: share — a device by its ticket, asked of svrngs running here");
            let refused =
                |told: Option<Told>| Refused::Said(told.map_or(answer.1.clone(), |t| t.error));
            let shared: device::Shared = answered(&answer).map_err(refused)?;
            device_said(&shared, &asked, names.into_values().collect())
        }
        Verb::Share(mut asked, groups, preview, pause, with, (span, each, mut conditions)) => {
            let known = share::well_known_kind(asked.port);
            // Grouping a lend unnamed names the one lent on this port, else `<main>-<port>`: the row a friend on an
            // older svrngs sees (GIVE §6.1).
            if let (Some(with), None) = (&with, &asked.name) {
                let source = asked
                    .raw
                    .map_or(Source::Port(asked.port), |r| Source::Raw(r, asked.port));
                let mut lent = lend::all(&root).into_iter().flatten().flatten();
                asked.name = match (lent.find(|l| l.source == source), with) {
                    (Some(lent), _) => Some(lent.name),
                    (None, share::With::Main(main)) => {
                        Some(share::companion_name(main, asked.port)?)
                    }
                    (None, share::With::Alone) => None,
                };
            }
            let kind = || LendName::parse(share::kind_of(&asked, known.clone())?.as_str()).ok();
            let named = asked.name.clone().or_else(kind);
            let had = named.as_ref().and_then(|n| lend::read(&root, n).ok()?);
            let main = named
                .as_ref()
                .map(|n| share::set_of(&root, (n, had.as_ref()), with.as_ref()));
            let main = main.transpose().map_err(share::ShareRefusal::Set)?;
            let main = main.flatten();
            // A lend grouped or let go is the program it was; a new companion, its main's.
            let program = had.as_ref().or(main.as_ref()).filter(|_| with.is_some());
            asked.kind = asked
                .kind
                .take()
                .or_else(|| program.map(|l| l.kind.clone()));
            // Published in the set it was in, then moved by `lend::regroup`, as the home page moves it: one decider.
            let was = had.as_ref().and_then(|h| h.terms.part_of.clone());
            let now = main.as_ref().map(|m| m.name.clone());
            if let (Some(set), Some(name)) = (now.as_ref().or(was.as_ref()), &named) {
                if !groups.is_empty() || asked.limit.is_some() || span.is_some() {
                    return Err(share::ShareRefusal::Follows(name.clone(), set.clone()).into());
                }
                asked.limit = main.as_ref().or(had.as_ref()).and_then(|l| l.terms.limit);
            }
            let pauses = named
                .as_ref()
                .and_then(|n| lend::pauses(&root, n, asked.limit));
            if let Some(words) = pauses.filter(|_| !pause) {
                return Err(Refused::Said(format!("{words} Run it again with --pause.")).into());
            }
            // A lend already made keeps its groups where none is named, so a forgotten flag closes nothing; a new one
            // has none. A companion's are its main's.
            let held = main.as_ref().or(had.as_ref().filter(|_| groups.is_empty()));
            let kept = held.and_then(|l| l.terms.audience.ids().map(<[_]>::to_vec));
            tracing::debug!(target: "cli", port = asked.port, ?kept, main = ?main.as_ref().map(|m| &m.name), "cli: share — the groups a lend already made keeps, where no group is named, or its main's; none for a new one, lent to no one yet");
            let groups = kept.unwrap_or(groups);
            let chosen = || audience_of(&root, &groups);
            let (audience, names) = chosen()?;
            asked.audience = audience;
            let claimed = if preview {
                let path = root.join("lock");
                let file =
                    present(File::open(&path)).map_err(|e| Unjudged::DataDir(path.clone(), e))?;
                let claimed =
                    file.map(|file| claim_file(path, file, || std::thread::sleep(A_MOMENT)));
                claimed.transpose()
            } else {
                claim(&root).map(Some)
            };
            let terms = match (&claimed, share::kind_of(&asked, known.clone())) {
                (Err(Refusal::Refused(Refused::Busy(_))), Some(kind)) => {
                    Some(terms_of(here, &kind, &groups).await?)
                }
                (claimed, kind) => {
                    tracing::debug!(target: "cli", busy = claimed.is_err(), ?kind, "cli: share — no group's terms asked: svrngs is not running here to read them, or no program is named");
                    None
                }
            };
            let theirs = terms.as_ref().map_or("", |(t, _)| *t);
            let mut lend = share::lend_of(&asked, known, theirs)?;
            lend.terms.part_of = was.clone();
            // `--for`: its end, from this computer's clock now; with no clock, one long past, so it is lent to nobody.
            lend.terms.ends = span
                .map(|m| svrngs_node::door::unix_now().unwrap_or(0) + 60 * i64::from(m.minutes()));
            // What its service says of itself, as the home page reads it; then its lender's amounts and conditions,
            // a condition's number in the unit it shows.
            let itself = match asked.raw {
                None => here.says_itself(asked.port).await,
                Some(_) => Ok(None),
            };
            if let Some(itself) = itself.map_err(Refused::Said)? {
                itself.onto(&mut lend.terms);
            }
            for c in &mut conditions {
                let shown = lend
                    .terms
                    .declares
                    .shown
                    .iter()
                    .find(|s| s.reading == c.reading);
                let (lend::Bound::AtLeast(n) | lend::Bound::MoreThan(n)) = &mut c.bound;
                *n = n.saturating_mul(shown.map_or(1, |s| s.per.get()));
            }
            if !lend.bound(each, conditions) {
                let units: Vec<_> = lend.counts().iter().map(|m| m.unit().0).collect();
                let units = Some(units.join(", ")).filter(|u| !u.is_empty());
                return Err(Refused::Said(format!(
                    "{} doesn't count or read that, so nothing was changed. It counts {}.",
                    lend.name,
                    units.unwrap_or("nothing".into())
                ))
                .into());
            }
            let terminal = here.terminal();
            if !(preview || terminal) && claimed.is_ok() {
                tracing::debug!(target: "cli", "cli: share — refused: no terminal, and no svrngs running here to take it, so none is started that would never return");
                return Err(Unjudged::NotRunning.into());
            }
            let asks = share::asks_paths(&lend.kind, asked.raw);
            if asks {
                let by = terms.as_ref().map_or("", |(_, by)| by.as_str());
                keep_back(here, &mut lend, terminal && !preview, (by, asked.port))?;
            }
            let availability = if !(preview || terminal) {
                Availability::ThisRun
            } else {
                Availability::Keep
            };
            let raw = asked.raw.unwrap_or(Raw::Tcp);
            let read =
                |pid: Option<share::Pid>| here.answering(raw, asked.port, pid.map(|p| p.pid));
            let intent = |lend, groups| run::Share {
                dir: &root,
                lend,
                terms: plan::Terms::of(groups, lend, availability),
                pid: asked.pid,
                replace: asked.replace,
                contract: theirs,
                pauses: pause,
                app: None,
                door: if availability == Availability::Keep
                    && login::entry(&home().unwrap_or_default(), &root) == Entry::Here
                {
                    run::door_return(None)
                } else {
                    plan::Return::Unknown
                },
            };
            let (observed, witness) = intent(&lend, names).observe(read)?;
            let reviewed = plan::plan(&observed).expect("share names its audience");
            let set = share::set_changed(
                &root,
                (&lend.name, &lend.terms.audience),
                had.as_ref(),
                main.as_ref(),
            );
            let words = set + &share_review(&reviewed, &witness.answers);
            if preview {
                return Ok(words);
            }
            let prompt = format!("{words}Type y, then press Enter: ");
            if terminal && !said_yes(here, &lend.name, &prompt)? {
                return Ok("Nothing was changed.\n".into());
            }
            let mut lend = lend.clone();
            if !lend.terms.sends.is_empty() && !sends_said(here, &lend)? {
                lend.terms.sends.clear();
            }
            let accounts = share::accounts_of(&lend.kind, theirs);
            let client = asked.sign_in.then(svrngs_node::oidc::client).transpose()?;
            if let Some(client) = &client {
                tracing::debug!(target: "cli", lend = %lend.name, "cli: share — it signs people in with svrngs: a client id and secret made for its app form");
                lend.terms.sign_in_with_svrngs = Some(client.clone());
            }
            let secret = if share::adds_headers(&lend, theirs) {
                here.prompt(&lend.name, &format!("If {} takes a password on each request, paste what it takes in its Authorization header, then press Enter (Enter alone for none): ", lend.name), false)?
            } else {
                tracing::debug!(target: "cli", lend = %lend.name, ?accounts, "cli: share — no password asked: it signs each person in, with svrngs, with accounts its lender makes (Accounts) or from the door's header (Header), or it is raw");
                None
            };
            let current = intent(&lend, chosen()?.1);
            let (observed, witness) = current.observe(read)?;
            let secret_header =
                lend::Credentials::Replace(secret.as_deref().map(|s| (lend::SECRET_HEADER, s)));
            let Some(report) = run::confirm(&reviewed.token, &observed, |ready| {
                current.execute(ready, &witness, secret_header)
            }) else {
                let mut words = plan::REVIEW_AGAIN.to_string();
                if let Some(review) = plan::plan(&observed) {
                    words += "\n";
                    words += &share_review(&review, &witness.answers);
                }
                return Err(Refused::Said(words).into());
            };
            let line = reviewed.report_words(&report);
            if !matches!(report, Done::Published { .. }) {
                return Err(Refused::Said(line).into());
            }
            let unmoved = unkept(&lend.name, "keeps the set it was in");
            let moved = with.as_ref().map(|_| lend::regroup(&root, &lend.name, now));
            moved.transpose().map_err(unmoved)?;
            eprintln!("{line}");
            eprint!("{}", also_listens(here, &lend, &witness.answers));
            if let Some((theirs, _)) = terms.as_ref().filter(|_| asks && terminal) {
                offer_terms(here, &lend, theirs)?;
            }
            let mut lend = lend::read(&root, &lend.name)
                .ok()
                .flatten()
                .ok_or_else(|| Unjudged::Keep(lend.name.to_string()))?;
            lend.terms.links = svrngs_node::described::keep(&root, &lend).await;
            share::code::asked(here, &root, &lend, &witness.answers)?;
            if asked.readers {
                share_readers(here, &lend, (asked.port, theirs)).await?;
            }
            let sharing = Said::Shared {
                open: open_to(&root, &lend),
                lend: Box::new(lend),
                answers: witness.answers,
                secret: secret.is_some(),
                accounts,
                client,
                issuer: None,
                terms,
            };
            match claimed {
                Err(Refusal::Refused(Refused::Busy(lock))) => {
                    tracing::debug!(target: "cli", lock = %lock.display(), "cli: share — svrngs runs here already, and reads the lend from its declaration");
                    let api = svrngs_node::api::kept_address(&root)?.ok_or(Unjudged::NotRunning)?;
                    format!("{}{RUNNING}", issued(sharing, api))
                }
                claimed => {
                    let claimed = claimed?.expect("the share is not a preview");
                    return start(Verb::Run, root, relay, claimed, Some(sharing)).await;
                }
            }
        }
        // At a terminal, bare `svrngs` is someone opening svrngs; with none,
        // as launchd, systemd and `restart` run it, it is svrngs running.
        Verb::Run if here.terminal() => open(here, None, false).await?,
        other => match (claim(&root), other) {
            (Err(Refusal::Refused(Refused::Busy(_))), Verb::Run) => {
                let api = svrngs_node::api::kept_address(&root)?.ok_or(Unjudged::NotRunning)?;
                let home = svrngs_node::home::address(api.port());
                tracing::debug!(target: "cli", %home, "cli: run — local home reminder");
                format!("svrngs is already running. Your home page is at {home}\nRun `svrngs open` to open it in your browser.\n")
            }
            (
                Err(Refusal::Refused(Refused::Busy(lock))),
                verb @ (Verb::Room(_) | Verb::Join { .. } | Verb::New { .. } | Verb::Link { .. }),
            ) => {
                tracing::debug!(target: "cli", lock = %lock.display(), "cli: svrngs runs here already, so it is asked");
                asked(here, verb, relay).await?
            }
            (claimed, other) => return start(other, root, relay, claimed?, None).await,
        },
    };
    Ok(said)
}

/// `check`: what the app at `dir` breaks of the app policy (EXTENSION_POINT.md §7) and svrngs-db's schema rules, by
/// file and line; refused if any.
fn checked(dir: &Path, was: Option<&Path>) -> Result<String, Refusal> {
    let shown = dir.display();
    let none = |d: &Path| {
        format!(
            "{} holds no index.html: an app is a folder with an index.html in it",
            d.display()
        )
    };
    let found = svrngs_node::folder::check::check(dir).ok_or(Refused::Said(none(dir)))?;
    let mut said: Vec<_> = (found.iter())
        .map(|(file, line, r)| format!("{file}:{line}: {}", r.words()))
        .collect();
    let schema = |d: &Path| {
        let read = present(std::fs::read_to_string(d.join(svrngs_db::SCHEMA)));
        read.map_err(|e| Refused::Said(format!("{}'s schema.sql can't be read: {e}", d.display())))
    };
    let earlier = was.map(|w| {
        w.join("index.html")
            .is_file()
            .then_some(w)
            .ok_or(Refused::Said(none(w)))
    });
    let earlier = earlier.transpose()?.map(schema).transpose()?.flatten();
    let made = schema(dir)?.map(|s| svrngs_db::check(&s, earlier.as_deref()));
    tracing::debug!(target: "cli", dir = %shown, page = said.len(), schema = ?made, follows = earlier.is_some(), "cli: check — the page held to the policy, and its schema.sql to svrngs-db's rule");
    if let Some(Err(r)) = &made {
        said.push(format!("schema.sql: {r}"));
    }
    let fix = "this page asks for what apps can't load, so it won't work as it is";
    if !said.is_empty() {
        return Err(Refused::Said(format!("{fix}:\n{}", said.join("\n"))).into());
    }
    let tables = made.and_then(Result::ok).unwrap_or_default();
    let named = |files: &[String]| -> String {
        files
            .iter()
            .map(|f| format!(" {f} names a file."))
            .collect()
    };
    let each = tables.into_iter().map(|(t, owned, files)| match owned {
        true => format!(" {t}, each row its person's own.{}", named(&files)),
        false => format!(" {t}, any member's to change.{}", named(&files)),
    });
    let each: String = each.collect();
    let each = (!each.is_empty()).then(|| format!(" Its database's tables:{each} A column you add stays in every copy of your group for good, so try a new one in a group of your own first."));
    Ok(format!(
        "Nothing in {shown} that apps can't load.{}\n",
        each.unwrap_or_default()
    ))
}

/// `svrngs card`: the card in `dir` (its compose.yaml) put on Give's shelf in `group`'s folder here, which carries it
/// to the group (`folder::shelve`).
fn card(root: &Path, dir: &Path, group: &str) -> Result<String, Refusal> {
    let seed = group_named(root, group)?;
    let kind = dir.file_name().unwrap_or_default().to_string_lossy();
    let text = std::fs::read_to_string(dir.join("compose.yaml"));
    let text = text.map_err(|e| Refused::Said(format!("{} holds no compose.yaml it can read ({e}): a card is a folder with its compose.yaml in it", dir.display())))?;
    let title = svrngs_node::folder::shelve(root, &seed, &kind, &text).map_err(Refused::Said)?;
    let name = seed.name();
    Ok(format!("{title} is on Give's shelf in {name}. Each person in {name} keeps it on their computer once they say yes on their home page.\n"))
}

/// `share --folder --group`, asked of the running node: it alone writes this computer's acts, as the journal's next
/// index is its process's.
async fn folder(here: &impl Here, dir: PathBuf, reference: &str) -> Result<String, Refusal> {
    let group = group_named(here.root(), reference)?.id();
    let asked = FolderAsk { dir, group };
    let (ok, text) = here.ask("/v1/folders", &asked).await?;
    tracing::debug!(target: "cli", ?asked, ok, "cli: the folder's ask answered");
    ok.then_some(text.clone())
        .ok_or(Refused::Folder(text).into())
}

/// `share --folder --stop`, asked of the running node: this computer stops sharing `dir`, its files kept, the group's
/// copies untouched.
async fn stop_folder(here: &impl Here, dir: PathBuf) -> Result<String, Refusal> {
    let asked = FolderStop { dir: dir.clone() };
    let (ok, text) = here.ask(svrngs_node::folder::STOP_ROUTE, &asked).await?;
    tracing::debug!(target: "cli", dir = %dir.display(), ok, "cli: the folder's stop answered");
    let read = serde_json::from_str(&text).ok().filter(|_| ok);
    let stopped: serde_json::Value = read.ok_or(Refused::Folder(text))?;
    let id = stopped["group"].as_str().unwrap_or_default();
    let group = called(&group::groups(here.root()), id);
    let dir = dir.display();
    Ok(format!("This computer no longer shares {dir}. Its files stay here, and nothing changed on anyone else's computer. To share it again: svrngs share --folder {dir} --group {group}\n"))
}

/// `svrngs room`: the lends `names` names turned on for the room by svrngs running here ([`room::ROUTE`]), and the room
/// then; else its refusal.
async fn room(here: &impl Here, names: Vec<LendName>) -> Result<Said, Refusal> {
    let answer = here.ask(room::ROUTE, &room::RoomAsk::Names(names)).await?;
    tracing::debug!(target: "cli", ok = answer.0, text = answer.1, "cli: room — svrngs running here answered");
    let refused = |told: Option<Told>| Refused::Said(told.map_or(answer.1.clone(), |t| t.error));
    answered(&answer)
        .map(Said::Room)
        .map_err(|told| refused(told).into())
}

/// What `share <ticket>` says: where the device is lent and reached here, the key it must let in, and once if it lets in
/// anyone.
fn device_said(shared: &device::Shared, asked: &device::Asked, groups: Vec<String>) -> String {
    use device::Admits::{Lets, Off, Refuses};
    let (name, port, key) = (&shared.name, shared.port, &shared.key);
    let to = Some(groups.join(", ")).filter(|g| !g.is_empty());
    let to = to.unwrap_or_else(|| "no one yet".into());
    let (id, alpn) = (asked.device.short(), asked.device.alpn.as_str());
    let mut said =
        format!("You lend {name} to {to}: the device {id} on {alpn}, reached by its own key.\n");
    said += &format!(
        "On this computer it answers at 127.0.0.1:{port}. Check it with `svrngs check {port}`.\n"
    );
    said += match shared.this_computer {
        Lets => "The device lets this computer in.\n".to_string(),
        Refuses => format!("The device doesn't let this computer in yet. Set it to let in this key:\n  {key}\n"),
        Off => format!("The device didn't answer now; it opens once it's on. Set it to let in this key:\n  {key}\n"),
    }
    .as_str();
    match &shared.anyone {
        Ok(Lets) => said += &format!("This device lets in anyone who has its ticket. Keep the ticket private, or set it to let in only this computer: {key}\n"),
        Ok(Refuses | Off) => {}
        // The lend stands; only this check didn't run, so the person is told it is unknown and how to try again.
        Err(why) => said += &format!("svrngs couldn't check whether this device lets in anyone who has its ticket ({why}). It is lent all the same; share it again to check.\n"),
    }
    said
}

/// What svrngs running here refuses with ([`answered`]): its words, and
/// their kind, where its route says one.
#[derive(serde::Deserialize)]
struct Told {
    error: String,
    #[serde(default)]
    kind: String,
}

/// An answer of svrngs running here, read as what it answers; else its
/// refusal, `None` where it answered neither, as an older build does.
fn answered<T: serde::de::DeserializeOwned>(
    (ok, text): &(bool, String),
) -> Result<T, Option<Told>> {
    let read = serde_json::from_str(text).ok().filter(|_| *ok);
    read.ok_or_else(|| serde_json::from_str(text).ok())
}

/// svrngs's answer to a removal, hand-on or leave in `seed`'s group, worded by `said`; only a success outcome
/// (removal.rs `Outcome`) is done.
fn said(
    seed: &Seed,
    (ok, text): (bool, String),
    said: impl FnOnce(Outcome) -> Said,
) -> Result<Said, Refusal> {
    let outcome: Outcome = serde_json::from_str(&text).map_err(|e| {
        tracing::debug!(target: "cli", error = %e, text = %text, "cli: refused — svrngs running here answered no outcome");
        Unjudged::Unchanged(seed.name().clone())
    })?;
    tracing::debug!(target: "cli", group = %seed.id(), ?outcome, ok, "cli: a removal, hand-on or leave asked");
    match outcome {
        _ if ok => Ok(said(outcome)),
        Outcome::Fault => Err(Unjudged::Unchanged(seed.name().clone()).into()),
        _ => Err(Refused::Said(said(outcome).to_string().trim_end().to_string()).into()),
    }
}

/// `svrngs open`: a one-time home page address with a code (give-session), opened or printed. Any account sees args;
/// only this account's browser enters.
async fn open(here: &impl Here, at: Option<&str>, print: bool) -> Result<String, Refusal> {
    let asked = serde_json::json!({ "at": at });
    let (ok, text) = here.ask(OPEN_ROUTE, &asked).await?;
    let open: Option<serde_json::Value> = serde_json::from_str(&text).ok().filter(|_| ok);
    let at = open.and_then(|o| Some(o["open"].as_str()?.to_string()));
    let at = at.ok_or_else(|| Unjudged::Unopened(text.trim().into()))?;
    let opened = !print && here.browse(at.as_ref());
    tracing::debug!(target: "cli", opened, print, "cli: open — the home page, with a code for its session, given to the browser, else shown");
    Ok(match opened {
        true => "Your home page is open in your browser.\n".into(),
        false => format!("Open this in your browser within a minute: {at}\n"),
    })
}

/// `port`: `asked` checked, kept as where svrngs listens, then svrngs restarted there; refused, the choice stays byte
/// for byte.
async fn port(here: &impl Here, asked: u16) -> Result<String, Refusal> {
    let root = here.root();
    let lent = lend::all(root).and_then(|all| all.into_iter().collect::<Result<Vec<_>, _>>());
    let lent = lent.map_err(|e| Unjudged::PortsUnread(e.to_string()))?;
    let played = svrngs_node::play::ports(root).map_err(Unjudged::PortsUnread)?;
    let bound = svrngs_node::api::kept_address(root)?.map(|a| a.port());
    let lends = lent.iter().find(|l| l.port() == NonZeroU16::new(asked));
    let at = SocketAddr::new(svrngs_node::api::DEFAULT.ip(), asked);
    let unmoved = match (lends, played.into_iter().find(|(_, p)| *p == asked)) {
        _ if asked < 1024 => Some(Unmoved::Range(asked)),
        (Some(lend), _) => Some(Unmoved::Lent(asked, lend.name.clone())),
        (_, Some((name, _))) => Some(Unmoved::Connect(asked, name)),
        // Where svrngs listens now, or last did, is its own to take again.
        _ if bound == Some(asked) => None,
        _ => match svrngs_node::api::bind(at).await {
            Ok(_probe) => None,
            Err(ApiError::Taken(_)) => Some(Unmoved::Taken(asked, holder(asked).await)),
            Err(e) => return Err(e.into()),
        },
    };
    tracing::debug!(target: "cli", asked, ?bound, ?unmoved, "cli: port — refused by range, a lend, Connect or a holder, else kept and svrngs restarted there");
    if let Some(unmoved) = unmoved {
        return Err(Refused::from(unmoved).into());
    }
    svrngs_node::api::write_address(root, svrngs_node::api::CHOSEN_FILE, at)?;
    let mut said = came_up(here, restart(root, true).await?).await?;
    let now = svrngs_node::api::kept_address(root)?.map_or(asked, |a| a.port());
    said += &format!("Your home page is at {}\n", svrngs_node::home::address(now));
    let signs = lent
        .iter()
        .filter(|l| l.terms.sign_in_with_svrngs.is_some());
    for name in signs.map(|l| l.name.as_str()) {
        let issuer = svrngs_node::oidc::issuer(now, name);
        said += &format!("{name} signs people in with svrngs at {issuer} now: set that as its issuer in the app.\n");
    }
    Ok(said)
}

/// Where `open` asks svrngs for an open, which starts svrngs where none
/// runs ([`Here::asked`]).
const OPEN_ROUTE: &str = "/v1/open";

/// One line, once svrngs over `here`, `started` just now, answers as this
/// build ([`Here::asked`], [`up`]); else why not.
async fn came_up(here: &impl Here, started: Started) -> Result<String, Refusal> {
    let asked = async || match here.asked("/v1/groups", None).await {
        Err(Refusal::Unjudged(Unjudged::NotRunning)) => None,
        asked => Some(asked),
    };
    up(here.root(), started, asked).await??;
    let elsewhere = elsewhere(here.root()).await;
    Ok(format!("svrngs {} is running.\n{elsewhere}", build()))
}

/// What svrngs over `root` says when it listens elsewhere this run than chosen, naming the holder (home.rs `elsewhere`);
/// else nothing.
async fn elsewhere(root: &Path) -> String {
    let chosen = svrngs_node::api::read_address(&root.join(svrngs_node::api::CHOSEN_FILE));
    let bound = svrngs_node::api::kept_address(root);
    tracing::debug!(target: "cli", ?chosen, ?bound, "cli: where svrngs listens this run, said where it is not its choice");
    let (Ok(Some(chosen)), Ok(Some(bound))) = (chosen, bound) else {
        return String::new();
    };
    let (chosen, bound) = (chosen.port(), bound.port());
    if chosen == bound {
        return String::new();
    }
    let said = svrngs_node::home::elsewhere(chosen, bound, holder(chosen).await.as_deref());
    said.map_or_else(String::new, |(said, run)| format!("{said} `{run}`\n"))
}

/// What holds TCP `port` on this computer, as a person reads it; none where it can't be read.
async fn holder(port: u16) -> Option<String> {
    let read =
        move || svrngs_node::uid::answering(lend::Raw::Tcp, port, None).map(Answering::holder);
    let read = tokio::task::spawn_blocking(read).await;
    read.ok().and_then(Result::ok).flatten()
}

/// What [`restart`] left starting, for [`up`] to watch: the login entry, a hand-started child, or one already starting.
/// Task Scheduler may accept early.
enum Started {
    Entry(Command),
    ByHand(std::process::Child),
    Already,
    #[cfg(any(windows, test))]
    Scheduled,
}

/// How long [`up`] waits on a svrngs that is alive and has not answered,
/// the one wait here that a clock ends: ten times the slowest start seen.
const START_CEILING: u32 = 300;

/// What `asked` gives once svrngs answers, waited by what `started` is doing, not a clock; a stop ends it at once.
/// [`START_CEILING`] bounds a live one.
async fn up<T>(
    root: &Path,
    mut started: Started,
    mut asked: impl AsyncFnMut() -> Option<T>,
) -> Result<T, Refusal> {
    let (limit, waiting) = (u64::from(START_CEILING), "it is running and");
    #[cfg(any(windows, test))]
    let (limit, waiting) = match &started {
        Started::Scheduled => (PROVE_WITHIN.as_secs(), "the Windows sign-in task"),
        _ => (limit, waiting),
    };
    let log = root.join(LOG);
    let last = |lines: usize| {
        let said = std::fs::read_to_string(&log).unwrap_or_default();
        let from = said.lines().count().saturating_sub(lines);
        said.lines().skip(from).collect::<Vec<_>>().join("\n")
    };
    for tick in 0.. {
        if let Some(answer) = asked().await {
            return Ok(answer);
        }
        let waited = tick / 10;
        if tick % 50 == 0 {
            eprintln!("svrngs is starting ({waited} s). {}", last(1));
        }
        let said = |how: std::process::Output| String::from_utf8_lossy(&how.stdout).into_owned();
        let stopped = match &mut started {
            Started::ByHand(svrngs) => svrngs.try_wait().ok().flatten().map(|s| s.to_string()),
            Started::Entry(how) => how.output().ok().and_then(|how| login::stopped(&said(how))),
            Started::Already => claim(root).is_ok().then(|| "it let go of its data".into()),
            #[cfg(any(windows, test))]
            Started::Scheduled => None,
        };
        tracing::debug!(target: "cli", waited, ?stopped, "cli: start — svrngs has not answered yet, and whether what was started is still alive");
        let pending = match stopped {
            Some(how) => format!("it stopped as it started ({how})"),
            None if waited < limit => {
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }
            None => format!("{waiting} had not answered after {waited} seconds"),
        };
        return Err(
            Refused::Stuck(format!("{pending}. {} ends:\n{}", log.display(), last(5))).into(),
        );
    }
    unreachable!("the wait ends by an answer, a stop or its ceiling")
}

#[cfg(test)]
#[path = "cli_tests.rs"]
mod tests;

/// `tried` again every 100 ms until it gives something, for as long as a
/// proof is waited for ([`PROVE_WITHIN`]): what it gave, or none in time.
async fn within<T>(mut tried: impl AsyncFnMut() -> Option<T>) -> Option<T> {
    for _ in 0..PROVE_WITHIN.as_millis() / 100 {
        if let Some(given) = tried().await {
            return Some(given);
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    None
}

/// How long [`restart`] waits on launchd or systemd for one ask: past systemd's 90 s `DefaultTimeoutStopSec`. A
/// backstop only.
const ASKED_CEILING: Duration = Duration::from_secs(120);

/// Whether `manager` took `how`, waited up to `ceiling` with ticks; past it, refused with how to see why
/// ([`Refused::Unreturned`]). Signals nothing (N1).
async fn ask(manager: &str, how: &[&str], ceiling: Duration) -> Result<bool, Refusal> {
    let asked = format!("{manager} {}", how.join(" "));
    let quiet = std::process::Stdio::null;
    let mut manager = tokio::process::Command::new(manager);
    let mut child = manager.args(how).stdout(quiet()).stderr(quiet()).spawn();
    let (tick, mut waited) = (Duration::from_secs(5).min(ceiling), Duration::ZERO);
    let done = loop {
        let Ok(child) = &mut child else { break false };
        if let Ok(done) = tokio::time::timeout(tick, child.wait()).await {
            break done.is_ok_and(|status| status.success());
        }
        waited += tick;
        if waited >= ceiling {
            tracing::debug!(target: "cli", asked, ?waited, "cli: restart — what keeps svrngs at login had not answered by the ceiling, so the command is refused");
            return Err(Refused::Unreturned(asked, waited.as_secs()).into());
        }
        let waited = waited.as_secs();
        eprintln!("svrngs is waiting on `{asked}` ({waited} s), which has not returned.");
    };
    tracing::debug!(target: "cli", asked, done, ?child, ?waited, "cli: restart — what keeps svrngs at login took the ask or not, or could not be asked");
    Ok(done)
}

/// Where svrngs started apart from a terminal writes what it says
/// ([`restart`]), as the login service's svrngs does.
pub(crate) const LOG: &str = "svrngs.log";

/// What [`restart`] marks the svrngs it starts by hand with, which nothing
/// else starts again, so it starts the one an update puts in its place.
const BY_HAND: &str = "SVRNGS_BY_HAND";

/// Execs this hand-started svrngs into its replacement by `argv`, never `current_exe` (Linux says deleted); fds close
/// on exec. Windows: a separate start.
fn again(argv: &[std::ffi::OsString]) {
    let [program, args @ ..] = argv else { return };
    let mut svrngs = Command::new(program);
    #[cfg(unix)]
    let tried = std::os::unix::process::CommandExt::exec(svrngs.args(args));
    #[cfg(windows)]
    let tried = std::os::windows::process::CommandExt::creation_flags(
        svrngs.args(args).arg("restart"),
        0x0208,
    )
    .spawn();
    tracing::warn!(target: "cli", ?tried, "cli: the svrngs an update put in place of this one, started by hand, not started in its place by exec, or started apart on Windows");
}

/// svrngs over `root` started, or with `stop` restarted: via launchd or systemd where it keeps svrngs at login, else
/// detached by hand once the old stops.
async fn restart(root: &Path, stop: bool) -> Result<Started, Refusal> {
    // launchd's domain, the data dir's owner's; asked only on a Mac.
    #[cfg(unix)]
    let uid = std::fs::metadata(root).map_or(0, |dir| std::os::unix::fs::MetadataExt::uid(&dir));
    #[cfg(not(unix))]
    let uid = 0;
    let home = home().unwrap_or_default();
    let (domain, file) = (format!("gui/{uid}"), login::file(&home));
    let (label, at) = (job::label(LOGIN_AGENT), file.to_string_lossy());
    let gui = format!("{domain}/{label}");
    // The entry loaded, so it runs now and at each login.
    let load: &[&str] = match cfg!(target_os = "macos") {
        true => &["bootstrap", &domain, &at],
        false => &["--user", "enable", "--now", LOGIN_UNIT],
    };
    let (manager, how): (_, &[&str]) = match (cfg!(target_os = "macos"), stop) {
        (true, true) => ("launchctl", &["kickstart", "-k", &gui]),
        (true, false) => ("launchctl", &["kickstart", &gui]),
        (false, true) => ("systemctl", &["--user", "restart", LOGIN_UNIT]),
        (false, false) => ("systemctl", load),
    };
    // How the entry is, asked of what keeps it, while its svrngs starts.
    let watched = || {
        let mut how = Command::new(manager);
        how.args(match cfg!(target_os = "macos") {
            true => vec!["print", &gui],
            false => vec!["--user", "is-active", LOGIN_UNIT],
        });
        Started::Entry(how)
    };
    let entry = if cfg!(windows) {
        Entry::None
    } else {
        login::entry(&home, root)
    };
    // Only svrngs's own binary, in a home, keeps itself: a test's, which
    // says how it starts one (`STARTS_AS`), is started by hand as before.
    let exe = std::env::current_exe().unwrap_or_default();
    let own = !cfg!(windows) && STARTS_AS.get().is_none() && home.is_absolute();
    let installed = own.then(|| Installed::of(&exe, root)).flatten();
    let path = std::env::var_os("PATH").unwrap_or_default();
    let named = login::named(&exe, &path).is_some();
    let step = login::step(installed, named, &entry);
    let mac = cfg!(target_os = "macos");
    // launchd must let go of a rewritten entry, and the svrngs the old one runs, before the new loads; until then a
    // bootstrap fails (web/install.sh `stop`).
    if step == Step::Rewrite && mac {
        let out = ask(manager, &["bootout", &gui], ASKED_CEILING).await?;
        let print = async || ask(manager, &["print", &gui], ASKED_CEILING).await.ok();
        let free = within(async || (!print().await?).then_some(())).await;
        tracing::debug!(target: "cli", out, ?free, "cli: restart — the entry to write again let go of, and whether launchd had");
    }
    let keeps = matches!(entry, Entry::Here | Entry::Older(_)) && step != Step::Rewrite;
    let kept = keeps && ask(manager, how, ASKED_CEILING).await?;
    tracing::debug!(target: "cli", manager, ?entry, kept, stop, "cli: restart — by what keeps svrngs running at login over this data dir, never an entry to write again; else by this program");
    if kept {
        return Ok(watched());
    }
    // One started by hand, which neither keeps, is asked to stop; one
    // starting is left to start.
    if let Err(Refusal::Refused(Refused::Busy(lock))) = claim(root) {
        tracing::debug!(target: "cli", stop, "cli: restart — svrngs runs here, started by hand, so it is asked to stop, or, starting it, none is started beside it");
        match stop {
            true => stopped(root, lock).await?,
            false => return Ok(Started::Already),
        }
    }
    #[cfg(windows)]
    if windows::start(root)? {
        return Ok(Started::Scheduled);
    }
    let mut svrngs = program(root)?;
    // An older entry's own program, still there, else this install's.
    let run = match &entry {
        Entry::Older(run) => run.clone(),
        _ => login::stable(&exe, &path),
    };
    // A gone entry's program said as it is written again.
    let was = match &entry {
        Entry::Gone(gone) => format!("The login entry ran {}, which is gone. ", gone.display()),
        _ => String::new(),
    };
    let kept = match (step, &entry) {
        (Step::ByHand, Entry::Gone(gone)) => {
            eprintln!("svrngs's login entry ({}) runs {}, which is gone, so svrngs starts here without it. Run `svrngs open` from the svrngs you installed, and it runs that one at login instead.", file.display(), gone.display());
            Ok(false)
        }
        (Step::ByHand, _) => Ok(false),
        (Step::Load, _) => Ok(ask(manager, load, ASKED_CEILING).await?),
        (Step::Write | Step::Rewrite, _) => match login::keep(&home, root, &run) {
            Ok(opener) => {
                // systemd reads a unit it may hold already again.
                let reload = ["--user", "daemon-reload"];
                let reread = mac || ask(manager, &reload, ASKED_CEILING).await?;
                let loaded = reread && ask(manager, load, ASKED_CEILING).await?;
                if loaded {
                    println!("{was}svrngs runs now, and whenever you log in ({}).\nTo open your home page again, open svrngs from your {opener}.", file.display());
                }
                Ok(loaded)
            }
            Err(e) if step == Step::Rewrite => {
                tracing::debug!(target: "cli", error = %e, "cli: refused — the login entry, let go of, not written again");
                return Err(Refused::Unwritten(file.clone(), e.to_string()).into());
            }
            Err(e) => Err(e),
        },
    };
    tracing::debug!(target: "cli", ?installed, ?named, ?step, ?kept, "cli: restart — an installed svrngs nothing keeps at login keeps itself and puts its opener in place, one with an entry over this data dir loads it, one whose entry's program is gone writes it again, and whether that started it; else this program does");
    if matches!(kept, Ok(true)) {
        return Ok(watched());
    }
    let stuck = |e: std::io::Error| Refusal::from(Refused::Stuck(e.to_string()));
    let log = File::options()
        .create(true)
        .append(true)
        .open(root.join(LOG));
    let log = log.map_err(stuck)?;
    let said = svrngs.stdout(log.try_clone().map_err(stuck)?).stderr(log);
    let said = said.stdin(std::process::Stdio::null()).env(BY_HAND, "1");
    // In its own process group so the terminal's hangup or Ctrl-C can't reach it; on Windows with no console
    // (DETACHED_PROCESS, CREATE_NEW_PROCESS_GROUP).
    #[cfg(unix)]
    let said = std::os::unix::process::CommandExt::process_group(said, 0);
    #[cfg(windows)]
    let said =
        std::os::windows::process::CommandExt::creation_flags(said, 0x0000_0008 | 0x0000_0200);
    let started = said.spawn();
    tracing::debug!(target: "cli", started = ?started.as_ref().map(|c| c.id()), "cli: restart — this program started over the data dir, apart from this terminal");
    started.map(Started::ByHand).map_err(stuck)
}

/// Asks the svrngs holding `lock` to stop ([`STOP_ROUTE`]) and waits for the lock: it stops itself, no signal (N1). Too
/// old: [`Refused::Unstopped`].
async fn stopped(root: &Path, lock: PathBuf) -> Result<(), Refusal> {
    let (_, asked) = asked_once(root, STOP_ROUTE, Some("{}".into())).await?;
    // Its answer may be cut short as it stops: svrngs away.
    let took = matches!(asked, Ok((200..=299, _)) | Err(Withheld::Away));
    let free = took && within(async || claim(root).ok()).await.is_some();
    tracing::debug!(target: "cli", took, free, asked = ?asked.as_ref().map(|a| a.0), "cli: restart — the svrngs holding this data dir asked, as you, to stop, and whether it let the data dir go");
    free.then_some(())
        .ok_or_else(|| Refused::Unstopped(lock).into())
}

/// `body` posted to, or `route` got of, svrngs at `root`'s address, once, as the token holder: the address and answer,
/// or why none. No token: no dial.
async fn asked_once(
    root: &Path,
    route: &str,
    body: Option<String>,
) -> Result<(String, svrngs_node::api::Asked), Refusal> {
    let read = |file| std::fs::read_to_string(root.join(file));
    let api = read(API_FILE).unwrap_or_default();
    let asked = match read(TOKEN_FILE) {
        Ok(token) => svrngs_node::api::asked(&api, route, token.trim(), body).await,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(Withheld::Another(None)),
        Err(e) => Err(ApiError::TokenFile(root.join(TOKEN_FILE), e))?,
    };
    Ok((api, asked))
}

/// This program as it starts svrngs over `root`: svrngs's binary, or a test's via [`STARTS_AS`]; any other program
/// svrngs is built into starts none.
fn program(root: &Path) -> Result<Command, Refusal> {
    let exe = std::env::current_exe().map_err(|e| Refused::Stuck(e.to_string()))?;
    let args = STARTS_AS.get().cloned();
    let ours = args.is_some() || exe.file_stem() == Some("svrngs".as_ref());
    let mut svrngs = Command::new(&exe);
    svrngs
        .args(args.unwrap_or_default())
        .env("SVRNGS_DIR", root);
    tracing::debug!(target: "cli", exe = %exe.display(), ours, "cli: this program, as it starts svrngs");
    let not = || Refused::Stuck(format!("{} is not svrngs", exe.display()));
    ours.then_some(svrngs).ok_or_else(|| not().into())
}

/// How a non-svrngs binary with svrngs built in (a test's) starts svrngs: its arguments before a verb's, set once at
/// start ([`program`]).
pub static STARTS_AS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

/// A data dir as a verb reaches it, and what answers asks of svrngs running there: the one boundary between the command
/// and that process (RUST_ARCH 7).
pub trait Here {
    fn root(&self) -> &Path;
    /// `body` posted to `route` as JSON, or `route` got where there is
    /// none: svrngs's status and its body.
    fn asked(&self, route: &str, body: Option<String>) -> impl Future<Output = Answered>;
    /// `body` posted to `route` ([`Here::asked`]): whether it answered
    /// success, and its body.
    fn ask(&self, route: &str, body: &impl serde::Serialize) -> impl Future<Output = Asked> {
        let body = serde_json::to_string(body).expect("an ask is JSON");
        async move {
            let (status, text) = self.asked(route, Some(body)).await?;
            Ok(((200..300).contains(&status), text))
        }
    }
    /// What answers on `port`, as `raw`, to approve, and the start now of
    /// `pid` ([`svrngs_node::uid::answering`]).
    fn answering(&self, raw: Raw, port: NonZeroU16, pid: Option<u32>) -> Result<Answering, Unread>;
    /// `lend`'s port, connected and checked, for what its lender sends it
    /// ([`svrngs_node::door::bound`]).
    fn bound(&self, lend: &Lend) -> impl Future<Output = Result<Bound, Unsent>>;
    /// What the service on `port` says of itself, for its lender's review (`described::says_itself`).
    fn says_itself(&self, port: NonZeroU16) -> impl Future<Output = Itself>;
    fn prompt(&self, name: &LendName, asked: &str, shown: bool) -> Prompted;
    /// Whether a person is at this terminal to answer a question: standard
    /// input is one.
    fn terminal(&self) -> bool {
        std::io::IsTerminal::is_terminal(&std::io::stdin())
    }
    /// `asked`, said at this terminal, and the line typed after it
    /// ([`typed`]), which a test types itself.
    fn typed(&self, asked: &str) -> Option<String> {
        typed(asked)
    }
    /// Whether the program that opens addresses on this computer took `what`:
    /// the one way the command reaches a browser, so a test stands in for it.
    fn browse(&self, what: &std::ffi::OsStr) -> bool;
}

pub type Asked = Result<(bool, String), Refusal>;
pub type Answered = Result<(u16, String), Refusal>;
pub type Prompted = Result<Option<String>, Refusal>;
pub type Itself = Result<Option<lend::SaysItself>, String>;

/// The product's: POST `body` to `route` of svrngs running here, at the
/// API it wrote, showing the token it keeps beside it.
impl Here for PathBuf {
    fn root(&self) -> &Path {
        self
    }
    fn answering(&self, raw: Raw, port: NonZeroU16, pid: Option<u32>) -> Result<Answering, Unread> {
        svrngs_node::uid::answering(raw, port.get(), pid)
    }
    async fn bound(&self, lend: &Lend) -> Result<Bound, Unsent> {
        svrngs_node::door::bound::here(self, lend).await
    }
    async fn says_itself(&self, port: NonZeroU16) -> Itself {
        svrngs_node::described::says_itself(port).await
    }
    /// macOS's `open`, `xdg-open` anywhere else (svrngs-node home.rs `opened`).
    fn browse(&self, what: &std::ffi::OsStr) -> bool {
        svrngs_node::home::opened(what).is_some()
    }
    /// Asks for the lend's password on this terminal, unechoed; `None` for an empty line or none. Only whether there is
    /// one is traced, never the value.
    fn prompt(&self, name: &LendName, asked: &str, shown: bool) -> Prompted {
        use std::io::{BufRead, IsTerminal, Write};
        let stdin = std::io::stdin();
        let terminal = stdin.is_terminal() && !shown;
        eprint!("{asked}");
        let _ = std::io::stderr().flush();
        let echo = |on: bool| {
            if terminal {
                let _ = std::process::Command::new("stty")
                    .arg(if on { "echo" } else { "-echo" })
                    .stdin(std::process::Stdio::inherit())
                    .status();
            }
        };
        echo(false);
        let mut line = String::new();
        let read = stdin.lock().read_line(&mut line);
        echo(true);
        eprintln!();
        read.map_err(|e| {
            tracing::debug!(target: "cli", error = %e, "cli: share — the password cannot be read");
            Unjudged::Prompt(e)
        })?;
        let secret = line.trim().to_string();
        tracing::debug!(target: "cli", lend = %name, given = !secret.is_empty(), terminal, "cli: share — the password asked for");
        Ok((!secret.is_empty()).then_some(secret))
    }
    /// Asked of svrngs at its written address, as the person, only once it proves on that connection it holds the
    /// token; anything else gets no token or code.
    async fn asked(&self, route: &str, body: Option<String>) -> Answered {
        // Where svrngs listens and its token, read for each ask, as a
        // restart writes them; with no token, an older one, if one holds
        // the data dir (below).
        let ask = || asked_once(self, route, body.clone());
        let (mut api, mut asked) = ask().await?;
        // A starting svrngs holds the lock before writing its token, maybe after this ask: so awaited, then asked again.
        let token = self.join(TOKEN_FILE);
        let busy = || match claim(self).err() {
            Some(Refusal::Refused(Refused::Busy(_))) => Ok(true),
            Some(Refusal::Unjudged(Unjudged::DataDir(at, e))) => Err(Unjudged::Unlooked(at, e)),
            _ => Ok(false),
        };
        // One look at the lock decides `held` too: a second could find a svrngs started since, before its token.
        let starting = matches!(asked, Err(Withheld::Another(None))) && busy()?;
        let written = async || token.exists().then_some(());
        if starting && within(written).await.is_some() {
            (api, asked) = ask().await?;
        }
        let tokenless = !token.exists();
        let theirs = match &asked {
            Err(Withheld::Another(theirs)) => theirs.clone(),
            _ => None,
        };
        // A build's release as numbers, `1.13.3 (<commit>)` as [1, 13, 3].
        let release =
            |b: &str| Vec::from_iter(b.split([' ', '.']).map_while(|n| n.parse::<u32>().ok()));
        if let Some(newer) = theirs.clone().filter(|b| release(b) > release(&build())) {
            return Err(Refused::Newer(newer).into());
        }
        let another = matches!(asked, Err(Withheld::Another(_)));
        if route == PROGRAMS_ROUTE && another && !tokenless {
            return Err(Refused::Older.into());
        }
        // Another build over this data dir, as an update leaves one: restarted once onto this one (operator,
        // 2026-11-21) and asked again 100 ms apart.
        let held = theirs.is_some() || another && starting;
        // `open` where no svrngs runs starts it, as `svrngs restart` does,
        // and waits for it as for a restart.
        let away = asked == Err(Withheld::Away) || tokenless;
        let starts = route == OPEN_ROUTE && away && !held;
        if held || starts {
            let started = restart(self, held).await?;
            let again = async || match ask().await {
                Ok((_, Err(Withheld::Away | Withheld::Another(_)))) => None,
                done => Some(done),
            };
            // A start is waited for by what was started ([`up`]); a restart
            // onto this build, as long as its proof is.
            let done = match starts {
                true => Some(up(self, started, again).await?),
                false => within(again).await,
            };
            if let Some(done) = done {
                (api, asked) = done?;
            }
        }
        tracing::debug!(target: "cli", api, route, ours = build(), ?theirs, starting, tokenless, held, starts, status = ?asked.as_ref().map(|a| a.0), "cli: svrngs of this build answered, or what answers was sent none of the token nor a code, and why");
        // Nothing there or no token-keeping svrngs; another build still; something else there, refused; or nothing
        // proved in time, so try again.
        let (status, text) = asked.map_err(|why| match why {
            Withheld::Away => Refusal::from(Unjudged::NotRunning),
            Withheld::Another(_) if tokenless && !held => Unjudged::NotRunning.into(),
            Withheld::Another(_) if held => Refused::Unrestarted(api.trim().into()).into(),
            Withheld::Another(_) | Withheld::Unproven => {
                Refused::Unproven(api.trim().into()).into()
            }
            Withheld::Unanswered => Unjudged::Unanswered(api.trim().into()).into(),
        })?;
        Ok((status, String::from_utf8_lossy(&text).into()))
    }
}

/// Start the node over the data dir `claimed` holds, do the verb, and run
/// until Ctrl-C.
async fn start(
    command: Verb,
    root: PathBuf,
    relay: &RelayConfig,
    _claimed: File,
    sharing: Option<Said>,
) -> Result<String, Refusal> {
    let key = identity::load_or_generate_node_key(&root)?;
    // The API, home page and lends keep the address chosen, so bookmarks and programs still work (svrn-docs
    // rings/demo/runs/start/2026-10-13/README.md §4).
    let api = svrngs_node::api::chosen(&root)?;
    // The relays `new --relay` or a link names, given the endpoint as it is
    // built, so it does not first wait on the build's (relay fallbacks).
    let asked: Vec<_> = match &command {
        Verb::New { relays, .. } => relays.iter().cloned().map(Into::into).collect(),
        Verb::Join { link, .. } => link.token.relays.clone(),
        _ => Vec::new(),
    };
    let seeds = group::seed_text;
    let every = svrngs_node::ring_sync::DEFAULT_RING_SYNC_INTERVAL;
    let places = home().map(|h| h.join("svrngs"));
    tracing::debug!(target: "cli", ?places, "cli: where a group's folder is placed, or none with no $HOME");
    let dirs = (root.clone(), places);
    // Keep, which the node starts before it answers anything (node.rs `KeepStarter`); one that can't start is said.
    #[cfg(unix)]
    let keep: KeepStarter = {
        let at = root.join("keep");
        Box::new(move || {
            svrngs_node::keep::mine::Keep::start(&at).inspect_err(|why| {
                tracing::warn!(target: "cli", why, "cli: what this computer keeps running is not kept: its controller did not start")
            })
        })
    };
    #[cfg(not(unix))]
    let keep: KeepStarter = Box::new(|| Err("no Keep runs on this system".into()));
    let node = Node::start_every(dirs, key.clone(), relay, &asked, seeds, api, (every, keep));
    let node = node.await.map_err(|e: NodeError| {
        tracing::debug!(target: "cli", error = %e, "cli: refused — the node did not start");
        match e {
            NodeError::Api(e) => Unjudged::Api(e),
            _ => Unjudged::Start,
        }
    })?;
    eprint!("{}", elsewhere(&root).await);
    if let Some(sharing) = sharing {
        println!("{}", issued(sharing, node.api_addr()));
    }
    // One `restart` started by hand, which nothing else starts again,
    // becomes the svrngs put in its place (update.rs `replaced`).
    let argv: Vec<_> = std::env::args_os().collect();
    let becomes = std::env::var_os(BY_HAND).is_some()
        && update::RESTARTS.set(Box::new(move || again(&argv))).is_ok();
    tracing::debug!(target: "cli", ?becomes, "cli: start — whether this svrngs, started by hand, becomes the one an update puts in its place itself");
    tokio::spawn(update::complete(root.clone()));
    let ran = serve(command, &root, &node, relay).await;
    // iroh says at error when an endpoint is dropped open, so it is closed
    // first, on a refusal as on Ctrl-C.
    node.net().close().await;
    ran.map(|()| String::new())
}

/// `origin`'s scheme and host, with its port: where a browser keeps what
/// a page there stores. `None` for what is not an http(s) address.
fn place(origin: &Origin) -> Option<(&str, &str)> {
    let (scheme, rest) = origin.as_str().split_once("://")?;
    let authority = rest.split(['/', '?']).next()?;
    let authority = authority.rsplit_once('@').map_or(authority, |(_, a)| a);
    Some((scheme, authority))
}

/// Checks `page`'s host serves the page at an unmade name under it, as phones need (u5-10); unjudged if its own address
/// fails (u5-2). No page, no check.
#[expect(
    clippy::disallowed_methods,
    reason = "draws a name nobody made, to ask the page's host for the page there"
)]
pub async fn checked_page(page: Option<Origin>) -> Result<Option<Origin>, Refusal> {
    let Some(page) = page else { return Ok(None) };
    // An address in brackets is IPv6's, a literal no name falls under.
    let named = place(&page).filter(|(_, a)| {
        let host = a.split(':').next().unwrap_or_default();
        !a.starts_with('[') && !host.is_empty() && host.parse::<std::net::IpAddr>().is_err()
    });
    let no = || Refusal::from(Refused::NoAppAddress(page.as_str().into()));
    let Some((scheme, authority)) = named else {
        tracing::debug!(target: "cli", page = page.as_str(), "cli: refused — the page is at an address no name falls under");
        return Err(no());
    };
    let unjudged = || Unjudged::CannotCheck(page.as_str().into());
    #[expect(clippy::disallowed_methods, reason = "dial: a group's page")]
    let client = svrngs_node::http::client().map_err(|error| {
            tracing::debug!(target: "cli", error, "cli: not judged — no client to ask the page's host with");
            unjudged()
        })?;
    let get = |url: String, host: Option<String>| {
        let client = &client;
        async move {
            let ask = client.get(&url).timeout(Duration::from_secs(10));
            let ask = match host {
                Some(host) => ask.header("host", host),
                None => ask,
            };
            let got = match ask.send().await {
                Ok(r) if r.status().is_success() => r.bytes().await.map_err(|e| format!("{e:?}")),
                Ok(r) => Err(r.status().to_string()),
                Err(e) => Err(format!("{e:?}")),
            };
            tracing::debug!(target: "cli", url, got = ?got.as_ref().map(|b| b.len()), "cli: asked for the page");
            got.ok()
        }
    };
    let ours = get(page.as_str().to_string(), None)
        .await
        .ok_or_else(unjudged)?;
    let mut nobodys = [0u8; 16];
    getrandom::fill(&mut nobodys).expect("failed to draw a name nobody made");
    let nobody = format!("{}.{authority}", hex::encode(nobodys));
    // Every name under localhost is this computer (RFC 6761), but Windows resolves only localhost itself, so ask
    // localhost with the name as Host.
    let (host, port) = match authority.split_once(':') {
        Some((host, port)) => (host, format!(":{port}")),
        None => (authority, String::new()),
    };
    let theirs = match host == "localhost" || host.ends_with(".localhost") {
        true => get(format!("{scheme}://localhost{port}/"), Some(nobody)).await,
        false => get(format!("{scheme}://{nobody}/"), None).await,
    };
    if theirs.as_ref() != Some(&ours) {
        tracing::debug!(target: "cli", page = page.as_str(), served = ?theirs.map(|b| b.len()), "cli: refused — a name nobody made under the page's host does not serve the page");
        return Err(no());
    }
    tracing::debug!(target: "cli", page = page.as_str(), authority, "cli: a name nobody made under the page's host serves the page, so each app opens at an address of its own");
    Ok(Some(page))
}

/// A link as printed: the client's, and the https one for a group that
/// keeps a page origin, whose host its apps open under on a phone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Printed {
    pub client: String,
    pub https: Option<String>,
    pub page: Option<Origin>,
}

impl Printed {
    /// As svrngs running here told it ([`new_running`], [`link_running`]):
    /// the page is the https link's origin.
    fn told(client: String, https: Option<String>) -> Self {
        let link = https.as_deref().and_then(Link::parse);
        let page = link.and_then(|l| l.origin);
        Self {
            client,
            https,
            page,
        }
    }
}

impl std::fmt::Display for Printed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "  {}", self.client)?;
        if let Some(https) = &self.https {
            writeln!(f, "\nor, to open it in a browser:\n\n  {https}")?;
        }
        if let Some((_, host)) = self.page.as_ref().and_then(place) {
            writeln!(f, "\nOn a phone, each app opens at an address of its own under {host}, which can see which app is opened.")?;
        }
        Ok(())
    }
}

/// What `share` says once the node knows its API address `api`: a sign-in names its issuer from that port, as the door
/// does (SIGN_IN_WITH_SVRNGS §5).
fn issued(mut said: Said, api: SocketAddr) -> Said {
    if let Said::Shared {
        lend,
        client: Some(_),
        issuer,
        ..
    } = &mut said
    {
        *issuer = Some(svrngs_node::oidc::issuer(api.port(), lend.name.as_str()));
    }
    said
}

/// Said after a share only where svrngs ran already, never by the one a share starts.
const RUNNING: &str = "svrngs is running here already, so this is in effect now.\n";

/// What a verb tells the person, in DESIGN §1's words alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    /// `new`: the group made, its first link, and the groups called so
    /// already (#138).
    Made {
        seed: Seed,
        link: Printed,
        beside: Vec<group::Namesake>,
    },
    /// `link`: a new link to a group.
    /// A new link; a device link's person when it is one (bash-devices).
    Linked {
        seed: Seed,
        link: Printed,
        device: Option<Person>,
    },
    /// `join`: let in by the link's issuer, as `person`.
    Joined {
        seed: Seed,
        person: Name,
    },
    /// `join` of a group this computer is in already.
    AlreadyIn(Seed),
    /// After `join`: the group's folder at `dir`, kept the same as
    /// everyone's, or why not.
    Folder {
        group: Name,
        dir: PathBuf,
        placed: Result<(), String>,
    },
    /// The bare command: the names of the groups it runs for, where this
    /// computer's apps reach them, and what the people in them lend.
    Running {
        groups: Vec<Name>,
        /// Groups an older svrngs made: held, and changing nothing.
        older: Vec<Name>,
        api: SocketAddr,
        lends: Lends,
    },
    /// `share`: `lend` declared, with a secret or none; `accounts`, how it signs each person in and the lender's part,
    /// when the well-known ports table says.
    Shared {
        lend: Box<Lend>,
        /// Who it is open to ([`open_to`]), as its lender is told it.
        open: String,
        /// What answers on its port, approved, as its lender is shown it.
        answers: Vec<Answer>,
        secret: bool,
        accounts: Option<share::Signs<'static>>,
        /// The client its lender copies into the app's form, when it signs
        /// people in with svrngs: shown once, then never again.
        client: Option<SignInWithSvrngs>,
        /// The issuer that client names, when it has one.
        issuer: Option<String>,
        /// Its groups' own terms for its program ([`terms_of`]), empty for none, with who wrote them where; `None` when
        /// svrngs was not running to read them.
        terms: Option<Read>,
    },
    /// `unshare`: no longer lent.
    Unshared(LendName),
    Narrowed(LendName),
    /// `trust`: the lend, who it is open to now ([`open_to`]), and the
    /// lender's words for the key.
    Trusted(LendName, String, String),
    /// `unshare --key`: the lend, and the words of each key taken away.
    Untrusted(LendName, Vec<String>),
    /// `trust --from`: the lend, who it is open to now, the group's name,
    /// and the link that lends it to them.
    Lent(LendName, String, String, String),
    /// `borrow`: the link kept, and whether it was not kept already.
    Borrowed(Box<svrngs_node::borrow::Borrow>, bool),
    /// `room`: each lend on for the room, and where it is served or why not.
    Room(Vec<room::InRoom>),
    /// `remove` or `handover` (U7): what happened to `person` in `group`.
    Removal {
        group: Name,
        person: Name,
        outcome: Outcome,
    },
    /// `leave` (groups-leave): what happened as you left `group`.
    Left {
        group: Name,
        outcome: Outcome,
    },
}

impl Said {
    /// The group's folder as svrngs running here told it ([`join_running`],
    /// [`new_running`]): where it is, and why not placed, if it was not.
    fn told_folder(seed: &Seed, dir: String, placed: Option<String>) -> Self {
        let (group, dir) = (seed.name().clone(), PathBuf::from(dir));
        let placed = placed.map_or(Ok(()), Err);
        Said::Folder { group, dir, placed }
    }
}

impl std::fmt::Display for Said {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Said::Made { seed, link, beside } => {
                writeln!(f, "Made {}, with you as {}.", seed.name(), seed.founder())?;
                if !beside.is_empty() {
                    writeln!(f, "{}", namesakes_said(beside, seed.name().as_str()))?;
                }
                write!(f, "Send this link to the people you want in it. It works for a day, while this computer is on:\n\n{link}")
            }
            Said::Linked { seed, link, device } => {
                let group = seed.name();
                match device {
                    None => writeln!(f, "A new link to {group}. Any link you sent before stops letting anyone new in; everyone it let in stays.")?,
                    Some(person) => {
                        writeln!(f, "A link that adds another computer or phone of yours to {group}: open it there, and it joins as you, {person}, asked no name. Send it to nobody else: whoever opens it joins as you. Any link you sent before stops letting anyone new in; everyone it let in stays.")?;
                        writeln!(f, "A computer or phone already in {group} on its own stays as it joined.")?;
                    }
                }
                write!(f, "It works for a day, while this computer is on:\n\n{link}")
            }
            Said::Joined { seed, person } => {
                writeln!(f, "You're in {}, as {person}.", seed.name())
            }
            Said::AlreadyIn(seed) => {
                writeln!(f, "You're in {} already, on this computer.", seed.name())
            }
            Said::Folder { group, dir, placed } => match placed {
                Ok(()) => writeln!(
                    f,
                    "{group}'s folder is {}: what anyone in {group} puts there reaches this computer, and what you put there reaches theirs.",
                    dir.display()
                ),
                Err(why) => writeln!(
                    f,
                    "{group}'s folder is not at {}: {why}. `svrngs share --folder <dir> --group {group}` keeps it where you choose.",
                    dir.display()
                ),
            },
            Said::Running { groups, older, api, lends } => {
                for group in older {
                    writeln!(f, "{}", svrngs_node::made_older(group.as_str()))?;
                }
                // The release and commit first, as `svrngs version` says them,
                // so a journal dates which svrngs each start ran.
                if groups.is_empty() {
                    writeln!(
                        f,
                        "Running svrngs {}. You are in no group yet: make one on your home page, at the address below, or with `svrngs new <name>`.",
                        build()
                    )?;
                } else {
                    let names: Vec<&str> = groups.iter().map(Name::as_str).collect();
                    writeln!(f, "Running svrngs {} for {}.", build(), names.join(", "))?;
                }
                writeln!(f, "Apps on this computer reach your groups at http://{api}.")?;
                let home = svrngs_node::home::address(api.port());
                writeln!(f, "Your home page, the same address each time svrngs starts: {home}")?;
                for lent in &lends.lent {
                    let (name, kind, who, at) = (&lent.offered.name, &lent.offered.kind, &lent.person, &lent.address);
                    let what = (name.as_str() != kind.as_str()).then(|| format!(" ({kind})"));
                    writeln!(f, "{who}'s {name}{}, in your browser: {at}", what.unwrap_or_default())?;
                }
                let u = &lends.unlisted;
                for (people, why) in [
                    (&u.unanswered, "did not answer, so what they lend is not listed"),
                    (&u.unheard, "has not heard of yours yet, so what they lend is not listed yet"),
                    (&u.refused, "answered without saying what they lend, so it is not listed"),
                    (&u.older, "runs an older svrngs, so what they lend is not listed"),
                ] {
                    for person in people {
                        writeln!(f, "{}'s computer {why}.", person.person)?;
                    }
                }
                Ok(())
            }
            Said::Shared {
                lend,
                open,
                answers,
                secret,
                accounts,
                client,
                issuer,
                terms,
            } => {
                // `share` lends a port; a group's folder carries an app.
                let (name, (port, raw)) = match &lend.source {
                    Source::Port(port) | Source::Device(port, _) => (&lend.name, (port, String::new())),
                    Source::Raw(raw, port) => (&lend.name, (port, format!("{} ", raw.said()))),
                    Source::Carried(..) => return writeln!(f, "{} is carried in its group's folder.", lend.name),
                };
                let nobody = lend.terms.keys.is_empty() && lend.terms.audience.ids().is_some_and(<[_]>::is_empty);
                match lend.terms.limit {
                    _ if nobody => writeln!(f, "You lend {name} ({raw}port {port}) to no one yet. {}", plan::open_it(name, *port))?,
                    Some(n) => writeln!(f, "You lend {name} ({raw}port {port}) to {open}, up to {n} {} at once.",
                        if n.get() == 1 { "person" } else { "people" })?,
                    None => writeln!(f, "You lend {name} ({raw}port {port}) to {open}, as many at once as want it. \
                        To let fewer in at once, change it on your home page, or `svrngs share {port} --group <group> --limit <number>`.")?,
                }
                let (each, beside, another) = match lend.raw() {
                    Raw::Tcp => ("before each connection it carries there", " While another program is on the port, it is closed.", None),
                    Raw::Udp => ("before and after each batch of datagrams it sends there", "", Some("another program is on the port")),
                };
                let closes = |when: &str| format!(" If {when}, {name} closes until you approve what runs there: `svrngs approve {name}`.");
                // The same program's restart is carried where its approval records what it follows (door/bound.rs `adopted`).
                let restart = match (&lend.terms.keep, &lend.terms.follows) {
                    (Some(_), _) => String::new(),
                    (None, None | Some(lend::Follows::Nothing)) => closes(&format!("the program starts again{}", another.map(|a| format!(", or {a}")).unwrap_or_default())),
                    (None, Some(_)) => format!(" If the same program starts again, the share follows it.{}", another.map(closes).unwrap_or_default()),
                };
                writeln!(f, "Lent {name}: {}. svrngs checks port {port} {each}.{beside}{restart}", what_answers(answers))?;
                if raw.is_empty() {
                    writeln!(f, "{}", crate::check::summary(lend.terms.links.as_ref(), *port))?;
                }
                let ((theirs, by), kind) = (terms.clone().unwrap_or_default(), &lend.kind);
                // How its people sign in, in the words of who wrote the group's file.
                let shipped = share::accounts_of(kind, "");
                let by = Some(by).filter(|_| *accounts != shipped).unwrap_or_default();
                let unknown = raw.is_empty() && theirs.is_empty();
                if let Some(told) = share::unrecognized(&lend.kind).filter(|_| unknown) {
                    writeln!(f, "{told}")?;
                }
                if terms.is_none() {
                    writeln!(f, "svrngs wasn't running, so this keeps only the terms svrngs ships for {kind}. A programs/{kind}.txt in your groups' folders is read once it runs: share it again then.")?;
                }
                match accounts {
                    Some(share::Signs::Accounts(how)) => writeln!(
                        f,
                        "{} asks each person to sign in once, with an account you make them. In {}{by}: {how}. Then tell each person theirs.",
                        lend.name, lend.kind
                    )?,
                    Some(share::Signs::Header(what)) => writeln!(
                        f,
                        "{} signs each person in as themselves, with nothing typed, once it takes them from svrngs: in {}{by}, {what}.",
                        lend.name, lend.kind
                    )?,
                    None => {}
                }
                let (table, group) = (share::kept_of(kind, ""), share::kept_of(kind, theirs));
                let (kept, typed): (Vec<_>, Vec<_>) = lend.terms.refused.iter().partition(|p| table.contains(p));
                // One line for each reason paths are kept back, never one line a path.
                let (filed, own): (Vec<&RefusedPath>, Vec<_>) = typed.into_iter().partition(|p| group.contains(p));
                let listed = |paths: &[&RefusedPath]| paths.iter().map(|p| p.as_str()).collect::<Vec<_>>().join(", ");
                if !own.is_empty() {
                    writeln!(f, "They cannot open {}.", listed(&own))?;
                }
                if !filed.is_empty() {
                    let them = if filed.len() == 1 { "it" } else { "them" };
                    writeln!(f, "They cannot open {}: your groups' programs/{kind}.txt keeps {them} back.", listed(&filed))?;
                }
                if !kept.is_empty() {
                    writeln!(f, "They cannot open {}: svrngs keeps these back whenever a {} is lent, since they show one person's use of it to the others or change it for everyone.",
                        listed(&kept), lend.kind)?;
                }
                if let Some(words) = &lend.terms.asks {
                    writeln!(
                        f,
                        "An app uses it only once the person it acts for says yes to: \"{words}\"."
                    )?;
                }
                for kind in &lend.terms.reads {
                    writeln!(
                        f,
                        "It can open the {kind} your groups lend, as whoever opens it."
                    )?;
                }
                if let Some(upload) = lend.terms.upload {
                    writeln!(
                        f,
                        "Each is told their share of the {upload} upload you stated."
                    )?;
                }
                if *secret {
                    writeln!(
                        f,
                        "Its password stays on this computer; nobody you lend it to receives it."
                    )?;
                }
                if let (Some(client), Some(issuer)) = (client, issuer) {
                    writeln!(f, "Sign-in credentials created; app setup still required. Follow the app's OpenID Connect setup guide: install any required OpenID Connect plugin, then configure it with issuer {issuer}, client id {}, client secret {}. Reach the issuer from the app server on this computer, not the computer of the person opening the app; a container has its own loopback. Test sign-in through your group's app list after setup.",
                        client.client_id, client.client_secret.as_deref().unwrap_or_default())?;
                    writeln!(f, "{} Copy the secret now: it is not shown again. App setup guides: https://github.com/alexsbryan/svrngs/tree/main/apps", svrngs_node::oidc::DEVIATIONS)?;
                }
                writeln!(f, "`svrngs unshare {}` stops lending it.", lend.name)
            }
            Said::Unshared(name) => writeln!(f, "You no longer lend {name}."),
            Said::Narrowed(name) => writeln!(f, "Those groups cannot open {name}."),
            Said::Trusted(name, open, words) => {
                writeln!(f, "{name} is open to {open}.")?;
                writeln!(f, "{words} can use {name}, as lent; they cannot see your files, your other programs, or who else borrows it. `svrngs unshare {name} --key \"{words}\"` stops them.")
            }
            Said::Lent(name, open, to, link) => {
                writeln!(f, "{name} is open to {open}.")?;
                writeln!(f, "{to} can use {name}, as lent; they cannot see your files, your other programs, or who else borrows it. Anyone they pass the link to can use it too, until you stop it: `svrngs unshare {name} --key \"{to}\"`. Send {to} this link:")?;
                writeln!(f, "{link}")
            }
            Said::Borrowed(link, new) => {
                let (lend, to, from) = (&link.lend, &link.to, &link.from);
                let had = if *new { "" } else { "You had this link already. " };
                writeln!(f, "{had}This link says it lends {lend} to “{to}” from “{from}”; it opens on this computer now.")?;
                writeln!(f, "Anyone with the link can use {lend} as “{to}”: pass it only to your group. The page it opens is served by whoever made the link.")
            }
            Said::Untrusted(name, words) => writeln!(f, "A pass from {} no longer opens {name}.", words.join(" or ")),
            Said::Removal {
                group,
                person,
                outcome,
            } => {
                let decides = |who: &Option<Person>| match who {
                    Some(p) => p.to_string(),
                    None => "whoever decides who is removed".into(),
                };
                match outcome {
                    Outcome::Out => writeln!(f, "{person} is no longer in {group}. What {person} already has stays with them; nothing new reaches them."),
                    Outcome::Asked { decides: who } => {
                        let who = decides(who);
                        writeln!(f, "You asked {who} to remove {person} from {group}. {person} stays in it until {who} does.")
                    }
                    Outcome::Handed => writeln!(f, "{person} now decides who is removed from {group}, instead of you."),
                    Outcome::Offered => writeln!(f, "{person} decides who is removed from {group} once they accept it, with `svrngs accept {group}` or on their home page. Until then nobody does; `svrngs accept {group}` here takes it back."),
                    Outcome::Uncounted => writeln!(f, "{group}'s record would not count that from you, so nothing changed (RUST_LOG=debug says why)."),
                    Outcome::NotInGroup => writeln!(f, "Nobody called {person} is in {group}."),
                    Outcome::Which { joined } => {
                        let each: Vec<String> = joined.iter().map(|j| format!("`--joined {}`", joined_said(j))).collect();
                        writeln!(f, "svrngs cannot tell which person called {person} in {group} you mean, so nothing changed. Say which by when they joined, adding one of these to the command: {}.", each.join(", "))
                    }
                    Outcome::Decides => writeln!(f, "{person} decides who is removed from {group}, so cannot be removed: hand that to someone else first, with `svrngs handover <name> --group {group}`."),
                    Outcome::Own => writeln!(f, "{person} is you, and you cannot remove yourself from {group}, so nothing changed: `svrngs leave {group}` leaves it."),
                    Outcome::NotDecider { decides: who } => writeln!(f, "Only {} can let someone else decide who is removed from {group}.", decides(who)),
                    Outcome::NotDeciderUnread => writeln!(f, "You do not decide who is removed from {group}, and this computer could not read who is in the group, so cannot say who does (RUST_LOG=debug says why)."),
                    Outcome::NotIn | Outcome::Left | Outcome::LeftVacant => writeln!(f, "You are no longer in {group}."),
                    _ => writeln!(f, "{group} cannot be changed on this computer (RUST_LOG=debug says why)"),
                }
            }
            Said::Left { group, outcome } => match outcome {
                Outcome::Left => writeln!(f, "You left {group}, from every computer and phone of yours. Your copy of it and the files its folder gave you stay on this computer; nothing new reaches you, and what you lend no longer reaches its people. Rejoining needs a new invitation, and this computer cannot rejoin yet."),
                Outcome::Decides => writeln!(f, "You decide who is removed from {group}, so you cannot leave it yet: hand that to someone else first, with `svrngs handover <name> --group {group}`, then leave."),
                Outcome::LeftVacant => writeln!(f, "You left {group}, from every computer and phone of yours, and nobody decides who is removed from it now: the others agree together on who does. Your copy of it and the files its folder gave you stay on this computer; nothing new reaches you. Rejoining needs a new invitation, and this computer cannot rejoin yet."),
                Outcome::NotIn => writeln!(f, "You are no longer in {group}."),
                Outcome::Taken => writeln!(f, "You decide who is removed from {group} now."),
                Outcome::NotOffered => writeln!(f, "Nobody handed you who is removed from {group}, so there is nothing to accept. Whoever decides it hands it on with `svrngs handover <name> --group {group}`."),
                Outcome::NotDecider { .. } => writeln!(f, "Only whoever decides who is removed from {group} can move it."),
                // Fault, and what the leave route never answers.
                _ => writeln!(f, "{group} cannot be changed on this computer (RUST_LOG=debug says why)"),
            },
            Said::Room(on) => {
                writeln!(f, "Whenever svrngs runs here, these are exposed to this computer's WiFi: anyone on it can open them as you; nobody off it can. Each stays on the WiFi where you exposed it, until you close it on your home page.")?;
                for l in on {
                    let whose = l.person.as_ref().map_or(String::new(), |p| format!("{p}'s "));
                    writeln!(f, "{whose}{}: {}", l.name, l.said)?;
                }
                Ok(())
            }
        }
    }
}

/// `--joined`: `started`, for whoever started the group, or a time in the
/// home page's form ([`WHEN`]), as [`joined_said`] says it.
fn joined_of(raw: &str) -> Result<Joined, String> {
    if raw == "started" {
        return Ok(Joined::Started);
    }
    (chrono::DateTime::parse_from_str(raw, WHEN).ok())
        .map(|t| Joined::At(t.timestamp()))
        .ok_or_else(|| format!("--joined `{raw}` is not when someone joined: `started`, or a time as svrngs says it, such as \"2026-10-12 14:03:22 -0700\""))
}

/// The groups new group `name` shares its name with, worded exactly as the home page's question.js `namesakes` (#138,
/// #157; tests/home_group.rs).
pub fn namesakes_said(beside: &[group::Namesake], name: &str) -> String {
    let at = |t| chrono::DateTime::from_timestamp(t, 0).map(|t| t.with_timezone(&chrono::Local));
    let said = |g: &group::Namesake| {
        let whose = (g.maker.as_ref()).map_or("yours".into(), |m| format!("{m}’s"));
        let since = (g.since.and_then(at)).map(|t| t.format(", since %-d %b").to_string());
        format!("{} ({whose}{})", g.name, since.unwrap_or_default())
    };
    let another = ["a second", "another"][usize::from(beside.len() > 1)];
    let all = beside.iter().map(said).collect::<Vec<_>>().join(" and ");
    format!("You’re already in {all}. This is {another} group called {name}.")
}

/// When a person joined, as a person adds it to the command.
fn joined_said(joined: &Joined) -> String {
    match joined {
        Joined::Started => "started".into(),
        Joined::At(t) => chrono::DateTime::from_timestamp(*t, 0).map_or_else(
            || "at a time this computer cannot write".into(),
            |t| format!("\"{}\"", t.with_timezone(&chrono::Local).format(WHEN)),
        ),
    }
}

/// Whether the lender answers y at this terminal to apps sending where its terms say (CONTRACTS.md §2, §10); no
/// terminal means no, said so.
fn sends_said(here: &impl Here, lend: &Lend) -> Result<bool, Refusal> {
    let paths: Vec<&str> = lend.terms.sends.iter().map(|s| s.path()).collect();
    let (name, at) = (&lend.name, paths.join(" and "));
    let terminal = here.terminal();
    let words = format!("People in your group can use all of {name} that isn't kept back. Apps your friends open on their computers can only read it, unless you let them also send to it at {at}; even then, each app sends only after the friend who opened it says yes. Let apps send? Type y, then press Enter: ");
    let yes = terminal && said_yes(here, name, &words)?;
    tracing::debug!(target: "cli", lend = %name, terminal, yes, "cli: share — its lender's yes to apps sending to it, or none");
    if !yes {
        eprintln!("Apps your friends open on their computers can only read {name}, not send to it at {at}; people in your group still use all of it that isn't kept back. To let apps send, run this again in a terminal and type y.");
    }
    Ok(yes)
}

/// `share`'s one question for a program with no shipped terms (can-73253e18435e): its answer if `asked`, else the
/// stronger set.
fn keep_back(
    here: &impl Here,
    lend: &mut Lend,
    asked: bool,
    (by, port): (&str, NonZeroU16),
) -> Result<(), Refusal> {
    let unread = |e: lend::LendError| Refused::Said(e.to_string());
    let last = lend::last_kept(here.root(), &lend.kind).map_err(unread)?;
    let (kept, reopened) = share::stronger(&lend.terms.refused, &last);
    let reopened = share::reopened_words(&lend.kind, &reopened, by).map(|w| w + "\n");
    let question = reopened.unwrap_or_default() + &share::keep_back_question(&lend.kind, &kept);
    let enter = match kept.as_slice() {
        [] => "Enter alone for none".to_string(),
        _ => format!(
            "Enter alone keeps {}, - keeps none back",
            share::spaced(&kept)
        ),
    };
    let answer = if asked {
        let words =
            format!("{question}\nType them with a space between, then press Enter ({enter}): ");
        here.prompt(&lend.name, &words, true)?
    } else {
        let kind = &lend.kind;
        eprintln!("{question} To keep a path back, run this again in a terminal, or add it: `svrngs share {port} --program {kind} --refuse /api/delete`.");
        None
    };
    tracing::debug!(target: "cli", lend = %lend.name, asked, answered = answer.is_some(), kept = kept.len(), "cli: share — which paths friends can't reach, its lender's answer or the stronger set");
    lend.terms.refused =
        share::kept_answer(answer.as_deref().unwrap_or(""), kept).map_err(unread)?;
    Ok(())
}

/// Offers to save what `lend` keeps back as its groups' `programs/<kind>.txt` (can-73253e18435e), when it differs from
/// `theirs`.
fn offer_terms(here: &impl Here, lend: &Lend, theirs: &str) -> Result<(), Refusal> {
    let offers = share::offers(&lend.kind, &lend.terms.refused, theirs);
    tracing::debug!(target: "cli", lend = %lend.name, offers, "cli: share — its paths offered as its groups' terms where they differ");
    let asked = format!("Save this as your groups' terms for {}, so whoever lends it next is offered the same? Type y, then press Enter: ", lend.kind);
    if offers && said_yes(here, &lend.name, &asked)? {
        eprintln!(
            "{}",
            svrngs_node::folder::save_terms(here.root(), lend, theirs)
        );
    }
    Ok(())
}

/// Whether its lender, asked `words` at this terminal of the lend `name`,
/// types y or yes: anything else, nothing typed included, is no.
fn said_yes(here: &impl Here, name: &LendName, words: &str) -> Result<bool, Refusal> {
    let said = here.prompt(name, words, true)?.unwrap_or_default();
    Ok(["y", "yes"].contains(&said.to_lowercase().as_str()))
}

/// Ports near `lend`'s its program holds, each with the line lending it in this set: a hint, never automatic, as
/// games hold admin ports too.
fn also_listens(here: &impl Here, lend: &Lend, answers: &[Answer]) -> String {
    let ours = |a: &Answer| match a {
        Answer::Program { pid, program, .. } => Some((*pid, program.clone())),
        _ => None,
    };
    let (Some(port), Some((pid, program))) = (lend.port(), answers.iter().find_map(ours)) else {
        return String::new();
    };
    let lent = lend::all(here.root()).into_iter().flatten().flatten();
    let lent: Vec<_> = lent.map(|l| (l.port(), l.raw())).collect();
    let near = (port.get().saturating_sub(NEAR)..=port.get().saturating_add(NEAR))
        .filter_map(NonZeroU16::new);
    let mut said = String::new();
    for (at, raw) in near
        .filter(|p| *p != port)
        .flat_map(|p| [(p, Raw::Udp), (p, Raw::Tcp)])
    {
        let read = (!lent.contains(&(Some(at), raw)))
            .then(|| here.answering(raw, at, None).ok())
            .flatten();
        let same = read.is_some_and(|a| {
            a.shown
                .iter()
                .filter_map(|(_, a)| ours(a))
                .any(|(p, _)| p == pid)
        });
        tracing::debug!(target: "cli", lend = %lend.name, at, ?raw, same, "cli: share — whether its program also listens on a port near its own, unlent");
        if same {
            let (flag, main) = (raw.said().to_lowercase(), lend.counted_as());
            said += &format!("{program} also listens on {at} ({}). To bundle it with this: svrngs share {at} --{flag} --with {main}\n", raw.said());
        }
    }
    said
}

/// How far from a lend's port [`also_listens`] looks: Steam servers take the next one or two (GIVE §6.1).
const NEAR: u16 = 2;

fn share_review(reviewed: &plan::Plan<'_>, answers: &[Answer]) -> String {
    let words = reviewed.words();
    let mut lines = vec![words.promise];
    lines.extend(words.reason);
    lines.extend((!answers.is_empty()).then(|| what_answers(answers)));
    lines.extend([words.impact, words.button, String::new()]);
    lines.join("\n")
}

/// `svrngs share --readers`: the account `lend`'s reading apps get, signed in once where the table says how, else a
/// pasted Authorization value; kept.
async fn share_readers(
    here: &impl Here,
    lend: &Lend,
    (port, terms): (NonZeroU16, Terms),
) -> Result<(), Refusal> {
    let name = &lend.name;
    let ask = |words: String, shown| here.prompt(name, &words, shown);
    let refused = |why: String| Refused::Readers(name.clone(), why);
    let unsent = |why| refused(share::unsent_words(name, why));
    let checked = || async { here.bound(lend).await.map_err(unsent) };
    if let Some(how) = share::key_of(&lend.kind, terms) {
        let key = ask(format!("Paste the key you made in {name}: "), false)?;
        let key = key.ok_or_else(|| refused("nothing was given".into()))?;
        let tried = match how.2.is_empty() {
            true => None,
            false => share::tried(checked().await?, port, Some(how), &key).await,
        };
        let said = share::key_said(&lend.kind, tried).map_err(&refused)?;
        share::keep_key(here.root(), name, Some(how), &key).map_err(|e| refused(e.to_string()))?;
        eprintln!("{said} Apps that read {name} are let in with that key, to look only; a person opening it still signs in as themselves.");
        return Ok(());
    }
    let line = match share::readers_of(&lend.kind, terms) {
        Some(how) => {
            let words =
                format!("The name of the account in {name} that apps reading it are let in as: ");
            let account = ask(words, true)?.unwrap_or_default();
            let password = ask("Its password: ".into(), false)?.unwrap_or_default();
            share::sign_in_readers(checked().await?, port, how, &account, &password)
                .await
                .map_err(refused)?
        }
        None => ask(
            format!(
                "Paste what an app reading {name} is let in with, in its Authorization header: "
            ),
            false,
        )?
        .ok_or_else(|| refused("nothing was given".into()))?,
    };
    lend::keep_readers(here.root(), name, (lend::SECRET_HEADER, &line))
        .map_err(|e| refused(e.to_string()))?;
    eprintln!("Apps that read {name} are let in as that account, to look only; a person opening it still signs in as themselves.");
    Ok(())
}

/// The terms groups `groups` hold for `kind` in `programs/<kind>.txt`, via svrngs running here (`Folders::agreed`,
/// CONTRACTS §2); refused, never empty.
async fn terms_of(here: &impl Here, kind: &Program, groups: &[String]) -> Result<Read, Refusal> {
    let named = |name: &String| group_named(here.root(), name).map(|g| g.id());
    let ids: Vec<String> = groups.iter().map(named).collect::<Result<_, _>>()?;
    let (ok, text) = here.ask(PROGRAMS_ROUTE, &(ids, kind)).await?;
    tracing::debug!(target: "cli", ?groups, %kind, ok, text, "cli: share — its groups' own terms for the program, read through their records, or why not");
    // An older svrngs answers what it can't read in words, not JSON.
    match (ok, serde_json::from_str::<(String, String)>(&text)) {
        (true, Ok((text, by))) => Ok((text.leak(), by)),
        (false, _) => Err(serde_json::from_str(&text)
            .map_or(Refused::Older, Refused::Said)
            .into()),
        (true, Err(_)) => Err(Refused::Older.into()),
    }
}

/// A group's own terms ([`terms_of`]), and who wrote them where, as its
/// lender is told it after their `accounts:` or `header:` words.
type Read = (Terms, String);

/// `svrngs approve`: lend `name`'s port approved only as its lender saw it, by `token` or a y at a terminal; else
/// nothing approved (SHARE_BINDING §5.4).
pub fn approve(
    here: &impl Here,
    name: &LendName,
    (pid, token): (Option<share::Pid>, Option<String>),
    keeping: Keeping,
) -> Result<String, Refusal> {
    let (lend, port) = share::shared(here.root(), name)?;
    let read = || here.answering(lend.raw(), port, pid.map(|p| p.pid));
    let terminal = here.terminal();
    tracing::debug!(target: "cli", lend = %name, given = token.is_some(), terminal, "cli: approve — what answers approved by the token given, else said and asked at a terminal, else refused");
    let token = match token {
        Some(token) => token,
        None if !terminal => return Err(Refused::Unshown(name.clone()).into()),
        None => {
            let (seen, answers) = share::approve((port, lend.raw()), read(), pid, None)?;
            let asked = format!("Now answering on {name}'s port: {}. Keep sharing {name} with it? Type y, then press Enter: ", what_answers(&answers));
            if !said_yes(here, name, &asked)? {
                return Ok(format!("Nothing approved: {name} stays closed.\n"));
            }
            share::token(&seen)
        }
    };
    let read = read();
    let follows = read.as_ref().ok().and_then(|r| r.follows.clone());
    let (approved, answers) = share::approve((port, lend.raw()), read, pid, Some(&token))?;
    let keep = share::granted(&lend, (&approved, &answers), keeping)?;
    let again = keep
        .as_ref()
        .map_or("", |_| ", and each time it starts again");
    share::reapproved(here.root(), name, (approved, keep), follows)?;
    let kept = what_answers(&answers);
    Ok(format!("{name} is kept to {kept} now{again}.\n"))
}

/// `svrngs approve`: lend `name`, then each going with it (GIVE §6.1 #8); a token or pid names one port's program, so
/// a set refuses them.
fn approve_set(
    here: &impl Here,
    name: &LendName,
    (pid, token): (Option<share::Pid>, Option<String>),
) -> Result<String, Refusal> {
    let going =
        lend::companions(here.root(), name).map_err(unkept(name, "is approved as before"))?;
    tracing::debug!(target: "cli", lend = %name, ?going, "cli: approve — a lend and each going with it");
    if !going.is_empty() && (pid.is_some() || token.is_some()) {
        let each: Vec<_> = going.iter().map(LendName::as_str).collect();
        let words = format!("--token and --pid each name one port's program, and {name}'s bundle holds {} too: approve each by its own name with them, or run `svrngs approve {name}` at a terminal", each.join(", "));
        return Err(Refused::Said(words).into());
    }
    let mut said = approve(here, name, (pid, token), Keeping::Shown)?;
    for each in &going {
        said += &approve(here, each, (None, None), Keeping::Shown)?;
    }
    Ok(said)
}

/// `svrngs keep <port> -- <command>`: the lend on `port` kept running from the command, then approved only as that kept
/// job's grant; else nothing.
async fn keep(here: &impl Here, port: &str, args: &[String]) -> Result<String, Refusal> {
    let unlent = || Refused::Said(format!("Nothing is lent on port {port} here. {UNLENT}"));
    let lent = lend::all(here.root()).map_err(|e| Refused::Said(e.to_string()))?;
    let on = |l: Lend| Some((l.port().filter(|p| p.to_string() == port)?, l));
    let (at, lend) = lent.into_iter().flatten().find_map(on).ok_or_else(unlent)?;
    if let Some(main) = &lend.terms.part_of {
        // One program serves a set: it is kept by its main's port.
        let at = lend::read(here.root(), main)
            .ok()
            .flatten()
            .and_then(|m| m.port());
        let at = at.map_or("its port".to_string(), |p| p.to_string());
        let words = format!("{} is bundled with {main}, so it runs as {main} does: `svrngs keep {at} -- <command>` keeps {main} running", lend.name);
        return Err(Refused::Said(words).into());
    }
    // Its folder is the one this runs in, which it starts in too.
    let argv = args
        .strip_prefix(&["--".to_owned()])
        .unwrap_or(args)
        .to_vec();
    let folder = std::path::absolute(".").map_err(|e| Refused::Said(e.to_string()))?;
    let runs = KeepRuns::Words {
        argv,
        folder,
        argv0: None,
    };
    let said = kept(here, lend.name.to_string(), at, runs, false).await?;
    #[cfg(unix)]
    let named = svrngs_node::keep::Name::new(lend.name.as_str());
    #[cfg(unix)]
    let unit = svrngs_node::job::kept_as(&named.map_err(|e| Refused::Said(e.to_string()))?);
    #[cfg(not(unix))]
    let unit = lend.name.to_string();
    let read = here.answering(lend.raw(), at, None);
    let (seen, _) = share::approve((at, lend.raw()), read, None, None)?;
    let token = (None, Some(share::token(&seen)));
    let approved = approve(here, &lend.name, token, Keeping::Kept(Some(&unit)))?;
    Ok(format!("{said}\n{approved}"))
}
const UNLENT: &str =
    "Lend it first on your home page (`svrngs open`), with Lend apps, then run this again.";

/// `svrngs run <name> --port <port> [--folder] [--at-boot]` with a command after `--`, `--command`, or `--card
/// <compose.yaml>`: kept running ([`kept`]).
async fn run_app(here: &impl Here, name: String, args: &[String]) -> Result<String, Refusal> {
    let said = |why: String| Refusal::from(Refused::Said(why));
    let mut parts = args.splitn(2, |w| w == "--");
    let mut flags = parts.next().unwrap_or_default();
    let argv = parts.next().filter(|a| !a.is_empty());
    let (mut port, mut folder, mut line, mut card, mut at_boot) = (None, None, None, None, false);
    while let [flag, rest @ ..] = flags {
        flags = match (flag.as_str(), rest) {
            ("--port", [v, rest @ ..]) if port.is_none() => {
                let read = v.parse::<NonZeroU16>();
                port = Some(read.map_err(|_| said("Give a port from 1 to 65535.".into()))?);
                rest
            }
            ("--folder", [v, rest @ ..]) if folder.is_none() => (folder = Some(v), rest).1,
            ("--command", [v, rest @ ..]) if line.is_none() => (line = Some(v), rest).1,
            ("--card", [v, rest @ ..]) if card.is_none() => (card = Some(v), rest).1,
            ("--at-boot", rest) if !at_boot => (at_boot = true, rest).1,
            _ => return Err(said(format!("unexpected Run option: {flag}"))),
        };
    }
    let port = port.ok_or_else(|| said("Give the port it answers on with --port.".into()))?;
    let runs = match (argv, line, card) {
        (Some(argv), None, None) => KeepRuns::Words {
            argv: argv.to_vec(),
            folder: std::path::absolute(folder.map_or(".", String::as_str))
                .map_err(|e| said(e.to_string()))?,
            argv0: None,
        },
        (None, Some(command), None) => KeepRuns::Line {
            command: command.clone(),
            folder: folder.cloned().unwrap_or_default(),
        },
        (None, None, Some(card)) => KeepRuns::Card {
            text: std::fs::read_to_string(card).map_err(|e| said(format!("{card}: {e}")))?,
        },
        _ => {
            return Err(said(
                "Give one command: after --, with --command, or with --card.".into(),
            ))
        }
    };
    kept(here, name, port, runs, at_boot).await
}

/// `runs` kept as `name` on `port`. A shell-split command is shown and kept only on Enter, so a mistaken line never
/// runs unseen; no terminal: not kept.
async fn kept(
    here: &impl Here,
    name: String,
    port: NonZeroU16,
    runs: KeepRuns,
    mut at_boot: bool,
) -> Result<String, Refusal> {
    if let KeepRuns::Words { argv, folder, .. } = &runs {
        if !here.terminal() {
            tracing::debug!(target: "cli", name, "cli: run — refused, no terminal to press Enter in");
            return Err(Refused::Said("svrngs keep asks you to press Enter in a terminal before it keeps anything, and there is no terminal here, so nothing was kept. Run it in a terminal, or use Keep it running on your home page.".into()).into());
        }
        let shown = argv.iter().map(String::as_str);
        let shown =
            shlex::try_join(shown).unwrap_or_else(|_| "(a command with a NUL in it)".into());
        let asked = format!("\nsvrngs will keep this running as {name}, answering on port {port}, and start it again after a restart:\n\n    {shown}\n    in {}\n\nPress Enter to keep it, or Ctrl+C to leave everything as it is. ", folder.display());
        if here.typed(&asked).as_deref() != Some("") {
            return Err(Refused::Said("Nothing was kept.".into()).into());
        }
        #[cfg(unix)]
        if !at_boot && svrngs_node::keep::mine::asks_at_boot() {
            let asked = format!("{} [y/N] ", svrngs_node::keep::mine::AT_BOOT_ASK);
            at_boot = matches!(here.typed(&asked).as_deref(), Some("y" | "Y" | "yes"));
        }
    }
    let asked = KeepAsk {
        name,
        port,
        runs,
        at_boot,
    };
    let answer = here.ask(plan::KEEP_ROUTE, &asked).await?;
    tracing::debug!(target: "cli", ok = answer.0, text = answer.1, "cli: run — svrngs running here answered");
    answered(&answer)
        .map_err(|told| Refused::Said(told.map_or(answer.1.clone(), |t| t.error)).into())
}

/// `asked`, said at this terminal, and the line typed after it, trimmed;
/// none where nothing could be read, an end of input included.
fn typed(asked: &str) -> Option<String> {
    use std::io::{BufRead, Write};
    eprint!("{asked}");
    let _ = std::io::stderr().flush();
    let mut line = String::new();
    let read = std::io::stdin().lock().read_line(&mut line);
    tracing::debug!(target: "cli", ?read, "cli: run — a question at the terminal answered");
    matches!(read, Ok(n) if n > 0).then(|| line.trim().to_string())
}

/// `svrngs rules <name> [--first on|off] [--cores <n>|none] [--memory <size>|none]`: a kept program's rules changed via
/// svrngs running here; said whole.
async fn rules(here: &impl Here, name: String, flags: &[String]) -> Result<String, Refusal> {
    let mut rules = plan::Rules::new();
    let mut flags = flags;
    while let [flag, word, rest @ ..] = flags {
        let rule = match flag.as_str() {
            "--first" => plan::Rule::First,
            "--cores" => plan::Rule::Cores,
            "--memory" => plan::Rule::Memory,
            _ => break,
        };
        if rules.insert(rule, word.clone()).is_some() {
            break;
        }
        flags = rest;
    }
    if let [flag, ..] = flags {
        return Err(Refused::Said(format!("unexpected rules option: {flag}. Give --first on|off, --cores <n>|none or --memory <size>|none, each once.")).into());
    }
    let answer = here.ask(plan::RULES_ROUTE, &(name, rules)).await?;
    tracing::debug!(target: "cli", ok = answer.0, text = answer.1, "cli: rules — svrngs running here answered");
    let (said, after): (String, String) = answered(&answer)
        .map_err(|told| Refused::Said(told.map_or(answer.1.clone(), |t| t.error)))?;
    Ok(format!("{said}\n{after}"))
}

/// What answers on a port, as its lender is told: each program in its folder, or another's account, joined by "and".
/// `share::approve` refuses none.
fn what_answers(answers: &[Answer]) -> String {
    let said: Vec<String> = answers.iter().map(ToString::to_string).collect();
    said.join(" and ")
}

/// `svrngs unshare`: withdraw lend `name` from `here`'s data dir, as the home page's Stop does ([`withdrawn`]), or take
/// `groups` from who can open it.
pub async fn unshare(
    here: &impl Here,
    name: &LendName,
    groups: &[String],
) -> Result<Said, Refusal> {
    let root = here.root();
    let keep = |e: lend::LendError| {
        tracing::debug!(target: "cli", lend = %name, error = %e, "cli: unshare — the lend cannot be withdrawn");
        Unjudged::Keep(name.to_string())
    };
    let ids = groups.iter().map(|g| group_named(root, g).map(|s| s.id()));
    let ids = ids.collect::<Result<Vec<_>, _>>()?;
    let narrowed = |lend: &mut Lend| {
        if let Audience::Selected(kept) = &mut lend.terms.audience {
            kept.retain(|id| !ids.contains(id));
        }
    };
    tracing::debug!(target: "cli", lend = %name, groups = ids.len(), "cli: unshare — those groups only, or none named and it is withdrawn");
    let (done, said): (_, fn(LendName) -> Said) = match ids.is_empty() {
        true => (withdrawn(here, name).await?, Said::Unshared),
        // A companion's groups are its main's, so they are narrowed there.
        false => (
            lend::deciding(root, name).and_then(|n| lend::mutate(root, &n, narrowed)),
            Said::Narrowed,
        ),
    };
    if done.map_err(keep)? {
        return Ok(said(name.clone()));
    }
    // Each lend that reads, its name.
    let lent = lend::all(root).map_err(keep)?.into_iter().flatten();
    let lent = lent.map(|l| l.name).collect();
    tracing::debug!(target: "cli", lend = %name, "cli: unshare — refused, nothing lent by that name");
    let name = name.clone();
    Err(Refused::NotLent { name, lent }.into())
}

/// `svrngs trust`: `key` added to lend `name`'s trusted keys in `words`, committed on return ([`lend::trust`] judges it
/// and sets the longest pass).
pub fn trust(
    root: &Path,
    name: &LendName,
    key: lend::Signer,
    words: String,
) -> Result<Said, Refusal> {
    let not_yet = unkept(name, "trusts no new key");
    let found = lend::trust(root, name, key, words.clone()).map_err(not_yet)?;
    tracing::debug!(target: "cli", lend = %name, ?found, "cli: trust — the key added, or why not");
    match found {
        lend::Trusting::Added => {}
        lend::Trusting::Unlent => return Err(not_lent(root, name)),
        lend::Trusting::Listed => return Err(Refused::Listed(name.clone()).into()),
        lend::Trusting::NotAPage => return Err(Refused::NotAPage(name.clone()).into()),
    }
    let open = open_to(root, &lent_here(root, name, "trusts that key now")?);
    Ok(Said::Trusted(name.clone(), open, words))
}

/// `svrngs trust --from`: a link for `to` to borrow lend `name` from this computer at the build's relays
/// ([`svrngs_node::borrow::lend_to`]); key listed.
pub fn lend_to(
    root: &Path,
    relay: &RelayConfig,
    name: &LendName,
    to: String,
    from: String,
) -> Result<Said, Refusal> {
    // A group this computer is in is lent to by `share --group`: a link is a secret for a group its lender is not in,
    // so none is made for one it is.
    let held = group::groups(root);
    let mine = |s: &&Seed| s.name().to_string().eq_ignore_ascii_case(to.trim());
    if let (Some(mine), Ok((lend, port))) = (held.iter().find(mine), share::shared(root, name)) {
        tracing::debug!(target: "cli", lend = %name, group = %mine.name(), "cli: trust --from — refused, the group named is one this computer is in");
        return Err(Refused::Said(format!("You’re in {0} on this computer, so it needs no link. To lend {name} to it, run `svrngs share {port} --program {1} --name {name} --group \"{0}\"`, with a --group for each group that opens it. A link is for a group you’re not in.", mine.name(), lend.kind)).into());
    }
    let key = identity::load_or_generate_node_key(root)?;
    let issuer = svrngs_node::iroh::SecretKey::from_bytes(&key.to_bytes()).public();
    let lent = svrngs_node::borrow::lend_to(root, (issuer, relay.build()), name, to.clone(), from);
    let made = lent.map_err(unkept(name, "lends to no one new"))?;
    let link = match made {
        Ok(made) => made.encode(),
        Err(lend::Trusting::Listed) => return Err(Refused::Linked(name.clone(), to).into()),
        Err(lend::Trusting::NotAPage) => return Err(Refused::NotAPage(name.clone()).into()),
        Err(lend::Trusting::Unlent | lend::Trusting::Added) => return Err(not_lent(root, name)),
    };
    let open = open_to(root, &lent_here(root, name, "lends to them now")?);
    Ok(Said::Lent(name.clone(), open, to, link))
}

/// `svrngs unshare <name> --key`: each key `named` (key or lender's words) removed from the lend's trusted keys; names
/// are unique ([`lend::trust`]).
pub fn untrust(root: &Path, name: &LendName, named: &[String]) -> Result<Said, Refusal> {
    let still = "still trusts every key it did";
    let keys = lent_here(root, name, still)?.terms.keys;
    let is = |k: &lend::Key, raw: &String| k.key.as_str() == raw || &k.name == raw;
    let any = |k: &lend::Key| named.iter().any(|raw| is(k, raw));
    if let Some(raw) = named.iter().find(|raw| !keys.iter().any(|k| is(k, raw))) {
        let trusted: Vec<&str> = keys.iter().map(|k| k.name.as_str()).collect();
        let trusted = Some(trusted.join(", ")).filter(|t| !t.is_empty());
        tracing::debug!(target: "cli", lend = %name, raw, "cli: unshare --key — refused, no key it trusts is that");
        let trusted = trusted.unwrap_or("no key".into());
        return Err(Refused::NotTrusted(name.clone(), raw.clone(), trusted).into());
    }
    let words = keys.into_iter().filter(any).map(|k| k.name).collect();
    let taken = lend::mutate(root, name, |l| l.terms.keys.retain(|k| !any(k)));
    if !taken.map_err(unkept(name, still))? {
        return Err(not_lent(root, name));
    }
    tracing::debug!(target: "cli", lend = %name, ?named, "cli: unshare --key — those keys taken away");
    Ok(Said::Untrusted(name.clone(), words))
}

/// A group this computer holds, of `held`, by its name; any other by its id.
fn called(held: &[Seed], id: &str) -> String {
    let seed = held.iter().find(|s| s.id() == id);
    seed.map_or(id.to_string(), |s| s.name().to_string())
}

/// Who `lend` is open to, as its lender is told it: its groups by name,
/// then whoever holds a pass from a key it trusts, by its lender's words.
pub fn open_to(root: &Path, lend: &Lend) -> String {
    let held = group::groups(root);
    let ids = lend.terms.audience.ids().unwrap_or_default();
    let groups: Vec<String> = ids.iter().map(|id| called(&held, id)).collect();
    let keys: Vec<&str> = lend.terms.keys.iter().map(|k| k.name.as_str()).collect();
    let mut said = groups.join(", ");
    if !keys.is_empty() {
        let and = if said.is_empty() { "" } else { ", and to " };
        said += &format!("{and}whoever holds a pass from {}", keys.join(" or "));
    }
    let paused = "no one yet".to_string();
    Some(said).filter(|s| !s.is_empty()).unwrap_or(paused)
}

/// How long `mine --for` holds or `share --for` lends, from `7d`, `1h` or `90m` (LENDER_HOLD §3.9): minutes, one to a
/// year, so its end never wraps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ForSpan(u32);

impl ForSpan {
    pub fn parse(typed: &str) -> Option<Self> {
        let units = [('d', 1440), ('h', 60), ('m', 1)];
        let (n, each) = units
            .iter()
            .find_map(|(u, each)| Some((typed.strip_suffix(*u)?, *each)))?;
        let minutes = n.parse::<u32>().ok()?.checked_mul(each)?;
        (1..=366 * 24 * 60)
            .contains(&minutes)
            .then_some(Self(minutes))
    }

    pub fn minutes(self) -> u32 {
        self.0
    }
}

/// As a person says it: "1 hour", "90 minutes".
impl std::fmt::Display for ForSpan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (n, unit) = if self.0.is_multiple_of(60) {
            (self.0 / 60, "hour")
        } else {
            (self.0, "minute")
        };
        write!(f, "{n} {unit}{}", if n == 1 { "" } else { "s" })
    }
}

/// `svrngs mine`: the lender using `name` for `span`, until they say, or done (LENDER_HOLD.md §3.9), worded by
/// [`lend::Held::of`], never decided here.
pub fn mine(
    root: &Path,
    name: &LendName,
    span: Option<Option<ForSpan>>,
) -> Result<String, Refusal> {
    let still = "is shared as it was";
    let now = svrngs_node::door::unix_now()
        .ok_or(Refused::Said("this computer's clock can't be read".into()))?;
    let at = |m: ForSpan| lend::Back::At(now + 60 * i64::from(m.minutes()));
    let back = span.map(|m| m.map_or(lend::Back::Done, at));
    let limit = lent_here(root, name, still)?.terms.limit;
    lend::keep_mine(root, name, back, now).map_err(unkept(name, still))?;
    tracing::debug!(target: "cli", lend = %name, ?back, ?limit, "cli: mine — its lender using it, or done");
    let until = match span {
        None => return Ok(format!("You’re done with {name}. It’s shared again.\n")),
        Some(None) => format!("until you say: `svrngs mine {name} --done`"),
        Some(Some(m)) => format!("for {m}"),
    };
    Ok(match lend::Held::of(limit) {
        lend::Held::Lock => format!("Sharing is paused while you use {name}, {until}.\n"),
        lend::Held::OnePlace(_) => {
            format!("You keep one place of {name} {until}. Your group shares the rest.\n")
        }
    })
}

/// Lend `name` as declared here; refused as [`unkept`] with what `still` holds, or as [`not_lent`].
fn lent_here(root: &Path, name: &LendName, still: &'static str) -> Result<Lend, Refusal> {
    let read = lend::read(root, name).map_err(unkept(name, still))?;
    read.ok_or_else(|| not_lent(root, name))
}

fn not_lent(root: &Path, name: &LendName) -> Refusal {
    let lent = lend::all(root).into_iter().flatten().flatten();
    let (name, lent) = (name.clone(), lent.map(|l| l.name).collect());
    tracing::debug!(target: "cli", lend = %name, "cli: refused — nothing lent by that name");
    Refused::NotLent { name, lent }.into()
}

/// Why a lend's declaration could not be read or changed, traced, and said
/// after what `still` holds of its keys: what stopped, why, and the fix.
pub(crate) fn unkept(name: &LendName, still: &'static str) -> impl Fn(lend::LendError) -> Unjudged {
    let name = name.clone();
    move |e| {
        tracing::debug!(target: "cli", lend = %name, error = %e, "cli: the lend cannot be changed");
        Unjudged::Untouched(name.clone(), still, e.to_string())
    }
}

/// Lend `name` withdrawn ([`room::withdraw`]), room off first: by svrngs running here, else by this command holding the
/// data dir (`withdraw_stopped`).
async fn withdrawn(
    here: &impl Here,
    name: &LendName,
) -> Result<Result<bool, lend::LendError>, Refusal> {
    let root = here.root();
    let key = svrngs_node::actor_of(&identity::load_or_generate_node_key(root)?);
    let claimed = claim(root);
    let running = matches!(claimed, Err(Refusal::Refused(Refused::Busy(_))));
    tracing::debug!(target: "cli", lend = %name, running, "cli: unshare — the room told by svrngs running here, else by its own owner here");
    if running {
        // svrngs's refusal in its words, or why it was not asked.
        let off = |key, name| async move {
            let asked = here
                .ask(room::ROUTE, &room::RoomAsk::Off { key, name })
                .await;
            let (ok, said) = asked.map_err(|refused| refused.to_string())?;
            ok.then_some(()).ok_or(said)
        };
        return Ok(room::withdraw(root, &key, name, off).await);
    }
    let _held = claimed?;
    Ok(room::withdraw_stopped(root, &key, name).await)
}

/// What the bare command prints: the groups held, where apps reach them,
/// and what the people in them lend, asked now.
pub async fn running(root: &Path, node: &Node) -> Said {
    let (older, groups): (Vec<_>, Vec<_>) = group::groups(root).into_iter().partition(Seed::older);
    let named = |seeds: Vec<Seed>| seeds.iter().map(|s| s.name().clone()).collect();
    Said::Running {
        groups: named(groups),
        older: named(older),
        api: node.api_addr(),
        lends: node.lends().await,
    }
}

/// A verb on a started node, asked of it as of svrngs running here
/// ([`asked`]), then the wait for Ctrl-C.
async fn serve(
    mut command: Verb,
    root: &Path,
    node: &Node,
    relay: &RelayConfig,
) -> Result<(), Refusal> {
    let stays = !matches!(command, Verb::Join { run: false, .. });
    // The wait for a relay before the exchange is Host::join's, so the home page and a running svrngs wait as this does.
    if let Verb::Join { person, .. } = &mut command {
        let named = person.take().or_else(user_name);
        *person = Some(named.ok_or(Refused::NoNameToJoin)?);
    }
    let said = match command {
        Verb::Run => running(root, node).await.to_string(),
        verb => asked(&root.to_path_buf(), verb, relay).await?,
    };
    println!("{said}");
    if !stays {
        tracing::debug!(target: "cli", "cli: join --no-run — stopping once in");
        return Ok(());
    }
    println!("Leave this running; Ctrl-C stops it.");
    node.stopped().await;
    tracing::debug!(target: "cli", "cli: stopping");
    Ok(())
}

/// A join the node did not let this computer in by, in the command's
/// refusals.
impl From<NotJoined> for Refusal {
    fn from(why: NotJoined) -> Self {
        match why {
            NotJoined::LinkRefused => Refused::LinkRefused.into(),
            NotJoined::NameTaken { holder, group } => Refused::NameTaken { holder, group }.into(),
            NotJoined::IssuerAway => Unjudged::IssuerAway.into(),
            NotJoined::Offline => Unjudged::Offline.into(),
            NotJoined::Keep { group } => Unjudged::Keep(group.to_string()).into(),
            NotJoined::Left { group } => Refused::Left(group).into(),
            NotJoined::Older { group } => Refused::MadeOlder(group).into(),
            why @ (NotJoined::Asked { .. } | NotJoined::InWith { .. }) => {
                Refused::Said(why.to_string()).into()
            }
        }
    }
}

/// `verb` asked of svrngs running over `here`'s data dir, the one writer of this computer's acts; the command words
/// what it answered.
pub async fn asked(here: &impl Here, verb: Verb, relay: &RelayConfig) -> Result<String, Refusal> {
    let tried = &relay.relay_urls;
    Ok(match verb {
        Verb::Room(names) => room(here, names).await?.to_string(),
        Verb::Join { link, person, .. } => {
            let person = person.or_else(user_name).ok_or(Refused::NoNameToJoin)?;
            join_running(here, &link, &person).await?.1
        }
        Verb::Link {
            group,
            origin,
            device,
            relays,
        } => link_running(here, &group, origin, device, relays, tried).await?,
        Verb::New {
            name,
            person,
            origin,
            relays,
        } => new_running(here, name, person, origin, relays, tried).await?,
        _ => unreachable!("asked only of what svrngs running here does"),
    })
}

/// How soon a join held as an ask is asked again, so it joins a few seconds after its Let in: a dial each time.
const ASK_AGAIN: Duration = Duration::from_secs(5);

/// `svrngs join` via the running svrngs (the one writer) or one [`serve`] started; one answering none of it is older:
/// [`Refused::Older`], not the lock's.
async fn join_running(
    here: &impl Here,
    link: &Link,
    person: &Name,
) -> Result<(String, String), Refusal> {
    let whole = match &link.origin {
        Some(page) => https_link(page, &link.token),
        None => client_link(&link.token),
    };
    let asked = JoinAsk {
        link: whole,
        person: person.as_str().to_string(),
    };
    let older = |why: String| {
        tracing::debug!(target: "cli", %why, "cli: the svrngs running here answered no join, as one of an older build does not");
        Refused::Older
    };
    let mut waiting = false;
    let said = loop {
        let (_, text) = here.ask(JOINS_ROUTE, &asked).await?;
        let said: JoinOutcome =
            serde_json::from_str(&text).map_err(|e| older(format!("{e}: {text}")))?;
        let JoinOutcome::Not(why @ NotJoined::Asked { .. }) = &said else {
            break said;
        };
        if !std::mem::replace(&mut waiting, true) {
            println!("{why}\nKeep this window open; it joins by itself.");
        }
        tracing::debug!(target: "cli", "cli: the join is held as an ask, so it is asked again in ASK_AGAIN");
        tokio::time::sleep(ASK_AGAIN).await;
    };
    let (seed, person, dir, placed) = match said {
        JoinOutcome::In {
            seed,
            person,
            dir,
            placed,
        } => (seed, Some(person), dir, placed),
        JoinOutcome::AlreadyIn { seed, dir, placed } => (seed, None, dir, placed),
        JoinOutcome::Not(why) => return Err(why.into()),
    };
    let seed = Seed::from_text(&seed).map_err(&older)?;
    let first = match person {
        Some(person) => Said::Joined {
            seed: seed.clone(),
            person,
        },
        None => Said::AlreadyIn(seed.clone()),
    };
    let folder = Said::told_folder(&seed, dir, placed);
    Ok((seed.id(), format!("{first}{folder}")))
}

/// The name a group knows its founder or joiner by without `--as`: the `$USER` account's full name, else `$USER`
/// (bash-person (e)); always printed.
pub fn user_name() -> Option<Name> {
    let user = std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" }).ok()?;
    let full = full_name(&user);
    let taken =
        (full.as_deref().and_then(|f| Name::parse(f).ok())).or_else(|| Name::parse(&user).ok());
    tracing::debug!(target: "cli", %user, ?full, ?taken, "cli: the name with no --as — the account's full name if it is a name, else $USER");
    taken
}

/// The account's full name if the system shows one: macOS `id -F`, Linux GECOS to its first comma, Windows
/// `Get-LocalUser` (language-independent).
fn full_name(user: &str) -> Option<String> {
    let local = format!(
        "(Get-LocalUser -Name '{}').FullName",
        user.replace('\'', "''")
    );
    let (cmd, args) = match (cfg!(target_os = "macos"), cfg!(windows)) {
        (true, _) => ("id", vec!["-F", user]),
        (_, true) => ("powershell", vec!["-NoProfile", "-Command", &local]),
        _ => ("getent", vec!["passwd", user]),
    };
    let out = std::process::Command::new(cmd).args(args).output().ok();
    let text = String::from_utf8(out.filter(|o| o.status.success())?.stdout).ok()?;
    let name = match cfg!(target_os = "linux") {
        true => text.split(':').nth(4)?.split(',').next()?.trim(),
        false => text.trim(),
    };
    (!name.is_empty()).then(|| name.to_string())
}

/// The groups `share` lends to, each `--group` per [`group_named`]: none named is none, never all (LENDING_SCOPE).
/// Declaration keeps the selected order.
pub fn audience_of(
    root: &Path,
    named: &[String],
) -> Result<(Audience, std::collections::BTreeMap<String, String>), Refusal> {
    let (mut ids, mut names) = (Vec::new(), std::collections::BTreeMap::new());
    for reference in named {
        let group = group_named(root, reference)?;
        let id = group.id();
        if names.insert(id.clone(), group.name().to_string()).is_none() {
            ids.push(id);
        }
    }
    Ok((Audience::Selected(ids), names))
}

/// The one group held under `root` that `reference` names, by its name or
/// the start of its id ([`group::named`]): `link`'s and `share --folder`'s.
pub fn group_named(root: &Path, reference: &str) -> Result<Seed, Refusal> {
    let held = group::groups(root);
    match group::named(&held, reference).as_slice() {
        [] => {
            tracing::debug!(target: "cli", reference, held = held.len(), "cli: refused — no group by that name");
            Err(Refused::NoGroup(reference.to_string()).into())
        }
        [one] if one.older() => {
            tracing::debug!(target: "cli", reference, "cli: refused — an older svrngs made the group, so nothing in it changes");
            Err(Refused::MadeOlder(one.name().clone()).into())
        }
        [one] => Ok((*one).clone()),
        many => {
            let ids = many.iter().map(|s| s.id()[..8].to_string()).collect();
            tracing::debug!(target: "cli", reference, n = many.len(), "cli: refused — the name is ambiguous");
            let name = reference.to_string();
            Err(Refused::Ambiguous { name, ids }.into())
        }
    }
}

/// `svrngs new` via the running svrngs, the one writer ([`group::NEW_ROUTE`]): page checked first, an unreached relay
/// said; no group answered is older.
async fn new_running(
    here: &impl Here,
    name: Name,
    person: Option<Name>,
    origin: Option<Origin>,
    relays: Vec<RelayUrl>,
    tried: &[String],
) -> Result<String, Refusal> {
    let person = person
        .or_else(user_name)
        .ok_or_else(|| Refused::NoName(name.clone()))?;
    let page = checked_page(origin).await?;
    let asked = group::NewAsk {
        name: name.as_str().into(),
        person: person.as_str().into(),
        origin: page.map(|p| p.as_str().into()),
        relays,
    };
    let answer = here.ask(group::NEW_ROUTE, &asked).await?;
    let made: group::NewMade = answered(&answer).map_err(|told| -> Refusal {
        let Some(told) = told else { return Refused::Older.into() };
        tracing::debug!(target: "cli", why = told.error, "cli: refused — the svrngs running here made no group");
        Unjudged::Keep(name.to_string()).into()
    })?;
    let seed = Seed::from_text(&made.seed).map_err(|_| Refused::Older)?;
    tracing::debug!(target: "cli", online = made.online, ?tried, "cli: new — made by the svrngs running here, which had reached a relay or not");
    unreached(made.online, tried);
    let link = Printed::told(made.client, made.https);
    let folder = Said::told_folder(&seed, made.dir, made.placed);
    let beside = made.beside;
    Ok(format!("{}\n{folder}", Said::Made { seed, link, beside }))
}

/// `svrngs link` via the running svrngs, the one writer ([`LINKS_ROUTE`]): page checked first, refusals in their words;
/// no link answered is older.
async fn link_running(
    here: &impl Here,
    group: &str,
    origin: Option<Origin>,
    device: bool,
    relays: Vec<RelayUrl>,
    tried: &[String],
) -> Result<String, Refusal> {
    let page = checked_page(origin).await?;
    let seed = group_named(here.root(), group)?;
    let asked = Linking {
        group: seed.id(),
        device,
        relays,
        origin: page.map(|p| p.as_str().into()),
        ..Linking::default()
    };
    let answer = here.ask(LINKS_ROUTE, &asked).await?;
    tracing::debug!(target: "cli", ok = answer.0, text = answer.1, "cli: link — svrngs running here answered");
    let made: LinkMade = answered(&answer).map_err(|told| -> Refusal {
        let Some(Told { error, kind }) = told else { return Refused::Older.into() };
        tracing::debug!(target: "cli", error, kind, "cli: refused — svrngs running here made no link");
        match kind.as_str() {
            "not_in" => Refused::NotIn(seed.name().clone()).into(),
            "unkept" => Unjudged::Keep(seed.name().to_string()).into(),
            _ => Refused::Said(error).into(),
        }
    })?;
    // An older svrngs says nothing of a relay: nor does the command, then.
    tracing::debug!(target: "cli", online = ?made.online, ?tried, "cli: link — made by the svrngs running here, which had reached a relay or not, or did not say");
    unreached(made.online.unwrap_or(true), tried);
    let link = Printed::told(made.client, made.https);
    let device = made.device;
    Ok(Said::Linked { seed, link, device }.to_string())
}

/// Says this computer reached no relay, where it `tried` any, once [`Host::online`] came to none: by a `join` that
/// started svrngs, or by `new`/`link`.
fn unreached(online: bool, tried: &[String]) {
    if !online && !tried.is_empty() {
        tracing::debug!(target: "cli", ?tried, "cli: this computer has reached no relay, and is told so");
        let secs = svrngs_node::node::ONLINE_WAIT.as_secs();
        eprintln!("svrngs: after {secs} s, this computer has not yet reached the server your groups find it through. It goes on, and keeps trying; until it does, they may not reach you (RUST_LOG=debug names the server).");
    }
}

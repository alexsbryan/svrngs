// SPDX-License-Identifier: AGPL-3.0-or-later
//! Why the command stopped, in a person's words, and each stop's exit code, in a file of its own so changing either
//! does not touch the parser.

use std::path::PathBuf;

use svrngs_node::api::{build, ApiError, PROVE_WITHIN};
use svrngs_node::lend::LendName;
use svrngs_node::oidc::KeyFailure;

use crate::group::Name;
use crate::identity::KeyError;
use crate::share::ShareRefusal;

/// Why the command stopped: refused (exit 1) or not judged, a precondition absent (exit 3); `update`'s by its verdict.
/// Words a person's (DESIGN §1).
#[derive(Debug, thiserror::Error)]
pub enum Refusal {
    #[error(transparent)]
    Refused(#[from] Refused),
    #[error(transparent)]
    Unjudged(#[from] Unjudged),
    /// `update` could not judge the page, or refused what it offered.
    #[error(transparent)]
    Update(#[from] svrngs_node::update::UpdateError),
    /// `check <port>` found what isn't as the guide asks, or couldn't judge it: its report, exiting by its verdict.
    #[error("{0}")]
    Check(crate::check::Report),
}

/// Another module's refusal, by `?`, as the kind it is.
macro_rules! refusal_from {
    ($($e:ty => $kind:ident),*) => {
        $(impl From<$e> for Refusal {
            fn from(e: $e) -> Self {
                Refusal::$kind(e.into())
            }
        })*
    };
}
refusal_from!(KeyError => Unjudged, ApiError => Unjudged, KeyFailure => Unjudged, ShareRefusal => Refused);

/// It ran and refused: exit 1.
#[derive(Debug, thiserror::Error)]
pub enum Refused {
    /// Refused in the words of what refused it: a plan, a run, a group's terms, `room`/`link --relay`, `check`, or
    /// `remove`/`handover` via `Said::Removal`.
    #[error("{0}")]
    Said(String),
    #[error(
        "svrngs is already running on this computer ({0} is held); stop it, then run this again"
    )]
    Busy(PathBuf),
    #[error("the svrngs running here is too old to do this: run `svrngs update`, then `svrngs restart`, then run this again")]
    Older,
    #[error("who are you in {0}? say `svrngs new {0} --as <your name>`")]
    NoName(Name),
    #[error("who are you? open the link again with `svrngs join <link> --as <your name>`")]
    NoNameToJoin,
    #[error("this link lets nobody new in: ask whoever sent it for a new one")]
    LinkRefused,
    #[error("someone in {group} already goes by {holder}, so you were not let in as them. If that's you, add this computer from one of yours: `svrngs link {group} --device` there makes a link it joins as you by. Else join under another name, with `--as <your name>` after the link")]
    NameTaken { holder: Name, group: Name },
    #[error("you're no longer in {0} on this computer, and you can't join it again from here yet: join from your phone or another computer instead")]
    Left(Name),
    #[error("you are in no group called {0} on this computer")]
    NoGroup(String),
    /// An older svrngs made the group: nothing in it changes now.
    #[error("{}", svrngs_node::made_older(.0.as_str()))]
    MadeOlder(Name),
    #[error("more than one group here is called {name}; say which by the start of its id: {}", ids.join(", "))]
    Ambiguous { name: String, ids: Vec<String> },
    #[error("you are not in {0} on this computer, so you cannot send its link")]
    NotIn(Name),
    #[error(transparent)]
    Share(#[from] ShareRefusal),
    #[error("{0}'s readers were not let in: {1}")]
    Readers(LendName, String),
    #[error("you lend nothing called {name} from this computer{}", lent_now(.lent))]
    NotLent { name: LendName, lent: Vec<LendName> },
    #[error("{0} has a link for {1} already. To make a new one, stop the first with `svrngs unshare {0} --key \"{1}\"`, then run this again")]
    Linked(LendName, String),
    #[error("{0} trusts that key, or a key by that name, already. To give it another name, take it away with `svrngs unshare {0} --key <key>`, then trust it again")]
    Listed(LendName),
    #[error("{0} is not a page lent from a port here (it is lent with --udp or --tcp, or from a group's folder), and a pass from a key opens only such a page: lend the page with `svrngs share <port>`, then trust the key")]
    NotAPage(LendName),
    /// The lend, the key or name as typed, and the names of those it trusts.
    #[error("{0} trusts no key {1}, by its key or its name; it trusts {2}")]
    NotTrusted(LendName, String, String),
    #[error("{0} gives each app no address of its own, so on a phone every app would open where your group's page keeps who each person is. Use a host that serves your page at every name under it, as group.svrnme.sh does")]
    NoAppAddress(String),
    #[error("the folder was refused: {0}")]
    Folder(String),
    #[error("you are in no group on this computer, so a relay for your groups would let nobody through: join one first, or say --open to relay for everyone")]
    RelayForNobody,
    #[error("svrngs approve shows you what answers on {0}'s port before it keeps sharing {0}, and there's no terminal here to ask you: run it in a terminal, or press Keep sharing it on your home page")]
    Unshown(LendName),
    /// What answers at the address svrngs wrote didn't prove it is svrngs
    /// (svrngs-node api.rs `asked`).
    #[error("Something other than your svrngs answers at {0}, where svrngs listens, so svrngs sent it none of your token. Stop that program (`lsof -nP -iTCP -sTCP:LISTEN` on a Mac, or `ss -ltnp` on Linux, names each program listening), then start svrngs again with `svrngs restart`")]
    Unproven(String),
    /// The svrngs holding `{0}`, kept by nothing at login, still holds it once asked to stop (cli.rs `stopped`): one
    /// too old to be asked.
    #[error("The svrngs running here didn't stop when asked, as one older than this one ({}) can't: stop it with `kill $(lsof -t {})`, then run this again", build(), .0.display())]
    Unstopped(PathBuf),
    /// Why cli.rs `restart` started no svrngs.
    #[error("svrngs couldn't start here: {0}")]
    Stuck(String),
    /// What keeps svrngs running at login, asked `{0}` by cli.rs `restart`,
    /// had not returned after `{1}` seconds.
    #[error("svrngs asked what keeps it running at login to start it, by `{0}`, which had not returned after {1} seconds, so svrngs stopped waiting. {then}", then = let_go())]
    Unreturned(String, u64),
    /// svrngs's login entry, at `{0}`, not written again in today's form by
    /// cli.rs `restart`, launchd or systemd having let the old one go: why.
    #[error("svrngs couldn't write its login entry ({path}) again: {1}. Delete that file, then run `svrngs open`, which writes it new", path = .0.display())]
    Unwritten(PathBuf, String),
    /// A newer svrngs than this command runs here, the build it names.
    #[error("The svrngs running here ({0}) is newer than this command ({ours}), so it was asked nothing: run `svrngs update`, then this again", ours = build())]
    Newer(String),
    /// Restarted as the login service runs it, what answers there is still
    /// another build than this command.
    #[error("svrngs restarted the svrngs your login service runs, and what answers at {0} is still another build than this one ({ours}), so svrngs sent it none of your token: your login service runs another svrngs than this one, so update that one, or use it", ours = build())]
    Unrestarted(String),
    /// `ask`'s route refused by svrngs running here: its status and words.
    #[error("svrngs refused {0}: {1} {2}")]
    Asked(String, u16, String),
    #[error(transparent)]
    Unmoved(#[from] Unmoved),
}

/// A precondition of the run is absent, so nothing is claimed: exit 3.
#[derive(Debug, thiserror::Error)]
pub enum Unjudged {
    #[error("no place for svrngs's data: set $SVRNGS_DIR, or $HOME for ~/.svrngs")]
    NoDataDir,
    #[error("cannot make {0}: {1}")]
    DataDir(PathBuf, std::io::Error),
    #[error(transparent)]
    Key(#[from] KeyError),
    #[error("this computer cannot be reached from here yet (RUST_LOG=debug says why)")]
    Start,
    #[error(transparent)]
    Api(#[from] ApiError),
    #[error(
        "svrngs can't read which ports your lends use ({0}), so it moved nothing: run it again"
    )]
    PortsUnread(String),
    #[error("this computer is online, but the computer that sent this link did not answer; it may be off, so try again later")]
    IssuerAway,
    #[error("this computer isn't online yet, so it couldn't reach the computer that sent this link: check your internet connection, then try again")]
    Offline,
    #[error("cannot keep {0} on this computer (RUST_LOG=debug says why)")]
    Keep(String),
    /// A lend's keys, as `trust` or `unshare --key` left them: `{0} {1}`.
    #[error("{0} {1}: svrngs could not read or change its settings just then ({2}). Run it again")]
    Untouched(LendName, &'static str, String),
    #[error("cannot read the password: {0}")]
    Prompt(std::io::Error),
    #[error("cannot make a sign-in for it on this computer: {0}")]
    SignIn(#[from] KeyFailure),
    #[error("svrngs is not running on this computer: start it with `svrngs`, then run this again")]
    NotRunning,
    /// What answers at svrngs's address has no proof to give, and its data
    /// dir's lock can't be looked at, so nothing is restarted.
    #[error("what answers at svrngs's address is older than this command or isn't svrngs, and svrngs can't tell whether an older svrngs holds {lock} ({1}), so it restarted nothing and sent none of your token: run `svrngs restart` if svrngs runs here, then try again", lock = .0.display())]
    Unlooked(PathBuf, std::io::Error),
    #[error("svrngs running here did not open your home page: {0}")]
    Unopened(String),
    #[error("Nothing at {0}, where svrngs listens, proved it is your svrngs within {within} seconds, so svrngs sent it none of your token. Try again in a moment; if this keeps happening, run `svrngs restart`",
        within = PROVE_WITHIN.as_secs())]
    Unanswered(String),
    #[error("cannot tell from here whether {0} gives each app an address of its own: the page does not open there (RUST_LOG=debug says why); try again")]
    CannotCheck(String),
    #[error("{0} cannot be changed on this computer (RUST_LOG=debug says why)")]
    Unchanged(Name),
    #[error("the groups this computer is in cannot be read on it ({0}), so a relay for them could not tell whom to let through")]
    GroupsUnread(String),
    #[error("the relay did not start: {0}")]
    RelayStart(String),
}

/// Why `svrngs port <n>` leaves svrngs where it is, with the port asked: a closed set (AGENTS 9).
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum Unmoved {
    #[error("svrngs listens at a port from 1024 to 65535, not {0}: below 1024 a program needs the system's leave. Choose another, as `svrngs port 7876`")]
    Range(u16),
    #[error("you lend {1} from port {0}, so svrngs can't listen there: choose another port")]
    Lent(u16, LendName),
    #[error("{word} opens {1} at port {0} on this computer, so svrngs can't listen there: choose another port", word = svrngs_node::play::word())]
    Connect(u16, LendName),
    #[error("{holder} holds port {0} on this computer: stop it, or choose another port", holder = .1.as_deref().unwrap_or("another program"))]
    Taken(u16, Option<String>),
}

/// How to see why launchd or systemd holds svrngs's login entry and not
/// start it, and to let it go, so the next `svrngs open` starts svrngs.
fn let_go() -> String {
    use svrngs_node::job::{LOGIN_AGENT, LOGIN_UNIT};
    match cfg!(target_os = "macos") {
        true => format!("`launchctl print gui/$(id -u)/{LOGIN_AGENT}` says why; `launchctl bootout gui/$(id -u)/{LOGIN_AGENT}` lets it go, and then `svrngs open` starts svrngs."),
        false => format!("`systemctl --user status {LOGIN_UNIT}` says why; `systemctl --user stop {LOGIN_UNIT}` stops it, and then `svrngs open` starts svrngs."),
    }
}

fn lent_now(lent: &[LendName]) -> String {
    let names: Vec<&str> = lent.iter().map(LendName::as_str).collect();
    let said = (!lent.is_empty()).then(|| format!("; you lend {}", names.join(", ")));
    said.unwrap_or_default()
}

impl Refusal {
    /// 1 for a refusal, 3 for a precondition absent (cli.rs's module docs); `check <port>`'s by its verdict.
    pub fn exit_code(&self) -> u8 {
        match self {
            Refusal::Check(report) => report.verdict().exit_code(),
            Refusal::Update(e) if e.judged() => 1,
            Refusal::Refused(_) => 1,
            Refusal::Unjudged(_) | Refusal::Update(_) => 3,
        }
    }
}

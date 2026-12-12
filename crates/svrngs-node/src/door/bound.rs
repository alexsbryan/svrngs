// SPDX-License-Identifier: AGPL-3.0-or-later
//! A share's port, written only through its check (SHARE_BINDING §5.2, §5.7): only [`bound`] connects, checked before
//! any byte; UDP via [`Flow`].

use std::net::{Ipv4Addr, SocketAddr};
use std::num::NonZeroU16;
use std::path::Path;
use std::time::Duration;

use tokio::net::UdpSocket;

use crate::door::Using;
use crate::iroh::{Duplex, Net, PortAnswer, PortRead};
use crate::job::{Keep, Now, Scope};
use crate::lend::{Follows, Hold, Lend, LendError, LendName, Raw, Source, Terms};
use crate::share::{self, ShareRefusal};
use crate::uid::{Conn, Unread};
use eudoxia_community::binding::{self, Approved, Chosen, Held, Read, Took};

/// Why a kept UDP lend isn't renewed where its port can't be kept to it alone, as Share refuses it
/// ([`ShareRefusal::UdpBeside`]).
const BESIDE: &str = "it lets other programs listen beside it on every address, or can't be read";

/// How long a share's port has to take a connection; a body then takes as long as it takes.
pub(crate) const CONNECT_WITHIN: Duration = Duration::from_secs(10);

/// A connection to a share's port that nothing has checked: what
/// [`Net::service`] answers, opened by [`bound`] alone.
pub struct Unchecked(Box<dyn Duplex>, Conn);

impl Unchecked {
    /// `stream`, connected at `conn`'s two ends, unchecked.
    pub(crate) fn new(stream: Box<dyn Duplex>, conn: Conn) -> Self {
        Self(stream, conn)
    }
}

/// A connection to a share's port that its check carried: the one thing a
/// request, a WebSocket, a raw TCP connection or a credential is written on.
pub struct Bound(Box<dyn Duplex>);

impl Bound {
    /// The connection, to write on.
    pub(crate) fn stream(self) -> Box<dyn Duplex> {
        self.0
    }
}

/// Why nothing was written to a share's port.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unsent {
    /// Nothing took the connection, or nothing is on the port.
    Away,
    /// Something answers that the share doesn't carry to.
    Held(Hold),
    /// A device lend's device didn't answer, and what a fresh dial of it found.
    Device(crate::device::Admits),
}

/// What a share's port is judged with: the transport that reads it, the
/// folder its lend is kept in, where a hold is kept, and the lend.
pub(crate) type Judged<'a> = (&'a dyn Net, &'a Path, &'a Lend);

/// The target determines how to open a checked stream and explain a failed handshake. A device's local pipe is never dialled.
pub(crate) enum Target<'a> {
    Program(Judged<'a>),
    NoStream,
    Device(&'a dyn Net, &'a LendName, &'a crate::device::Device),
}

impl<'a> Target<'a> {
    pub(crate) fn of(at @ (net, _, lend): Judged<'a>) -> Self {
        tracing::debug!(target: "door", lend = %lend.name, "door: selecting the upstream stream by source");
        match &lend.source {
            Source::Device(_, device) => Self::Device(net, &lend.name, device),
            Source::Port(_) | Source::Raw(Raw::Tcp, _) => Self::Program(at),
            Source::Raw(Raw::Udp, _) | Source::Carried(..) => Self::NoStream,
        }
    }

    pub(crate) async fn open(&self) -> Result<Bound, Unsent> {
        let (net, name, device) = match *self {
            Self::NoStream => return Err(Unsent::Away),
            Self::Program(at) => return bound(at).await,
            Self::Device(net, name, device) => (net, name, device),
        };
        let opened = net.device(device).await;
        tracing::debug!(target: "door", lend = %name, device = device.short(), opened = opened.is_some(), "door: device reached by key, no port read");
        match opened {
            Some(stream) => Ok(Bound(stream)),
            None => Err(self.away().await),
        }
    }

    pub(super) async fn away(&self) -> Unsent {
        let Self::Device(net, name, device) = *self else {
            return Unsent::Away;
        };
        let (admits, why) = net.device_admits(device).await;
        tracing::warn!(target: "door", lend = %name, device = device.short(), ?admits, why, "door: a device didn't answer, and what a fresh dial found");
        Unsent::Device(admits)
    }
}

/// A program connection is usable only after its live port check.
async fn bound((net, dir, lend): Judged<'_>) -> Result<Bound, Unsent> {
    let at = reached(lend)?;
    let taken = tokio::time::timeout(CONNECT_WITHIN, net.service(at)).await;
    // Past it, `Elapsed` is read as `std::io::ErrorKind::TimedOut` (tokio's
    // `From<Elapsed> for std::io::Error`).
    let taken = taken.unwrap_or_else(|e| Err(e.into()));
    let Unchecked(stream, conn) = taken.map_err(away(lend))?;
    let read = net.read_port(Raw::Tcp, at.port(), Some(conn)).await;
    judged((net, dir, lend), read).await.map(|()| Bound(stream))
}

/// How long a lend's port has to take a connection to be said running.
/// A refused one says so at once; this bounds a port that drops it.
const ANSWER_WAIT: Duration = Duration::from_millis(300);

/// `lend`'s TCP port as listed: whether it takes a connection within [`ANSWER_WAIT`], and [`judged`] by a read through it.
pub(crate) async fn listed((net, dir, lend): Judged<'_>) -> (Option<bool>, Result<(), Unsent>) {
    let Ok(at) = reached(lend) else {
        return (None, Err(Unsent::Away));
    };
    let dialed = tokio::time::timeout(ANSWER_WAIT, net.service(at));
    let taken = dialed.await.ok().and_then(Result::ok);
    // Held open until read: what took it is known only while the connection stands.
    let conn = taken.as_ref().map(|Unchecked(_, conn)| *conn);
    let read = net.read_port(Raw::Tcp, at.port(), conn).await;
    (Some(conn.is_some()), judged((net, dir, lend), read).await)
}

/// [`checked`]; where held, approved afresh as its lender would ([`renewed`], [`adopted`]), else [`held_in_file`].
pub(crate) async fn judged((net, dir, lend): Judged<'_>, read: PortRead) -> Result<(), Unsent> {
    let checked = checked(lend, &read);
    // Only its lender lifts a hold (`renewed`, `adopted`), so a held lend's checks, a UDP one's each packet, read no more.
    let held = lend.terms.approved.as_ref().is_some_and(|a| a.held);
    let unread = lend.terms.follows.is_none();
    let follows = !unread && lend.terms.follows != Some(Follows::Nothing);
    let port = lend.port().map_or(0, NonZeroU16::get);
    let judged = match (checked, &lend.terms.keep, &read) {
        (checked, ..) if held => checked,
        (Err(Unsent::Held(Hold::Another)), Some(keep), Ok(read)) => {
            let job = net.job(keep.unit.clone(), cgroup(read)).await;
            let read_alone = |a: PortAnswer| a.is_ok_and(|a| share::alone(Raw::Udp, &a));
            let alone =
                lend.raw() == Raw::Tcp || read_alone(net.answering(Raw::Udp, port, None).await);
            let job = alone.then_some(()).ok_or(BESIDE).and(job);
            renewed(dir, lend, keep, (read, job))
        }
        (Err(Unsent::Held(held)), _, Ok(read))
            if held == Hold::Unapproved || held == Hold::Another && follows =>
        {
            // svrngs's own copy stays held, for its lender to approve as the job svrngs keeps (keep-running.js `carry`).
            if held == Hold::Another && keepers_copy(net, lend, read).await {
                Err(Unsent::Held(held))
            } else {
                let answering = net.answering(lend.raw(), port, None).await;
                adopted(dir, lend, read, answering, Vouch::Follows)
            }
        }
        (Ok(()), _, Ok((_, took))) if unread => {
            let answering = net.answering(lend.raw(), port, None).await;
            followed(dir, lend, took, answering);
            Ok(())
        }
        (checked, ..) => checked,
    };
    tracing::debug!(target: "door", lend = %lend.name, held, ?judged, "door: a lend's port judged, approved afresh unless its approval is held");
    held_in_file(dir, lend, (judged, &read))
}

/// Whether `read` is the job svrngs keeps `lend`'s program as ([`crate::job::kept_as`]), so not the program it follows.
#[cfg(unix)]
async fn keepers_copy(net: &dyn Net, lend: &Lend, read: &(Read, Took)) -> bool {
    let Ok(name) = crate::keep::Name::new(lend.name.as_str()) else {
        return false;
    };
    let job = net.job(crate::job::kept_as(&name), cgroup(read)).await;
    let copy =
        (job.as_ref()).is_ok_and(|j| job_approval(j, &read.0, &read.1, lend.raw()).is_some());
    tracing::debug!(target: "door", lend = %lend.name, copy, unread = ?job.as_ref().err(), "door: whether what answers is the job svrngs keeps the lend's program as, left held for its lender");
    copy
}

#[cfg(not(unix))]
async fn keepers_copy(_: &dyn Net, _: &Lend, _: &(Read, Took)) -> bool {
    false
}

/// The cgroup a unit's read is kept by ([`Net::job`]): what took the connection, else the one a datagram's sockets share.
fn cgroup((now, took): &(Read, Took)) -> Option<u64> {
    let mut of = now.sockets.iter().map(|s| s.cgroup);
    let shared = of.next().flatten().filter(|c| of.all(|o| o == Some(*c)));
    let cgroup = match took {
        Took::Cgroup(c) => Some(*c),
        Took::Datagram | Took::Flow { .. } => shared,
        Took::Lineage(_) | Took::Waiting => None,
    };
    tracing::debug!(target: "door", ?took, ?shared, ?cgroup, "door: the cgroup a unit is read by: what took the connection, else the one a datagram's sockets share, else none");
    cgroup
}

/// Approves a unit-kept lend held [`Hold::Another`] afresh from its unit as now (SHARE_BINDING §11, DESIGN.md), only
/// while judged ([`written`]); traced.
pub(crate) fn renewed(
    dir: &Path,
    lend: &Lend,
    keep: &Keep,
    ((now, took), job): (&(Read, Took), crate::job::Read),
) -> Result<(), Unsent> {
    let fresh = || {
        let another = |why| (Hold::Another, why);
        let before = lend.terms.approved.as_ref().filter(|a| !a.held);
        let before = before.ok_or(another("held: only its lender approves again"))?;
        let job = Some(job.map_err(another)?).filter(|job| job.grants(keep));
        let job = job.ok_or((Hold::Changed, "its files changed since its lender kept it"))?;
        let new = job_approval(&job, now, took, lend.raw()).filter(|n| n.at == before.at);
        let new = new.ok_or(another("not all the service's, or moved"))?;
        Ok((new, job.keep))
    };
    let (renewed, why) = match fresh() {
        Err((hold, why)) => (Err(Unsent::Held(hold)), why),
        Ok((new, grant)) => {
            let made = (Some(new), Some(grant));
            let edit = |t: &mut Terms| (t.approved, t.keep) = made.clone();
            written(dir, lend, (now, took), Hold::Another, edit)
        }
    };
    tracing::debug!(target: "door", lend = %lend.name, ?keep, why, ?renewed, "door: a kept lend renewed after a restart, or why not");
    renewed
}

/// Why svrngs approves what answers on a lend's port itself, where its lender's approval would be taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Vouch {
    /// A lend from before approvals, or the program its approval follows started again (ruling can-d1d1e715a03f).
    Follows,
    /// What svrngs started there, though held: forwarded by the process its own record names, Podman's gvproxy by pid
    /// (ruling can-fbff7f52417d).
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Started(u32),
}

/// svrngs's own approval of what answers on `lend`'s port, for what `vouch` knows of it, over the lend as judged.
pub(crate) fn adopted(
    dir: &Path,
    lend: &Lend,
    (now, took): &(Read, Took),
    answering: PortAnswer,
    vouch: Vouch,
) -> Result<(), Unsent> {
    let before = lend.terms.approved.as_ref();
    let held = before.map_or(Hold::Unapproved, |_| Hold::Another);
    let follows = answering.as_ref().ok().and_then(|a| a.follows.clone());
    let fresh = || {
        let not = |why| (Unsent::Held(held), why);
        let port = lend.port().ok_or(not("no port"))?;
        let approving = share::approve((port, lend.raw()), answering, None, None);
        let (new, _) = approving.map_err(|refused| match refused {
            // Where the check saw another program, nothing answering now leaves its hold standing.
            ShareRefusal::NothingListens(_) if held == Hold::Unapproved => {
                (Unsent::Away, "nothing answers")
            }
            _ => not("what answers isn't what its lender could approve, or nothing does"),
        })?;
        let ours = |b: &Approved| !b.held && b.at == new.at && follows.is_some();
        let program = lend.terms.follows == follows;
        let same = match vouch {
            Vouch::Follows => before.is_none_or(|b| ours(b) && program),
            Vouch::Started(pid) => program && before.is_some_and(|b| restarted(b, now, pid)),
        };
        same.then_some(())
            .ok_or(not("held, moved, or another program"))?;
        binding::check(Some(&new), now, took).map_err(|_| not("not what was judged"))?;
        Ok(new)
    };
    let (adopted, why) = match fresh() {
        Err((unsent, why)) => (Err(unsent), why),
        Ok(new) => {
            let made = (Some(new), follows.clone());
            let edit = |t: &mut Terms| (t.approved, t.follows) = made.clone();
            written(dir, lend, (now, took), held, edit)
        }
    };
    tracing::debug!(target: "door", lend = %lend.name, ?vouch, ?held, ?follows, why, ?adopted, "door: what answers on a lend's port approved by svrngs itself, for a lend from before approvals, the program its approval follows or one svrngs started, or why not");
    adopted
}

/// Whether `now` is one socket on 127.0.0.1 held by `pid` alone, a process `before` didn't approve, so a hold made
/// while it ran stays.
fn restarted(before: &Approved, now: &Read, pid: u32) -> bool {
    let anew = |h: &binding::Process| h.0 == pid && !before.processes.contains(h);
    let alone = |s: &binding::Socket| s.holders.len() == 1 && s.holders.iter().all(anew);
    matches!(now.sockets.as_slice(), [s] if s.at == Ipv4Addr::LOCALHOST && alone(s))
}

/// Records what an approval made before svrngs recorded it follows, only from a read the approval carries; else
/// [`Follows::Nothing`], so it's read once.
pub(crate) fn followed(dir: &Path, lend: &Lend, took: &Took, answering: PortAnswer) {
    let approved = lend.terms.approved.as_ref();
    let carries = |a: &&crate::uid::Answering| binding::check(approved, &a.read, took).is_ok();
    let why = match answering.as_ref().ok().filter(carries) {
        None => "what answers now isn't what it approved, or can't be read",
        Some(a) => {
            let follows = a.follows.clone().unwrap_or(Follows::Nothing);
            let edit = |t: &mut Terms| t.follows = Some(follows.clone());
            written(dir, lend, (&a.read, took), Hold::Another, edit).1
        }
    };
    tracing::debug!(target: "door", lend = %lend.name, why, "door: what a carried approval made before svrngs recorded it follows, recorded from what answers now, or why not");
}

/// `edit` written to `lend`'s terms only while it is still the lend judged ([`mutated`]), so a newer approval is never
/// written over; else held `held`.
#[track_caller]
fn written(
    dir: &Path,
    lend: &Lend,
    (now, took): (&Read, &Took),
    held: Hold,
    edit: impl Fn(&mut Terms),
) -> (Result<(), Unsent>, &'static str) {
    let mut carried = false;
    let kept = mutated(dir, &lend.name, |l| {
        // Compared as read: a bundled lend is judged with its main's terms, which its own file doesn't hold.
        let judged = lend.terms.revision.is_some() && crate::lend::through(dir, l.clone()) == *lend;
        if judged {
            edit(&mut l.terms);
        }
        carried = judged || binding::check(l.terms.approved.as_ref(), now, took).is_ok();
    });
    tracing::debug!(target: "door", lend = %lend.name, ?kept, carried, "door: an approval svrngs made written, unless the lend changed since it was judged, and whether it carries");
    let stands = carried && matches!(kept, Ok(true));
    let why = "written, unless it changed meanwhile";
    (stands.then_some(()).ok_or(Unsent::Held(held)), why)
}

pub(super) fn job_approval(job: &Now, read: &Read, took: &Took, raw: Raw) -> Option<Approved> {
    // A datagram has no taker to judge, so every UDP socket must be the unit's; a TCP read must name its taker.
    let datagram = raw == Raw::Udp;
    let approved = match (&job.scope, took) {
        (Scope::Cgroups(ids), took) if datagram || matches!(took, Took::Cgroup(_)) => {
            binding::approve(read, Some(&Chosen::Cgroups(ids.clone()))).ok()?
        }
        #[cfg(target_os = "macos")]
        (Scope::Agent(root), took)
            if datagram || matches!(took, Took::Lineage(up) if up.contains(root)) =>
        {
            let approved = binding::approve(read, None).ok()?;
            // A Mac's UDP socket has no lasting id to approve it by, so each is judged by its holders.
            let on = (read.sockets.iter()).filter(|s| datagram || approved.sockets.contains(&s.id));
            let held = |s: &binding::Socket| {
                crate::job::holds(&job.scope, s.cgroup, &s.holders, crate::uid::descends)
            };
            if !on.into_iter().all(held) {
                return None;
            }
            approved
        }
        _ => return None,
    };
    binding::check(Some(&approved), read, took)
        .ok()
        .map(|()| approved)
}

/// Whether `keep`'s unit holds `port` as `approved` now: read through a connection made to it, or for UDP its sockets.
pub(crate) fn witnesses_job((port, raw): (u16, Raw), approved: &Approved, keep: &Keep) -> bool {
    let peer = SocketAddr::new(approved.at, port);
    #[expect(
        clippy::disallowed_methods,
        reason = "dial: witness the unit before saving access"
    )]
    let socket =
        (raw == Raw::Tcp).then(|| std::net::TcpStream::connect_timeout(&peer, CONNECT_WITHIN));
    let fresh = || {
        let conn = match &socket {
            Some(socket) => {
                let local = socket.as_ref().ok()?.local_addr().ok()?;
                Some(Conn { local, peer })
            }
            None => None,
        };
        let (read, took) = crate::uid::port(raw, port, conn).ok()?;
        let job = crate::job::now(&keep.unit)
            .ok()
            .filter(|j| j.grants(keep))?;
        job_approval(&job, &read, &took, raw)
    };
    let witnessed = fresh().as_ref() == Some(approved);
    tracing::debug!(target: "door", port, ?raw, ?keep, witnessed, "door: unit witnessed at share save");
    witnessed
}

/// [`bound`] with this computer's own readers, `lend` kept in `dir`: for a
/// command with no node's transport, as `svrngs share --readers` is.
pub async fn here(dir: &Path, lend: &Lend) -> Result<Bound, Unsent> {
    let at = reached(lend)?;
    let Unchecked(stream, conn) = dial(at).await.map_err(away(lend))?;
    let port = at.port();
    let read = tokio::task::spawn_blocking(move || crate::uid::port(Raw::Tcp, port, Some(conn)));
    let stopped = Err(Unread::Failed("the read stopped"));
    let read = read.await.unwrap_or(stopped);
    decided(dir, lend, read).map(|()| Bound(stream))
}

/// Where `lend`'s TCP service is dialled: its port at the approved address, or 127.0.0.1 if approved for nothing
/// ([`adopted`]). Another kind is refused.
fn reached(lend: &Lend) -> Result<SocketAddr, Unsent> {
    let port = lend.program_port().filter(|_| lend.raw() == Raw::Tcp);
    let approved = lend.terms.approved.as_ref();
    let ip = approved.map_or(Ipv4Addr::LOCALHOST.into(), |a| a.at);
    let at = port.map(|p| SocketAddr::new(ip, p.get()));
    tracing::debug!(target: "door", lend = %lend.name, ?at, "door: where a lend's TCP port is dialled, or why it isn't");
    at.ok_or(Unsent::Away)
}

/// What a connection to `lend`'s port that nothing took is, traced.
fn away(lend: &Lend) -> impl FnOnce(std::io::Error) -> Unsent + '_ {
    move |e| {
        tracing::warn!(target: "door", lend = %lend.name, error = %e, within = ?CONNECT_WITHIN, "door: the lend's service took no connection, refused or not in time");
        Unsent::Away
    }
}

/// [`checked`], an unapproved program seen then holding a UDP share until reapproved ([`held_in_file`]).
pub(crate) fn decided(dir: &Path, lend: &Lend, read: PortRead) -> Result<(), Unsent> {
    held_in_file(dir, lend, (checked(lend, &read), &read))
}

/// Judges a share's port against its approval, writing nothing, traced; unread is [`Hold::Unjudged`].
fn checked(lend: &Lend, read: &PortRead) -> Result<(), Unsent> {
    let approved = lend.terms.approved.as_ref();
    // An approval of another boot sees no program on an empty port: away, as in its own boot, not held.
    let empty =
        |now: &Read| approved.is_some_and(|a| !a.held) && now.sockets.is_empty() && !now.unlisted;
    let checked = match read {
        Ok((now, _)) if empty(now) => Err(Unsent::Away),
        Ok((now, took)) => binding::check(approved, now, took).map_err(|held| match held {
            Held::Unapproved => Unsent::Held(Hold::Unapproved),
            Held::Another => Unsent::Held(Hold::Another),
            Held::Unjudged => Unsent::Held(Hold::Unjudged),
            Held::Empty => Unsent::Away,
        }),
        Err(_) => Err(Unsent::Held(Hold::Unjudged)),
    };
    tracing::debug!(target: "door", lend = %lend.name, ?approved, ?read, ?checked, "door: what is on the lend's port, carried when it is what its lender approved, else held");
    checked
}

/// `checked`; a UDP share held as another's held in its file until reapproved (SHARE_BINDING_REVIEWS §6 #3), where
/// `read` fails its file's approval too.
fn held_in_file(
    dir: &Path,
    lend: &Lend,
    (checked, read): (Result<(), Unsent>, &PortRead),
) -> Result<(), Unsent> {
    let seen = checked == Err(Unsent::Held(Hold::Another)) && lend.raw() == Raw::Udp;
    if seen && lend.terms.approved.as_ref().is_some_and(|a| !a.held) {
        let kept = mutated(dir, &lend.name, |now| {
            // Judged by the file's own approval: one svrngs renewed since `lend` was read is held where `read` fails it too.
            let file = now.terms.approved.as_ref();
            let another = |(r, t): &(Read, Took)| binding::check(file, r, t) == Err(Held::Another);
            let judged = read.as_ref().is_ok_and(another);
            if let Some(approved) = now.terms.approved.as_mut().filter(|_| judged) {
                approved.held = true;
            }
        });
        tracing::warn!(target: "door", lend = %lend.name, ?kept, "door: held until its lender approves again — a program not approved was seen where the door reaches it");
    }
    checked
}

/// `edit` made to the lend `name`'s file ([`crate::lend::mutate`]) unless it changes nothing; a lock held waited on 20 ms.
#[track_caller]
fn mutated(
    dir: &Path,
    name: &LendName,
    mut edit: impl FnMut(&mut Lend),
) -> Result<bool, LendError> {
    // Read unlocked, so a stale flow's each batch takes no lock; what the edit leaves as it is was so at this read.
    let mut now = crate::lend::read(dir, name).ok().flatten();
    let had = now.clone();
    now.iter_mut().for_each(&mut edit);
    let unchanged = now.is_some() && now == had;
    tracing::debug!(target: "door", lend = %name, unchanged, "door: a lend's file edited, unless the edit changes nothing there");
    if unchanged {
        return Ok(true);
    }
    let (mut kept, mut tries) = (crate::lend::mutate(dir, name, &mut edit), 0..20);
    while matches!(kept, Err(LendError::Busy { .. })) && tries.next().is_some() {
        std::thread::sleep(Duration::from_millis(1));
        kept = crate::lend::mutate(dir, name, &mut edit);
    }
    kept
}

/// One UDP flow's socket on 127.0.0.1, connected to the share's approved port alone: written only by [`Flow::send`],
/// read only by [`Flow::recv`].
pub(crate) struct Flow {
    /// Its own socket among the lend's open flows ([`Took::Flow`]). Declared first so it drops first: it leaves the
    /// flows before `socket` closes.
    open: crate::door::Flowing,
    socket: UdpSocket,
    port: u16,
    /// An answer read and not yet given, its length in `buf`: kept while checked, so a check a `select!` drops loses
    /// none (SHARE_BINDING_REVIEWS §6 #4).
    answer: Option<usize>,
    buf: Vec<u8>,
}

impl Flow {
    /// `socket`, on 127.0.0.1:0, connected to `at` alone, open among the
    /// flows `using` keeps of the lend `name` while it is.
    #[expect(clippy::disallowed_methods, reason = "dial: a checked flow")]
    pub(crate) async fn open(
        socket: UdpSocket,
        (at, using, name): (SocketAddr, &crate::door::Using, &crate::lend::LendName),
    ) -> std::io::Result<Self> {
        socket.connect(at).await?;
        let open = using.flow(name, socket.local_addr()?);
        let (port, buf) = (at.port(), vec![0; 65_535]);
        Ok(Self {
            socket,
            port,
            answer: None,
            buf,
            open,
        })
    }

    /// The port's answer to this flow, given once its sockets check (SHARE_BINDING §5.2); a failed check drops it and
    /// holds the flow. Cancel-safe.
    pub(crate) async fn recv(&mut self, judged: Judged<'_>) -> Result<&[u8], Unsent> {
        if self.answer.is_none() {
            let got = self.socket.recv(&mut self.buf).await.map_err(|e| {
                tracing::debug!(target: "door", port = self.port, error = %e, "udp: an answer not read from the lent port");
                Unsent::Away
            })?;
            self.answer = Some(got);
        }
        let checked = self.check(judged).await;
        let got = self.answer.take().unwrap_or_default();
        checked.map(|()| &self.buf[..got])
    }

    /// Sends `first` and queued `more`, checking sockets before the first and after each batch (SHARE_BINDING §5.2),
    /// until a check fails or a sweep passes.
    pub(crate) async fn send(
        &self,
        judged: Judged<'_>,
        first: Vec<u8>,
        more: &mut tokio::sync::mpsc::Receiver<Vec<u8>>,
    ) -> Result<(), Unsent> {
        if let Err(unsent) = self.check(judged).await {
            let queued = more.len();
            tracing::debug!(target: "door", port = self.port, len = first.len(), queued, ?unsent, "udp: a packet dropped unsent — the port's check before it held it; the queued wait");
            return Err(unsent);
        }
        let sweep = tokio::time::Instant::now() + super::udp::SWEEP;
        let mut batch = vec![first];
        while !batch.is_empty() {
            for datagram in batch.drain(..) {
                if let Err(e) = self.socket.send(&datagram).await {
                    tracing::debug!(target: "door", port = self.port, error = %e, "udp: a packet not carried — the lent port refused it");
                }
            }
            self.check(judged).await?;
            // So the flow's loop re-reads its lend each sweep, which a steady stream of packets kept from it.
            let due = tokio::time::Instant::now() < sweep;
            batch.extend(std::iter::from_fn(|| {
                due.then(|| more.try_recv().ok()).flatten()
            }));
        }
        Ok(())
    }

    /// The share's port read and checked against `lend`'s approval now.
    pub(crate) async fn check(&self, (net, dir, lend): Judged<'_>) -> Result<(), Unsent> {
        let read = udp_port(net, self.port, self.open.of()).await;
        judged((net, dir, lend), read).await
    }
}

/// A UDP share's `port` as each check reads it, with the flows `using` names for `lend` by socket address, so a
/// server's socket answering one is known.
pub(crate) async fn udp_port(net: &dyn Net, port: u16, of: (&Using, &LendName)) -> PortRead {
    let read = net.read_port(Raw::Udp, port, None).await;
    let now = read.as_ref().ok().map(|(now, _)| &now.sockets);
    let to = |s: &binding::Socket| match s.peer {
        binding::Peer::To(at) => Some(at),
        binding::Peer::Unread | binding::Peer::Unconnected => None,
    };
    let peers = now.map(|sockets| sockets.iter().filter_map(to).collect());
    let (named, new) = of.0.flows(of.1, peers).await;
    read.map(|(now, _)| (now, Took::Flow { named, new }))
}

/// A TCP connection to this computer's `at`, unchecked: the product's
/// [`Net::service`].
#[expect(clippy::disallowed_methods, reason = "dial: checked by bound")]
pub(crate) async fn dial(at: SocketAddr) -> std::io::Result<Unchecked> {
    let stream = tokio::net::TcpStream::connect(at).await?;
    let conn = crate::iroh::ends(&stream)?;
    Ok(Unchecked::new(Box::new(stream), conn))
}

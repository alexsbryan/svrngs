// SPDX-License-Identifier: AGPL-3.0-or-later
//! A share's port, written to only through its check (svrn-docs
//! SHARE_BINDING §5.2, §5.7). The transport opens an [`Unchecked`]
//! connection, which nothing but [`bound`] opens, at the address its
//! approval names: it reads the port's sockets and what took the
//! connection, and [`eudoxia_community::binding::check`] decides, before any byte is
//! sent. A [`Bound`] is what the door's HTTP, its WebSocket upgrade, its raw
//! TCP and the lender's credentials (share.rs `tried`, `sign_in_readers`) are
//! written on; a UDP share's datagrams go only through a [`Flow`], checked
//! before and after each, and each answer before it is carried. A program
//! not approved seen where the door reaches a UDP share holds it until its
//! lender approves again ([`decided`]); a TCP connection is judged alone. A
//! path that dials unchecked doesn't build: each dial is a disallowed
//! method, allowed only where door/tests.rs lists it.

use std::net::{Ipv4Addr, SocketAddr};
use std::num::NonZeroU16;
use std::path::Path;
use std::time::Duration;

use tokio::net::UdpSocket;

use crate::door::Using;
use crate::iroh::{Duplex, Net, PortAnswer, PortRead};
use crate::job::{Keep, Now, Scope};
use crate::lend::{Follows, Hold, Lend, LendError, LendName, Raw, Terms};
use crate::share::ShareRefusal;
use crate::uid::{Conn, Unread};
use eudoxia_community::binding::{self, Approved, Chosen, Held, Read, Took};

/// How long a share's port has to take a connection; once connected, a
/// body takes as long as it takes, as upstream's `forward_stream` bounded
/// only its connect.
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
}

/// What a share's port is judged with: the transport that reads it, the
/// folder its lend is kept in, where a hold is kept, and the lend.
pub(crate) type Judged<'a> = (&'a dyn Net, &'a Path, &'a Lend);

/// `lend`'s TCP port, connected within [`CONNECT_WITHIN`] at the address
/// its approval names and checked: a [`Bound`] when what is on it and what
/// took the connection are what its lender approved, else why not, at warn.
pub(crate) async fn bound((net, dir, lend): Judged<'_>) -> Result<Bound, Unsent> {
    let at = reached(lend)?;
    let taken = tokio::time::timeout(CONNECT_WITHIN, net.service(at)).await;
    // Past it, `Elapsed` is read as `std::io::ErrorKind::TimedOut` (tokio's
    // `From<Elapsed> for std::io::Error`).
    let taken = taken.unwrap_or_else(|e| Err(e.into()));
    let Unchecked(stream, conn) = taken.map_err(away(lend))?;
    let read = net.read_port(Raw::Tcp, at.port(), Some(conn)).await;
    judged((net, dir, lend), read).await.map(|()| Bound(stream))
}

/// [`decided`], and where it is held, approved afresh as its lender's
/// approval would be: a TCP lend kept to a unit and held [`Hold::Another`],
/// with the unit read now ([`Net::job`], [`renewed`]); a TCP lend whose
/// approval follows its program and held so, and a lend approved for
/// nothing, with what answers read now ([`Net::answering`], [`adopted`]);
/// never where it is unjudged or away. A TCP lend carried whose approval
/// was made before svrngs recorded what it follows has that recorded from
/// what answers now ([`followed`]), so its program's next restart is
/// followed.
pub(crate) async fn judged((net, dir, lend): Judged<'_>, read: PortRead) -> Result<(), Unsent> {
    let checked = decided(dir, lend, read.clone());
    let tcp = lend.raw() == Raw::Tcp;
    let keep = lend.terms.keep.as_ref().filter(|_| tcp);
    let unread = lend.terms.follows.is_none();
    let follows = tcp && !unread && lend.terms.follows != Some(Follows::Nothing);
    let port = lend.port().map_or(0, NonZeroU16::get);
    match (checked, keep, read) {
        (Err(Unsent::Held(Hold::Another)), Some(keep), Ok(read)) => {
            let took = match read.1 {
                Took::Cgroup(c) => Some(c),
                _ => None,
            };
            let job = net.job(keep.unit.clone(), took).await;
            renewed(dir, lend, keep, (&read, job))
        }
        (Err(Unsent::Held(held)), _, Ok(read))
            if held == Hold::Unapproved || held == Hold::Another && follows =>
        {
            let answering = net.answering(lend.raw(), port, None).await;
            adopted(dir, lend, &read, answering)
        }
        (Ok(()), _, Ok((_, took))) if tcp && unread => {
            followed(
                dir,
                lend,
                &took,
                net.answering(lend.raw(), port, None).await,
            );
            Ok(())
        }
        (checked, ..) => checked,
    }
}

/// `lend`, kept to `keep`'s unit and held [`Hold::Another`] on `now`,
/// approved afresh from that read, as the unit is now (svrn-docs
/// KEEP_SHARING_ON_RESTART §2): never over a hold, and only with its files
/// as granted, else [`Hold::Changed`]; only on a connection whose taker was
/// read; with every socket on its address and what took the connection in
/// the unit's subtree now, at the address approved before; and only while
/// its approval is still the one judged, or carried by the one made since
/// ([`written`]). Its grant is written with it as one made now, so a grant
/// the last release made is taken once ([`crate::job::Now::grants`]). Every
/// branch traced.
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
        let new = job_approval(&job, now, took).filter(|n| n.at == before.at);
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

/// What answers on `lend`'s port, `answering`, read just after `read`,
/// approved by svrngs itself where its lender's approval of it would be
/// taken ([`crate::share::approve`]), with the program it follows, and no
/// grant, which only an approval its lender was shown makes:
/// - approved for nothing, a lend from before approvals, which shared
///   whatever answered there then: what answers now; nothing there, it is
///   away until something does;
/// - held [`Hold::Another`], its approval following a program
///   ([`crate::lend::Follows`]): only where it isn't held, every socket
///   there is that program's, the same executable file run by the same
///   account, or the same other account's, and at the address approved
///   before; any other program stays held, for its lender to choose.
///
/// Either only where the new approval carries `read` itself, and only
/// while the lend is still the one judged, or carried by the approval made
/// since ([`written`]). Every branch traced; the write is kept with this
/// code and what became of its approval ([`crate::events`]).
pub(crate) fn adopted(
    dir: &Path,
    lend: &Lend,
    (now, took): &(Read, Took),
    answering: PortAnswer,
) -> Result<(), Unsent> {
    let before = lend.terms.approved.as_ref();
    let held = before.map_or(Hold::Unapproved, |_| Hold::Another);
    let follows = answering.as_ref().ok().and_then(|a| a.follows.clone());
    let fresh = || {
        let not = |why| (Unsent::Held(held), why);
        let port = lend.port().ok_or(not("no port"))?;
        let approving = crate::share::approve((port, lend.raw()), answering, None, None);
        let (new, _) = approving.map_err(|refused| match refused {
            ShareRefusal::NothingListens(_) => (Unsent::Away, "nothing answers"),
            _ => not("what answers isn't what its lender could approve"),
        })?;
        let ours = |b: &Approved| !b.held && b.at == new.at && follows.is_some();
        let same = before.is_none_or(|b| ours(b) && lend.terms.follows == follows);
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
    tracing::debug!(target: "door", lend = %lend.name, ?held, ?follows, why, ?adopted, "door: what answers on a lend's port approved by svrngs itself, for a lend from before approvals or the program its approval follows, or why not");
    adopted
}

/// What the approval of `lend`, carried by a connection `took` took, follows
/// ([`Follows`]), recorded where it was made before svrngs recorded it,
/// from `answering`, read just after: only where that read carries the
/// approval too, so it is never taken from a program the approval doesn't
/// name; where it names nothing to follow, [`Follows::Nothing`], so it is
/// read once. Written as [`adopted`] writes ([`written`]); the connection is
/// carried either way.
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

/// `edit` made to `lend`'s terms in its file only while that is still the
/// lend judged ([`mutated`]), so an approval made since is never written
/// over: carried when it was, or when the approval made since carries
/// `now` and `took`; else held `held`; and why, for its caller's trace.
/// Kept with its caller's code.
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
        let judged = lend.terms.revision.is_some() && &*l == lend;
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

pub(super) fn job_approval(job: &Now, read: &Read, took: &Took) -> Option<Approved> {
    let approved = match (&job.scope, took) {
        (Scope::Cgroups(ids), Took::Cgroup(_)) => {
            binding::approve(read, Some(&Chosen::Cgroups(ids.clone()))).ok()?
        }
        #[cfg(target_os = "macos")]
        (Scope::Agent(root), Took::Lineage(up)) if up.contains(root) => {
            let approved = binding::approve(read, None).ok()?;
            let on = read
                .sockets
                .iter()
                .filter(|s| approved.sockets.contains(&s.id));
            if !on.into_iter().all(|s| {
                !s.holders.is_empty() && s.holders.iter().all(|&p| crate::uid::descends(p, *root))
            }) {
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

pub(crate) fn witnesses_job(port: u16, approved: &Approved, keep: &crate::job::Keep) -> bool {
    let peer = SocketAddr::new(approved.at, port);
    #[expect(
        clippy::disallowed_methods,
        reason = "dial: witness the unit before saving access"
    )]
    let socket = std::net::TcpStream::connect_timeout(&peer, CONNECT_WITHIN);
    let fresh = || {
        let socket = socket.ok()?;
        let conn = Conn {
            local: socket.local_addr().ok()?,
            peer,
        };
        let (read, took) = crate::uid::port(Raw::Tcp, port, Some(conn)).ok()?;
        let job = crate::job::now(&keep.unit)
            .ok()
            .filter(|j| j.grants(keep))?;
        job_approval(&job, &read, &took)
    };
    let witnessed = fresh().as_ref() == Some(approved);
    tracing::debug!(target: "door", port, ?keep, witnessed, "door: unit witnessed at share save");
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

/// Where `lend`'s TCP service is dialled: its port, at the address its
/// approval names, or, approved for nothing, at 127.0.0.1, where what
/// answers is approved by svrngs itself ([`adopted`]). One of another kind
/// is refused, and nothing dialled.
fn reached(lend: &Lend) -> Result<SocketAddr, Unsent> {
    let port = lend.port().filter(|_| lend.raw() == Raw::Tcp);
    let approved = lend.terms.approved.as_ref();
    let ip = approved.map_or(Ipv4Addr::LOCALHOST.into(), |a| a.at);
    let at = port
        .map(|port| SocketAddr::new(ip, port.get()))
        .ok_or(Unsent::Away);
    tracing::debug!(target: "door", lend = %lend.name, ?at, "door: where a lend's TCP port is dialled, or why it isn't");
    at
}

/// What a connection to `lend`'s port that nothing took is, traced.
fn away(lend: &Lend) -> impl FnOnce(std::io::Error) -> Unsent + '_ {
    move |e| {
        tracing::warn!(target: "door", lend = %lend.name, error = %e, within = ?CONNECT_WITHIN, "door: the lend's service took no connection, refused or not in time");
        Unsent::Away
    }
}

/// A share's port as `read`, judged against `lend`'s approval ([`binding::check`]),
/// each branch traced; an unread port, or one with a socket whose holder
/// can't be read, held [`Hold::Unjudged`]. A program not approved seen
/// there holds a UDP share in `dir` too, until its lender approves again
/// ([`hold`]); a TCP connection is judged alone, so it holds only itself.
pub(crate) fn decided(dir: &Path, lend: &Lend, read: PortRead) -> Result<(), Unsent> {
    let approved = lend.terms.approved.as_ref();
    let checked = match &read {
        Ok((now, took)) => binding::check(approved, now, took).map_err(|held| match held {
            Held::Unapproved => Unsent::Held(Hold::Unapproved),
            Held::Another => Unsent::Held(Hold::Another),
            Held::Unjudged => Unsent::Held(Hold::Unjudged),
            Held::Empty => Unsent::Away,
        }),
        Err(_) => Err(Unsent::Held(Hold::Unjudged)),
    };
    tracing::debug!(target: "door", lend = %lend.name, ?approved, ?read, ?checked, "door: what is on the lend's port, carried when it is what its lender approved, else held");
    let seen = checked == Err(Unsent::Held(Hold::Another)) && lend.raw() == Raw::Udp;
    if seen && approved.is_some_and(|a| !a.held) {
        hold(dir, lend);
    }
    checked
}

/// `lend` held in its file until its lender approves again, so neither the
/// program going nor svrngs starting again opens it (SHARE_BINDING_REVIEWS
/// §6 #3): only while its approval is still the one judged, so an approval
/// made since is never held for what it didn't see ([`mutated`]); past
/// that wait, the check that saw it has refused its datagram all the same.
fn hold(dir: &Path, lend: &Lend) {
    let kept = mutated(dir, &lend.name, |now| {
        let judged = now.terms.approved == lend.terms.approved;
        if let Some(approved) = now.terms.approved.as_mut().filter(|_| judged) {
            approved.held = true;
        }
    });
    tracing::warn!(target: "door", lend = %lend.name, ?kept, "door: held until its lender approves again — a program not approved was seen where the door reaches it");
}

/// `edit` made to the lend `name`'s file ([`crate::lend::mutate`]): another
/// change holding its lock is waited on a moment, up to 20 ms.
#[track_caller]
fn mutated(
    dir: &Path,
    name: &LendName,
    mut edit: impl FnMut(&mut Lend),
) -> Result<bool, LendError> {
    let (mut kept, mut tries) = (crate::lend::mutate(dir, name, &mut edit), 0..20);
    while matches!(kept, Err(LendError::Busy { .. })) && tries.next().is_some() {
        std::thread::sleep(Duration::from_millis(1));
        kept = crate::lend::mutate(dir, name, &mut edit);
    }
    kept
}

/// One UDP flow's socket on 127.0.0.1, connected to a share's port alone
/// at the address its approval names: written to only by [`Flow::send`],
/// checked before and after, and its answers given only by [`Flow::recv`].
pub(crate) struct Flow {
    /// Its own socket among its lend's open flows, which each check names
    /// ([`Took::Flow`]): a server's socket for one is answering it. First,
    /// as a struct's fields drop in the order they are declared: so it
    /// leaves the flows before `socket` closes, and a flow that takes the
    /// socket's port after it is never taken out with it.
    open: crate::door::Flowing,
    socket: UdpSocket,
    port: u16,
    /// An answer read and not yet given, its length in `buf`: kept while it
    /// is checked, so a check a `select!` drops loses none
    /// (SHARE_BINDING_REVIEWS §6 #4).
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

    /// What the share's port answers this flow, given once its sockets are
    /// checked as for a datagram sent (SHARE_BINDING §5.2): a check failing
    /// drops the answer and holds the flow; one that can't be read is away.
    /// Cancel-safe: an answer read while a check was dropped is checked and
    /// given at the next call.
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

    /// `first`, and each datagram queued behind it in `more`, sent to the
    /// share's port, its sockets read and checked against `lend`'s
    /// approval just before the first and just after each batch
    /// (SHARE_BINDING §5.2): a batch queued while one went out is sent on
    /// the check after it, so each datagram has a check just before it and
    /// one just after. A check failing sends nothing more, and a datagram
    /// the port refuses is traced.
    pub(crate) async fn send(
        &self,
        judged: Judged<'_>,
        first: Vec<u8>,
        more: &mut tokio::sync::mpsc::Receiver<Vec<u8>>,
    ) -> Result<(), Unsent> {
        self.check(judged).await?;
        let mut batch = vec![first];
        while !batch.is_empty() {
            for datagram in batch.drain(..) {
                if let Err(e) = self.socket.send(&datagram).await {
                    tracing::debug!(target: "door", port = self.port, error = %e, "udp: a packet not carried — the lent port refused it");
                }
            }
            self.check(judged).await?;
            batch.extend(std::iter::from_fn(|| more.try_recv().ok()));
        }
        Ok(())
    }

    /// The share's port read and checked against `lend`'s approval now.
    pub(crate) async fn check(&self, (net, dir, lend): Judged<'_>) -> Result<(), Unsent> {
        decided(dir, lend, udp_port(net, self.port, self.open.of()).await)
    }
}

/// A UDP share's `port` read as each of its checks judges it, a flow's and
/// its lender's list's alike: with the flows `using` names for `lend` by
/// this read, each by its own socket's address, so a server's socket
/// answering one is known ([`Took::Flow`]).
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

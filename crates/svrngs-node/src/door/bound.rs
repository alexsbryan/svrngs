// SPDX-License-Identifier: AGPL-3.0-or-later
//! A share's port, written only through its check (SHARE_BINDING §5.2, §5.7): only [`bound`] connects, checked before
//! any byte; UDP via [`Flow`].

use std::net::SocketAddr;
use std::path::Path;
use std::time::Duration;

use tokio::net::UdpSocket;

use crate::door::Using;
use crate::iroh::{Duplex, Net, PortRead};
use crate::job::{Keep, Now, Scope};
use crate::lend::{Hold, Lend, LendError, LendName, Raw};
use crate::uid::{Conn, Unread};
use eudoxia_community::binding::{self, Approved, Chosen, Held, Read, Took};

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
}

/// What a share's port is judged with: the transport that reads it, the
/// folder its lend is kept in, where a hold is kept, and the lend.
pub(crate) type Judged<'a> = (&'a dyn Net, &'a Path, &'a Lend);

/// `lend`'s TCP port, connected within [`CONNECT_WITHIN`] at the approved address and checked: [`Bound`] if what is
/// there was approved, else why not.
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

/// [`decided`], and a unit-kept TCP lend held [`Hold::Another`] renewed from the unit read now ([`renewed`]); never
/// where unjudged or away.
pub(crate) async fn judged((net, dir, lend): Judged<'_>, read: PortRead) -> Result<(), Unsent> {
    let checked = decided(dir, lend, read.clone());
    let keep = lend.terms.keep.as_ref().filter(|_| lend.raw() == Raw::Tcp);
    match (checked, keep, read) {
        (Err(Unsent::Held(Hold::Another)), Some(keep), Ok(read)) => {
            let took = match read.1 {
                Took::Cgroup(c) => Some(c),
                _ => None,
            };
            let job = net.job(keep.unit.clone(), took).await;
            renewed(dir, lend, keep, (&read, job))
        }
        (checked, ..) => checked,
    }
}

/// Approves a unit-kept lend held [`Hold::Another`] afresh from its unit as it is now (KEEP_SHARING_ON_RESTART §2),
/// under strict conditions, traced.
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
    let (mut carried, mut kept) = (false, None);
    let (hold, why) = match fresh() {
        Err(not) => not,
        Ok((new, grant)) => {
            kept = Some(mutated(dir, &lend.name, |l| {
                let judged = lend.terms.revision.is_some() && &*l == lend;
                if judged {
                    (l.terms.approved, l.terms.keep) = (Some(new.clone()), Some(grant.clone()));
                }
                carried = judged || binding::check(l.terms.approved.as_ref(), now, took).is_ok();
            }));
            (Hold::Another, "written, unless it changed meanwhile")
        }
    };
    let stands = carried && matches!(kept, Some(Ok(true)));
    let renewed = stands.then_some(()).ok_or(Unsent::Held(hold));
    tracing::debug!(target: "door", lend = %lend.name, ?keep, why, ?kept, ?renewed, "door: a kept lend renewed after a restart, or why not");
    renewed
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

/// Where `lend`'s TCP service is dialled: its port at the approved address. Another kind, or approved for nothing, is
/// refused and nothing dialled.
fn reached(lend: &Lend) -> Result<SocketAddr, Unsent> {
    let port = lend.port().filter(|_| lend.raw() == Raw::Tcp);
    let approved = lend.terms.approved.as_ref();
    let at = match (port, approved) {
        (None, _) => Err(Unsent::Away),
        (_, None) => Err(Unsent::Held(Hold::Unapproved)),
        (Some(port), Some(a)) => Ok(SocketAddr::new(a.at, port.get())),
    };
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

/// Judges a share's port against its approval, traced; unread is [`Hold::Unjudged`]. An unapproved program seen holds a
/// UDP share until reapproved.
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

/// Holds `lend` in its file until reapproved, across restarts (SHARE_BINDING_REVIEWS §6 #3), only while its approval is
/// the one judged ([`mutated`]).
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

    /// Sends `first` and queued `more`, checking sockets just before the first and after each batch (SHARE_BINDING
    /// §5.2); a failed check sends no more.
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

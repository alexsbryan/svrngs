// SPDX-License-Identifier: AGPL-3.0-or-later
//! A device that runs iroh, lent by its ticket (DESIGN §3): what its lend file names, its pipe on 127.0.0.1, its share.

use std::net::Ipv4Addr;
use std::num::NonZeroU16;
use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use iroh::{Endpoint, EndpointAddr};
use iroh_tickets::endpoint::EndpointTicket;
use n0_future::task::AbortOnDropHandle;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::alpn::Alpn;
use crate::door::LendRefusal;
use crate::iroh::{Duplex, Net};
use crate::lend::{self, Audience, Lend, LendName, Program, Source, Terms};

/// Where svrngs's command asks the running node to lend a device by its ticket ([`share`]).
pub const ROUTE: &str = "/v1/devices";

/// A device's ALPN as its lender gave it: 1 to 64 printable ASCII bytes, never one of svrngs's own protocols, so a lend
/// never dials a member's.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct DeviceAlpn(String);

impl TryFrom<String> for DeviceAlpn {
    type Error = String;
    fn try_from(raw: String) -> Result<Self, String> {
        let printable = raw.bytes().all(|b| b.is_ascii_graphic());
        if raw.is_empty() || raw.len() > 64 || !printable {
            return Err(format!(
                "`{raw}` is no device's ALPN: 1 to 64 letters, digits or signs, with no space"
            ));
        }
        if Alpn::ALL.iter().any(|a| a.bytes() == raw.as_bytes()) {
            return Err(format!("`{raw}` is svrngs's own protocol, never a device's: give the ALPN the device serves"));
        }
        Ok(Self(raw))
    }
}

impl DeviceAlpn {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A device's endpoint, written as iroh writes a ticket so its lender's file holds what they pasted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Ticket(pub EndpointAddr);

impl TryFrom<String> for Ticket {
    type Error = String;
    fn try_from(raw: String) -> Result<Self, String> {
        let read = raw.trim().parse::<EndpointTicket>();
        let read = read.map_err(|e| {
            format!("that ticket doesn't read ({e}): copy all of it, as the device printed it")
        });
        Ok(Self(read?.endpoint_addr().clone()))
    }
}

impl From<Ticket> for String {
    fn from(ticket: Ticket) -> Self {
        EndpointTicket::new(ticket.0).to_string()
    }
}

/// A device as its lend file names it: the endpoint its ticket holds, which the QUIC handshake proves, and the ALPN it
/// answers HTTP on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Device {
    pub ticket: Ticket,
    pub alpn: DeviceAlpn,
}

impl Device {
    /// Its key, short, as a person reads it beside a lend.
    pub fn short(&self) -> String {
        self.ticket.0.id.fmt_short().to_string()
    }
}

/// What a dial of a device found: it let the dialler in, it closed the connection after the handshake, or none was
/// made in time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Admits {
    Lets,
    Refuses,
    Off,
}

/// How long a dial waits on a device's close after its handshake: a device that lets in one key closes at once.
const CLOSED_WITHIN: std::time::Duration = std::time::Duration::from_secs(1);

/// What `endpoint`'s key finds dialling `device`, on a connection of its own, closed after, and the words the device
/// closed it with; traced.
pub(crate) async fn admits(endpoint: &Endpoint, device: &Device) -> (Admits, String) {
    let (to, alpn) = (device.ticket.0.clone(), device.alpn.as_str().as_bytes());
    let within = Some(crate::door::bound::CONNECT_WITHIN);
    let dialled = crate::iroh::dialled(endpoint, to, alpn, within).await;
    let (admits, why) = match &dialled {
        Err(e) => (Admits::Off, format!("{e:?}")),
        Ok(conn) => match tokio::time::timeout(CLOSED_WITHIN, conn.closed()).await {
            Ok(iroh::endpoint::ConnectionError::ApplicationClosed(c)) => (
                Admits::Refuses,
                String::from_utf8_lossy(&c.reason).into_owned(),
            ),
            Ok(closed) => (Admits::Refuses, closed.to_string()),
            Err(_) => (Admits::Lets, String::new()),
        },
    };
    if let Ok(conn) = dialled {
        conn.close(0u32.into(), b"asked whether it lets this key in");
    }
    tracing::debug!(target: "device", device = device.short(), me = %endpoint.id().fmt_short(), ?admits, why, "device: whether it lets this key in, closed at once, or none made");
    (admits, why)
}

/// What someone opening `name`, lent by `lender` (none known: "its lender"), is told when its device didn't answer,
/// `admits` read on a fresh dial.
pub fn words(lender: Option<&str>, name: &LendName, admits: Admits) -> String {
    let whose = lender.map_or("Its lender’s".into(), |p| format!("{p}’s"));
    let who = lender.unwrap_or("its lender");
    match admits {
        Admits::Refuses => format!("{whose} {name} is closed for now: the device doesn’t let {who}’s computer in. Try again once {who} sets it to let in the key `svrngs share` printed."),
        Admits::Off => format!("{whose} {name} isn’t answering: the device may be off or away from its network. Try again later."),
        Admits::Lets => format!("{whose} {name} took the request and didn’t answer it. Try again, or ask {who} to look at the device."),
    }
}

/// What a program on this computer is told when the pipe to `device` got no answer: for its lender, so with the key
/// and the device's own words.
fn piped_words(device: &Device, (admits, why): (Admits, String), key: &str) -> String {
    let id = device.short();
    match admits {
        Admits::Refuses => {
            format!(
                "The device {id} doesn't let this computer in (\"{why}\"): set it to let in {key}."
            )
        }
        Admits::Off => {
            format!("The device {id} didn't answer: it may be off or away from its network.")
        }
        Admits::Lets => format!("The device {id} took the connection and didn't answer it."),
    }
}

/// The node's pipes, one per device lend: a listener on 127.0.0.1 held while the node runs, by lend.
#[derive(Clone)]
pub struct Pipes(Arc<PipesIn>);

struct PipesIn {
    net: Arc<dyn Net>,
    dir: PathBuf,
    /// The relays a dial from a throwaway key goes out by ([`share`]): this node's own.
    relay: crate::guest::RelayConfig,
    held: tokio::sync::watch::Sender<std::collections::BTreeMap<LendName, AbortOnDropHandle<()>>>,
}

impl Pipes {
    /// The pipes for `dir`'s device lends, each bound at its recorded port, or a fresh one recorded in its place.
    pub async fn start(net: Arc<dyn Net>, dir: PathBuf, relay: crate::guest::RelayConfig) -> Self {
        let pipes = Self(Arc::new(PipesIn {
            net,
            dir,
            relay,
            held: Default::default(),
        }));
        // Unread, as the home page's list says too (home.rs `lent`): sharing a device again binds its pipe ([`shared`]).
        let dir = lend::lends_dir(&pipes.0.dir);
        let read = lend::all(&pipes.0.dir).inspect_err(|e| tracing::warn!(target: "device", dir = %dir.display(), error = %e, "device: the lends can't be read, so no pipe is bound until a device is shared again"));
        for lend in read.into_iter().flatten() {
            let Ok(lend) = lend.inspect_err(|e| tracing::warn!(target: "device", dir = %dir.display(), error = %e, "device: a lend can't be read, so a device in it gets no pipe")) else {
                continue;
            };
            // Its error is traced where it is made ([`Pipes::open`]).
            if let Some((port, _)) = lend.device() {
                drop(pipes.open(lend.name.clone(), port).await);
            }
        }
        pipes
    }

    /// `name`'s pipe bound at `port`, else at a fresh one written in its place, and held: the port it holds, or why none.
    async fn open(&self, name: LendName, port: NonZeroU16) -> std::io::Result<NonZeroU16> {
        let bound = match bind(port.get()).await {
            Ok(bound) => Ok(bound),
            Err(e) => {
                tracing::warn!(target: "device", lend = %name, port, error = %e, "device: its pipe's port is taken, so it moves to a fresh one");
                self.fresh(&name).await
            }
        };
        let (listener, port) = bound.inspect_err(|e| {
            tracing::warn!(target: "device", lend = %name, error = %e, "device: no pipe bound, so it's reached only through the door")
        })?;
        self.hold(name, listener);
        Ok(port)
    }

    /// Whether `name`'s pipe is held and still taking connections.
    fn holds(&self, name: &LendName) -> bool {
        self.0
            .held
            .borrow()
            .get(name)
            .is_some_and(|t| !t.is_finished())
    }

    /// A fresh port on 127.0.0.1, written as `name`'s.
    async fn fresh(&self, name: &LendName) -> std::io::Result<(TcpListener, NonZeroU16)> {
        let (listener, port) = bind(0).await?;
        let moved = lend::mutate(&self.0.dir, name, |l| {
            if let Source::Device(at, _) = &mut l.source {
                *at = port;
            }
        });
        moved.map_err(std::io::Error::other)?;
        Ok((listener, port))
    }

    /// `listener` held as `name`'s pipe, any it held before let go.
    fn hold(&self, name: LendName, listener: TcpListener) {
        let (net, dir) = (self.0.net.clone(), self.0.dir.clone());
        let task = AbortOnDropHandle::new(tokio::spawn(pipe(net, dir, name.clone(), listener)));
        self.0
            .held
            .send_modify(|held| drop(held.insert(name, task)));
    }
}

/// A pipe's listener on 127.0.0.1 alone at `port`, 0 for a fresh one, and its port: the one place a pipe binds.
async fn bind(port: u16) -> std::io::Result<(TcpListener, NonZeroU16)> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    let port = NonZeroU16::new(listener.local_addr()?.port()).expect("a bound port");
    Ok((listener, port))
}

/// Each connection `listener` takes, piped to the device `name`'s lend names now, until it names none at this port.
async fn pipe(net: Arc<dyn Net>, dir: PathBuf, name: LendName, listener: TcpListener) {
    let at = listener.local_addr().map(|a| a.port()).unwrap_or_default();
    while let Ok((tcp, _)) = listener.accept().await {
        let lend = lend::read(&dir, &name).ok().flatten();
        let Some((_, device)) = lend
            .as_ref()
            .and_then(Lend::device)
            .filter(|(p, _)| p.get() == at)
        else {
            tracing::debug!(target: "device", lend = %name, port = at, "device: its pipe let go, as no device is lent at this port by that name now");
            return;
        };
        let (net, device, name) = (net.clone(), device.clone(), name.clone());
        tokio::spawn(async move {
            let piped = piped(net.as_ref(), &device, tcp).await;
            tracing::debug!(target: "device", lend = %name, device = device.short(), ?piped, "device: a local connection piped to it, or why not");
        });
    }
}

/// `tcp`'s bytes to a stream on `device` and back, untouched; where it never answered, a 502 that says why.
async fn piped(net: &dyn Net, device: &Device, mut tcp: TcpStream) -> Result<(), Admits> {
    let answered = match net.device(device).await {
        Some(stream) => answer(stream, &mut tcp).await,
        None => Err(()),
    };
    if answered.is_ok() {
        return Ok(());
    }
    let (admits, why) = net.device_admits(device).await;
    let words = piped_words(device, (admits, why), &net.id().to_string());
    let body =
        serde_json::json!({"title": "The device didn't answer", "status": 502, "detail": words})
            .to_string();
    let head =
        "HTTP/1.1 502 Bad Gateway\r\ncontent-type: application/problem+json\r\nconnection: close";
    let _ = tcp
        .write_all(format!("{head}\r\ncontent-length: {}\r\n\r\n{body}", body.len()).as_bytes())
        .await;
    Err(admits)
}

/// `tcp` copied to `stream` while its first answer is read: Ok once one is passing through, the rest copied after.
async fn answer(stream: Box<dyn Duplex>, tcp: &mut TcpStream) -> Result<(), ()> {
    let (mut from, mut to) = tcp.split();
    let mut first = vec![0; 16 * 1024];
    let (mut answers, mut asks) = tokio::io::split(stream);
    let up = async {
        let _ = tokio::io::copy(&mut from, &mut asks).await;
        let _ = asks.shutdown().await;
        std::future::pending::<()>().await
    };
    let down = async {
        let n = answers
            .read(&mut first)
            .await
            .ok()
            .filter(|n| *n > 0)
            .ok_or(())?;
        let _ = to.write_all(&first[..n]).await;
        let _ = tokio::io::copy(&mut answers, &mut to).await;
        Ok(())
    };
    // The device has said all it will once `down` ends: an asker keeping its side open must not hold the answer back.
    tokio::select! {
        done = down => done,
        () = up => Ok(()),
    }
}

/// What svrngs's command asks to lend a device ([`ROUTE`]).
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Asked {
    pub device: Device,
    pub kind: Program,
    pub name: LendName,
    /// The groups it is lent to, by stable id.
    pub groups: Vec<String>,
    /// The one-time code an unpaired device printed: sent once ([`paired`]) before anything is lent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pair: Option<PairCode>,
}

/// A device's one-time pairing code, as it printed it: 1 to 64 letters, digits or signs, with no space.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct PairCode(String);

impl TryFrom<String> for PairCode {
    type Error = String;
    fn try_from(raw: String) -> Result<Self, String> {
        let fits = (1..=64).contains(&raw.len()) && raw.bytes().all(|b| b.is_ascii_graphic());
        fits.then_some(Self(raw.clone())).ok_or(format!(
            "`{raw}` is no pairing code: copy it as the device printed it"
        ))
    }
}

/// Where a device takes its pairing code (docs/guide/build.md, Devices): `POST`, the code as a plain-text body.
pub const PAIR_PATH: &str = "/svrngs-pair";

/// `code` sent once to `device` at [`PAIR_PATH`], as this computer's key: Ok on a 2xx, so it lets in this key from now
/// on; else words and the fix.
async fn paired(net: &dyn Net, device: &Device, code: &PairCode) -> Result<(), String> {
    let id = device.short();
    let off = format!("The device {id} didn't answer to pair: it may be off or away from its network. Nothing was lent.");
    let mut stream = net.device(device).await.ok_or(off.clone())?;
    let ask = format!("POST {PAIR_PATH} HTTP/1.1\r\nhost: device\r\ncontent-type: text/plain\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}", code.0.len(), code.0);
    let mut answer = Vec::new();
    let asked = async {
        stream.write_all(ask.as_bytes()).await?;
        // Finished, so a device that reads its ask to the end answers too.
        stream.shutdown().await?;
        (&mut stream).take(4096).read_to_end(&mut answer).await
    };
    let asked = tokio::time::timeout(crate::door::bound::CONNECT_WITHIN, asked).await;
    let answer = String::from_utf8_lossy(&answer);
    let status = answer.split_whitespace().nth(1).unwrap_or_default();
    let said = answer
        .split_once("\r\n\r\n")
        .map_or("", |(_, body)| body.trim());
    tracing::debug!(target: "device", device = id, ?asked, status, said, "device: its pairing code sent, and what it answered");
    match (asked, status.starts_with('2')) {
        (Ok(Ok(_)), true) => Ok(()),
        (Ok(Ok(_)), false) if !status.is_empty() => Err(format!("The device {id} didn't take that pairing code ({status}: {said}). A code pairs once: clear the key at the device so it prints a new code, then share it again with that one. Nothing was lent.")),
        _ => match net.device_admits(device).await {
            (Admits::Refuses, why) => Err(format!("The device {id} closed the connection without taking the code (\"{why}\"): it may be paired with another key already. Clear the key at the device so it prints a new code, then share it again with that one. Nothing was lent.")),
            _ => Err(off),
        },
    }
}

/// What `device` finds dialled from `throwaway`, a key nobody let in, closed after; could-not-judge where none was made.
async fn anyone(throwaway: Result<Endpoint, String>, device: &Device) -> Result<Admits, String> {
    let endpoint = throwaway.inspect_err(|e| {
        tracing::warn!(target: "device", error = %e, "device: no throwaway key, so whether it lets in anyone is not judged")
    })?;
    let (anyone, _) = admits(&endpoint, device).await;
    endpoint.close().await;
    Ok(anyone)
}

/// What the node answers: the lend, its pipe's port, the key the device must let in, and what each dial found.
#[derive(Debug, Serialize, Deserialize)]
pub struct Shared {
    pub name: LendName,
    pub port: NonZeroU16,
    pub key: String,
    /// This computer's own key, dialled.
    pub this_computer: Admits,
    /// A key nobody let in, dialled once and thrown away; could-not-judge, and why, where no such key could be made.
    pub anyone: Result<Admits, String>,
}

/// [`ROUTE`]: `asked` lent as a page at a pipe of this node's, its name's pipe kept if it is a device already.
pub(crate) async fn share(
    State(at): State<crate::node::Asking>,
    Json(asked): Json<Asked>,
) -> Response {
    match shared(&at.pipes, asked).await {
        Ok(shared) => Json(shared).into_response(),
        Err(words) => LendRefusal::Closed.say(StatusCode::CONFLICT, words),
    }
}

async fn shared(pipes: &Pipes, asked: Asked) -> Result<Shared, String> {
    let (dir, name) = (&pipes.0.dir, asked.name.clone());
    let had = lend::read(dir, &name).map_err(|e| e.to_string())?;
    let kept = had.as_ref().and_then(Lend::device).map(|(port, _)| port);
    tracing::debug!(target: "device", lend = %name, had = had.is_some(), ?kept, "device: a share by ticket, its pipe kept where it is a device already");
    if had.is_some() && kept.is_none() {
        return Err(format!(
            "{name} is already lent from a port here: give this device another name with --name"
        ));
    }
    if let Some(code) = &asked.pair {
        paired(pipes.0.net.as_ref(), &asked.device, code).await?;
    }
    let (listener, port) = match kept {
        Some(port) => (None, port),
        None => {
            let bound = bind(0).await;
            let (listener, port) =
                bound.map_err(|e| format!("no port on 127.0.0.1 for its pipe: {e}"))?;
            (Some(listener), port)
        }
    };
    let lend = Lend {
        name: name.clone(),
        source: Source::Device(port, asked.device.clone()),
        kind: asked.kind,
        terms: Terms {
            audience: Audience::Selected(asked.groups),
            ..Terms::default()
        },
    };
    let rev = lend::revision(dir, &name).map_err(|e| e.to_string())?;
    lend::publish(dir, lend, rev, (lend::Credentials::Replace(None), false))
        .map_err(|e| e.to_string())?;
    let port = match listener {
        Some(listener) => {
            pipes.hold(name.clone(), listener);
            port
        }
        None if pipes.holds(&name) => port,
        // Kept, but unbound at start: bound now, so the port said is one that answers.
        None => pipes
            .open(name.clone(), port)
            .await
            .map_err(|e| format!("{name} is lent, but its pipe has no port on 127.0.0.1: {e}"))?,
    };
    let this_computer = pipes.0.net.device_admits(&asked.device).await.0;
    let throwaway = crate::guest::build_relayed_endpoint(
        iroh::SecretKey::generate(),
        Vec::new(),
        &pipes.0.relay,
    )
    .await;
    let anyone = anyone(throwaway, &asked.device).await;
    let key = pipes.0.net.id().to_string();
    tracing::debug!(target: "device", lend = %name, port, ?this_computer, ?anyone, "device: lent by its ticket at its pipe, and what each dial found");
    Ok(Shared {
        name,
        port,
        key,
        this_computer,
        anyone,
    })
}

#[cfg(test)]
#[path = "device_tests.rs"]
mod tests;

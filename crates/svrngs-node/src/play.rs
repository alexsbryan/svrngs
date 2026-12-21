// SPDX-License-Identifier: AGPL-3.0-or-later
//! Play (GIVE.md §3, §6): a lent port opened on `127.0.0.1` while Play is on; it carries no token, so any program here
//! acts as this person.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::num::NonZeroU16;
use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{routing::get, Json, Router};
use n0_future::task::AbortOnDropHandle;
use serde::{Deserialize, Serialize};
use svrngs_core::pass::Label;
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, UdpSocket};

use crate::door::{refuse, tcp, udp, Kind};
use crate::folder::carried::Handled;
use crate::lend::{LendName, Offered, Raw};
use crate::node::Asking;
use crate::origin::{reach, Appending, Unconsented};
use crate::ring_routes::err;
use crate::room::owner::{asked_for, listen, Listener};
use crate::room::{kept, page_port_of, port_of};
use crate::session::{peer, Shown};
use crate::uid::Owner;
use crate::Person;

/// What the home page calls Play, on its button and in every message: the one word, kept where the page reads it.
pub fn word() -> &'static str {
    (include_str!("home/page/connect.js").split('\'').nth(1)).expect("connect.js quotes the word")
}

/// Where Play is read and turned on and off: the home page's button ([`word`]) and Stop.
pub const ROUTE: &str = "/v1/play";

/// The file in the data dir that keeps which lends have Play on.
pub const PLAY_FILE: &str = "play.json";

/// A lend with Play on, as [`PLAY_FILE`] keeps it: the lender's key, the lend's name, and its raw port's way, or none
/// for a lend at an address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct On {
    key: String,
    name: LendName,
    raw: Option<Raw>,
    #[serde(skip_serializing_if = "Option::is_none")]
    local_port: Option<NonZeroU16>,
    /// The main lend its set is turned on and off by (GIVE §6.1 #5), fixed at Connect; none for a main or a lend alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    part_of: Option<LendName>,
}

/// What Play's port for a lend at an address is asked with: the node, the lend, and the port's address.
type Asked = State<(Asking, Label, SocketAddr)>;

/// What has Play on, as Play's owner last looked: where [`shown`] reads whether Play is open at an address; only Play's
/// owner writes it.
pub(crate) type Played = tokio::sync::watch::Sender<Vec<Playing>>;

/// Where a lend with Play on is now: a closed set (AGENTS 9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "is", content = "words", rename_all = "snake_case")]
pub enum Open {
    /// Listening at its port; the lender's last words of a program it
    /// refused, if any (a limit reached).
    At(Option<String>),
    /// This computer's person and its lender stand in no group held here
    /// together now.
    Apart,
    /// Which groups this computer is in cannot be read.
    Unread,
    /// Its lender's computer did not open it, in its words.
    Unopened(String),
    /// Another program on this computer holds its port.
    Taken,
}

impl Open {
    /// What the home page says of it, the one wording, a program connecting
    /// `at`.
    pub fn said(&self, at: &str) -> String {
        match self {
            Open::At(None) => format!("Connect to {at}."),
            Open::At(Some(w)) => format!("Connect to {at}. Its lender’s computer last said: {w}."),
            Open::Apart => "Closed: you and its lender are in no group together now.".into(),
            Open::Unread => "Closed for now: this computer cannot read which groups it is in.".into(),
            Open::Unopened(w) => format!("Closed for now: {w}. It opens again on its own once it can."),
            Open::Taken => format!("Closed for now: another program on this computer holds {at}. Stop that program, and it opens again."),
        }
    }
}

/// A lend with Play on, as [`ROUTE`] answers it: whose it is (`None` if no held group names the key), its name, where a
/// program connects, and its state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Playing {
    pub person: Option<Person>,
    pub key: String,
    pub name: LendName,
    pub at: String,
    pub open: Open,
    pub said: String,
    /// The main lend it was turned on with ([`On::part_of`]), so its row is drawn under it, its way said: "also 2457
    /// (UDP)".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part_of: Option<LendName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw: Option<Raw>,
}

/// What Play is asked at [`ROUTE`]: the lend `name` of the computer whose
/// key is `key`, turned on or off.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlayAsk {
    On {
        key: String,
        name: LendName,
        local_port: Option<NonZeroU16>,
    },
    Off {
        key: String,
        name: LendName,
    },
}

/// A change to what has Play on, sent to its owner.
pub(crate) type Turn = kept::Turn<On>;

/// Each raw lend open, by label: the member's half of the door, its lender's last words of a program refused. A lend
/// at an address is a [`Listening`]'s.
type Opened = BTreeMap<Label, ((u16, Raw), udp::Carried, Option<String>)>;

/// A raw lend's port bound and carrying nothing, so no other program takes it while Play is on and its lend is away.
enum Idle {
    Udp(UdpSocket),
    Tcp(Arc<TcpListener>),
}

/// Each program at a raw lend's held TCP port, told `said`, its row's words, at once and closed: none waits on silence.
async fn telling(listener: Arc<TcpListener>, said: String) {
    while let Ok((mut program, _)) = listener.accept().await {
        let told = program.write_all(format!("{said}\n").as_bytes()).await;
        let _ = program.shutdown().await;
        tracing::debug!(target: "play", said, ?told, "play: a program at a raw lend's held port told at once why it is closed, and closed");
    }
}

/// The loopbacks a lend at an address is served on, 127.0.0.1 last: its bind is the one said.
const LOOPBACKS: [IpAddr; 2] = [
    IpAddr::V6(Ipv6Addr::LOCALHOST),
    IpAddr::V4(Ipv4Addr::LOCALHOST),
];

/// Each lend at an address served, by its label and whether on ::1.
type Pages = BTreeMap<(Label, bool), Listener>;

/// What Play holds: each raw lend carried, each lend at an address served on 127.0.0.1 and, if `true`, on ::1, each
/// raw lend's port kept idle.
#[derive(Default)]
struct Held {
    open: Opened,
    pages: Pages,
    idle: BTreeMap<Label, ((u16, Raw), Idle)>,
    /// Each held TCP port's [`telling`], started each look with its row's words then.
    tells: Vec<AbortOnDropHandle<()>>,
}

/// Play's owner's handle ([`spawn`]), held by the node's routers.
pub(crate) type Plays = kept::Owner<Turn, Playing>;

/// Play's one owner for the node's life: lends with Play on, read from [`PLAY_FILE`] at start, written at each turn,
/// opened each look and each ask.
pub(crate) fn spawn(at: Asking, asked: kept::Asks<Turn, Playing>) -> AbortOnDropHandle<()> {
    let (file, mut held) = (at.door.data_dir.join(PLAY_FILE), Held::default());
    let played = async move |on: &[On]| play(&at, on, &mut held).await;
    let id: kept::Id<On> = |o| (&o.key, &o.name, o.part_of.as_ref());
    AbortOnDropHandle::new(tokio::spawn(kept::run(file, asked, id, played)))
}

/// Where Play opens `o` on this computer: its local port, else its label's; none for a lend whose key is no key.
fn opens_at(o: &On) -> Option<(Label, u16)> {
    let label = Label::of_hex(&o.key, o.name.as_str())?;
    let page = o.raw.is_none().then(|| page_port_of(&label));
    let port = (o.local_port.map(NonZeroU16::get).or(page)).unwrap_or_else(|| port_of(&label));
    Some((label, port))
}

/// Each lend with Play on in `data_dir` and the port it opens at, which `svrngs port` keeps svrngs off; unread, why.
pub fn ports(data_dir: &std::path::Path) -> Result<Vec<(LendName, u16)>, String> {
    let on: Vec<On> = crate::declared::read_json(&data_dir.join(PLAY_FILE))?.unwrap_or_default();
    Ok(on
        .iter()
        .filter_map(|o| Some((o.name.clone(), opens_at(o)?.1)))
        .collect())
}

/// Opens each lend `on` while its person and its lender share a held group, keeps its port bound either way, lets
/// go of the rest, and tells [`Played`].
async fn play(at: &Asking, on: &[On], held: &mut Held) -> Vec<Playing> {
    let (mut was, mut plays) = (std::mem::take(held), Vec::new());
    drop(std::mem::take(&mut was.tells));
    let (open, pages, idling) = (&mut held.open, &mut held.pages, &mut held.idle);
    for o in on {
        let Some((label, port)) = opens_at(o) else {
            continue;
        };
        let mut kept = (was.open.remove(&label)).filter(|((bound, raw), (_, task), _)| {
            *bound == port && Some(*raw) == o.raw && !task.is_finished()
        });
        let idle = (was.idle.remove(&label)).filter(|(b, _)| Some(*b) == o.raw.map(|r| (port, r)));
        let mut idle = idle.map(|(_, socket)| socket);
        let mut taken = None;
        // On ::1 too, where this computer has it: there another account's program could answer `localhost`.
        for ip in LOOPBACKS.into_iter().filter(|_| o.raw.is_none()) {
            taken = serve(at, &label, SocketAddr::new(ip, port), &mut was, pages).await;
        }
        let shared = at.host.shared_with(&o.key);
        if let Some((_, (_, task), _)) = kept.take_if(|_| !matches!(shared, Ok((_, Some(_))))) {
            // Ended and waited for: its socket is closed before the port is bound idle below, at this same look.
            task.abort();
            drop(task.await);
        }
        let now = match (shared, kept) {
            (Err(_), _) => Open::Unread,
            (Ok((_, None)), _) => Open::Apart,
            (Ok(_), Some((bound, (mut told, task), mut last))) => {
                last = std::iter::from_fn(|| told.try_recv().ok()).last().or(last);
                open.insert(label.clone(), (bound, (told, task), last.clone()));
                Open::At(last)
            }
            (Ok(_), None) if o.raw.is_none() => taken.map_or(Open::At(None), |e| unbound(port, e)),
            (Ok(_), None) => opened(at, o, (label.clone(), port), idle.take(), open).await,
        };
        let bare = format!("127.0.0.1:{port}");
        let to = o.raw.map_or(format!("http://{bare}/"), |_| bare.clone());
        if let (Some(raw), false) = (o.raw, matches!(now, Open::At(_))) {
            let kept = bound(port, raw, idle).await;
            if let Ok(Idle::Tcp(listener)) = &kept {
                let told = tokio::spawn(telling(listener.clone(), now.said(&to)));
                held.tells.push(AbortOnDropHandle::new(told));
            }
            let kept = kept.map(|i| idling.insert(label.clone(), ((port, raw), i)).is_some());
            tracing::debug!(target: "play", %label, port, refused = ?kept.err(), "play: a raw lend not carried keeps its port bound, so no other program takes it while Play is on; TCP tells each why");
        }
        tracing::debug!(target: "play", key = o.key, lend = %o.name, to, ?now, "play: open only while its person and its lender stand in a group together");
        plays.push(Playing {
            person: (at.host.rail.standing_anywhere(&o.key)).map(|(_, m)| m.person),
            key: o.key.clone(),
            name: o.name.clone(),
            said: now.said(&to),
            at: to,
            open: now,
            part_of: o.part_of.clone(),
            raw: o.raw,
        });
    }
    at.played.send_replace(plays.clone());
    plays
}

/// Why `port` on 127.0.0.1 was not bound: another program holds it, or the system's words.
fn unbound(port: u16, e: std::io::Error) -> Open {
    tracing::debug!(target: "play", port, error = %e, "play: could not bind the local port, held by another program or refused by the system");
    match e.kind() {
        std::io::ErrorKind::AddrInUse => Open::Taken,
        _ => Open::Unopened(e.to_string()),
    }
}

/// The socket `had` for `port` on 127.0.0.1, or one bound there now, UDP or TCP as `raw`.
async fn bound(port: u16, raw: Raw, had: Option<Idle>) -> std::io::Result<Idle> {
    let local = (Ipv4Addr::LOCALHOST, port);
    Ok(match (had, raw) {
        (Some(idle), _) => idle,
        (None, Raw::Udp) => Idle::Udp(UdpSocket::bind(local).await?),
        (None, Raw::Tcp) => Idle::Tcp(Arc::new(TcpListener::bind(local).await?)),
    })
}

/// Serves `label` at `on` ([`at_port`]) while Play is on, its lend open or away, by the listener `was` had there
/// or a new one. Or why not.
async fn serve(
    at: &Asking,
    label: &Label,
    on: SocketAddr,
    was: &mut Held,
    to: &mut Pages,
) -> Option<std::io::Error> {
    let key = (label.clone(), on.is_ipv6());
    let state = (at.clone(), label.clone(), on);
    let had = (was.pages.remove(&key)).filter(|(a, t)| *a == on && !t.is_finished());
    let bound = match had {
        Some(kept) => Ok(kept),
        None => listen(on, Router::new().fallback(at_port).with_state(state)).await,
    };
    tracing::debug!(target: "play", %label, %on, refused = ?bound.as_ref().err(), "play: a lend at an address is served at its port while Play is on; while it is away the door refuses what is asked there");
    bound.map(|kept| drop(to.insert(key, kept))).err()
}

/// Opens raw lend `o` at `port` on 127.0.0.1, on the socket held `idle` or a new one, carried to its lender:
/// [`Open::At`], or why not.
async fn opened(
    at: &Asking,
    o: &On,
    (label, port): (Label, u16),
    idle: Option<Idle>,
    open: &mut Opened,
) -> Open {
    let to = (at.host.contact(&o.key)).and_then(|c| at.host.transport.endpoint_addr_for(&c));
    let (Some(to), net, name, Some(raw)) = (to, &*at.host.transport, &o.name, o.raw) else {
        return Open::Apart;
    };
    let socket = match bound(port, raw, idle).await {
        Ok(socket) => socket,
        Err(e) => return unbound(port, e),
    };
    let carried = match socket {
        Idle::Udp(socket) => udp::carried(net, to, name, socket).await,
        Idle::Tcp(listener) => tcp::carried(net, to, name, listener).await,
    };
    tracing::info!(target: "play", lend = %name, port, refused = ?carried.as_ref().err(), "play: opened on 127.0.0.1 and carried to its lender, or not");
    match carried {
        Ok(carried) => drop(open.insert(label, ((port, raw), carried, None))),
        Err(e) => return Open::Unopened(e.to_string()),
    }
    Open::At(None)
}

/// The route, for [`crate::api::router`] and the home page to serve.
pub(crate) fn router(asking: Asking) -> Router {
    (Router::new().route(ROUTE, get(listed).post(turn))).with_state(asking)
}

/// `GET /v1/play`: each lend with Play on, where it is open or why not.
async fn listed(State(at): State<Asking>) -> Response {
    turned(&at, Turn::Read).await
}

/// `POST /v1/play`: turns `ask`; how bytes travel is asked of the lender's computer, never taken from the page. A
/// carried app is not Play's.
async fn turn(State(at): State<Asking>, Json(ask): Json<PlayAsk>) -> Response {
    let (key, name, local_port) = match ask {
        PlayAsk::Off { key, name } => return turned(&at, Turn::Off(key, name)).await,
        PlayAsk::On {
            key,
            name,
            local_port,
        } => (key, name, local_port),
    };
    let lent = match at.host.shared_with(&key) {
        Ok((groups, Some(_))) => at.host.lends_in(&groups, None).await.lent,
        _ => Vec::new(),
    };
    let theirs: Vec<&Offered> = (lent.iter())
        .filter(|l| l.key == key && l.offered.group.is_none())
        .map(|l| &l.offered)
        .collect();
    // A companion's Connect is its main's: a set is turned on whole (GIVE §6.1 #5).
    let asked = theirs.iter().find(|o| o.name == name);
    let main = asked.and_then(|o| o.part_of.clone()).unwrap_or(name);
    let set: Vec<&Offered> = (theirs.iter().copied())
        .filter(|o| o.name == main || o.part_of.as_ref() == Some(&main))
        .collect();
    let raw = set.iter().find(|o| o.name == main).map(|o| o.raw);
    tracing::debug!(target: "play", key, lend = %main, ?raw, ?local_port, set = set.len(), "play: turned on only as its lender lends it now, a set whole; only a raw lend or a set can open a local port");
    let Some(raw) = raw else {
        let words = format!("{main} is not lent to this computer now");
        return err(StatusCode::CONFLICT, words);
    };
    if local_port.is_some() && raw.is_none() && set.len() == 1 {
        return refuse(Kind::Path, "Only a TCP or UDP lend can use a fixed port.");
    }
    if let [_] = set[..] {
        let on = On {
            key,
            name: main,
            raw,
            local_port,
            part_of: None,
        };
        return turned(&at, Turn::On(vec![on])).await;
    }
    // Its own ports are free if each binds now where Play opens it, all at once, then let go.
    let free = set.iter().map(|o| async {
        let usual = o.usual?.get();
        bound(usual, o.raw.unwrap_or(Raw::Tcp), None).await.ok()
    });
    let free = n0_future::join_all(free).await.iter().all(Option::is_some);
    let label = Label::of_hex(&key, main.as_str());
    let ports = spaced(&set, (&main, local_port), free, label.as_ref().map(port_of));
    let ports = match ports {
        Ok(ports) => ports,
        Err(words) => return refuse(Kind::Path, words),
    };
    let each = set.iter().zip(ports).map(|(o, port)| On {
        key: key.clone(),
        name: o.name.clone(),
        raw: o.raw,
        local_port: Some(port),
        part_of: o.part_of.clone(),
    });
    turned(&at, Turn::On(each.collect())).await
}

/// `set`'s local ports in order, spaced as its lender's are (GIVE §6.1 #4): from the port typed, else its own if all
/// are free, else `hashed`.
fn spaced(
    set: &[&Offered],
    (main, typed): (&LendName, Option<NonZeroU16>),
    all_free: bool,
    hashed: Option<u16>,
) -> Result<Vec<NonZeroU16>, String> {
    let usual = |o: &&Offered| o.usual.map(|u| i32::from(u.get()));
    let own = set.iter().find(|o| o.name == *main).and_then(usual);
    let offsets: Option<Vec<i32>> = set.iter().map(|o| Some(usual(o)? - own?)).collect();
    let Some(offsets) = offsets else {
        tracing::debug!(target: "play", lend = %main, "play: refused — a set its lender listed without its program's ports");
        return Err(format!("{main}'s computer didn't say which ports its set uses, so it can't be connected here yet"));
    };
    let base = match (typed, all_free, own, hashed) {
        (Some(typed), ..) => i32::from(typed.get()),
        (None, true, Some(own), _) => own,
        (None, _, _, Some(hashed)) => i32::from(hashed),
        (None, ..) => {
            return Err(format!(
                "{main} can't be connected here: its lender's key isn't one"
            ))
        }
    };
    let (low, high) = (offsets.iter().min(), offsets.iter().max());
    let (low, high) = (low.copied().unwrap_or(0), high.copied().unwrap_or(0));
    let fits = 1024 <= base + low && base + high <= 65535;
    tracing::debug!(target: "play", lend = %main, ?typed, all_free, base, low, high, fits, "play: a set's base port, typed, its own while free, or its main's label's, each port kept at its spacing");
    if !fits {
        let (first, last) = (base + low, base + high);
        return Err(format!("{main}'s ports would run from {first} to {last}, and a port here is 1024 to 65535: type a local port from {} to {}.", 1024 - low, 65535 - high));
    }
    let port = |d: &i32| u16::try_from(base + d).ok().and_then(NonZeroU16::new);
    Ok(offsets.iter().filter_map(port).collect())
}

/// Why Play lets in no program at a lend's address it opened, in the words
/// its refusal says: a closed set (AGENTS 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub(crate) enum Unplayed {
    #[error("{} lets in programs of your own account on this computer, and this came from another account’s", word())]
    Theirs,
    /// Whose program it is can't be read: why.
    #[error("{w} lets in programs of your own account on this computer, and which account this came from can’t be read here: {0}", w = word())]
    Unread(&'static str),
    /// It asked what svrngs answers at the lend's address in the lend's place (`crate::surface::AppRoute`), or by a
    /// read's address.
    #[error("{} lets a program on this computer use the lend itself, and this asked svrngs’s own address there, which answers only your browser, or a program asking as you through apps/client/svrngs.mjs", word())]
    Svrngs,
}

/// Headers clients send API keys in (`authorization`, `x-api-key`, `api-key`, `x-goog-api-key`; read 2026-11-21),
/// stripped from requests Play lets in.
pub(crate) const KEYS: [&str; 4] = ["authorization", "x-api-key", "api-key", "x-goog-api-key"];

/// Whether the socket a program asked from, as `owner`, is of this
/// process's account, `me`: Play's rule of whose program it lets in.
fn ours(owner: Owner, me: Option<u32>) -> Result<(), Unplayed> {
    match (owner, me) {
        (Owner::Uid(uid), Some(me)) if uid == me => Ok(()),
        (Owner::Uid(_) | Owner::NotMine, Some(_)) => Err(Unplayed::Theirs),
        (Owner::Unjudged(why), _) => Err(Unplayed::Unread(why)),
        (_, None) => Err(Unplayed::Unread("this program's own account can't be read")),
        (Owner::NoReader, _) => Err(Unplayed::Unread("this system has no reader of sockets")),
    }
}

/// Whether Play lets `req` in at lend `l`'s own origin: a program of this account ([`let_in`]), never a page.
pub(crate) async fn shown(at: &Asking, l: &Label, req: &mut Request) -> Result<Shown, Response> {
    let its = |p: &Playing| Label::of_hex(&p.key, p.name.as_str()).as_ref() == Some(l);
    let on = (at.played.borrow().iter()).any(|p| its(p) && matches!(p.open, Open::At(_)));
    if !on || crate::api::page_of(req.headers()).is_some() {
        tracing::debug!(target: "play", label = %l, on, "play: a lend's address lets in by Play no page, and nothing while Play is off");
        return Ok(Shown::Neither);
    }
    let net = &*at.host.transport;
    let owner = at.sessions.whose(peer(req), at.host.api_port, net).await;
    let_in(owner, l, req)?;
    Ok(Shown::Played)
}

/// Lets `req` in as Play does: the socket it came on is `owner`'s, this account; no key it sent goes on.
fn let_in(owner: Owner, label: &Label, req: &mut Request) -> Result<(), Response> {
    let judged = ours(owner.clone(), crate::uid::mine().ok());
    tracing::debug!(target: "play", %label, ?owner, ?judged, "play: on for this lend, so it lets in a program of this account, whatever key it sends");
    judged.map_err(|why| refuse(Kind::Closed, why.to_string()))?;
    let headers = req.headers_mut();
    KEYS.iter().for_each(|key| drop(headers.remove(*key)));
    Ok(())
}

/// A request at `addr`, the port Play serves `label` at: let in if it asks for `addr` itself and is no page's.
async fn at_port(State((at, label, addr)): Asked, mut req: Request) -> Handled {
    let (asked, named) = asked_for(addr, &req);
    let paged = crate::api::page_of(req.headers()).is_some();
    tracing::debug!(target: "play", %label, ?asked, named, paged, "play: a lend's port answers a program asking for its own address, never a page or a name");
    if !named || paged {
        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, addr.port()));
        let why = format!("this answers programs on this computer at http://{addr}/ itself, never a page in a browser or a name");
        return Err(refuse(Kind::Closed, why));
    }
    let net = &*at.host.transport;
    let owner = at.sessions.whose(peer(&req), addr.port(), net).await;
    let_in(owner, &label, &mut req)?;
    let played = Appending::Denied(Unconsented::Played);
    reach(&at, label.clone(), label, played, req).await
}

/// `turn` made by Play's owner, and what has Play on then; or why that can't be read (opening nothing until a turn
/// rewrites it), or refused if stopped.
async fn turned(at: &Asking, turn: Turn) -> Response {
    let plays = at.plays.turn(turn).await;
    tracing::debug!(target: "play", made = plays.is_some(), unread = ?plays.as_ref().and_then(|p| p.as_ref().err()), "play: asked of its owner: what has Play on, why it cannot be read, or refused as it has stopped");
    match plays {
        Some(Ok(plays)) => Json(plays).into_response(),
        Some(Err(why)) => refuse(Kind::Fault, format!("This computer cannot read what you have {w} on ({why}), so nothing is open. Press {w} again, and it starts over from that one.", w = word())),
        None => refuse(Kind::Fault, format!("{} cannot be changed on this computer now", word())),
    }
}

#[cfg(test)]
mod tests;

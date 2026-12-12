// SPDX-License-Identifier: AGPL-3.0-or-later
//! The room's owner: one task for the node's life, told by messages ([`Room`]), owning the lends on and their
//! listeners; and a lend's withdrawal.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::Path;

use axum::extract::{Request, State};
use axum::http::header::HOST;
use axum::middleware::{from_fn, Next};
use axum::response::Response;
use axum::Router;
use n0_future::task::AbortOnDropHandle;
use svrngs_core::pass::Label;

use super::{kept, port_of, serves, InRoom, On, Served, Turn, ROOM_FILE};
use crate::door::{refuse, Kind};
use crate::folder::carried::Handled;
use crate::lend::{LendError, LendName};
use crate::network::{guess, Whereabouts};
use crate::node::Asking;
use crate::origin::{Appending, Unconsented};

/// How often the room rereads the network: the longest a lend stays served after a move to a network giving the same
/// address, unseen by iroh's watch.
pub(crate) use crate::network::LOOK_EVERY;

/// Where a lend is served, and its listener.
pub(crate) type Listener = (SocketAddr, AbortOnDropHandle<()>);

/// Each lend served, by its label.
pub(crate) type Listening = BTreeMap<Label, Listener>;

/// The room's owner's handle ([`spawn`]), held by the node's routers.
pub(crate) type Room = kept::Owner<Turn, InRoom>;

/// How the room's store tells its lends apart: by the lender's key and the
/// lend's name.
const ID: kept::Id<On> = |o| (&o.key, &o.name, None);

/// The room's one owner for the node's life: lends on, read from [`ROOM_FILE`] at start, written at each turn, served
/// each [`LOOK_EVERY`] and each ask.
pub(crate) fn spawn(at: Asking, asked: kept::Asks<Turn, InRoom>) -> AbortOnDropHandle<()> {
    let (file, mut listening) = (at.door.data_dir.join(ROOM_FILE), Listening::new());
    let served = async move |on: &[On]| serve(&at, on, &mut listening).await;
    AbortOnDropHandle::new(tokio::spawn(kept::run(file, asked, ID, served)))
}

/// Turns lend `name`, and a main's set (GIVE §6.1 #8), off for the room, then withdraws it: the one way svrngs takes a
/// lend back.
pub async fn withdraw<Off: std::future::Future<Output = Result<(), String>>>(
    dir: &Path,
    key: &str,
    name: &LendName,
    off: impl Fn(String, LendName) -> Off,
) -> Result<bool, LendError> {
    let going = crate::lend::companions(dir, name)?;
    tracing::debug!(target: "room", lend = %name, ?going, "room: a lend withdrawn with each lend going with it; a companion alone goes alone");
    for each in going.iter().cloned().chain([name.clone()]) {
        let told = off(key.to_string(), each.clone()).await;
        tracing::debug!(target: "room", lend = %each, ?told, "room: a lend withdrawn is turned off for the room first, so one lent again under its name starts off this network; refused, nothing withdrawn, while the room's owner can't be told");
        told.map_err(|why| LendError::Unclosed(each, why))?;
    }
    for each in &going {
        crate::lend::withdraw(dir, each)?;
    }
    crate::lend::withdraw(dir, name)
}

/// `room`, the room's owner, told to turn the lend `name` of the computer
/// whose key is `key` off ([`Turn::Off`]); or why not: it has stopped.
pub(crate) async fn off(room: &Room, key: String, name: LendName) -> Result<(), String> {
    let made = room.turn(Turn::Off(key, name)).await;
    made.map(drop)
        .ok_or_else(|| "the room's owner has stopped".into())
}

/// [`withdraw`] with svrngs stopped: the room's store changed by its own owner's one turn, serving nothing, never
/// written behind it.
pub async fn withdraw_stopped(dir: &Path, key: &str, name: &LendName) -> Result<bool, LendError> {
    let (room, asked) = Room::new();
    // Its turn is answered after it is written, so it is let go then.
    let owner = kept::run(dir.join(ROOM_FILE), asked, ID, async |_: &[On]| Vec::new());
    let _owner = AbortOnDropHandle::new(tokio::spawn(owner));
    withdraw(dir, key, name, |k, n| off(&room, k, n)).await
}

/// Serves each lend `on` or not, as [`serves`] decides on the network read now: listeners kept, bound or dropped
/// accordingly; and the room as it stands.
async fn serve(at: &Asking, on: &[On], listening: &mut Listening) -> Vec<InRoom> {
    if on.is_empty() {
        tracing::debug!(target: "room", "room: no lend on, so no network read and no listener kept");
        listening.clear();
        return Vec::new();
    }
    let here = crate::network::now().await;
    let (network, address, tunnel) = (here.network, here.address, here.tunnel);
    let (mut was, rail) = (std::mem::take(listening), &at.host.rail);
    let mut room = Vec::new();
    for o in on {
        let Some(label) = Label::of_hex(&o.key, o.name.as_str()) else {
            continue;
        };
        let served = match serves(&o.network, network.as_ref(), address, port_of(&label)) {
            Served::At(addr) => match was.remove(&label).filter(|(a, _)| *a == addr) {
                Some(kept) => {
                    listening.insert(label, kept);
                    Served::At(addr)
                }
                None => at_room(at, label, addr, listening).await,
            },
            closed => closed,
        };
        room.push(InRoom {
            person: rail.standing_anywhere(&o.key).map(|(_, m)| m.person),
            key: o.key.clone(),
            name: o.name.clone(),
            said: served.said_beside(tunnel.as_deref()),
            served,
        });
    }
    room
}

/// Binds `addr` and serves one lend's `routes` there, each request with its caller's address: the room's and Play's.
/// Or why it is not bound.
pub(crate) async fn listen(addr: SocketAddr, routes: Router) -> std::io::Result<Listener> {
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let routes = routes.into_make_service_with_connect_info::<SocketAddr>();
    let serving = tokio::spawn(async move { drop(axum::serve(listener, routes).await) });
    Ok((addr, AbortOnDropHandle::new(serving)))
}

/// Serves `label` at `addr` to callers on this network asking for `addr`: [`Served::At`], or [`Served::Taken`] when
/// another program holds it.
async fn at_room(at: &Asking, label: Label, addr: SocketAddr, listening: &mut Listening) -> Served {
    let door = move |request: Request, next: Next| from_this_network(addr, request, next);
    let state = (at.clone(), label.clone());
    let routes = Router::new()
        .fallback(in_room)
        .with_state(state)
        .layer(from_fn(door));
    let bound = listen(addr, routes).await;
    tracing::info!(target: "room", %addr, %label, refused = ?bound.as_ref().err(), "room: serving a lend to this computer's network, unless another program holds its address");
    bound.map_or(Served::Taken, |kept| {
        listening.insert(label, kept);
        Served::At(addr)
    })
}

/// What `request` asked for, its `Host` or else its authority, and whether that is `at` itself: never a name, which
/// anyone could point here.
pub(crate) fn asked_for(at: SocketAddr, request: &Request) -> (Option<&str>, bool) {
    let host = request.headers().get(HOST).map(|h| h.to_str().ok());
    let asked = host.unwrap_or(request.uri().authority().map(|a| a.as_str()));
    (asked, asked.and_then(|a| a.parse().ok()) == Some(at))
}

/// A room door caller proves nothing of entries to write as this person: its one check is of addresses, which prove no
/// person, so each is refused.
pub(super) const IN_ROOM: Appending = Appending::Denied(Unconsented::NetworkOnly);

/// A request at the room door, carried to its lend as at its origin, for
/// the lend's own page: the room serves one lend at each port.
async fn in_room(State((at, label)): State<(Asking, Label)>, req: Request) -> Handled {
    crate::origin::reach(&at, label.clone(), label, IN_ROOM, req).await
}

/// Serves only a caller on this network ([`guess`]) asking for the room by its address `at`, not a name, which anyone
/// could point here; else 403.
pub(super) async fn from_this_network(at: SocketAddr, request: Request, next: Next) -> Response {
    let caller = crate::session::peer(&request).map(|c| c.ip());
    let (asked, to_room) = asked_for(at, &request);
    let home = guess(caller) == Whereabouts::Home;
    tracing::debug!(target: "room", ?caller, home, ?asked, to_room, %at, path = %request.uri().path(), "room: let in only a caller on this network asking for the room's address; any other refused, saying why");
    let why = match (home, to_room) {
        (true, true) => return next.run(request).await,
        (true, false) => format!("this is opened only at its own address on this WiFi, never by a name or another address: type http://{at}/ itself"),
        (false, _) => "this is opened only on the network of the computer that serves it".into(),
    };
    refuse(Kind::Closed, why)
}

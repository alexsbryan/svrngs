// SPDX-License-Identifier: AGPL-3.0-or-later
//! HTTP body bytes and requests observed at this computer's lend door.
//! One thread owns the local SQLite file; a failed write makes reads unreadable,
//! never a success-shaped zero. The service still answers when counting fails.
//! The thread ends with its node ([`Ended`]): it touches the data directory
//! no more once the node's drop returns. It holds, too, the last state kept
//! of each lend, the door's verdict on one of its own and what a friend's
//! answered, so each is kept as it changes ([`crate::events::Last`]).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc;

use rusqlite::{params, Connection};
use serde::Serialize;
use tokio::sync::oneshot;

use super::feed::{Event, Outcome, State};
use crate::events::{self, Last};

#[derive(Clone)]
pub(crate) struct Usage(mpsc::Sender<Ask>);

enum Ask {
    Fault(&'static str),
    Began(String, i64),
    Ended(String, u64, u64, bool),
    Read(oneshot::Sender<Result<Snapshot, String>>),
    Changed(events::Event),
    FirstJudgedHeld(crate::lend::LendName, oneshot::Sender<Option<i64>>),
    /// Its owner's end ([`Ended`]): what was asked before it is written,
    /// then the file is closed and the thread ends.
    Stop,
}

/// The end of a count's thread, held by its node and dropped after the
/// node's store is shut (node.rs `Node`): the thread told to stop and
/// waited for, so nothing of it writes in the data directory after the
/// node is gone. A handle kept longer, by a task not yet dropped, asks a
/// thread that is gone, and its count is not kept, as one asked of a
/// stopped node is not.
pub(crate) struct Ended(mpsc::Sender<Ask>, Option<std::thread::JoinHandle<()>>);

impl Drop for Ended {
    fn drop(&mut self) {
        let _ = self.0.send(Ask::Stop);
        let joined = self.1.take().map(std::thread::JoinHandle::join);
        tracing::debug!(target: "usage", panicked = joined.is_some_and(|j| j.is_err()), "usage: the node stopped, so its count wrote what it was asked and closed its file");
    }
}

#[derive(Serialize)]
pub(crate) struct Snapshot {
    pub since: i64,
    pub lends: BTreeMap<String, Totals>,
}

#[derive(Serialize)]
pub(crate) struct Totals {
    pub requests: u64,
    pub errors: u64,
    pub in_bytes: u64,
    pub out_bytes: u64,
    pub last_at: i64,
}

impl Usage {
    /// A count kept in the data directory `dir`, or nowhere for a test's,
    /// and its thread's end ([`Ended`]), which its owner holds while it counts.
    pub(super) fn spawn(dir: Option<PathBuf>) -> (Self, Ended) {
        let (tx, rx) = mpsc::channel();
        let thread = std::thread::spawn(move || {
            let mut last = dir.as_deref().map(Last::read).unwrap_or_default();
            let path = dir.as_ref().map(|d| d.join("usage.sqlite"));
            let opened = path.map_or_else(Connection::open_in_memory, Connection::open);
            let mut db = opened.and_then(|db| {
                db.execute_batch("CREATE TABLE IF NOT EXISTS usage_meta (since INTEGER NOT NULL);
                    INSERT INTO usage_meta SELECT unixepoch() WHERE NOT EXISTS (SELECT 1 FROM usage_meta);
                    CREATE TABLE IF NOT EXISTS usage (
                        lend TEXT PRIMARY KEY, requests INTEGER NOT NULL DEFAULT 0, errors INTEGER NOT NULL DEFAULT 0,
                        in_bytes INTEGER NOT NULL DEFAULT 0, out_bytes INTEGER NOT NULL DEFAULT 0, last_at INTEGER NOT NULL DEFAULT 0
                    );")?;
                Ok(db)
            }).map_err(|e| e.to_string());
            // Its file closed as the closure ends, before its owner's wait does.
            for ask in rx.iter().take_while(|ask| !matches!(ask, Ask::Stop)) {
                if let Ask::Fault(why) = ask {
                    tracing::warn!(target: "usage", why, "usage: the local count cannot be trusted");
                    db = Err(why.into());
                    continue;
                }
                if let Ask::Changed(event) = ask {
                    if let Some(dir) = &dir {
                        last.keep(dir, event);
                    }
                    continue;
                }
                if let Ask::FirstJudgedHeld(lend, reply) = ask {
                    let _ = reply.send(last.first_judged_held(&lend));
                    continue;
                }
                if let Ask::Read(reply) = ask {
                    let read = |db| snapshot(db).map_err(|e| e.to_string());
                    let _ = reply.send(db.as_ref().map_err(Clone::clone).and_then(read));
                    continue;
                }
                let Ok(conn) = &mut db else { continue };
                let write = match ask {
                    Ask::Began(lend, at) => conn.execute(
                        "INSERT INTO usage (lend, requests, last_at) VALUES (?1, 1, ?2)
                        ON CONFLICT(lend) DO UPDATE SET requests=requests+1, last_at=?2",
                        params![lend, at],
                    ),
                    Ask::Ended(lend, received, out, error) => conn.execute(
                        "UPDATE usage SET in_bytes=in_bytes+?2, out_bytes=out_bytes+?3, errors=errors+?4 WHERE lend=?1",
                        params![lend, received, out, error],
                    ),
                    Ask::Read(_) | Ask::Fault(_) | Ask::Stop | Ask::Changed(_) | Ask::FirstJudgedHeld(..) => {
                        unreachable!()
                    }
                };
                if let Err(e) = write {
                    tracing::warn!(target: "usage", error = %e, "usage: the local count failed; usage is unreadable until this computer restarts");
                    db = Err(e.to_string());
                }
            }
        });
        (Self(tx.clone()), Ended(tx, Some(thread)))
    }

    /// The totals' one feed, an ask's [`Event`]: a request counted at its
    /// time as it begins; as it ends, its bodies' bytes, and an error
    /// unless it was answered under 400.
    pub(super) fn said(&self, event: &Event) {
        let lend = event.lend.clone();
        let ask = match event.state {
            State::Began => match super::unix_secs(event.at) {
                Some(at) => Ask::Began(lend, at),
                None => Ask::Fault("clock before 1970"),
            },
            State::Ended {
                outcome,
                received,
                out,
                ..
            } => {
                let answered = matches!(outcome, Outcome::Answered { status } if status < 400);
                Ask::Ended(lend, received, out, !answered)
            }
        };
        let _ = self.0.send(ask);
    }

    /// `event`, a lend's state, kept where it changed ([`crate::events`]).
    pub(crate) fn changed(&self, event: events::Event) {
        let _ = self.0.send(Ask::Changed(event));
    }

    /// When the door first judged `lend`, its own, held as it is
    /// ([`Last::first_judged_held`]).
    pub(crate) async fn first_judged_held(&self, lend: crate::lend::LendName) -> Option<i64> {
        let (reply, read) = oneshot::channel();
        self.0.send(Ask::FirstJudgedHeld(lend, reply)).ok()?;
        read.await.ok().flatten()
    }

    pub(super) async fn read(&self) -> Result<Snapshot, String> {
        let (reply, read) = oneshot::channel();
        self.0.send(Ask::Read(reply)).map_err(|e| e.to_string())?;
        read.await.map_err(|e| e.to_string())?
    }
}

/// What `db` holds, or SQLite's why it cannot be read, said in words once
/// at the read ([`Usage::read`]).
fn snapshot(db: &Connection) -> rusqlite::Result<Snapshot> {
    let since = db.query_row("SELECT since FROM usage_meta", [], |r| r.get(0))?;
    let mut statement =
        db.prepare("SELECT lend, requests, errors, in_bytes, out_bytes, last_at FROM usage")?;
    let rows = statement.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            Totals {
                requests: r.get(1)?,
                errors: r.get(2)?,
                in_bytes: r.get(3)?,
                out_bytes: r.get(4)?,
                last_at: r.get(5)?,
            },
        ))
    })?;
    let lends = rows.collect::<Result<_, _>>()?;
    Ok(Snapshot { since, lends })
}

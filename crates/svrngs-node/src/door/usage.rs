// SPDX-License-Identifier: AGPL-3.0-or-later
//! Body bytes and requests seen at this computer's lend door, kept by one thread in SQLite; a failed write reads as
//! unreadable, never zero.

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
    /// At most `want` of an account's `limit` ([`reserve`]): the hold and what it holds, none when the count fails.
    Reserve(Account, oneshot::Sender<Option<(i64, u64)>>),
    /// What each account of a lend has used ([`used`]); none when the count cannot say.
    Used(String, oneshot::Sender<Option<BTreeMap<String, u64>>>),
    /// What a hold used, once; the rest freed. One never closed stays held (APP_CONTRACT "Measured use").
    Close(i64, u64),
    /// Its owner's end ([`Ended`]): what was asked before it is written,
    /// then the file is closed and the thread ends.
    Stop,
}

/// A count thread's end, dropped after the node's store shuts: nothing writes in the data dir after the node is gone; a
/// later ask is not kept.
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
                    );
                    CREATE TABLE IF NOT EXISTS holds (account TEXT NOT NULL,
                        maximum INTEGER NOT NULL CHECK(maximum > 0), actual INTEGER CHECK(actual BETWEEN 0 AND maximum));
                    CREATE INDEX IF NOT EXISTS holds_by_account ON holds(account);")?;
                Ok(db)
            }).map_err(|e| e.to_string());
            // Its file closed as the closure ends, before its owner's wait does.
            for ask in rx.iter().take_while(|ask| !matches!(ask, Ask::Stop)) {
                let write = match (ask, &mut db) {
                    (Ask::Fault(why), db) => {
                        tracing::warn!(target: "usage", why, "usage: the local count cannot be trusted");
                        *db = Err(why.into());
                        continue;
                    }
                    (Ask::Changed(event), _) => {
                        let _ = dir.as_ref().map(|dir| last.keep(dir, event));
                        continue;
                    }
                    (Ask::FirstJudgedHeld(lend, reply), _) => {
                        let _ = reply.send(last.first_judged_held(&lend));
                        continue;
                    }
                    (Ask::Read(reply), db) => {
                        let read = |db| snapshot(db).map_err(|e| e.to_string());
                        let _ = reply.send(db.as_ref().map_err(Clone::clone).and_then(read));
                        continue;
                    }
                    (Ask::Reserve(asked, reply), db) => {
                        let held = db.as_mut().map_err(|e| e.clone());
                        let held = held.and_then(|db| reserve(db, &asked).map_err(|e| e.to_string()));
                        tracing::debug!(target: "usage", account = asked.0, want = ?asked.2, ?held, "usage: a hold asked within its limit; an error gives none");
                        let _ = reply.send(held.ok());
                        continue;
                    }
                    (Ask::Used(lend, reply), db) => {
                        let _ = reply.send(db.as_ref().ok().and_then(|db| used(db, &lend).ok()));
                        continue;
                    }
                    (_, Err(_)) | (Ask::Stop, _) => continue,
                    (Ask::Close(hold, used), Ok(conn)) => {
                        let closed = conn.execute("UPDATE holds SET actual=?2 WHERE rowid=?1 AND actual IS NULL AND ?2<=maximum", params![hold, used]);
                        if !matches!(closed, Ok(1)) {
                            tracing::warn!(target: "usage", hold, used, ?closed, "usage: a hold not closed: unknown, closed already or over its maximum, so it stays as it was");
                        }
                        continue;
                    }
                    (Ask::Began(lend, at), Ok(conn)) => conn.execute(
                        "INSERT INTO usage (lend, requests, last_at) VALUES (?1, 1, ?2)
                        ON CONFLICT(lend) DO UPDATE SET requests=requests+1, last_at=?2",
                        params![lend, at],
                    ),
                    (Ask::Ended(lend, received, out, error), Ok(conn)) => conn.execute(
                        "UPDATE usage SET in_bytes=in_bytes+?2, out_bytes=out_bytes+?3, errors=errors+?4 WHERE lend=?1",
                        params![lend, received, out, error],
                    ),
                };
                if let Err(e) = write {
                    tracing::warn!(target: "usage", error = %e, "usage: the local count failed; usage is unreadable until this computer restarts");
                    db = Err(e.to_string());
                }
            }
        });
        (Self(tx.clone()), Ended(tx, Some(thread)))
    }

    /// The totals' one feed, an ask's [`Event`]: a request counted as it begins; as it ends, its bodies' bytes, and an
    /// error unless answered under 400.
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

    /// A hold on `account`: its id and what it holds, 0 when the balance is spent; none when the count cannot say.
    pub(super) async fn reserve(&self, account: Account) -> Option<(i64, u64)> {
        let (reply, read) = oneshot::channel();
        self.0.send(Ask::Reserve(account, reply)).ok()?;
        read.await.ok().flatten()
    }

    /// What each account of `lend` has used, by account; none when the count cannot say.
    pub(super) async fn used(&self, lend: String) -> Option<BTreeMap<String, u64>> {
        let (reply, read) = oneshot::channel();
        self.0.send(Ask::Used(lend, reply)).ok()?;
        read.await.ok().flatten()
    }

    pub(super) fn close(&self, hold: i64, used: u64) {
        let _ = self.0.send(Ask::Close(hold, used));
    }

    pub(super) async fn read(&self) -> Result<Snapshot, String> {
        let (reply, read) = oneshot::channel();
        self.0.send(Ask::Read(reply)).map_err(|e| e.to_string())?;
        read.await.map_err(|e| e.to_string())?
    }
}

/// One balance, its limit, and the least and most one hold asks: the account names a lend, person, measure and period.
pub(crate) type Account = (String, u64, std::ops::RangeInclusive<u64>);

/// A hold within its limit, durable before any use: every hold counts, one open at its maximum (house-lab f6d22d8
/// clean/src/meter.rs `used`).
fn reserve(db: &mut Connection, (account, limit, want): &Account) -> rusqlite::Result<(i64, u64)> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let sum = "SELECT coalesce(sum(coalesce(actual, maximum)), 0) FROM holds WHERE account=?1";
    let left = limit.saturating_sub(tx.query_row(sum, [account], |r| r.get(0))?);
    let held = Some(left.min(*want.end()))
        .filter(|h| h >= want.start())
        .unwrap_or(0);
    let insert = "INSERT INTO holds (account, maximum) SELECT ?1, ?2 WHERE ?2 > 0";
    tx.execute(insert, params![account, held])?;
    let hold = tx.last_insert_rowid();
    tx.commit()?;
    Ok((hold, held))
}

/// Each account of `lend` with what its holds sum to, as [`reserve`] counts them: one open at its maximum.
fn used(db: &Connection, lend: &str) -> rusqlite::Result<BTreeMap<String, u64>> {
    let sum = "SELECT account, sum(coalesce(actual, maximum)) FROM holds WHERE account>=?1||'/' AND account<?1||'0' GROUP BY account";
    let mut sums = db.prepare(sum)?;
    let sums = sums.query_map([lend], |r| Ok((r.get(0)?, r.get(1)?)))?;
    sums.collect()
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

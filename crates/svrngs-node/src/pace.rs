// SPDX-License-Identifier: AGPL-3.0-or-later
//! A holder's sends, paced and admitted by its uplink's queue as delay, never bytes (svrn-docs broadcast spike, v4).

use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

use crate::iroh::BLOBS_RECEIVE_WINDOW;
use crate::node::ANSWER_WITHIN;

/// The most queue a holder keeps at its uplink: v4 pinged p95 99.9 and 127.0 ms against a 140 ms bar, 512 KiB windows.
pub(super) const QUEUE_WITHIN: Duration = Duration::from_millis(60);

/// How often the pace is learned and waiting writes let out, while any get is served.
pub(super) const TICK: Duration = Duration::from_millis(10);

/// The most gets served at once: v4 ran with 2, so a get waits behind one other's write, never past its asker's bound.
pub(super) const SERVING_MOST: usize = 2;

/// The pace before anything is learned, bytes a second: 1 Mbit/s, as a 4.1 Mbit/s start queued 448 ms on 3 (v4 smoke).
const PACE_START: f64 = 125_000.0;

/// The most the pace rises in a second, at no queue: 70% ran 0.3 s past a 3 Mbit/s uplink to 250-320 ms (v4 smoke).
const RISE: f64 = 0.3;

/// The share of its ceiling the pace rises to at [`RISE`], then at a tenth: at RISE it queued 107-196 ms (silent-rests run).
const NEAR: f64 = 0.9;

/// One write as iroh-blobs throttles it, "usually 16 KiB" (provider/events.rs `Throttle`).
const WRITE: f64 = 16_384.0;

/// A write waits at most this long whatever the queue, so every get moves and its asker never takes it as asleep.
const MOVES_EVERY: Duration = Duration::from_millis(200);

/// A peer, by its key: its least RTT outlives a connection, so a redial under load keeps the baseline it learned quiet.
pub(super) type Peer = [u8; 32];

/// How a get is answered: let in now, queued by the part it asks, or turned away (`RateLimited`).
pub(super) enum Admit<G> {
    Now(G),
    Queued,
    Away,
}

/// A holder's sends: the pace it learned, the writes waiting on it, each peer's RTTs and each connection's gets.
pub(super) struct Sends<A, G> {
    /// Bytes a second, kept through idle spells: a new ask starts at what the uplink took last.
    rate: f64,
    /// The rate the queue last went past the bound at, raised as a slow rise passes it; whether it is past now.
    ceiling: Option<f64>,
    over: bool,
    tokens: f64,
    /// Each peer's least RTT ever, and each connection's peer and RTT now.
    least: BTreeMap<Peer, Duration>,
    rtts: BTreeMap<u64, (Peer, Duration)>,
    /// Gets served on each connection, and those queued, earliest part first, then by arrival.
    serving: BTreeMap<u64, usize>,
    queued: BTreeMap<(u64, u64), (u64, G)>,
    arrived: u64,
    /// Writes waiting on the pace, in the order they asked.
    waiting: VecDeque<(f64, A)>,
    /// What was let out in the last second, by when, so the pace rises only while it is what holds writes back.
    let_out: VecDeque<(Instant, f64)>,
    last_tick: Instant,
    last_grant: Instant,
}

impl<A, G> Sends<A, G> {
    pub(super) fn new(now: Instant) -> Self {
        Sends {
            rate: PACE_START,
            ceiling: None,
            over: false,
            tokens: WRITE,
            least: BTreeMap::new(),
            rtts: BTreeMap::new(),
            serving: BTreeMap::new(),
            queued: BTreeMap::new(),
            arrived: 0,
            waiting: VecDeque::new(),
            let_out: VecDeque::new(),
            last_tick: now,
            last_grant: now,
        }
    }

    /// Whether a get is served or a write waits: only then does the pace tick.
    pub(super) fn busy(&self) -> bool {
        !self.serving.is_empty() || !self.queued.is_empty() || !self.waiting.is_empty()
    }

    /// Each connection's peer and RTT now, on its selected path.
    pub(super) fn measured(&mut self, rtts: impl IntoIterator<Item = (u64, Peer, Duration)>) {
        self.rtts = rtts
            .into_iter()
            .map(|(conn, peer, rtt)| (conn, (peer, rtt)))
            .collect();
        for (peer, rtt) in self.rtts.values() {
            let least = self.least.entry(*peer).or_insert(*rtt);
            *least = (*least).min(*rtt);
        }
    }

    /// The queue at this holder's uplink: each served connection's RTT over its peer's least, the larger; `None`
    /// unmeasured.
    pub(super) fn delay(&self) -> Option<Duration> {
        let served = self.serving.keys().filter_map(|conn| self.rtts.get(conn));
        // Served alone: an idle peer's RTT is stale (slice1-fixes run). The larger: one first met under load reads ~0.
        served
            .map(|(peer, rtt)| rtt.saturating_sub(self.least[peer]))
            .max()
    }

    /// A get on `conn` asking `part` first, `go` handed back to serve it: now, once its turn comes, or never.
    pub(super) fn admit(&mut self, conn: u64, part: u64, go: G) -> Admit<G> {
        if self.queued.is_empty() && self.room() {
            *self.serving.entry(conn).or_default() += 1;
            return Admit::Now(go);
        }
        if self.queued.len() >= self.answered_within() {
            return Admit::Away;
        }
        self.arrived += 1;
        self.queued.insert((part, self.arrived), (conn, go));
        Admit::Queued
    }

    /// Whether one more get is let in: when none is, or while fewer than [`SERVING_MOST`] are and the queue at the
    /// uplink is within [`QUEUE_WITHIN`].
    fn room(&self) -> bool {
        let serving: usize = self.serving.values().sum();
        serving == 0 || (serving < SERVING_MOST && self.delay().is_none_or(|d| d <= QUEUE_WITHIN))
    }

    /// How many gets may wait: each waits out a part per get ahead of it at the pace, within its asker's
    /// [`ANSWER_WITHIN`].
    fn answered_within(&self) -> usize {
        let parts = self.rate * ANSWER_WITHIN.as_secs_f64() / f64::from(BLOBS_RECEIVE_WINDOW);
        (parts as usize).saturating_sub(self.serving.values().sum())
    }

    /// The queued gets let in now, earliest part first, as gets end and the queue at the uplink allows.
    pub(super) fn next(&mut self) -> Vec<G> {
        let mut gone = Vec::new();
        while self.room() {
            let Some((_, (conn, go))) = self.queued.pop_first() else {
                break;
            };
            *self.serving.entry(conn).or_default() += 1;
            gone.push(go);
        }
        gone
    }

    /// A get on `conn` ended, however it ended.
    pub(super) fn ended(&mut self, conn: u64) {
        if let Some(n) = self.serving.get_mut(&conn) {
            *n -= 1;
            self.serving.retain(|_, n| *n > 0);
        }
    }

    /// `conn` closed: none of its gets is served or waits.
    pub(super) fn closed(&mut self, conn: u64) {
        self.serving.remove(&conn);
        self.queued.retain(|_, (c, _)| *c != conn);
    }

    /// A write of `size`, handed back if it goes now; one on a connection the provider holds none of is not paced.
    pub(super) fn write(&mut self, paced: bool, size: u64, asker: A, now: Instant) -> Option<A> {
        if !paced || (self.waiting.is_empty() && self.grant(size as f64, now)) {
            return Some(asker);
        }
        self.waiting.push_back((size as f64, asker));
        None
    }

    /// The pace learned from the queue since the last tick, and the waiting writes it lets out now.
    pub(super) fn tick(&mut self, now: Instant) -> Vec<A> {
        // An idle spell is no credit: at most ten ticks' worth.
        let dt = now
            .saturating_duration_since(self.last_tick)
            .min(TICK * 10)
            .as_secs_f64();
        self.last_tick = now;
        let second_ago = now.checked_sub(Duration::from_secs(1)).unwrap_or(now);
        self.let_out.retain(|(at, _)| *at > second_ago);
        let sent: f64 = self.let_out.iter().map(|(_, b)| b).sum();
        if let Some(d) = self.delay() {
            // How far from the bound: -1 (twice it or more) to 1 (no queue). Down up to 100% a second, up to RISE.
            let target = QUEUE_WITHIN.as_secs_f64();
            let off = ((target - d.as_secs_f64()) / target).clamp(-1.0, 1.0);
            if off < 0.0 && !self.over {
                self.ceiling = Some(self.rate);
            }
            self.over = off < 0.0;
            if off < 0.0 {
                self.rate *= 1.0 + off * dt;
            } else if !self.waiting.is_empty() && sent >= 0.6 * self.rate {
                // Up only while the pace holds writes back, most of it let out lately: it can't run ahead of few asks.
                let near = self.ceiling.is_some_and(|c| self.rate >= NEAR * c);
                self.rate *= 1.0 + RISE * off * dt / if near { 10.0 } else { 1.0 };
                self.ceiling = self.ceiling.map(|c| c.max(self.rate));
            }
        }
        self.rate = self.rate.max(WRITE * 4.0);
        let depth = (self.rate * QUEUE_WITHIN.as_secs_f64()).max(WRITE);
        self.tokens = (self.tokens + self.rate * dt).min(depth);
        let mut out = Vec::new();
        while let Some((size, _)) = self.waiting.front() {
            if !self.grant(*size, now) {
                break;
            }
            out.extend(self.waiting.pop_front().map(|(_, a)| a));
        }
        out
    }

    /// May a write of `size` go: within the bucket, a burst of at most rate × [`QUEUE_WITHIN`], or one each
    /// [`MOVES_EVERY`].
    fn grant(&mut self, size: f64, now: Instant) -> bool {
        let go = self.tokens > 0.0 || now.saturating_duration_since(self.last_grant) > MOVES_EVERY;
        if go {
            self.tokens -= size;
            self.last_grant = now;
            self.let_out.push_back((now, size));
        }
        go
    }

    /// What the pace says of itself: its rate in bytes a second, the queue, gets served and queued, writes waiting.
    pub(super) fn said(&self) -> (u64, Option<Duration>, [usize; 3]) {
        let served = self.serving.values().sum();
        let counts = [served, self.queued.len(), self.waiting.len()];
        (self.rate as u64, self.delay(), counts)
    }
}

#[cfg(test)]
#[path = "pace_tests.rs"]
mod tests;

// SPDX-License-Identifier: AGPL-3.0-or-later
//! Which holder a fetch asks for which part: several at once, each the least busy that holds it (APP_FILES §13.4 d).

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use iroh_blobs::api::proto::Bitfield;
use iroh_blobs::protocol::{ChunkRanges, ChunkRangesExt};

use crate::iroh::BLOBS_RECEIVE_WINDOW;

/// A part in chunks of 1 KiB: one receive window, so one get of a part is what one window carries.
const PART: u64 = BLOBS_RECEIVE_WINDOW as u64 / 1024;

/// Most gets a fetch has out at once, and to one holder: the spike's v2-v4 ran these.
const AT_ONCE: usize = 6;
const PER_HOLDER: usize = 2;

/// How long a holder that turned a get away rests before it is asked again, as the spike's readers did.
const REST: Duration = Duration::from_millis(300);

/// How a get of a part ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Got {
    Part,
    /// Its holder's queue was past its bound: asked again once it rests.
    TurnedAway,
    /// Refused, failed or silent: its holder is left out for the rest of the fetch.
    Nothing,
}

/// One holder as a fetch sees it.
#[derive(Default)]
struct Holder {
    /// What it said it holds, verified on its side; `None` before it says or when it can't, as an old one can't.
    have: Option<Bitfield>,
    out: usize,
    rests_until: Option<Instant>,
    gone: bool,
}

/// A fetch's holders, by their place in the order asked, and the parts asked of them.
pub(super) struct Swarm {
    holders: Vec<Holder>,
    out: BTreeSet<u64>,
}

impl Swarm {
    pub(super) fn new(holders: usize) -> Self {
        let holders = std::iter::repeat_with(Holder::default)
            .take(holders)
            .collect();
        let out = BTreeSet::new();
        Swarm { holders, out }
    }

    /// Holder `h` said it holds `bits` more.
    pub(super) fn told(&mut self, h: usize, bits: &Bitfield) {
        self.holders[h]
            .have
            .get_or_insert_with(Bitfield::empty)
            .update(bits);
    }

    /// The gets to ask now, `(part, holder, ranges)`. Until the size is proved here, one: part 0 and the last chunk,
    /// which proves it.
    pub(super) fn asks(
        &mut self,
        local: &Bitfield,
        now: Instant,
    ) -> Vec<(u64, usize, ChunkRanges)> {
        let parts = match local.validated_size() {
            None if self.out.is_empty() => 0..1,
            None => 0..0,
            Some(size) => 0..size.div_ceil(1024).div_ceil(PART),
        };
        let mut asks = Vec::new();
        for part in parts {
            if self.out.len() >= AT_ONCE {
                break;
            } else if self.out.contains(&part) {
                continue;
            }
            let mut want = ChunkRanges::chunks(part * PART..(part + 1) * PART);
            if local.validated_size().is_none() {
                want |= ChunkRanges::last_chunk();
            }
            let want = &want - &local.ranges;
            let Some(h) = (!want.is_empty())
                .then(|| self.holder_for(&want, part, now))
                .flatten()
            else {
                continue;
            };
            self.out.insert(part);
            self.holders[h].out += 1;
            asks.push((part, h, want));
        }
        asks
    }

    /// Who is asked for `want`: one that said it holds it, then the least busy, then turn about by part, so a
    /// folder's writer isn't asked for all.
    fn holder_for(&self, want: &ChunkRanges, part: u64, now: Instant) -> Option<usize> {
        let n = self.holders.len();
        let askable = |(_, h): &(usize, &Holder)| {
            !h.gone
                && h.out < PER_HOLDER
                && h.rests_until.is_none_or(|t| t <= now)
                && h.have.as_ref().is_none_or(|b| b.ranges.is_superset(want))
        };
        let holders = self.holders.iter().enumerate().filter(askable);
        let turn = |at: usize| (at + n - (part as usize % n.max(1))) % n.max(1);
        holders
            .min_by_key(|(at, h)| (h.have.is_none(), h.out, turn(*at)))
            .map(|(at, _)| at)
    }

    /// The get of `part` from `h` ended as `got`.
    pub(super) fn done(&mut self, part: u64, h: usize, got: Got, now: Instant) {
        self.out.remove(&part);
        let holder = &mut self.holders[h];
        holder.out -= 1;
        match got {
            Got::Part => {}
            Got::TurnedAway => holder.rests_until = Some(now + REST),
            Got::Nothing => holder.gone = true,
        }
    }

    /// When the next holder that rests may be asked again; `None` when none rests.
    pub(super) fn rested(&self, now: Instant) -> Option<Instant> {
        let rests = self
            .holders
            .iter()
            .filter(|h| !h.gone)
            .filter_map(|h| h.rests_until);
        rests.filter(|t| *t > now).min()
    }

    /// Whether every holder is out of this fetch.
    pub(super) fn ended(&self) -> bool {
        self.holders.iter().all(|h| h.gone)
    }
}

#[cfg(test)]
#[path = "swarm_tests.rs"]
mod tests;

// SPDX-License-Identifier: AGPL-3.0-or-later
//! Which holder a fetch asks for which part: several at once, each the least busy that holds it (APP_FILES §13.4 d).

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use iroh_blobs::api::proto::Bitfield;
use iroh_blobs::protocol::{ChunkRanges, ChunkRangesExt};

use crate::iroh::BLOBS_RECEIVE_WINDOW;
use crate::node::ANSWER_WITHIN;

/// A part in chunks of 1 KiB: one receive window, so one get of a part is what one window carries.
const PART: u64 = BLOBS_RECEIVE_WINDOW as u64 / 1024;

/// Most gets a fetch has out at once, and to one holder: the spike's v2-v4 ran these.
const AT_ONCE: usize = 6;
const PER_HOLDER: usize = 2;

/// How long a holder that turned a get away rests before it is asked again, as the spike's readers did.
pub(super) const REST: Duration = Duration::from_millis(300);

/// How long a seeder may hold nothing new and still be waited on: the spike's 30 s window. Not measured in svrngs.
const SEEDER_QUIET: Duration = Duration::from_secs(30);

/// How a get of a part ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Got {
    Part,
    /// Its holder's queue was past its bound: asked again once it rests.
    TurnedAway,
    /// Reset at a gap in what its holder holds: one that told rests, and leaves after [`SEEDER_QUIET`] of only gaps; one
    /// unread leaves.
    Gap,
    /// No byte within [`ANSWER_WITHIN`]: one that tells what it holds is awake, its get queued past it, so it rests; else out.
    Silent,
    /// Refused or failed: its holder is left out for the rest of the fetch.
    Nothing,
}

/// What a holder said it holds.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Have {
    /// Its observe not answered yet: never asked, as it holds nothing it would tell of, and a get of it fails at the gap.
    Waiting,
    /// Its verified bitfield, grown each time it says more.
    Told(Bitfield),
    /// Its observe refused or failed, as an older version's is: asked as the record names it, after those that told.
    Unread,
}

/// One holder as a fetch sees it.
struct Holder {
    have: Have,
    /// When it last said it holds more: a seeder quiet past [`SEEDER_QUIET`] is not waited on.
    grew: Instant,
    out: usize,
    rests_until: Option<Instant>,
    /// When it first gave a gap, since it last gave a part.
    gaps: Option<Instant>,
    gone: bool,
}

/// A fetch's holders, by their place in the order asked; the parts asked, of whom; and each part's first seeder.
pub(super) struct Swarm {
    holders: Vec<Holder>,
    out: BTreeMap<u64, usize>,
    /// The fetch's computers in key order, this one `None`.
    keys: Vec<(String, Option<usize>)>,
    /// Those of [`Self::keys`] not whole when the size was proved: part k's seeder is `k % len`, fixed from then.
    ring: Vec<Option<usize>>,
}

impl Swarm {
    /// A fetch of `holders`' keys, in the order asked, by this computer, `me`.
    pub(super) fn new(holders: &[&str], me: &str, now: Instant) -> Self {
        let mut keys: Vec<(String, Option<usize>)> = (holders.iter().enumerate())
            .map(|(h, k)| (k.to_string(), Some(h)))
            .collect();
        keys.push((me.to_string(), None));
        keys.sort();
        let holder = || Holder {
            have: Have::Waiting,
            grew: now,
            out: 0,
            rests_until: None,
            gaps: None,
            gone: false,
        };
        let holders = std::iter::repeat_with(holder).take(holders.len()).collect();
        Swarm {
            holders,
            out: BTreeMap::new(),
            keys,
            ring: Vec::new(),
        }
    }

    /// Holder `h` said it holds `bits` more, or, `None`, that it can't say.
    pub(super) fn told(&mut self, h: usize, bits: Option<&Bitfield>, now: Instant) {
        let holder = &mut self.holders[h];
        let grew = match (bits, &mut holder.have) {
            (None, have) => {
                *have = Have::Unread;
                false
            }
            (Some(bits), Have::Told(have)) => have.update(bits).changed(),
            // A holder that tells what it holds is back in the fetch, though an unread ask of it failed.
            (Some(bits), have) => {
                *have = Have::Told(bits.clone());
                holder.gone = false;
                true
            }
        };
        if grew {
            holder.grew = now;
        }
    }

    /// The gets to ask now, `(part, holder, ranges)`. Until the size is proved here, one: part 0 and the last chunk,
    /// which proves it.
    pub(super) fn asks(
        &mut self,
        local: &Bitfield,
        now: Instant,
    ) -> Vec<(u64, usize, ChunkRanges)> {
        let sized = local.validated_size();
        let parts = match sized {
            None if self.out.is_empty() => 0..1,
            None => 0..0,
            Some(size) => 0..size.div_ceil(1024).div_ceil(PART),
        };
        if sized.is_some() && self.ring.is_empty() {
            let ring = self
                .keys
                .iter()
                .map(|(_, h)| *h)
                .filter(|h| h.is_none_or(|h| !self.whole(h)));
            self.ring = ring.collect();
        }
        let mut asks = Vec::new();
        for part in parts {
            if self.out.len() >= AT_ONCE {
                break;
            } else if self.out.contains_key(&part) {
                continue;
            }
            let mut want = ChunkRanges::chunks(part * PART..(part + 1) * PART);
            if sized.is_none() {
                want |= ChunkRanges::last_chunk();
            }
            let want = &want - &local.ranges;
            let Some(h) = (!want.is_empty())
                .then(|| self.holder_for(&want, part, sized.is_some(), now))
                .flatten()
            else {
                continue;
            };
            self.out.insert(part, h);
            self.holders[h].out += 1;
            asks.push((part, h, want));
        }
        asks
    }

    /// Who is asked for `want`: who told, the least busy, turn about by part; a whole holder only for this computer's
    /// parts (spike v3).
    fn holder_for(
        &self,
        want: &ChunkRanges,
        part: u64,
        sized: bool,
        now: Instant,
    ) -> Option<usize> {
        let n = self.holders.len();
        let seeder = self.seeder(part);
        // One of its own parts pulled from a whole holder at a time, as the spike's seeders pulled.
        let mine = self
            .out
            .iter()
            .filter(|(p, h)| self.seeder(**p) == Some(None) && self.whole(**h));
        let pulling = mine.count();
        let askable = |(at, h): &(usize, &Holder)| {
            let waits_on_seeder = match seeder {
                None => false,
                Some(None) => pulling > 0,
                Some(Some(c)) => c != *at && self.carrying(c, now),
            };
            let held = match &h.have {
                // A store tells nothing of a blob it holds none of (slice1-fixes run: m9 asked such peers, all reset).
                Have::Waiting => false,
                Have::Told(b) => b.ranges.is_superset(want),
                Have::Unread => true,
            };
            !h.gone
                && h.out < PER_HOLDER
                && h.rests_until.is_none_or(|t| t <= now)
                && held
                && !(sized && self.whole(*at) && waits_on_seeder)
        };
        let holders = self.holders.iter().enumerate().filter(askable);
        let turn = |at: usize| (at + n - (part as usize % n.max(1))) % n.max(1);
        holders
            .min_by_key(|(at, h)| (h.have == Have::Unread, h.out, turn(*at)))
            .map(|(at, _)| at)
    }

    /// Part `part`'s seeder, `Some(None)` this computer; `None` with no other computer fetching, as when a blob's
    /// holders all hold it whole.
    fn seeder(&self, part: u64) -> Option<Option<usize>> {
        (self.ring.len() > 1).then(|| self.ring[part as usize % self.ring.len()])
    }

    /// Whether holder `h` said it holds the whole blob: a folder's writer, or a computer that holds it already.
    fn whole(&self, h: usize) -> bool {
        matches!(&self.holders[h].have, Have::Told(b) if b.is_complete())
    }

    /// Whether holder `c` is still taken to carry its parts: in the fetch, saying what it holds, and growing lately.
    fn carrying(&self, c: usize, now: Instant) -> bool {
        let h = &self.holders[c];
        !h.gone && h.have != Have::Unread && now < h.grew + SEEDER_QUIET
    }

    /// The get of `part` from `h` ended as `got`.
    pub(super) fn done(&mut self, part: u64, h: usize, got: Got, now: Instant) {
        self.out.remove(&part);
        let holder = &mut self.holders[h];
        holder.out -= 1;
        match got {
            Got::Part => holder.gaps = None,
            // A writer queued past the bound once left 8 of 9 fetches for good (spike-cubic, svrn-docs slice1 README).
            Got::Silent if matches!(holder.have, Have::Told(_)) => {
                holder.rests_until = Some(now + ANSWER_WITHIN);
            }
            Got::Gap if holder.have == Have::Unread => holder.gone = true,
            // One telling of bytes its store can't give would be asked for as long as the fetch runs.
            Got::Gap if now >= *holder.gaps.get_or_insert(now) + SEEDER_QUIET => holder.gone = true,
            Got::TurnedAway | Got::Gap => holder.rests_until = Some(now + REST),
            Got::Silent | Got::Nothing => holder.gone = true,
        }
    }

    /// When the fetch may ask something it can't now: a holder's rest ends, or a seeder is no longer waited on.
    pub(super) fn wakes(&self, now: Instant) -> Option<Instant> {
        let live = self.holders.iter().filter(|h| !h.gone);
        let rests = live.clone().filter_map(|h| h.rests_until);
        let quiet = (0..self.holders.len())
            .filter(|c| self.carrying(*c, now))
            .map(|c| self.holders[c].grew + SEEDER_QUIET);
        let waiting = live
            .filter(|h| h.have == Have::Waiting)
            .map(|h| h.grew + ANSWER_WITHIN);
        rests.chain(quiet).chain(waiting).filter(|t| *t > now).min()
    }

    /// Whether every holder is out of this fetch.
    pub(super) fn ended(&self) -> bool {
        self.holders.iter().all(|h| h.gone)
    }
}

#[cfg(test)]
#[path = "swarm_tests.rs"]
mod tests;

// SPDX-License-Identifier: AGPL-3.0-or-later
//! Who the door lets in to a lend and each person's share of its upload: pure and synchronous, time an argument (DESIGN
//! §3; upstream `fair_share_cap`).

use std::collections::BTreeMap;
use std::num::{NonZeroU16, NonZeroU32};
use std::time::{Duration, Instant};

use crate::lend::{Key, Lend, LendName};
use crate::network::Whereabouts;
use svrngs_core::pass::Label;

/// How long a person whose last request ended still counts on a lend: a player fetches the next part of a stream every
/// few seconds.
pub const WINDOW: Duration = Duration::from_secs(30);

/// The door's answer to a person asking for a lend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Let in and counted: `people` counted with them, each told `share` bits a second of the declared upload, `None`
    /// when the lend declares none.
    In {
        people: NonZeroU32,
        share: Option<u64>,
    },
    /// Let in uncounted: guessed in the lender's home.
    Home,
    /// Refused: the lend's `limit` is reached by `using` people, none of
    /// them this one.
    Full { using: u32, limit: NonZeroU16 },
    /// Refused: the app asking has read this lend as this person past
    /// [`READS_A_MINUTE`] ([`Reads::read`]); it may again after this long.
    TooFast(Duration),
}

/// One person's use of one lend.
#[derive(Debug, Clone, Copy)]
struct Viewer {
    in_flight: usize,
    /// When their last request began or ended.
    last: Instant,
}

impl Viewer {
    fn counted(&self, now: Instant, window: Duration) -> bool {
        self.in_flight > 0 || now.saturating_duration_since(self.last) < window
    }
}

/// What one count is of: a lend's people, or, by the revision its entry
/// was stamped at ([`Key::since`]), the computers one key it lists lets in.
pub type Of = (LendName, Option<u64>);

/// What [`Counts::used`] says of one count: how many it counts, the
/// answers they have open, and the seconds since the last began or ended.
pub type Used = (u32, usize, Option<u64>);

/// Who is using each lend, by person, and under each key it lists, by
/// computer: the door's own state, never in the record.
#[derive(Debug, Default)]
pub struct Counts(BTreeMap<Of, BTreeMap<String, Viewer>>);

impl Counts {
    /// `actor` at `whereabouts` asks for `lend` at `now`: let in, counted until [`Self::end`] and, for a person,
    /// [`WINDOW`]; refused, nothing changes.
    pub fn ask(
        &mut self,
        (lend, by): (&Lend, Option<&Key>),
        actor: &str,
        whereabouts: Whereabouts,
        now: Instant,
    ) -> Verdict {
        if whereabouts == Whereabouts::Home {
            return Verdict::Home;
        }
        let window = by.map_or(WINDOW, |_| Duration::ZERO);
        let viewers = (self.0.entry((lend.name.clone(), by.map(Key::since)))).or_default();
        // A key's computers are kept past their answers, for its lender's
        // line ([`Self::used`]), and counted only while one is open.
        viewers.retain(|_, v| by.is_some() || v.counted(now, window));
        let counted = |v: &Viewer| v.counted(now, window);
        let using = viewers.values().filter(|v| counted(v)).count();
        let known = viewers.get(actor).is_some_and(counted);
        let limit = by.map_or(lend.terms.limit, |k| k.at_once);
        if let Some(limit) = eudoxia_community::lend::full(known, using, limit) {
            return Verdict::Full {
                using: u32::try_from(using).unwrap_or(u32::MAX),
                limit,
            };
        }
        let viewer = viewers.entry(actor.to_string()).or_insert(Viewer {
            in_flight: 0,
            last: now,
        });
        viewer.in_flight += 1;
        viewer.last = now;
        let people = viewers.values().filter(|v| counted(v)).count();
        let people = NonZeroU32::new(u32::try_from(people).unwrap_or(u32::MAX))
            .expect("this person is counted");
        // The upload divided evenly, as `fair_share_cap` divides a budget, floored with no minimum: an upload too small
        // to divide is the lender's to raise.
        Verdict::In {
            people,
            share: lend.terms.upload.map(|u| u.bps() / u64::from(people.get())),
        }
    }

    /// A request `actor` began on `lend` ended at `now`, its answer whole
    /// or abandoned. One that was never let in is no one's.
    pub fn end(&mut self, lend: &Of, actor: &str, now: Instant) {
        if let Some(v) = self.0.get_mut(lend).and_then(|p| p.get_mut(actor)) {
            v.in_flight = v.in_flight.saturating_sub(1);
            v.last = now;
        }
    }

    /// Who one count counts at `now`, their open answers, and seconds since the last began or ended
    /// (LENDING_CLUB_BORROW.md); counts, never names.
    pub fn used(&self, of: &Of, now: Instant) -> Used {
        let kept = |v: &&Viewer| of.1.is_some() || v.counted(now, WINDOW);
        let viewers = self.0.get(of).map(BTreeMap::values);
        let viewers: Vec<_> = viewers.into_iter().flatten().filter(kept).collect();
        let open = viewers.iter().map(|v| v.in_flight).sum();
        let ago = |v: &&Viewer| now.saturating_duration_since(v.last).as_secs();
        let n = u32::try_from(viewers.len()).unwrap_or(u32::MAX);
        (n, open, viewers.iter().map(ago).min())
    }

    /// Each person or computer one count counts at `now`, by key: for the door alone, to count each group's own.
    pub fn who(&self, of: &Of, now: Instant) -> Vec<String> {
        let kept = |(_, v): &(&String, &Viewer)| of.1.is_some() || v.counted(now, WINDOW);
        let viewers = self.0.get(of).into_iter().flatten().filter(kept);
        viewers.map(|(k, _)| k.clone()).collect()
    }
}

/// Reads an app may make of one lend as one person at once and per minute; set well clear of any page, to stop read
/// loops (EXTENSION_POINT §7, G2).
pub const READS_A_MINUTE: u32 = 600;

/// Each reader's next due read, a GCRA refill at its rate a minute; in memory alone, so a restart grants a fresh burst.
#[derive(Debug)]
pub struct Reads<K = (LendName, String, Label)>(BTreeMap<K, Instant>, u32);

impl<K: Ord> Default for Reads<K> {
    fn default() -> Self {
        Self::a_minute(READS_A_MINUTE)
    }
}

impl<K: Ord> Reads<K> {
    /// Reads held to `rate` a minute, each reader's burst as many.
    pub fn a_minute(rate: u32) -> Self {
        Self(BTreeMap::new(), rate)
    }

    /// The reader `at` reads at `now`: none when it may, and it is counted; else how long before it may.
    pub fn read(&mut self, at: K, now: Instant) -> Option<Duration> {
        let each = Duration::from_secs(60) / self.1;
        // A due time past is a full burst, the same as none kept.
        self.0.retain(|_, due| *due > now);
        let due = self.0.get(&at).map_or(now, |d| (*d).max(now)) + each;
        let wait = due.saturating_duration_since(now + each * self.1);
        if !wait.is_zero() {
            return Some(wait);
        }
        self.0.insert(at, due);
        None
    }
}

#[cfg(test)]
mod tests;

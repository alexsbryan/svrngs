// SPDX-License-Identifier: AGPL-3.0-or-later
//! Who the door lets in to a lend and each person's share of its upload: pure and synchronous, time an argument (DESIGN
//! §3; upstream `fair_share_cap`).

use std::collections::{BTreeMap, BTreeSet};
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
    /// Refused: `whose` limit is reached by `using` people, none of them this one.
    Full {
        using: u32,
        limit: NonZeroU16,
        whose: Bound,
    },
    /// Refused: the app asking has read this lend as this person past
    /// [`READS_A_MINUTE`] ([`Reads::read`]); it may again after this long.
    TooFast(Duration),
}

/// Whose number a [`Verdict::Full`] reached: the lender's for everyone, or one house's for those it let in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bound {
    Lender,
    House,
}

/// The group whose house let a use in, and how many it lets use the lend at once through it.
pub type House = (String, Option<NonZeroU16>);

/// One use's place on one lend.
#[derive(Debug, Clone, Copy)]
struct Viewer {
    in_flight: usize,
    /// When their last request began or ended.
    last: Instant,
}

/// Whose a place is, whether at the lender's home, and the group whose house let it in: each held apart until it ends.
pub type At = (String, bool, Option<String>);

/// How many people hold the `live` places `f` picks, each person once.
fn people(live: &[&At], f: impl Fn(&At) -> bool) -> usize {
    BTreeSet::from_iter(live.iter().filter(|a| f(a)).map(|a| &a.0)).len()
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
pub struct Counts(BTreeMap<Of, BTreeMap<At, Viewer>>);

impl Counts {
    /// `actor` at `whereabouts` asks for `lend` at `now`, through `house` if any: let in, counted until
    /// [`Self::end`] and [`WINDOW`]; refused, unchanged.
    pub fn ask(
        &mut self,
        (lend, by, house): (&Lend, Option<&Key>, Option<&House>),
        actor: &str,
        whereabouts: Whereabouts,
        now: Instant,
    ) -> Verdict {
        // Home is uncounted by the lender's number and told no share, yet a house counts its own there too (§4).
        let home = whereabouts == Whereabouts::Home;
        if home && house.is_none() {
            return Verdict::Home;
        }
        let window = by.map_or(WINDOW, |_| Duration::ZERO);
        let viewers = (self.0.entry((lend.name.clone(), by.map(Key::since)))).or_default();
        // A key's computers are kept past their answers, for its lender's
        // line ([`Self::used`]), and counted only while one is open.
        viewers.retain(|_, v| by.is_some() || v.counted(now, window));
        let counted = |v: &Viewer| v.counted(now, window);
        let live: Vec<_> = viewers
            .iter()
            .filter(|(_, v)| counted(v))
            .map(|(at, _)| at)
            .collect();
        let ours = house.map(|h| h.0.clone());
        let our = |a: &At| a.2.is_some() && a.2 == ours;
        let (using, in_house) = (people(&live, |a| !a.1), people(&live, our));
        // Each number asks after its own places: a place away is the lender's, one through this house its (§4).
        let known = live.iter().any(|a| a.0 == actor && !a.1);
        let held = live.iter().any(|a| a.0 == actor && our(a));
        let full = |(known, using, limit), whose| {
            eudoxia_community::lend::full(known, using, limit).map(|l| (using, l, whose))
        };
        let limit = by.map_or(lend.terms.limit, |k| k.at_once);
        let lender = full((known, using, limit), Bound::Lender).filter(|_| !home);
        let house_full = || full((held, in_house, house.and_then(|h| h.1)), Bound::House);
        let full = lender.or_else(house_full);
        tracing::debug!(target: "door", lend = %lend.name, home, known, held, using, in_house, house = ?house, full = ?full,
            "door: a use counted against its lender's number over people away and its house's over people that house let in");
        if let Some((using, limit, whose)) = full {
            let using = u32::try_from(using).unwrap_or(u32::MAX);
            return Verdict::Full {
                using,
                limit,
                whose,
            };
        }
        let viewer = viewers.entry((actor.into(), home, ours)).or_insert(Viewer {
            in_flight: 0,
            last: now,
        });
        (viewer.in_flight, viewer.last) = (viewer.in_flight + 1, now);
        if home {
            return Verdict::Home;
        }
        let people = using + usize::from(!known);
        let people = NonZeroU32::new(u32::try_from(people).unwrap_or(u32::MAX))
            .expect("this person is counted");
        // The upload divided evenly, as `fair_share_cap` divides a budget, floored with no minimum: an upload too small
        // to divide is the lender's to raise.
        Verdict::In {
            people,
            share: lend.terms.upload.map(|u| u.bps() / u64::from(people.get())),
        }
    }

    /// [`Self::ask`] through the first of `houses` with room, or only the one of `theirs` holding `actor`'s place: one
    /// step, one house.
    pub fn through(
        &mut self,
        (lend, houses, theirs): (&Lend, &[House], &[String]),
        actor: &str,
        whereabouts: Whereabouts,
        now: Instant,
    ) -> Result<(House, Verdict), Vec<(String, Verdict)>> {
        let of = (lend.name.clone(), None);
        let bound = self.bound(&of, actor, now).filter(|b| theirs.contains(b));
        tracing::debug!(target: "door", actor, lend = %lend.name, ?bound, "door: a place held through one house binds the use to it");
        let asked = houses
            .iter()
            .filter(|h| bound.as_ref().is_none_or(|b| *b == h.0));
        let mut full = Vec::new();
        for house in asked {
            match self.ask((lend, None, Some(house)), actor, whereabouts, now) {
                v @ Verdict::Full {
                    whose: Bound::House,
                    ..
                } => full.push((house.0.clone(), v)),
                v => return Ok((house.clone(), v)),
            }
        }
        Err(full)
    }

    /// The house `actor` holds a live place on `of` through, if any: one use, one house, so their next request stays there.
    fn bound(&self, of: &Of, actor: &str, now: Instant) -> Option<String> {
        let live = |(at, v): &(&At, &Viewer)| at.0 == actor && v.counted(now, WINDOW);
        let viewers = self.0.get(of).into_iter().flatten();
        viewers.filter(live).find_map(|(at, _)| at.2.clone())
    }

    /// A request began on `lend` in place `at` ended at `now`, its answer whole or abandoned. One never let in is no one's.
    pub fn end(&mut self, lend: &Of, at: &At, now: Instant) {
        if let Some(v) = self.0.get_mut(lend).and_then(|p| p.get_mut(at)) {
            v.in_flight = v.in_flight.saturating_sub(1);
            v.last = now;
        }
    }

    /// Who one count counts at `now`, their open answers, and seconds since the last began or ended
    /// (LENDING_CLUB_BORROW.md); counts, never names.
    pub fn used(&self, of: &Of, now: Instant) -> Used {
        let kept = |(at, v): &(&At, &Viewer)| of.1.is_some() || (!at.1 && v.counted(now, WINDOW));
        let viewers: Vec<_> = self.0.get(of).into_iter().flatten().filter(kept).collect();
        let open = viewers.iter().map(|(_, v)| v.in_flight).sum();
        let ago = |(_, v): &(&At, &Viewer)| now.saturating_duration_since(v.last).as_secs();
        let n = people(&Vec::from_iter(viewers.iter().map(|(at, _)| *at)), |_| true);
        let n = u32::try_from(n).unwrap_or(u32::MAX);
        (n, open, viewers.iter().map(ago).min())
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

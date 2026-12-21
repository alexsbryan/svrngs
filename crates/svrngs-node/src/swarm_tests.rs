// SPDX-License-Identifier: AGPL-3.0-or-later
//! Which holder a fetch asks for which part ([`super::Swarm`]), on a clock the test moves.

#![allow(clippy::disallowed_methods)]

use super::*;

/// A blob of ten parts and a bit, in bytes.
const SIZE: u64 = 10 * 512 * 1024 + 100;

/// [`SIZE`]'s last chunk, which proves its size.
fn last() -> ChunkRanges {
    ChunkRanges::chunk(SIZE.div_ceil(1024) - 1)
}

/// What a store holding `parts` of [`SIZE`], its last chunk among them, says.
fn holding(parts: std::ops::Range<u64>) -> Bitfield {
    Bitfield::new(
        ChunkRanges::chunks(parts.start * PART..parts.end * PART) | last(),
        SIZE,
    )
}

fn whole() -> Bitfield {
    Bitfield::complete(SIZE)
}

/// A fetch by `me` of `n` holders keyed `h0`, `h1`, ..., which sort before it.
fn swarm(n: usize, now: Instant) -> Swarm {
    let keys: Vec<String> = (0..n).map(|h| format!("h{h}")).collect();
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    Swarm::new(&keys, "me", now)
}

/// **Until the size is proved here, one get: the first part and the last chunk.** Planted: the last chunk not asked.
#[test]
fn the_first_get_is_the_first_part_and_the_last_chunk() {
    let mut s = swarm(2, Instant::now());
    (0..2).for_each(|h| s.told(h, None, Instant::now()));
    let asks = s.asks(&Bitfield::empty(), Instant::now());
    let first = ChunkRanges::chunks(0..PART) | ChunkRanges::last_chunk();
    assert_eq!(asks, [(0, 0, first)]);
    assert!(
        s.asks(&Bitfield::empty(), Instant::now()).is_empty(),
        "and no other until it ends"
    );
}

/// **A get is one part less what is held, never the whole remainder**, six at once, two to a holder. Planted:
/// every part's ranges asked as one.
#[test]
fn a_get_is_one_part_less_what_is_held() {
    let mut s = swarm(3, Instant::now());
    (0..3).for_each(|h| s.told(h, Some(&whole()), Instant::now()));
    let local = Bitfield::new(ChunkRanges::chunks(0..PART + 10) | last(), SIZE);
    let asks = s.asks(&local, Instant::now());
    assert_eq!(asks.len(), 6, "{asks:?}");
    assert_eq!(asks[0].0, 1, "part 0 is held");
    assert_eq!(
        asks[0].2,
        ChunkRanges::chunks(PART + 10..2 * PART),
        "part 1 less its held 10 KiB"
    );
    for h in 0..3 {
        assert_eq!(
            asks.iter().filter(|a| a.1 == h).count(),
            2,
            "two to each of three holders"
        );
    }
}

/// **A part goes to who said it holds it, before who said nothing**; who holds none is never asked. Planted: the
/// bitfield unread.
#[test]
fn a_part_goes_to_a_holder_whose_bitfield_covers_it() {
    let mut s = swarm(3, Instant::now());
    s.told(0, Some(&holding(0..2)), Instant::now());
    s.told(1, Some(&holding(2..11)), Instant::now());
    s.told(2, None, Instant::now());
    let local = holding(0..1);
    let asks = s.asks(&local, Instant::now());
    let by: Vec<(u64, usize)> = asks.iter().map(|a| (a.0, a.1)).collect();
    assert_eq!(
        &by[..3],
        [(1, 0), (2, 1), (3, 1)],
        "each from who holds it, Cy's unknown last"
    );
    assert!(
        by[3..].iter().all(|(_, h)| *h == 2),
        "the rest, nobody saying, of Cy: {by:?}"
    );
}

/// **A holder that turns a get away rests, then is asked again; one that gave nothing is out.** Planted: a turn-away
/// taken as nothing.
#[test]
fn a_holder_that_turned_a_get_away_rests_and_one_that_failed_is_out() {
    let t0 = Instant::now();
    let mut s = swarm(2, Instant::now());
    (0..2).for_each(|h| s.told(h, Some(&whole()), Instant::now()));
    let local = holding(0..1);
    let mut out = s.asks(&local, t0);
    assert_eq!(out.len(), 4, "two to each: {out:?}");
    let of = |out: &[(u64, usize, ChunkRanges)], h| out.iter().position(|a| a.1 == h).unwrap();
    let (a, b) = (out.remove(of(&out, 0)), out.remove(of(&out, 1)));
    s.done(a.0, 0, Got::TurnedAway, t0);
    s.done(b.0, 1, Got::Nothing, t0);
    assert_eq!(s.wakes(t0), Some(t0 + REST));
    assert!(
        s.asks(&local, t0).is_empty(),
        "the one rests, the other is out"
    );
    let again = s.asks(&local, t0 + REST);
    assert_eq!(
        again.iter().map(|a| a.1).collect::<Vec<_>>(),
        [0],
        "holder 0 again, never 1"
    );
    assert!(!s.ended());
    for (part, h, _) in out.into_iter().chain(again) {
        s.done(part, h, Got::Nothing, t0);
    }
    assert!(s.ended(), "every holder out");
}

/// **A holder whose observe hasn't answered is never asked**, however long. Planted: waiting asked after
/// [`ANSWER_WITHIN`], as the first fix had it.
#[test]
fn a_holder_whose_observe_is_waiting_is_never_asked() {
    let t0 = Instant::now();
    let mut s = swarm(2, t0);
    s.told(0, Some(&whole()), t0);
    let local = holding(0..1);
    for at in [t0, t0 + ANSWER_WITHIN, t0 + SEEDER_QUIET * 2] {
        let asks = s.asks(&local, at);
        assert!(asks.iter().all(|a| a.1 == 0), "only who told: {asks:?}");
    }
}

/// **A gap rests a holder that told what it holds, and drops one unread**, asked blind. Planted: a gap drops every
/// holder.
#[test]
fn a_gap_rests_a_holder_that_told_and_drops_one_unread() {
    let t0 = Instant::now();
    let mut s = swarm(2, t0);
    s.told(0, Some(&whole()), t0);
    s.told(1, None, t0);
    let asks = s.asks(&holding(0..1), t0);
    for h in 0..2 {
        let part = asks.iter().find(|a| a.1 == h).unwrap().0;
        s.done(part, h, Got::Gap, t0);
    }
    assert_eq!(s.wakes(t0), Some(t0 + REST), "the one that told rests");
    let again = by(s.asks(&holding(0..1), t0 + REST));
    assert!(
        again.iter().all(|a| a.1 == 0) && !again.is_empty(),
        "and is asked again, never the unread: {again:?}"
    );
}

/// **A holder that gives only gaps is let go**; a part given starts it over. Planted: it rests each time; a part not
/// counted.
#[test]
fn a_holder_that_gives_only_gaps_is_let_go() {
    let t0 = Instant::now();
    let mut s = swarm(1, t0);
    s.told(0, Some(&whole()), t0);
    let local = holding(0..1);
    let mut give = |got: Got, at: Instant| {
        for (part, h, _) in s.asks(&local, at) {
            s.done(part, h, got, at);
        }
        s.ended()
    };
    assert!(!give(Got::Gap, t0));
    assert!(!give(Got::Part, t0 + REST), "it gave a part");
    let again = t0 + SEEDER_QUIET;
    assert!(!give(Got::Gap, again), "so its gaps count from here");
    assert!(!give(Got::Gap, again + SEEDER_QUIET - REST));
    assert!(give(Got::Gap, again + SEEDER_QUIET), "let go");
}

/// **A holder dropped unread is back once it tells what it holds**, as a member refused until its first part is.
/// Planted: `told` leaves `gone` as it was.
#[test]
fn a_holder_dropped_unread_is_back_once_it_tells() {
    let t0 = Instant::now();
    let mut s = swarm(1, t0);
    s.told(0, None, t0);
    let part = s.asks(&holding(0..1), t0)[0].0;
    s.done(part, 0, Got::Gap, t0);
    assert!(s.asks(&holding(0..1), t0).is_empty(), "dropped at its gap");
    s.told(0, Some(&holding(0..11)), t0);
    let back = by(s.asks(&holding(0..1), t0));
    assert!(
        !back.is_empty() && back.iter().all(|a| a.1 == 0),
        "asked again: {back:?}"
    );
}

/// **A silent get rests a holder that tells what it holds, and drops one unread.** Planted: silence taken as nothing.
#[test]
fn a_silent_holder_that_tells_rests_and_one_unread_is_out() {
    let t0 = Instant::now();
    let mut s = swarm(2, t0);
    s.told(0, Some(&whole()), t0);
    s.told(1, None, t0);
    let local = holding(0..1);
    let out = s.asks(&local, t0);
    for (part, h, _) in out {
        s.done(part, h, Got::Silent, t0);
    }
    assert!(
        s.asks(&local, t0).is_empty(),
        "the one rests, the other is out"
    );
    assert_eq!(s.wakes(t0), Some(t0 + ANSWER_WITHIN));
    let again = s.asks(&local, t0 + ANSWER_WITHIN);
    assert!(
        !again.is_empty() && again.iter().all(|a| a.1 == 0),
        "holder 0 again, never 1: {again:?}"
    );
}

/// The writer whole, two empty peers and this computer, holding part 0: seeders h1, h2, this, in turn by part.
fn carried(t0: Instant) -> (Swarm, Bitfield) {
    let mut s = swarm(3, t0);
    s.told(0, Some(&whole()), t0);
    let none = Bitfield::new(ChunkRanges::empty(), SIZE);
    (1..3).for_each(|h| s.told(h, Some(&none), t0));
    (s, holding(0..1))
}

/// `asks` as `(part, holder)`.
fn by(asks: Vec<(u64, usize, ChunkRanges)>) -> Vec<(u64, usize)> {
    asks.into_iter().map(|a| (a.0, a.1)).collect()
}

/// **The writer is asked only for this computer's own parts, one at a time.** Planted: the seeder rule off.
#[test]
fn the_writer_is_asked_only_for_this_computer_s_own_parts() {
    let t0 = Instant::now();
    let (mut s, local) = carried(t0);
    assert_eq!(
        by(s.asks(&local, t0)),
        [(2, 0)],
        "part 2 is this computer's (2 % 3), of the writer"
    );
}

/// **A part its seeder holds is asked of the seeder**, not the writer. Planted: the seeder rule off.
#[test]
fn a_part_its_seeder_holds_is_asked_of_it() {
    let t0 = Instant::now();
    let (mut s, local) = carried(t0);
    s.told(2, Some(&holding(0..2)), t0);
    let asks = by(s.asks(&local, t0));
    assert_eq!(
        asks,
        [(1, 2), (2, 0)],
        "part 1 of h2, its seeder; part 2 of the writer"
    );
}

/// **A seeder quiet past [`SEEDER_QUIET`] is not waited on**: its parts go to the writer. Planted: quiet waited on.
#[test]
fn a_quiet_seeder_is_not_waited_on() {
    let t0 = Instant::now();
    let (mut s, local) = carried(t0);
    assert_eq!(
        s.wakes(t0),
        Some(t0 + SEEDER_QUIET),
        "the fetch wakes as the seeders stop counting"
    );
    let later = by(s.asks(&local, t0 + SEEDER_QUIET));
    assert_eq!(
        later,
        [(1, 0), (2, 0)],
        "h2's part 1 and this computer's part 2, both of the writer"
    );
}

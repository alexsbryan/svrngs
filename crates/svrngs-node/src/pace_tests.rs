// SPDX-License-Identifier: AGPL-3.0-or-later
//! A holder's pace and admission by its measured queue ([`super::Sends`]), on a clock the test moves.

#![allow(clippy::disallowed_methods)]

use super::*;

const MS: Duration = Duration::from_millis(1);
const PART: u64 = 512 * 1024;
const PEER: Peer = [1; 32];

/// A holder serving one get on connection 1, to [`PEER`], whose RTT is 40 ms at its least; its clock.
fn serving() -> (Sends<u64, u64>, Instant) {
    let t0 = Instant::now();
    let mut s = Sends::new(t0);
    s.measured([(1, PEER, 40 * MS)]);
    assert!(let_in(&mut s, 1), "serving none, a get is admitted");
    (s, t0)
}

/// Whether a get on `conn` is let in now.
fn let_in(s: &mut Sends<u64, u64>, conn: u64) -> bool {
    matches!(s.admit(conn, 0, conn), Admit::Now(_))
}

/// One part's writes on connection 1 at `now`: how many went at once.
fn part(s: &mut Sends<u64, u64>, now: Instant) -> usize {
    (0..PART / WRITE as u64)
        .filter_map(|i| s.write(true, WRITE as u64, i, now))
        .count()
}

/// Ticks for `secs` with the queue at `delay` and a part's writes waiting throughout: the rate learned, bytes a second.
fn learned(s: &mut Sends<u64, u64>, t0: Instant, delay: Duration, secs: u32) -> f64 {
    let mut now = t0;
    for _ in 0..secs * 100 {
        now += TICK;
        s.measured([(1, PEER, 40 * MS + delay)]);
        if s.waiting.is_empty() {
            part(s, now);
        }
        s.tick(now);
    }
    s.rate
}

/// **A get's first bytes are paced too**: the 512 KiB that went without a turn is gone. Planted: every write let through.
#[test]
fn a_part_s_first_writes_wait_on_the_pace() {
    let (mut s, t0) = serving();
    let went = part(&mut s, t0);
    assert_eq!(went, 1, "one write in the bucket, the other 31 wait");
    assert_eq!(s.said().2[2], 31);
}

/// **A burst is at most rate x the bound**, however long it was idle. Planted: the bucket unbounded.
#[test]
fn an_idle_spell_lets_out_at_most_rate_times_the_bound() {
    let (mut s, t0) = serving();
    s.tick(t0 + Duration::from_secs(30));
    let now = t0 + Duration::from_secs(30) + MS;
    let went = part(&mut s, now) as f64 * WRITE;
    assert!(
        went <= PACE_START * QUEUE_WITHIN.as_secs_f64() + WRITE,
        "{went} bytes at once"
    );
}

/// **Under the bound the pace rises, at most RISE a second**, while it is what holds writes back. Planted: RISE at
/// 0.7, v4's first controller.
#[test]
fn the_pace_rises_under_the_bound_at_most_rise_a_second() {
    let (mut s, t0) = serving();
    let mut now = t0;
    part(&mut s, now);
    for _ in 0..100 {
        now += TICK;
        // As if the whole pace went out in the last second: only the bound holds the rise.
        s.let_out.push_back((now, s.rate));
        s.tick(now);
    }
    // v4 smoke's bound, 30% a second, not RISE itself, so a plant moving RISE is caught.
    let (rate, most) = (s.rate, PACE_START * 0.3_f64.exp());
    assert!(
        rate > PACE_START * 1.3 && rate <= most * 1.001,
        "{rate} after a second, at most {most}"
    );
}

/// **Past the bound the pace falls**, by how far past. Planted: the fall's branch out.
#[test]
fn the_pace_falls_past_the_bound() {
    let (mut s, t0) = serving();
    let rate = learned(&mut s, t0, QUEUE_WITHIN * 2, 1);
    assert!(
        rate < PACE_START * 0.6,
        "{rate} after a second at twice the bound"
    );
}

/// **A get is admitted only within the bound, or when none is served**; one is counted until it ends. Planted: every
/// get admitted.
#[test]
fn a_get_is_admitted_within_the_bound_or_when_none_is_served() {
    let (mut s, _) = serving();
    s.measured([(1, PEER, 40 * MS + QUEUE_WITHIN + MS)]);
    assert!(!let_in(&mut s, 2), "turned away past the bound");
    s.measured([(1, PEER, 40 * MS + QUEUE_WITHIN)]);
    assert!(let_in(&mut s, 2), "admitted at the bound");
    s.measured([(1, PEER, Duration::from_secs(1))]);
    s.ended(1);
    s.ended(2);
    assert!(let_in(&mut s, 1), "serving none, whatever the queue");
}

/// A write on a connection the provider holds none of is let through: only the in-process wire has one.
#[test]
fn a_write_on_a_connection_never_measured_is_not_paced() {
    let mut s = Sends::<u64, u64>::new(Instant::now());
    let now = Instant::now();
    assert!((0..64).all(|i| s.write(false, WRITE as u64, i, now).is_some()));
}

/// **Writes wait in the order they asked**, so no get waits out another past its asker's bound (APP_FILES §13.9).
/// Planted: the newest first.
#[test]
fn writes_wait_in_the_order_they_asked() {
    let (mut s, t0) = serving();
    s.write(true, WRITE as u64, 0, t0);
    for i in 1..5 {
        assert_eq!(s.write(true, WRITE as u64, i, t0), None);
    }
    let mut now = t0;
    let mut out = Vec::new();
    while out.len() < 4 {
        now += TICK;
        out.extend(s.tick(now));
    }
    assert_eq!(out, [1, 2, 3, 4]);
}

/// **No more than [`SERVING_MOST`] gets at once, however short the queue.** Planted: the count left out.
#[test]
fn a_third_get_is_turned_away_however_short_the_queue() {
    let (mut s, _) = serving();
    assert!(let_in(&mut s, 2), "a second, the queue empty");
    assert!(!let_in(&mut s, 3), "a third, turned away");
}

/// **A peer first met under load hides no queue**: one served peer learned at 40 ms, one at 240, both now 240.
/// Planted: the least, as v4 took it.
#[test]
fn a_peer_first_met_under_load_hides_no_queue() {
    let (mut s, _) = serving();
    assert!(let_in(&mut s, 2));
    s.measured([(1, PEER, 240 * MS), (2, [2; 32], 240 * MS)]);
    assert_eq!(s.delay(), Some(200 * MS));
}

/// **A peer not served is not read**: its RTT is stale, from when it was last sent to. Planted: every connection read.
#[test]
fn a_peer_not_served_is_not_read() {
    let (mut s, _) = serving();
    s.measured([(1, PEER, 40 * MS), (3, [3; 32], 40 * MS)]);
    s.measured([(1, PEER, 40 * MS), (3, [3; 32], 400 * MS)]);
    assert_eq!(s.delay(), Some(Duration::ZERO));
}

/// **A redial keeps its peer's baseline**: met at 40 ms, gone, back at 240 under load. Planted: the least forgotten as
/// it closes.
#[test]
fn a_redial_keeps_its_peer_s_baseline() {
    let (mut s, _) = serving();
    s.measured([]);
    s.measured([(1, PEER, 240 * MS)]);
    assert_eq!(s.delay(), Some(200 * MS));
}

/// Serving its two gets, its rate `rate`: queued gets past them wait.
fn full(rate: f64) -> Sends<u64, u64> {
    let (mut s, _) = serving();
    assert!(let_in(&mut s, 2));
    s.rate = rate;
    s
}

/// **Gets past the two served queue by their part and go earliest first**, as the spike's source served its seeders'
/// pulls. Planted: by arrival.
#[test]
fn queued_gets_go_earliest_part_first() {
    let mut s = full(1_000_000.0);
    assert!(matches!(s.admit(3, 9 * 512, 9), Admit::Queued));
    assert!(matches!(s.admit(4, 2 * 512, 2), Admit::Queued));
    s.ended(1);
    assert_eq!(s.next(), [2], "part 2 before part 9");
}

/// **No more wait than the pace answers within a get's bound**: three at 1 MB/s, none at the start. Planted: a queue
/// of any length.
#[test]
fn gets_past_what_the_pace_answers_within_its_bound_are_turned_away() {
    let mut s = full(1_000_000.0);
    for conn in 3..6 {
        assert!(matches!(s.admit(conn, 0, conn), Admit::Queued));
    }
    assert!(
        matches!(s.admit(6, 0, 6), Admit::Away),
        "ANSWER_WITHIN x rate / part, less the two served"
    );
    let mut s = full(PACE_START);
    assert!(
        matches!(s.admit(3, 0, 3), Admit::Away),
        "the start's pace answers none in time"
    );
}

/// **The pace nears the rate the queue last went past the bound at by a tenth of [`RISE`].** Planted: RISE near it.
#[test]
fn the_pace_nears_its_ceiling_slowly() {
    let (mut s, t0) = serving();
    s.rate = 1_000_000.0;
    let rate = learned(&mut s, t0, QUEUE_WITHIN * 2, 1);
    assert_eq!(s.ceiling, Some(1_000_000.0), "the rate as it went past");
    s.rate = 1_000_000.0;
    let mut now = t0 + Duration::from_secs(1);
    part(&mut s, now);
    for _ in 0..100 {
        now += TICK;
        s.measured([(1, PEER, 40 * MS)]);
        s.let_out.push_back((now, s.rate));
        s.tick(now);
    }
    assert!(rate < 1_000_000.0);
    let most = 1_000_000.0 * 0.03_f64.exp();
    assert!(
        s.rate > 1_000_000.0 && s.rate <= most * 1.001,
        "{} after a second near it",
        s.rate
    );
    assert_eq!(s.ceiling, Some(s.rate), "raised as the rise passes it");
}

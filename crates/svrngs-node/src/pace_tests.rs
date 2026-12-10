// SPDX-License-Identifier: AGPL-3.0-or-later
//! A holder's pace and admission by its measured queue ([`super::Sends`]), on a clock the test moves.

#![allow(clippy::disallowed_methods)]

use super::*;

const MS: Duration = Duration::from_millis(1);
const PART: u64 = 512 * 1024;

/// A holder serving one get on connection 1, whose RTT is 40 ms at its least; its clock.
fn serving() -> (Sends<u64>, Instant) {
    let t0 = Instant::now();
    let mut s = Sends::new(t0);
    s.rtt(1, Some(40 * MS));
    assert!(s.admit(1), "serving none, a get is admitted");
    (s, t0)
}

/// One part's writes on connection 1 at `now`: how many went at once.
fn part(s: &mut Sends<u64>, now: Instant) -> usize {
    (0..PART / WRITE as u64)
        .filter_map(|i| s.write(1, WRITE as u64, i, now))
        .count()
}

/// Ticks for `secs` with the queue at `delay` and a part's writes waiting throughout: the rate learned, bytes a second.
fn learned(s: &mut Sends<u64>, t0: Instant, delay: Duration, secs: u32) -> f64 {
    let mut now = t0;
    for _ in 0..secs * 100 {
        now += TICK;
        s.rtt(1, Some(40 * MS + delay));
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
    assert_eq!(s.said().3, 31);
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
    s.rtt(1, Some(40 * MS + QUEUE_WITHIN + MS));
    assert!(!s.admit(2), "turned away past the bound");
    s.rtt(1, Some(40 * MS + QUEUE_WITHIN));
    assert!(s.admit(2), "admitted at the bound");
    s.rtt(1, Some(Duration::from_secs(1)));
    s.ended(1);
    s.ended(2);
    assert!(s.admit(1), "serving none, whatever the queue");
}

/// A write on a connection never measured is let through: only the in-process wire has one, as it has no RTT.
#[test]
fn a_write_on_a_connection_never_measured_is_not_paced() {
    let mut s = Sends::new(Instant::now());
    let now = Instant::now();
    assert!((0..64).all(|i| s.write(9, WRITE as u64, i, now).is_some()));
}

/// **Writes wait in the order they asked**, so no get waits out another past its asker's bound (APP_FILES §13.9).
/// Planted: the newest first.
#[test]
fn writes_wait_in_the_order_they_asked() {
    let (mut s, t0) = serving();
    s.write(1, WRITE as u64, 0, t0);
    for i in 1..5 {
        assert_eq!(s.write(1, WRITE as u64, i, t0), None);
    }
    let mut now = t0;
    let mut out = Vec::new();
    while out.len() < 4 {
        now += TICK;
        out.extend(s.tick(now));
    }
    assert_eq!(out, [1, 2, 3, 4]);
}

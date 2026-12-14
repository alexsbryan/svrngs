// SPDX-License-Identifier: AGPL-3.0-or-later
#![allow(
    clippy::disallowed_methods,
    reason = "a simulated clock starts at any instant; no test waits on it"
)]
use super::*;

fn path(p: &str) -> SyncPath {
    SyncPath::parse(p).unwrap()
}

/// A file found at `size` bytes.
fn at(size: u64) -> Found {
    Some((size, None))
}

const SECOND: Duration = Duration::from_secs(1);

/// The acts an hour of `readings.csv` changing each second makes, stepped as synced.rs `keep_in_step` steps.
fn an_hour_of_a_logger(
    pace: &mut Pace,
    goes: impl Fn(&mut Pace, &SyncPath, Found, Instant) -> bool,
) -> usize {
    let (start, file) = (Instant::now(), path("readings.csv"));
    let mut acts = 0;
    for second in 0..3_600 {
        let now = start + Duration::from_secs(second);
        if pace.due().is_some_and(|due| due <= now) {
            pace.take_waiting();
        }
        if goes(pace, &file, at(second), now) {
            pace.went([&file].into_iter(), now);
            acts += 1;
        }
    }
    acts
}

/// A logger's path, never still, goes once a window and a second (DESIGN §3, item 7). Plant: the loop with no pacing,
/// 3,600.
#[test]
fn a_path_changed_each_second_goes_once_a_window() {
    let mut pace = Pace::new(Duration::from_secs(60));
    assert_eq!(an_hour_of_a_logger(&mut pace, Pace::goes), 59);
    let unpaced = |_: &mut Pace, _: &SyncPath, _: Found, _: Instant| true;
    assert_eq!(
        an_hour_of_a_logger(&mut Pace::new(Duration::from_secs(60)), unpaced),
        3_600,
        "the plant"
    );
}

/// A file written a MiB each 100 ms for 5 s, looked at each 50 ms for 65 s: when each change went, and its size.
fn a_slow_write(
    goes: impl Fn(&mut Pace, &SyncPath, Found, Instant) -> bool,
) -> Vec<(Duration, Found)> {
    let (t0, file) = (Instant::now(), path("big.bin"));
    let mut pace = Pace::new(Duration::from_secs(60));
    let mut went = Vec::new();
    for tick in 0..1_300 {
        let (now, written) = (
            t0 + Duration::from_millis(50 * tick),
            at(((tick / 2).min(50)) << 20),
        );
        if pace.due().is_some_and(|due| due <= now) {
            pace.take_waiting();
        }
        if went.last().map(|(_, f)| *f) != Some(written) && goes(&mut pace, &file, written, now) {
            pace.went([&file].into_iter(), now);
            went.push((now - t0, written));
        }
    }
    went
}

/// A file still being written goes once, whole, a second after its last write. Plant: a path's first change at once:
/// empty, then whole at 60 s.
#[test]
fn a_file_still_being_written_goes_once_whole_a_second_after_its_last_write() {
    let last_write = Duration::from_millis(5_000);
    assert_eq!(
        a_slow_write(Pace::goes),
        vec![(last_write + SECOND, at(50 << 20))]
    );
    let first_at_once = |pace: &mut Pace, path: &SyncPath, _: Found, now: Instant| {
        let due = pace
            .went
            .get(path)
            .map(|at| *at + pace.window)
            .filter(|due| *due > now);
        due.is_none()
    };
    let plant = a_slow_write(first_at_once);
    assert_eq!(plant[0], (Duration::ZERO, at(0)), "the plant");
    assert_eq!(plant[1].0, Duration::from_secs(60), "the plant");
}

/// A delete within its path's window goes once still: a temp name renamed away leaves as soon. Plant: a delete held
/// by the window, 60 s.
#[test]
fn a_delete_within_its_path_s_window_goes_once_still() {
    let (t0, tmp) = (Instant::now(), path("notes.txt.tmp"));
    let mut pace = Pace::new(Duration::from_secs(60));
    pace.went([&tmp].into_iter(), t0);
    let gone = t0 + Duration::from_secs(5);
    assert!(!pace.goes(&tmp, None, gone), "a second to stay gone");
    assert_eq!(pace.due(), Some(gone + SECOND));
    assert!(pace.goes(&tmp, None, gone + SECOND));
}

/// A version within its path's window waits for the window's end, holding no other path. Plant: one window a folder.
#[test]
fn a_change_within_its_path_s_window_waits_for_its_end_alone() {
    let (t0, a, b) = (Instant::now(), path("a.md"), path("b.md"));
    let mut pace = Pace::new(Duration::from_secs(60));
    assert!(!pace.goes(&a, at(1), t0), "a.md is still a second first");
    assert!(pace.goes(&a, at(1), t0 + SECOND));
    pace.went([&a].into_iter(), t0 + SECOND);
    let soon = t0 + Duration::from_secs(5);
    assert!(!pace.goes(&a, at(2), soon), "a.md waits");
    assert!(
        !pace.goes(&b, at(1), soon) && pace.goes(&b, at(1), soon + SECOND),
        "b.md goes once still"
    );
    assert_eq!(pace.due(), Some(t0 + Duration::from_secs(61)));
    assert_eq!(pace.waits(soon, 1_000), Some(Waits::Often { every: 60 }));
    assert_eq!(pace.take_waiting(), vec![a.clone()]);
    assert!(
        pace.goes(&a, at(2), t0 + Duration::from_secs(61)),
        "at the window's end"
    );
}

/// Paced, every change waits until the hour allows and then goes, the folder's row saying when. Plant: a pace
/// forgotten, a change going at once.
#[test]
fn a_paced_folder_waits_whole_and_says_until_when() {
    let (t0, a, b) = (Instant::now(), path("a.md"), path("b.md"));
    let mut pace = Pace::new(Duration::from_secs(60));
    let until = t0 + Duration::from_secs(600);
    assert!(!pace.goes(&a, at(1), t0) && pace.goes(&a, at(1), t0 + SECOND));
    pace.paced([&a].into_iter(), until);
    assert!(
        !pace.goes(&b, at(1), t0 + Duration::from_secs(2)),
        "a path never taken waits too"
    );
    assert_eq!(pace.waits(t0, 1_000), Some(Waits::Paced { at: 1_600 }));
    assert_eq!(pace.due(), Some(until));
    assert_eq!(pace.take_waiting(), vec![a.clone(), b.clone()]);
    assert!(pace.goes(&a, at(1), until) && pace.goes(&b, at(1), until));
    pace.went([&a, &b].into_iter(), until);
    assert_eq!(pace.waits(until, 1_600), None);
}

// SPDX-License-Identifier: AGPL-3.0-or-later
#![allow(clippy::disallowed_methods, reason = "a simulated clock starts at any instant; no test waits on it")]
use super::*;

fn path(p: &str) -> SyncPath {
    SyncPath::parse(p).unwrap()
}

/// The acts a loop makes in an hour of `readings.csv` changing each second: a step at each change and at each wake
/// for what waits, as synced.rs `keep_in_step` steps, the clock simulated.
fn an_hour_of_a_logger(
    pace: &mut Pace,
    goes: impl Fn(&mut Pace, &SyncPath, Instant) -> bool,
) -> usize {
    let (start, file) = (Instant::now(), path("readings.csv"));
    let mut acts = 0;
    for second in 0..3_600 {
        let now = start + Duration::from_secs(second);
        if pace.due().is_some_and(|due| due <= now) {
            pace.take_waiting();
        }
        if goes(pace, &file, now) {
            pace.went([&file].into_iter(), now);
            acts += 1;
        }
    }
    acts
}

/// **A logger's path changed each second makes one act a window** (A_RECORD_FOR_YEARS invariant 4): 60 in an hour
/// at a 60 s window. Plant: the loop with no pacing, 3,600.
#[test]
fn a_path_changed_each_second_goes_once_a_window() {
    let mut pace = Pace::new(Duration::from_secs(60));
    assert_eq!(an_hour_of_a_logger(&mut pace, Pace::goes), 60);
    let unpaced = |_: &mut Pace, _: &SyncPath, _: Instant| true;
    assert_eq!(
        an_hour_of_a_logger(&mut Pace::new(Duration::from_secs(60)), unpaced),
        3_600,
        "the plant"
    );
}

/// A path's first change goes at once; one within its window waits for the window's end, and another path is not
/// held by it. Plant: a window over the whole folder.
#[test]
fn a_change_within_its_path_s_window_waits_for_its_end_alone() {
    let (t0, a, b) = (Instant::now(), path("a.md"), path("b.md"));
    let mut pace = Pace::new(Duration::from_secs(60));
    assert!(pace.goes(&a, t0));
    pace.went([&a].into_iter(), t0);
    let soon = t0 + Duration::from_secs(5);
    assert!(!pace.goes(&a, soon), "a.md waits");
    assert!(pace.goes(&b, soon), "b.md goes");
    assert_eq!(pace.due(), Some(t0 + Duration::from_secs(60)));
    assert_eq!(pace.waits(soon, 1_000), Some(Waits::Often { every: 60 }));
    assert_eq!(pace.take_waiting(), vec![a.clone()]);
    assert!(
        pace.goes(&a, t0 + Duration::from_secs(60)),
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
    pace.paced([&a].into_iter(), until);
    assert!(
        !pace.goes(&b, t0 + Duration::from_secs(1)),
        "a path never taken waits too"
    );
    assert_eq!(pace.waits(t0, 1_000), Some(Waits::Paced { at: 1_600 }));
    assert_eq!(pace.due(), Some(until));
    assert_eq!(pace.take_waiting(), vec![a.clone(), b.clone()]);
    assert!(pace.goes(&a, until) && pace.goes(&b, until));
    pace.went([&a, &b].into_iter(), until);
    assert_eq!(pace.waits(until, 1_600), None);
}

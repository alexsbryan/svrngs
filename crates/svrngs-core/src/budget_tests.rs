// SPDX-License-Identifier: AGPL-3.0-or-later
//! The kept budget answers as the record read whole at the clock does.

use alloc::format;
use alloc::vec::Vec;
use serde_json::Value;

use super::*;
use crate::tests_support::*;
use crate::{Admission, Op, RailAct, SignedOp};

/// Seconds before `more` entries, as the door read them off the wire before the fold kept them: every act of the
/// app's own part, or voiding one, by the person.
fn read_whole(read: &Admission, app: &str, key: &str, more: usize, now: i64) -> i64 {
    let first = read.membership().person_of(key).map_or(key, |(f, _)| f);
    let all = serde_json::to_value(read.wire()).unwrap();
    let ops = all.as_array().unwrap();
    let prefix = format!("{app}/");
    let of_kind = |o: &Value| {
        o["payload"]["kind"]
            .as_str()
            .is_some_and(|k| k.starts_with(&prefix))
    };
    let voids = |o: &Value| {
        o.get("corrects")
            .is_some_and(|c| ops.iter().any(|t| &t["id"] == c && of_kind(t)))
    };
    let stamps = ops
        .iter()
        .filter(|o| o["person_key"] == first && (of_kind(o) || voids(o)));
    let stamps = stamps.filter_map(|o| o["ts_unix"].as_i64());
    wait_after(stamps.chain(core::iter::repeat_n(now, more - 1)), now)
}

fn entry(app: &str, n: u64) -> RailAct {
    let payload =
        Payload::new(serde_json::json!({ "kind": format!("{app}/note"), "n": n })).unwrap();
    RailAct::Record { payload }
}

/// Bursts of entries in two apps by three people, some stamped ahead of the clock, some voided: each wait read from the
/// kept due times is the record's read whole. Plant: a stamp ahead of the clock read from the kept due time.
#[test]
fn the_kept_wait_is_the_wait_of_the_record_read_whole() {
    let mut state: u64 = 0x2545_F491_4F6C_DD1D;
    let mut draw = |n: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % n
    };
    let (mut asked, mut waited) = (0, 0);
    for round in 0..12 {
        let now = 100_000;
        let mut lines: Vec<Op<SignedOp>> = Vec::new();
        for k in 1..=3u8 {
            let mut prev: Option<Op<SignedOp>> = None;
            for n in 0..100 + draw(300) {
                let window: u64 = [4_000, 600][round % 2];
                let ts = now - window as i64 + draw(window + 60 * (round as u64 % 3)) as i64;
                let app = ["x", "x", "x", "y"][draw(4) as usize];
                let act = match (draw(10), &prev) {
                    (0, Some(p)) => RailAct::Correct {
                        corrects: p.id.clone(),
                        replacement: None,
                    },
                    _ => entry(app, n),
                };
                let line = match &prev {
                    Some(p) => after(&key(k), p, ts, act),
                    None => signed(&key(k), ts, 0, act),
                };
                prev = Some(line.clone());
                lines.push(line);
            }
        }
        let read = admitted(&lines);
        for (app, k, more) in [("x", 1, 1), ("y", 2, 3), ("x", 3, 1), ("y", 1, 40)] {
            let key = crate::actor_of(&key(k));
            let wait = read.writes_wait(app, &key, more, now);
            assert_eq!(
                wait,
                read_whole(&read, app, &key, more, now),
                "round {round}, {app} by key {k}, {more} more"
            );
            asked += 1;
            waited += usize::from(wait > 0);
        }
    }
    assert!(
        waited > 0 && waited < asked,
        "{waited} of {asked} asks waited: both sides reached"
    );
}

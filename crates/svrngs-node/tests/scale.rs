//! The scale instrument: how one group's cost grows with its members, its
//! journal and its asleep computers. An instrument, not a check: it is
//! `#[ignore]`d, so `scripts/check.sh`'s pass of every test never runs it,
//! and it asserts only what makes a reading meaningful (the group
//! converged, every member was reached, an idle round moved nothing). What
//! `scripts/check.sh` does run here is the account's hand count, below, and
//! by name, in release, the ceiling's canary,
//! `an_idle_round_is_under_the_ceiling`: at 25 members and 10,000 acts an
//! idle round's account as every run reads it, its processor a reading
//! against 0.1 s (DESIGN §5, "The canaries"; PLAN §4, "The ceiling"),
//! and its step `group of 25`, the workflows and counts at the end of this
//! file (docs/CHECKS.md, "The group of 25").
//!
//! It stands up real nodes — the record, the round, iroh — as `canaries.rs`
//! does: in one process, no relay, peers reached by seeded loopback
//! addresses. Every member writes an equal share of the journal, so each
//! member has a run of its own to sync, as in a group where everyone has
//! written. (Until arch-view each act also carried a view naming every
//! member, `svrngs-core` `SignedOp::view`; a commit signs none now.)
//! Background sync is stopped before filling the journals, so a write's
//! notification cannot run another round inside one being timed.
//!
//! Run, one point at a time, in release:
//!
//! ```sh
//! SVRNGS_SCALE_MEMBERS=25 SVRNGS_SCALE_ACTS=10000 SVRNGS_SCALE_ASLEEP=0 \
//!   cargo test --release -p svrngs-node --test scale -- --ignored --nocapture
//! ```
//!
//! It prints one line, `SCALE {json}`:
//! - `idle_round_cpu_s` — the process's processor time for one computer's
//!   round with nothing to move. In one process it includes the answering
//!   side of every exchange, which is the per-computer average when every
//!   member rounds.
//! - `idle_round_wall_s` — how long that round took.
//! - `push_round_s` — the round after five appends: one write reaching
//!   everyone.
//! - `asleep_round` — with `SVRNGS_SCALE_ASLEEP` computers shut, how long
//!   one round took and how many it could not reach.
//! - `quiet_cpu_per_s` — the process's processor time a second over two
//!   seconds with no round running, after the idle rounds: what every node
//!   costs sitting idle, which a round's own reading includes for its wall
//!   time.
//! - `bytes_per_act`, `digest_pass_s`, `append_s`, and the journal's size.
//! - `view_bytes`, the bytes the journal's lines give to their writers'
//!   views, and `view_share`, their part of `oplog_bytes`, the journal
//!   file's own length (arch-view (a)).
//! - `rounds` — each measured round's own account of what it cost (`push`,
//!   the last `idle`, `asleep`): members `dialled`, `reached`, `asleep`
//!   (dialled and not reached) and `refused`; `acts_moved`, pulled and
//!   pushed; `cpu_s` and `wall_s`; and `folds`, each fold of a group's
//!   journal the round paid for, on either side of every exchange, counted
//!   `kept` (caught up from the journal's tail) or `rebuilt` (read from the
//!   top). A fold is counted from the debug line it traces ([`FOLDS`]), so
//!   one that traces nothing is not counted, and the hand count fails.
//!   And `failed`, each failed exchange's detail, which tells a dial past
//!   its cap (asleep) from an answer too slow (late).
//! - `write` — one act from node 0 reaching everyone, every computer's
//!   round reacting as its own would ([`a_write`]): steps, exchanges, posts,
//!   whole-journal offers, bytes, dials and each failure's detail.
//!
//! Before `write`, every computer rounds once ([`warm`]), so every pair
//! holds a connection, as in a running group: `write` and `push_round_s`
//! are a write's cost, never first contact, and `write` fails if it dialled
//! anyone (svrn-docs `group-scale/RECHECK_TIER1.md` §1). Readings of
//! `push_round_s` before 2026-12-03 include first contact. The hand count
//! below stays cold: its count includes each member's first admission.
//!
//! The account's hand count, `the_account_matches_a_hand_count`, is not
//! ignored: a small round, one member killed after the round has listed it
//! and before it is dialled, whose every number is counted from the code by
//! hand beside it.
//!
//! **The ring** (ring25): three more instruments over the same harness, at
//! a group's core size, asking what a join, a lends read and a wake cost
//! at N computers, and how many rounds each takes to land. They read
//! counts first — rounds, exchanges, asks, connections, bytes — and times
//! only as readings. Each prints one line, `RING {json}`. Debug builds
//! answer the same counts; release is for the times:
//!
//! ```sh
//! SVRNGS_RING_MEMBERS=25 SVRNGS_RING_ASLEEP=5 SVRNGS_RING_AWAY=0 \
//!   cargo test --release -p svrngs-node --test scale ring_join -- --ignored --exact --nocapture
//! ```
//!
//! - `ring_join`: a converged group of N - 1 (`stand_up`), the last
//!   `SVRNGS_RING_ASLEEP` of them asleep (never member 0, the admitter),
//!   and an N-th computer let in by member 0 and synced once from it, as
//!   join.rs `join` does. With `SVRNGS_RING_AWAY=1` the admitter's
//!   endpoint closes right after that sync. Then steps until every other
//!   awake computer answers the joiner's lends ask (`arrived_at_step`), at
//!   most [`RING_STEPS`] at a time: first the admitter's own round alone,
//!   which its write wakes in the product (node.rs `on_write`), when it is
//!   up; then every awake computer's round at once, the joiner's
//!   included. When it never arrives with the admitter away, the admitter
//!   comes back (its node restarted over its own data dir) and its round on
//!   starting is the next step (`admitter_back_at_step`). Fields: `sync`,
//!   what the joiner's one exchange pulled and pushed; `after_sync`, the
//!   joiner's first read, the scene's (every field of a read below); each
//!   step's `who`, `rounds`, and summed over them `reached` (exchanges),
//!   `refused`, `asleep` (a dial not answered within its cap), `late` (an
//!   answer not whole within its bound), `unreached` (every dial by the
//!   joiner of a computer that has not heard of it, which closes it as
//!   not admitted, and any other failure), `failed_here`, `acts_moved`, `holders` (computers but the joiner whose
//!   register names the joiner), `holders_awake`, `bytes` and `conns` (see
//!   below), `wall_s`, `cpu_s`, and `read`, the joiner's read after it;
//!   totals `rounds`, `exchanges`, `step_bytes`, and `wall_s` from the
//!   admission.
//! - `ring_lends`: a converged group of N, the last k asleep, member 0
//!   reading. `reads`, three single reads, each: `asks` (computers dialled,
//!   one per other key standing), `answered`, `unheard`, `unanswered`,
//!   `refused`, `older`, `lent`, `bytes`, `conns`, `wall_s`, `cpu_s`; their
//!   medians `wall_s` and `cpu_s`; `polled`, a page asking every
//!   `SVRNGS_RING_EVERY_S` (5) for `SVRNGS_RING_TICKS` (4) ticks without
//!   waiting on its last answer, each read's start and end from the first
//!   tick, and `in_flight_max`, the most reads running at once; and
//!   `group_tick`, every awake computer reading at once: `readers`,
//!   `complete` (only the asleep computers unanswered), `asks`, `bytes`,
//!   `conns`, `wall_s`, `cpu_s`.
//! - `ring_wake`: `ring_join`'s group, at least one asleep, the admitter up
//!   and its round run, so every awake computer has heard the join
//!   (`before`, the joiner's read then). The first sleeper comes back,
//!   restarted (`woke_s`); `reads`, each reader's reads — `member`, member
//!   0, and `joiner` — until the sleeper is in none of its lists, the first
//!   before any round, the second after the woken computer's round on
//!   starting (step `woken`), each after that after a step of everyone;
//!   `listed_at_read`, the read of each reader that listed it; `steps`.
//!
//! `bytes` is every endpoint's bytes sent over IP and `conns` the
//! connections each opened (iroh's counters, summed over the process, so
//! both sides of every exchange), over the reading's window: whatever else
//! the endpoints sent in it is counted too. `cpu_s` is the whole
//! process's, every computer's side included. A step's rounds run at once,
//! one exchange per member each, so a step is a round of the group, not of
//! one computer. The joiner's addresses are seeded in every lookup before
//! the join, as a relay or the record would tell them; a woken computer's
//! loop is stopped as it starts, so its round on starting runs as a step.
//!
//! First run, at N = 3 in debug, 2026-11-30, branch `ring25`: the join
//! arrived at step 1 with the admitter up, its read after sync 1 unheard;
//! with the admitter away it never arrived in three steps (the joiner's
//! read 1 unheard, the one other computer holding nothing), and arrived at
//! the admitter's round on its return. One read with one asleep took 3.00
//! s (ANSWER_WITHIN), and a page asking every 5 s never had two in flight.
//! The woken computer was unheard to the joiner until its own round, and
//! listed by member 0 at once.
//!
//! Its record: first run 2026-10-05 at `15a9de7` (svrn-docs
//! `rings/runs/size-2026-10-05/`). Fitted on points up to 100 members, its
//! cost line predicted the 150-member idle round at 188 CPU-seconds before
//! it ran; it took 166. One run is not a rate (AGENTS.md 7): repeat a point
//! before reading a difference smaller than about 5% (the size run's two
//! readings of one point).
//!
//! ceiling-2, the digest kept (17f4611), predicted 2026-10-08 02:58 PDT,
//! before its runs, all in release on this computer:
//! - at 25 members and 2,000 acts, the idle round's processor about 15 s
//!   at 4d50557 (the instrument, promoted, read 15.09 s at that point,
//!   THE_CEILING.md "Order of work") and 0.5 to 2 s at 17f4611: the
//!   register, read whole once per member and twice by node 0, is what is
//!   left.
//! - at 25 and 10,000, the idle round's processor 3 to 10 s at 17f4611
//!   (73.1 s at `15a9de7`; the prototype's digest kept, 6.4 s), its
//!   account: digest kept 96 and rebuilt 0, offer kept 48 and rebuilt 0,
//!   write index kept 96, register rebuilt 26 (four digest catch-ups, two
//!   offers and one register read per member, as ceiling-1's 5-member
//!   idle round counted its register); and the write reaching everyone
//!   (`push_round_s`) in 25 to 60 s (206 s at `15a9de7`; 76 s with the
//!   prototype's digest kept).
//!
//! Measured 2026-10-08, after the predictions:
//! - 25 x 2,000, one run each: 14.12 s at 4d50557 and 1.13 s at 17f4611,
//!   confirmed; the idle account at 4d50557 digest rebuilt 48, offer
//!   rebuilt 48, register rebuilt 26.
//! - 25 x 10,000 at 17f4611, three runs: the idle round's processor 5.70,
//!   5.68 and 6.52 s (median 5.70), confirmed, its account in each exactly
//!   the one predicted; the write reaching everyone 54.2, 92.0 and 58.0 s,
//!   the median inside the 25 to 60 predicted and one of three above it:
//!   not confirmed. At 4d50557, one run: 67.1 s idle (73.1 s at
//!   `15a9de7`), its account digest rebuilt 48, offer rebuilt 48, register
//!   rebuilt 26, and 188 s for the write. What the idle round still pays
//!   for is the register, read whole 26 times: ceiling-4's fold.
//!
//! ceiling-3, each signature checked once (1f22ee6), predicted 2026-10-08
//! 03:26 PDT, before its runs, at 25 members and 10,000 acts in release,
//! three runs at 5a32d9e (the commit before) and three at 1f22ee6:
//! - the write reaching everyone (`push_round_s`), median 45 to 70 s at
//!   5a32d9e (54.2, 92.0, 58.0 at 17f4611, the same offer) and 28 to 45 s
//!   at 1f22ee6; the push round's own `cpu_s` lower by 12 to 22 s. Why:
//!   each of the 24 exchanges reads the log whole twice, an offer on each
//!   side, and each read verified its 10,054 lines, about 482,000
//!   signatures at 25 to 45 us.
//! - the idle round's processor unchanged, each median within 15% of the
//!   other (5.70 s at 17f4611): its 48 offers are answered unread and
//!   check no signature, as the prototype's idle round stayed at 6.4 s
//!   (THE_CEILING.md, "+ signatures once").
//! - every fold count in both rounds' accounts the same at both commits,
//!   and `append_s` within 15%: `commit` still checks every signature.
//!
//! Measured 2026-10-08, after the predictions, three runs each, the two
//! commits alternated, the computer's load average 31 to 50 throughout:
//! - the write reaching everyone 53.28, 53.10, 54.93 s at 5a32d9e (median
//!   53.28) and 37.51, 37.64, 37.82 s at 1f22ee6 (median 37.64), both
//!   confirmed; the push round's `cpu_s` medians 56.44 and 39.75 s, 16.7 s
//!   lower, confirmed. The effect, 15.6 s, is over three times the wider
//!   spread (1.8 s).
//! - the idle round's processor 5.53, 6.20, 5.68 s (median 5.68) and
//!   5.50, 5.55, 5.67 s (median 5.55), 2% apart, confirmed.
//! - every fold count the same in all six runs, confirmed: push digest kept
//!   264, offer kept 72 and rebuilt 48, register rebuilt 98, write index
//!   kept 336; idle as ceiling-2's. `append_s` medians 0.740 and 0.734 s,
//!   confirmed. What the write still pays for is the register, read whole
//!   98 times (ceiling-4's fold), and the 48 offers read whole, each line
//!   parsed and its id derived, no longer verified.
//!
//! ceiling-4, the register kept (8991334), predicted 2026-10-08 04:01 PDT,
//! before its runs, at 25 members and 10,000 acts in release, three runs at
//! 61de5bc (the commit before, the register read whole) and three at
//! 8991334, alternated:
//! - the idle round's processor, median 4.5 to 7 s at 61de5bc (5.55 s at
//!   1f22ee6, whose idle round is the same code) and 0.005 to 0.06 s at
//!   8991334, under the bar of 0.1 s (the prototype's register kept,
//!   0.010 s, THE_CEILING.md). Why: what the idle round paid for was 26
//!   register reads of the whole log, about 0.2 s each; kept, each costs a
//!   catch-up that reads no line and the seed's few hundred bytes.
//! - its account at 8991334: register kept 26 and rebuilt 0 (the push
//!   round before it folded every register once, and moved only records),
//!   digest kept 96, offer kept 48, write index kept 122 (96 and the 26
//!   register reads); at 61de5bc register rebuilt 26, write index kept 96.
//! - the write reaching everyone (`push_round_s`), median 12 to 25 s at
//!   8991334 (37.64 s at 1f22ee6): its 98 register reads, about 20 s of
//!   one exchange after another, kept; its account register rebuilt 25
//!   (each node's first read) and kept 73, write index kept 434.
//!
//! Measured 2026-10-08, after the predictions, three runs each, the two
//! commits alternated, each built in a target of its own, load average 3 to
//! 9 throughout (`uptime` before each):
//! - the idle round's processor 5.66, 5.58, 6.14 s at 61de5bc (median
//!   5.66) and 0.0101, 0.0098, 0.0096 s at 8991334 (median 0.0098), both
//!   confirmed, under the bar by ten times; the prototype's, 0.010 s.
//! - every account as predicted, in all six: idle register kept 26 and
//!   rebuilt 0, write index kept 122, at 8991334; register rebuilt 26 and
//!   write index kept 96 at 61de5bc; digest kept 96 and offer kept 48 at
//!   both. Confirmed.
//! - the write reaching everyone 38.33, 37.74, 39.68 s at 61de5bc (median
//!   38.33) and 16.82, 16.92, 16.92 s at 8991334 (median 16.92), confirmed;
//!   its account register rebuilt 25 and kept 73, write index kept 434.
//!   What it still pays for is the 48 offers read whole.
//! - void, and not counted: three earlier runs labelled 8991334 built in
//!   the plant's target, whose fingerprints named the worktree's files, so
//!   cargo ran the plant's binary; their accounts read register rebuilt 26,
//!   the plant's.
//!
//! Then the line, as the size run's was: fitted on 10, 25 and 50 members at
//! 10,000 acts, three runs each, an idle round's processor as (N - 1)(a +
//! b N), THE_CEILING.md's model term; its prediction for 100 members at
//! 2,000 acts, a point it was not fitted on in either variable, written and
//! timestamped in a commit before that point runs.
//!
//! The fit, 2026-10-08, all at e851793 (8991334's folds), load average 6 to
//! 8: the idle round's processor at 10 x 10,000 0.0030, 0.0031, 0.0028 s
//! (median 0.0030) and at 50 x 10,000 0.0284, 0.0271, 0.0277 s (median
//! 0.0277), with 25 x 10,000's median above, 0.0098. Least squares on each
//! exchange's share, c / (N - 1) = a + b N: a = 0.270 ms, b = 5.85 us, so
//! c(N) = (N - 1)(0.270 ms + 5.85 us N), residuals under 0.2 ms at all
//! three. (THE_CEILING.md's prototype, (N - 1)(0.18 + 0.009 N) ms.)
//!
//! Its prediction, 2026-10-08 04:22 PDT, before any run at that point: at
//! 100 members and 2,000 acts, a point the line was not fitted on in either
//! variable, the idle round's processor median 0.085 s, three runs,
//! confirmed if the median is within 0.064 to 0.106 s (25% either side;
//! the size run's line missed its unfitted point by 12%) and refuted
//! otherwise. That 2,000 acts rather than 10,000 changes nothing is the
//! structural claim under it: a kept fold reads no act. Its account: digest
//! kept 396, offer kept 198, register kept 101, write index kept 497, each
//! rebuilt 0 (4 (N - 1), 2 (N - 1), N + 1 and their sum, as at 10, 25 and
//! 50).
//!
//! Measured 2026-10-08, after the prediction, three runs at ae45c71, load
//! average 8 to 12: 0.1341, 0.0964, 0.1245 s (median 0.1245). Refuted: 47%
//! over the line, outside its band. The account was the one predicted in
//! all three, so every exchange answered from kept folds, as at the fitted
//! points: what the line missed is not a fold read whole.
//!
//! The hypothesis, 2026-10-08 04:27 PDT (its commit, ebaad9b, at 04:27:57;
//! that commit's subject says 04:41, a stamp not read off the clock), before
//! any run that reads it: a
//! round's processor includes the whole process's for its wall time, and
//! N idle nodes cost about N times one, a term (N q)(wall) the line lacks.
//! `quiet_cpu_per_s` at 100 members between 0.2 and 0.6 s a second, enough
//! to cover half or more of the 0.04 s the line missed over the round's
//! 0.07 to 0.11 s of wall; at 10 members under a tenth of that. Refuted if
//! it is under 0.2 at 100.
//!
//! Measured after it, one run each at ebaad9b, load average 10 to 15:
//! `quiet_cpu_per_s` 0.0001 at 10 members and 0.002 at 100. Refuted: idle
//! nodes cost the reading nothing to speak of. (Those runs' idle rounds,
//! 0.0155 s at 10 x 10,000 and 0.1184 s at 100 x 2,000.) What the line
//! missed is in the exchange: each one's share, c / (N - 1), is 0.333,
//! 0.408 and 0.565 ms at 10, 25 and 50 and 1.26 ms at 100, its slope 5.0,
//! 6.3 and then 13.8 us a member, steeper as N grows; what in an exchange
//! grows faster than N is not yet found.
//!
//! The line refitted, 2026-10-08 04:31 PDT, with that term: c / (N - 1) =
//! a + b N + c N^2 by least squares on the four medians (10, 25, 50 at
//! 10,000 acts; 100 at 2,000): a = 0.326 ms, b = 0.575 us, c = 87.3 ns,
//! within 3.3% of all four. Its prediction, before any run there: 75
//! members at 5,000 acts, a point it was not fitted on in either variable,
//! the idle round's processor median 0.064 s over three runs, confirmed if
//! within 0.048 to 0.080 s (25% either side), refuted otherwise; the
//! account digest kept 296, offer kept 148, register kept 76, write index
//! kept 372, rebuilt 0 each.
//!
//! Measured 2026-10-08, after it, three runs at cb396e7, load average 25
//! to 76 (other work on this computer): 0.0864, 0.0587, 0.0586 s, median
//! 0.0587, 8% under the line: confirmed, the account the one predicted in
//! all three. So the line that holds is the refitted one,
//! (N - 1)(0.326 ms + 0.575 us N + 87.3 ns N^2); the first, linear in its
//! share, was refuted at 100 members, and the term that refuted it is in
//! the exchange and unexplained. At 150 members the refitted line reads 0.35 s, a reading
//! for the next ring to test, not a result.
//!
//! It needs the process's own processor time, which std does not give;
//! `getrusage` through `libc` is the one way the lock already holds, and the
//! one `unsafe` block below is that call. It counts folds with a
//! `tracing-subscriber` layer of its own, interested in the folds' and the
//! round's targets alone, so the rest of the debug lines cost nothing.

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]
mod common;
use common::loopback_sockets;
#[path = "common/timing.rs"]
mod timing;
#[path = "common/unjudged.rs"]
mod unjudged;
use svrngs_node::iroh::Net as _;

use std::collections::BTreeMap;
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use tracing::field::{Field, Visit};
use tracing::subscriber::Interest;
use tracing::{Event, Metadata};
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::Layer;

use svrngs_core::tests_support::Batch;
use svrngs_node::iroh::{PublicKey, RelayConfig};
use svrngs_node::node::{Lends, Node};
use svrngs_node::ring_sync::RoundOutcome;
use svrngs_node::{actor_of, Digest, Payload, Person, RailAct, Roster, SigningKey};

const GROUP: &str = "scale";

/// No node's own round inside a measured one.
const A_DAY: Duration = Duration::from_secs(86_400);

fn setting(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(default)
}

fn signing(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

fn key(seed: u8) -> PublicKey {
    PublicKey::from_bytes(&signing(seed).verifying_key().to_bytes()).unwrap()
}

/// This process's processor time so far, user and system, and its peak
/// resident memory in bytes as the platform reports it (bytes on macOS,
/// kilobytes on Linux, the peak working set's bytes on Windows).
#[cfg(unix)]
fn usage() -> (f64, i64) {
    // SAFETY: `getrusage` writes one `rusage` it is given a valid pointer
    // to; a zeroed `rusage` is a valid value of that plain C struct.
    let ru = unsafe {
        let mut ru: libc::rusage = std::mem::zeroed();
        libc::getrusage(libc::RUSAGE_SELF, &mut ru);
        ru
    };
    let secs = |tv: libc::timeval| tv.tv_sec as f64 + tv.tv_usec as f64 / 1e6;
    (secs(ru.ru_utime) + secs(ru.ru_stime), ru.ru_maxrss as i64)
}

#[cfg(windows)]
fn usage() -> (f64, i64) {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let mut t = [FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    }; 4];
    let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    // SAFETY: each call writes only the structs it is given valid pointers
    // to, of the sizes it is told; zeroed counters are a valid plain struct.
    let (read, m) = unsafe {
        let mut m: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        let [c, e, k, u] = &mut t;
        let read = GetProcessTimes(GetCurrentProcess(), c, e, k, u) != 0
            && K32GetProcessMemoryInfo(GetCurrentProcess(), &mut m, size) != 0;
        (read, m)
    };
    assert!(read, "this process's times and memory are read");
    let secs =
        |f: FILETIME| (u64::from(f.dwHighDateTime) << 32 | u64::from(f.dwLowDateTime)) as f64 / 1e7;
    (secs(t[2]) + secs(t[3]), m.PeakWorkingSetSize as i64)
}

fn cpu_secs() -> f64 {
    usage().0
}

fn dir_bytes(p: &std::path::Path) -> u64 {
    let mut n = 0;
    if let Ok(rd) = std::fs::read_dir(p) {
        for e in rd.flatten() {
            let m = e.metadata().unwrap();
            n += if m.is_dir() {
                dir_bytes(&e.path())
            } else {
                m.len()
            };
        }
    }
    n
}

/// The bytes the journal's lines give to a writer's view (`SignedOp::view`):
/// for each line holding one, its `,"view":` key and its value as written,
/// counted from the file itself, beside the file's own length (arch-view (a)).
fn view_bytes(group_dir: &std::path::Path) -> (u64, u64) {
    let text = std::fs::read_to_string(group_dir.join("ring_oplog.jsonl")).unwrap();
    let view = text
        .lines()
        .filter_map(|l| {
            serde_json::from_str::<serde_json::Value>(l)
                .ok()?
                .get("view")
                .cloned()
        })
        .map(|v| (",\"view\":".len() + serde_json::to_string(&v).unwrap().len()) as u64)
        .sum();
    (view, text.len() as u64)
}

/// An expense-sized act: about two hundred bytes of payload.
fn act(i: usize) -> RailAct {
    RailAct::Record {
        payload: Payload::new(serde_json::json!({
            "kind": "scale",
            "i": i,
            "amount_cents": 4720,
            "note": "propane for the house, split four ways, with a sentence of context"
        }))
        .unwrap(),
    }
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

/// Every act any node holds, ingested by every node: a converged group
/// without paying a round per member to reach it. The rounds measured
/// afterwards are the steady state, not the catch-up.
async fn converge(nodes: &[Node]) {
    let mut all = Vec::new();
    for n in nodes {
        let (ops, more) = n
            .rail()
            .ops_missing_from_within(GROUP, &Digest::default(), usize::MAX)
            .unwrap();
        assert!(!more, "an unbounded budget leaves nothing behind");
        all.extend(ops);
    }
    let all = Arc::new(all);
    let mut ingests = Vec::new();
    for n in nodes {
        let rail = n.rail().clone();
        let all = all.clone();
        ingests.push(tokio::task::spawn_blocking(move || {
            rail.ingest_all(GROUP, &all).unwrap();
        }));
    }
    for i in ingests {
        i.await.unwrap();
    }
}

/// What a fold's debug line says of it.
#[derive(Clone, Copy)]
enum Says {
    /// Its words name a read of the whole journal.
    Rebuilt,
    /// Its words name an answer from a kept fold, the journal unread.
    Kept,
    /// It carries `restarted`: true when the fold began again from the top.
    Restarted,
}

/// Each fold of a group's journal a round pays for, by the line it traces
/// in svrngs-runtime: the write index (journal.rs `Held::catch_up`, which
/// the digest is now caught up by too, so it counts every catch-up,
/// whatever asked for it), the digest (`RingJournal::digest`, and the
/// offer's own catch-up of it), the offer
/// (`RingJournal::ops_missing_from_within`, its three lines: answered from
/// the whole log, unread, or from the one kept for the peer's digest) and
/// the register (register.rs
/// `RingRail::standing`, its two lines: folded from the acts that move
/// membership, or answered from the standing kept since).
const FOLDS: [(&str, &str, Says); 7] = [
    (
        "write_index",
        "ring rail: write index caught up with the log",
        Says::Restarted,
    ),
    (
        "digest",
        "ring rail: digest caught up with the log",
        Says::Restarted,
    ),
    (
        "offer",
        "ring rail: offer folded from the whole log",
        Says::Rebuilt,
    ),
    (
        "offer",
        "ring rail: offer answered unread, the peer's digest is ours",
        Says::Kept,
    ),
    (
        "offer",
        "ring rail: offer answered from the one kept for this digest",
        Says::Kept,
    ),
    (
        "register",
        "register: standing read from the seed and the group's acts",
        Says::Rebuilt,
    ),
    (
        "register",
        "register: standing answered from the kept fold, no act that moves it since",
        Says::Kept,
    ),
];

/// The targets those lines and the round's membership line are traced at,
/// and the sync route's ([`SYNCED`]).
const TARGETS: [&str; 5] = [
    "svrngs_runtime::journal",
    "register",
    "svrngs_node::ring_sync",
    "transport",
    "rails",
];

/// The line the sync route traces for each call it answers (ring_routes.rs
/// `ring_sync`): each call carries the caller's digest and its answer this
/// copy's, so two digests are encoded for each.
const SYNCED: &str = "ring sync: exchange";

/// Digests encoded since the last [`take_digests`], two for each line at
/// [`SYNCED`].
static DIGESTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The line a request to a computer traces before it goes, on the
/// connection kept to it or one dialled (iroh.rs `kept`): with every round
/// stopped, one for each computer a lends read asks (C1, the group of 25).
const ASKED: &str = "iroh: a request on the connection kept to it, else on one dialled (#178)";

/// Requests traced at [`ASKED`] since the last [`take_asks`].
static ASKS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The line the round traces once it has listed its members and before it
/// dials any (ring_sync.rs `run_one_round`), where the hand count kills one.
const LISTED: &str = "ring sync: round membership";

/// Kept and rebuilt, per fold, since the last [`take_folds`].
static FOLDED: Mutex<BTreeMap<&str, (usize, usize)>> = Mutex::new(BTreeMap::new());

/// A round to hold at [`LISTED`]: it says so on `listed`, then waits for
/// `resume`.
struct Hold {
    listed: mpsc::Sender<()>,
    resume: mpsc::Receiver<()>,
}

static HOLD: Mutex<Option<Hold>> = Mutex::new(None);

/// One instrument reading at a time: the counts are the process's.
static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The line an exchange that failed traces, with its `detail` (ring_sync.rs
/// `exchange_with`): which of a dial past its cap ("not answered within
/// 4s") and an answer too slow ("no whole answer within 10s") it was, kept
/// so a reading tells asleep from late.
const FAILED: &str = "ring sync: exchange failed, so the member is unreachable this round";

/// Each [`FAILED`] line's detail since the last [`take_failures`].
static FAILURES: Mutex<Vec<String>> = Mutex::new(Vec::new());

#[derive(Default)]
struct Line {
    message: String,
    restarted: Option<bool>,
    detail: Option<String>,
}

impl Visit for Line {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        match field.name() {
            "message" => self.message = format!("{value:?}"),
            "detail" => self.detail = Some(format!("{value:?}")),
            _ => {}
        }
    }
    fn record_str(&mut self, field: &Field, value: &str) {
        match field.name() {
            "message" => self.message = value.to_string(),
            "detail" => self.detail = Some(value.to_string()),
            _ => {}
        }
    }
    fn record_bool(&mut self, field: &Field, value: bool) {
        if field.name() == "restarted" {
            self.restarted = Some(value);
        }
    }
}

struct Counter;

impl<S: tracing::Subscriber> Layer<S> for Counter {
    fn register_callsite(&self, meta: &'static Metadata<'static>) -> Interest {
        if meta.is_event() && TARGETS.contains(&meta.target()) {
            Interest::always()
        } else {
            Interest::never()
        }
    }

    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let mut line = Line::default();
        event.record(&mut line);
        if line.message == ASKED {
            ASKS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            return;
        }
        if line.message == FAILED {
            let detail = line
                .detail
                .expect("a failed exchange's line carries its detail");
            FAILURES.lock().unwrap().push(detail);
            return;
        }
        if line.message == SYNCED {
            DIGESTS.fetch_add(2, std::sync::atomic::Ordering::SeqCst);
            return;
        }
        if line.message == LISTED {
            if let Some(hold) = HOLD.lock().unwrap().take() {
                hold.listed.send(()).unwrap();
                hold.resume
                    .recv_timeout(Duration::from_secs(60))
                    .expect("the held round is resumed within a minute");
            }
            return;
        }
        let Some((fold, _, says)) = FOLDS.iter().find(|(_, m, _)| *m == line.message) else {
            return;
        };
        let kept = match says {
            Says::Rebuilt => false,
            Says::Kept => true,
            Says::Restarted => !line
                .restarted
                .expect("a caught-up fold's line carries `restarted`"),
        };
        let mut folded = FOLDED.lock().unwrap();
        let n = folded.entry(fold).or_default();
        if kept {
            n.0 += 1;
        } else {
            n.1 += 1;
        }
    }
}

fn count_folds() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        tracing::subscriber::set_global_default(tracing_subscriber::registry().with(Counter))
            .expect("the instrument's counter is the process's one subscriber");
    });
}

fn take_folds() -> BTreeMap<&'static str, (usize, usize)> {
    std::mem::take(&mut *FOLDED.lock().unwrap())
}

fn take_asks() -> usize {
    ASKS.swap(0, std::sync::atomic::Ordering::SeqCst)
}

fn take_failures() -> Vec<String> {
    std::mem::take(&mut *FAILURES.lock().unwrap())
}

/// Every computer's round once, all at once, each loop stopped, so every
/// pair holds the connection a running group keeps (iroh.rs `kept`), and the
/// counts it took are dropped: a reading after it is what a write costs, and
/// first contact (dials, handshakes, each member's `admit_dialer`) is a
/// reading of its own, never inside it. Not for the hand count, whose
/// count includes each member's `admit_dialer`. Every round reaches every
/// member and moves nothing, or nothing after it is a reading.
async fn warm(nodes: &[Node]) {
    let outs = n0_future::join_all(nodes.iter().map(|n| n.round())).await;
    for out in outs {
        assert_eq!(
            (out.peers_reached, out.ops_pulled + out.ops_pushed),
            (nodes.len() - 1, 0),
            "the warm-up round reached every member and moved nothing: {out:?}"
        );
    }
    take_folds();
    take_asks();
    take_failures();
    take_digests();
}

/// One write reaching everyone, as a running group reacts to it: node 0
/// commits one act, then steps of rounds, each of every computer whose
/// journal changed in the step before, all at once, as a change wakes that
/// computer's own round (node.rs `on_write`, the nudge), until a step
/// changes no journal. Steps stand in for the loops, so the reading is the
/// same on every run: a test waits on rounds, never a time.
///
/// Counted over the steps: `steps`, `exchanges` (each round's members
/// dialled), `posts` (every request, [`ASKED`]), `digests` ([`SYNCED`]),
/// `whole_offers` (offers read
/// from the whole journal, [`FOLDS`]), `bytes` and `dials` (every endpoint's
/// IP bytes sent and connections opened, [`wire`]), `failed` (each failed
/// exchange's detail), `folds`, `wall_s` and `cpu_s`. Its one claim, the
/// caller's to assert: `dials` is 0, after [`warm`].
async fn a_write(nodes: &[Node]) -> serde_json::Value {
    take_folds();
    take_asks();
    take_failures();
    take_digests();
    let digests = || -> Vec<Digest> {
        nodes
            .iter()
            .map(|n| n.rail().digest(GROUP).unwrap())
            .collect()
    };
    let (w, c, t) = (wire(nodes), cpu_secs(), Instant::now());
    nodes[0]
        .rail()
        .commit(GROUP, &Batch(vec![act(usize::MAX)]))
        .unwrap()
        .unwrap();
    let (mut held, mut woken, mut steps, mut exchanges) = (digests(), vec![0], 0, 0);
    while !woken.is_empty() {
        steps += 1;
        assert!(
            steps <= nodes.len(),
            "a write still moving after {} steps",
            nodes.len()
        );
        let outs = n0_future::join_all(woken.iter().map(|&i| nodes[i].round())).await;
        exchanges += (outs.iter())
            .map(|o| o.peers_reached + o.peers_refused + not_reached(o))
            .sum::<usize>();
        let now = digests();
        woken = (0..nodes.len()).filter(|&i| now[i] != held[i]).collect();
        held = now;
    }
    let (wall_s, cpu_s, after) = (t.elapsed().as_secs_f64(), cpu_secs() - c, wire(nodes));
    let folds = take_folds();
    serde_json::json!({
        "steps": steps, "exchanges": exchanges, "posts": take_asks(), "digests": take_digests(),
        "whole_offers": folds.get("offer").map_or(0, |f| f.1),
        "bytes": after.0 - w.0, "dials": after.1 - w.1,
        "failed": take_failures(), "folds": folds,
        "wall_s": wall_s, "cpu_s": cpu_s,
    })
}

/// The exchanges of a round that reached nobody: asleep, late, unreached,
/// and stopped here.
fn not_reached(o: &RoundOutcome) -> usize {
    o.peers_asleep + o.peers_late + o.peers_unreached + o.failed_here
}

fn take_digests() -> usize {
    DIGESTS.swap(0, std::sync::atomic::Ordering::SeqCst)
}

/// One round's own account of what it cost.
struct Cost {
    wall_s: f64,
    cpu_s: f64,
    out: svrngs_node::ring_sync::RoundOutcome,
    folds: BTreeMap<&'static str, (usize, usize)>,
    /// Each failed exchange's detail ([`FAILED`]).
    failed: Vec<String>,
    digests: usize,
}

impl Cost {
    /// [`Self::account`] with each failed exchange's detail, as a reading
    /// prints it; the account alone is what a check compares.
    fn reading(&self) -> serde_json::Value {
        let mut r = self.account();
        r["failed"] = self.failed.clone().into();
        r
    }

    /// Every member the round offered the group to is dialled, and lands in
    /// exactly one of reached, refused, asleep, late, unreached and failed
    /// here (ring_sync.rs `run_one_round`, the end of its peer loop).
    fn account(&self) -> serde_json::Value {
        let o = &self.out;
        serde_json::json!({
            "dialled": o.peers_reached + o.peers_refused + not_reached(o),
            "reached": o.peers_reached,
            "asleep": o.peers_asleep,
            "late": o.peers_late,
            "unreached": o.peers_unreached,
            "failed_here": o.failed_here,
            "refused": o.peers_refused,
            "acts_moved": o.ops_pulled + o.ops_pushed,
            // Encoded for the sync route's calls, on either side
            // ([`SYNCED`]): none where every member's ask says "same".
            "digests": self.digests,
            "cpu_s": self.cpu_s,
            "wall_s": self.wall_s,
            // Every fold, its lines counted: a fold that traced no line in
            // this round reads kept 0, rebuilt 0. A fold with two lines is
            // named twice, and answers the same both times.
            "folds": FOLDS.iter()
                .map(|(f, _, _)| {
                    let (kept, rebuilt) = self.folds.get(f).copied().unwrap_or_default();
                    (f.to_string(), serde_json::json!({"kept": kept, "rebuilt": rebuilt}))
                })
                .collect::<serde_json::Map<_, _>>(),
        })
    }
}

async fn timed_round(node: &Node) -> Cost {
    take_folds();
    take_failures();
    take_digests();
    let (c, t) = (cpu_secs(), Instant::now());
    let out = tokio::time::timeout(Duration::from_secs(3600), node.round())
        .await
        .expect("a round finishes within the hour");
    let (wall_s, cpu_s) = (t.elapsed().as_secs_f64(), cpu_secs() - c);
    Cost {
        wall_s,
        cpu_s,
        out,
        folds: take_folds(),
        failed: take_failures(),
        digests: take_digests(),
    }
}

/// Member `i`'s computer over `dir`, keyed by seed `i + 1`, no relay, its
/// own round once now and then a day apart.
async fn start_node(i: usize, dir: &std::path::Path) -> Node {
    let no_relay = RelayConfig {
        relay_urls: Vec::new(),
        n0_services: false,
        loopback_only: false,
    };
    Node::start_every(
        (dir.to_path_buf(), Some(dir.join("svrngs"))),
        signing(i as u8 + 1),
        &no_relay,
        &[],
        |_| Ok(None),
        "127.0.0.1:0".parse().unwrap(),
        A_DAY,
    )
    .await
    .expect("a node starts")
}

/// The group's seed: member 0's key alone, as `p1`.
fn founded() -> Roster {
    Roster::new(
        [(Person::parse("p1").unwrap(), vec![actor_of(&signing(1))])]
            .into_iter()
            .collect(),
    )
}

/// Seed `a`'s lookup with `b`'s loopback addresses, `b` being member `k`.
fn know(a: &Node, k: usize, b: &Node) {
    a.transport()
        .add_known_peer(key(k as u8 + 1), loopback_sockets(b.endpoint()));
}

/// A converged group of `members` real nodes, `acts` record acts written
/// in equal shares, with background sync stopped before setup writes.
async fn stand_up(members: usize, acts: usize) -> (Vec<tempfile::TempDir>, Vec<Node>) {
    let dirs: Vec<_> = (0..members).map(|_| tempfile::tempdir().unwrap()).collect();
    let mut nodes = Vec::new();
    for (i, d) in dirs.iter().enumerate() {
        nodes.push(start_node(i, d.path()).await);
        nodes.last().unwrap().stop_sync();
    }
    for node in &nodes {
        node.rail().set_seed(GROUP, &founded()).unwrap();
    }
    for i in 2..=members {
        let person = format!("p{i}");
        svrngs_core::tests_support::let_in_by(GROUP, &signing(i as u8), &person, |act| {
            nodes[0]
                .rail()
                .commit(GROUP, &Batch(vec![act]))
                .unwrap()
                .unwrap()
                .lines()[0]
                .id
                .clone()
        });
    }
    for (i, a) in nodes.iter().enumerate() {
        for (k, b) in nodes.iter().enumerate() {
            if i != k {
                know(a, k, b);
            }
        }
    }
    converge(&nodes).await;
    // One act each, converged, so every member has written before the rest.
    for (i, node) in nodes.iter().enumerate() {
        node.rail()
            .commit(GROUP, &Batch(vec![act(i)]))
            .unwrap()
            .unwrap();
    }
    converge(&nodes).await;
    let share = acts / members;
    let mut writes = Vec::new();
    for node in &nodes {
        let rail = node.rail().clone();
        writes.push(tokio::task::spawn_blocking(move || {
            let mut left = share;
            while left > 0 {
                // One commit per five hundred: a batch shares one stamp, so
                // writing fast does not run the clock ahead (DESIGN §6).
                let k = left.min(500);
                rail.commit(GROUP, &Batch((0..k).map(act).collect()))
                    .unwrap()
                    .unwrap();
                left -= k;
            }
        }));
    }
    for w in writes {
        w.await.unwrap();
    }
    // Where the group meets (relay fallbacks), which its computer writes on
    // its first round (node.rs `cut_over`), written here so the rounds
    // measured below are a group's past its first: none of them writes or
    // moves any.
    let meets = svrngs_core::MeetsAt(Default::default());
    nodes[0].rail().commit(GROUP, &meets).unwrap().unwrap();
    converge(&nodes).await;
    let digest = nodes[0].rail().digest(GROUP).unwrap();
    for node in &nodes[1..] {
        assert_eq!(
            node.rail().digest(GROUP).unwrap(),
            digest,
            "every copy holds the same journal before anything is measured"
        );
    }
    (dirs, nodes)
}

/// Three rounds of node 0 with nothing to move that each reached every
/// member: their wall and processor times, and the last one's cost. A
/// round that did not reach every member (a dial past its own bound on a
/// loaded host) is no idle round, so it is no reading: it is said and
/// another runs, until three have reached everyone, inside
/// [`timing::HANG_GUARD`]. An idle round that moved an act fails: the
/// group was converged before it (`stand_up`), so nothing was there to move.
async fn idle_rounds(nodes: &[Node]) -> (Vec<f64>, Vec<f64>, Cost) {
    let (mut wall, mut cpu, mut last) = (Vec::new(), Vec::new(), None);
    let began = Instant::now();
    while wall.len() < 3 {
        let cost = timed_round(&nodes[0]).await;
        let out = &cost.out;
        assert_eq!(
            out.ops_pulled + out.ops_pushed,
            0,
            "an idle round moved acts: {out:?}"
        );
        if out.peers_reached != nodes.len() - 1 {
            assert!(
                began.elapsed() < timing::HANG_GUARD,
                "no three idle rounds reached every member within the hang guard; the last \
                 reached {} of {}: {out:?}",
                out.peers_reached,
                nodes.len() - 1
            );
            println!("an idle round reached fewer than every member, so another runs: {out:?}");
            continue;
        }
        wall.push(cost.wall_s);
        cpu.push(cost.cpu_s);
        last = Some(cost);
    }
    (wall, cpu, last.expect("three idle rounds ran"))
}

/// The ceiling (DESIGN §5, "The canaries"; PLAN §4, "The ceiling"): at 25
/// members and 10,000 acts an idle round costs under this much processor:
/// the line its readings are said against, never a verdict (the
/// operator's ruling, 2026-11-30: no test fails on a time load can move).
/// Load only adds processor time, so the cheapest reading after the first
/// is the round's own; over the line, the `CEILING` line says WARNING.
const CEILING_CPU_S: f64 = 0.1;

/// The idle round's account at 25 x 10,000, the ceiling's claim that load
/// cannot move: every member dialled and reached, no act moved, and every
/// fold answered from its kept fold, none read from the top. Each count
/// stands in for a cost the ceiling's history paid (the module docs,
/// ceiling-2 to ceiling-4):
/// - `digests` 0: every exchange is its ask, which each member answers
///   "same" (ring_sync.rs `same`), so no call of the sync route is made and
///   no digest is encoded. 48 before the ask, two a call, one call an
///   exchange.
/// - `digest` kept 49, rebuilt 0: two catch-ups an exchange, the hash
///   asked and the hash answered (journal.rs `RingJournal::same`), and one
///   for the app databases' layout (carried.rs `Folders::kept`). 97 before
///   the ask, four an exchange. Rebuilt 48 was ceiling-2's digest read
///   whole on each exchange, 73.1 s at `15a9de7`.
/// - `offer` kept 0, rebuilt 0: no offer is made. 48 before the ask, two an
///   exchange, each answered unread. Rebuilt 48 was ceiling-2's offers read
///   whole, part of the same 73 s.
/// - `register` kept 28, rebuilt 0: one a member, its ask's standing check
///   (ring_routes.rs `ring_same`), which the sync route's was before, and
///   the round's own four before it dials. Rebuilt 26 was ceiling-4's
///   register read whole, 5.66 s of processor where kept it is 0.0098 s.
/// - `write_index` kept 104, rebuilt 0: the catch-up under every read
///   above and the round's other reads of the record, 152 before the ask,
///   48 fewer digest catch-ups. A catch-up that restarts from the top reads
///   the whole journal again.
///
/// ceiling-3's signatures checked once is not in it: an idle round checks
/// none, which its offers answered unread hold. It read the same in five
/// gate runs on 2026-11-30, alone and under load (one median 0.1247 s); a
/// change to what a round reads changes it, and that commit says why.
fn the_idle_account() -> serde_json::Value {
    serde_json::json!({
        "dialled": 24, "reached": 24, "asleep": 0, "late": 0, "unreached": 0,
        "failed_here": 0, "refused": 0,
        "acts_moved": 0,
        "digests": 0,
        "folds": {
            "digest": {"kept": 49, "rebuilt": 0},
            "offer": {"kept": 0, "rebuilt": 0},
            "register": {"kept": 28, "rebuilt": 0},
            "write_index": {"kept": 104, "rebuilt": 0},
        },
    })
}

/// The ceiling's canary (ceiling-4), the one scale number
/// `scripts/check.sh` holds, run there by name, in release. It fails on
/// the idle round's account ([`the_idle_account`]), which no load moves.
/// Its processor time is a reading on its `CEILING` line, against
/// [`CEILING_CPU_S`]: the median of three and the cheapest after the first
/// (a warm-up that folds each register once), said WARNING over the line,
/// never failed. Processor, not wall time: an asleep member's ten-second
/// timeout is its own dial's, the others dialled beside it
/// (asleep-1-none-held). Only rounds that reached every member are read
/// ([`idle_rounds`]).
#[tokio::test(flavor = "multi_thread", worker_threads = 12)]
#[ignore = "the ceiling's canary: run by name, in release, by scripts/check.sh"]
async fn an_idle_round_is_under_the_ceiling() {
    let _alone = ONE_AT_A_TIME.lock().await;
    count_folds();
    let (_dirs, nodes) = stand_up(25, 10_000).await;
    let (_, cpu, last) = idle_rounds(&nodes).await;
    let idle = median(cpu.clone());
    let cheapest = cpu[1..].iter().copied().fold(f64::INFINITY, f64::min);
    let warning = if cheapest >= CEILING_CPU_S {
        "; WARNING: the cheapest is over the ceiling, so the round itself may cost more than it"
    } else if idle >= CEILING_CPU_S {
        "; WARNING: the median is over the ceiling and the cheapest under it, \
         so load on this computer moved the reading"
    } else {
        ""
    };
    let mut account = last.account();
    println!(
        "CEILING idle round at 25 x 10,000: {idle:.4} s of processor, the median of {cpu:?}, \
         the cheapest after the first {cheapest:.4} s, against {CEILING_CPU_S} s{warning}; \
         the last round's account {account}"
    );
    for timed in ["cpu_s", "wall_s"] {
        account.as_object_mut().unwrap().remove(timed);
    }
    assert_eq!(
        account,
        the_idle_account(),
        "the idle round's account at 25 x 10,000 against the one every run reads"
    );
    for node in &nodes {
        node.endpoint().close().await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 12)]
#[ignore = "an instrument, not a check: run by hand, in release (see the module docs)"]
async fn scale() {
    let _alone = ONE_AT_A_TIME.lock().await;
    count_folds();
    let members = setting("SVRNGS_SCALE_MEMBERS", 5);
    let acts = setting("SVRNGS_SCALE_ACTS", 1000);
    let asleep = setting("SVRNGS_SCALE_ASLEEP", 0).min(members - 1);
    assert!(
        (2..=250).contains(&members),
        "a key per member is seeded from one byte"
    );
    let started = Instant::now();
    let (_dirs, nodes) = stand_up(members, acts).await;
    let digest = nodes[0].rail().digest(GROUP).unwrap();
    let setup_s = started.elapsed().as_secs_f64();

    let (held, _) = nodes[0]
        .rail()
        .ops_missing_from_within(GROUP, &Digest::default(), usize::MAX)
        .unwrap();
    let journal_acts = held.len();
    let journal_bytes = dir_bytes(&nodes[0].rail().group_dir(GROUP).unwrap());
    let (view_bytes, oplog_bytes) = view_bytes(&nodes[0].rail().group_dir(GROUP).unwrap());
    let digest_bytes = serde_json::to_vec(&digest).unwrap().len();
    // First contact, then one write reaching everyone as a running group
    // reacts to it: the per-write reading, whose one claim is that it dials
    // nobody new, so first contact is never in a write's cost.
    warm(&nodes).await;
    let write = a_write(&nodes).await;
    assert_eq!(
        write["dials"], 0,
        "the per-write reading dialled after the warm-up: {write}"
    );
    let digest_pass_s = median(
        (0..5)
            .map(|_| {
                let t = Instant::now();
                nodes[0].rail().digest(GROUP).unwrap();
                t.elapsed().as_secs_f64()
            })
            .collect(),
    );
    let append_s = median(
        (0..5)
            .map(|i| {
                let t = Instant::now();
                nodes[0]
                    .rail()
                    .commit(GROUP, &Batch(vec![act(i)]))
                    .unwrap()
                    .unwrap();
                t.elapsed().as_secs_f64()
            })
            .collect(),
    );
    // The five appends put node 0 ahead: its next round is one write
    // reaching everyone.
    let push = timed_round(&nodes[0]).await;

    let (idle_wall, idle_cpu, idle) = idle_rounds(&nodes).await;
    // What the process spends with no round running, every node idle: a
    // round's processor reading includes it for as long as the round takes.
    let c = cpu_secs();
    tokio::time::sleep(Duration::from_secs(2)).await;
    let quiet_cpu_per_s = (cpu_secs() - c) / 2.0;

    let mut asleep_round = None;
    let mut rounds = serde_json::json!({
        "push": push.reading(),
        "idle": idle.reading(),
    });
    if asleep > 0 {
        for node in &nodes[members - asleep..] {
            node.endpoint().close().await;
        }
        let cost = timed_round(&nodes[0]).await;
        asleep_round = Some((cost.wall_s, not_reached(&cost.out)));
        rounds["asleep"] = cost.reading();
    }

    println!(
        "SCALE {}",
        serde_json::json!({
            "members": members, "acts": acts, "asleep": asleep,
            "setup_s": setup_s,
            "journal_acts": journal_acts,
            "journal_bytes": journal_bytes,
            "bytes_per_act": journal_bytes as f64 / journal_acts as f64,
            "oplog_bytes": oplog_bytes,
            "view_bytes": view_bytes,
            "view_share": view_bytes as f64 / oplog_bytes as f64,
            "digest_bytes": digest_bytes,
            "digest_pass_s": digest_pass_s,
            "append_s": append_s,
            "push_round_s": push.wall_s,
            "push_pushed": push.out.ops_pushed,
            "idle_round_wall_s": median(idle_wall),
            "idle_round_cpu_s": median(idle_cpu),
            "quiet_cpu_per_s": quiet_cpu_per_s,
            "asleep_round": asleep_round,
            "rounds": rounds,
            "write": write,
            "max_rss": usage().1,
        })
    );
    for node in &nodes[..members - asleep] {
        node.endpoint().close().await;
    }
}

/// The account against a count made by hand from the code, on a round
/// small enough to count: four members, node 0 two acts ahead, and member
/// 3 killed after the round has listed it and before anything is dialled,
/// so the round dials a member that was awake when it began.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_account_matches_a_hand_count() {
    let _alone = ONE_AT_A_TIME.lock().await;
    count_folds();
    let (_dirs, nodes) = stand_up(4, 8).await;
    nodes[0]
        .rail()
        .commit(GROUP, &Batch(vec![act(100), act(101)]))
        .unwrap()
        .unwrap();

    // The killer runs on a worker; the round runs here and is held at its
    // membership line until member 3's computer is shut.
    let (listed_tx, listed) = mpsc::channel();
    let (resume, resume_rx) = mpsc::channel();
    *HOLD.lock().unwrap() = Some(Hold {
        listed: listed_tx,
        resume: resume_rx,
    });
    let doomed = nodes[3].endpoint().clone();
    let killer = tokio::spawn(async move {
        tokio::task::spawn_blocking(move || listed.recv())
            .await
            .unwrap()
            .expect("the round lists its members");
        doomed.close().await;
        resume.send(()).unwrap();
    });
    let cost = timed_round(&nodes[0]).await;
    killer.await.unwrap();
    assert!(
        HOLD.lock().unwrap().is_none(),
        "the round passed its membership line, so member 3 was killed mid-round"
    );

    let mut account = cost.account();
    let (cpu_s, wall_s) = (account["cpu_s"].take(), account["wall_s"].take());
    assert!(
        cpu_s.as_f64().unwrap() > 0.0 && wall_s.as_f64().unwrap() > 0.0,
        "{account}"
    );
    // Counted by hand. Each reached member (1 and 2) is asked first whether
    // it holds the same lines (ring_sync.rs `same`), since node 0's first
    // post gives nothing, and answers no, node 0 two acts ahead; then takes
    // two posts (ring_sync.rs `exchange`): to the first, empty, it answers
    // with node 0's six acts it holds, node 0's window travelling whole
    // because node 0's head is past its mark (svrngs-core sync.rs
    // `ops_missing_from_within`, "a mismatching window travels as one atomic
    // per-actor unit"), which node 0 already holds; the second pushes node
    // 0's two new acts, and is not asked first, as it gives; its answer,
    // nothing pulled and nothing left to offer, ends the exchange. Member 3
    // fails at its ask.
    // Every fold below is kept: each node's journal index was caught up by
    // `stand_up`'s last digests, node 0's again after its two acts, and
    // nothing replaces a file. An empty ingest returns before it folds.
    // - digests: each member answers 2 posts, each with a digest asked and
    //   a digest answered: 2 x 2 x 2 = 8, as before the ask.
    // - digest: node 0 asks its hash before the first post (journal.rs
    //   `RingJournal::same`, traced as the digest's catch-up) and its digest
    //   before each post, 3 per reached member, and its hash for member 3,
    //   1; each member answers the ask with its hash and each of its 2
    //   posts with its digest (`answer`), 3; and every offer below catches
    //   it up first (journal.rs `ops_missing_from_within`): 3 x 2 + 1 +
    //   3 x 2 + 8 = 21; and node 0's layout of the group, read once before
    //   it dials, for the app databases it keeps (carried.rs
    //   `Folders::kept`), 1: 22. 18 before the ask, its two hashes a member.
    // - offer: node 0 once a post and each member once a post, 2 each per
    //   reached member. Unread when the peer's digest is ours: node 0's
    //   after the push's answer, and the member's at post 2, once node 0's
    //   two acts landed, 2 x 2; read whole at post 1, the digests apart,
    //   each member's once and node 0's once: members 1 and 2 present node
    //   0 one digest, and no line enters node 0 between, so its second is
    //   answered from the one it kept (journal.rs `Derived::offer`): kept
    //   2 x 2 + 1, rebuilt 2 + 1. The ask reads no offer.
    // - write_index: every digest catch-up above, 21, the ingests that
    //   fold: node 0 finds the six acts held, once per reached member
    //   (`ingest_all`); each reached member catches up before and after
    //   landing the two (`ingest_all`, `Held::after_write`): 21 + 2 + 2 x 2
    //   = 27; every register read below catches up first
    //   (journal.rs `RingJournal::folded`), 11; node 0's question of
    //   whether the group says where it meets (node.rs `cut_over`), 1; its two
    //   questions of where the group meets (group.rs `meeting`), once for
    //   its endpoint at the round's start and once to dial it (relay
    //   fallbacks), 2; and its read of the record, after each reached
    //   member's exchange, that the member's app databases are judged by
    //   (ring_sync.rs `states`, `bound`), with none kept here posting
    //   nothing, 2; and the digest and the register read before it dials,
    //   which app databases it keeps (carried.rs `Folders::kept`), 2; and
    //   that layout read, stale since node 0's two acts moved its digest,
    //   reading the admission (folder.rs `layout`), which catches up before
    //   it answers from the kept fold (journal.rs `RingJournal::admission`),
    //   1, once at the round's start, before any dial: 46.
    //   40 before the ask: its two hashes and one standing check a member.
    // - register: node 0 asks whether its group already names its relay
    //   before it dials (ring_sync.rs `run_one_round`, `Host::say_relay`:
    //   it does, so no `RelayAt` is committed), lists its members (node.rs
    //   `standings`), offers the group to them (`run_one_round`) and asks
    //   whether it stands there to keep its app databases (`Folders::kept`);
    //   each member admits node 0's one connection (node.rs `admit_dialer`)
    //   and checks the ask (ring_routes.rs `ring_same`) and each of 2 posts
    //   (ring_routes.rs `standing_asker`): 4 + (1 + 3) x 2 = 12. Each
    //   member's first read folds (nothing asked its register before the
    //   round), and node 0's was folded before its first by `cut_over`'s
    //   read of the whole register, which traces no line counted here. A
    //   post's check runs before its ingest (ring_routes.rs `ring_sync`), so
    //   all three of a member's see the journal before the push, and the
    //   refold the two records make falls to the member's next reader,
    //   outside this round: node 0's 4 kept, each member's admit rebuilt and
    //   its ask and posts 1 and 2 kept: kept 4 + 3 x 2, rebuilt 2. 8 and 2
    //   before the ask.
    let hand = serde_json::json!({
        "dialled": 3, "reached": 2, "asleep": 1, "late": 0, "unreached": 0,
        "failed_here": 0, "refused": 0,
        "acts_moved": 4,
        "digests": 8,
        "cpu_s": null, "wall_s": null,
        "folds": {
            "write_index": {"kept": 46, "rebuilt": 0},
            "digest": {"kept": 22, "rebuilt": 0},
            "offer": {"kept": 5, "rebuilt": 3},
            "register": {"kept": 10, "rebuilt": 2},
        },
    });
    // Member 3, its endpoint closed, never answers its dial: asleep, the
    // dial's cap and the held handshake's idle timer being one cap (iroh.rs
    // `not_dialled`). On a mismatch the reading says each failure's detail.
    assert_eq!(
        account,
        hand,
        "the round's account against the hand count; its reading: {}",
        cost.reading()
    );
    for node in &nodes[..3] {
        node.endpoint().close().await;
    }
}

// ── The ring instrument: a join, a lends read and a wake at N (ring25) ──

/// How many steps of rounds a join is given to reach everyone awake before
/// the reading says it did not.
const RING_STEPS: usize = 3;

/// N and k from the environment, k capped at the members neither
/// admitting nor joining.
fn ring_settings() -> (usize, usize) {
    let n = setting("SVRNGS_RING_MEMBERS", 3);
    assert!(
        (3..=250).contains(&n),
        "a ring needs an admitter, a joiner and one more"
    );
    (n, setting("SVRNGS_RING_ASLEEP", 0).min(n - 2))
}

/// Bytes every endpoint has sent over IP, and the connections each has
/// opened, summed over `nodes`: the group's wire, both sides of every
/// exchange, from iroh's own counters (iroh 1.4.2
/// `socket/transports/ip.rs:343`, `socket/remote_map/remote_state.rs:393`).
fn wire(nodes: &[Node]) -> (u64, u64) {
    (nodes.iter()).fold((0, 0), |(b, c), n| {
        let m = &n.endpoint().metrics().socket;
        (
            b + m.send_ipv4.get() + m.send_ipv6.get(),
            c + m.num_conns_opened.get(),
        )
    })
}

/// Where `node` is dialled on loopback.
fn addr_of(node: &Node) -> svrngs_node::iroh::EndpointAddr {
    let mut at = svrngs_node::iroh::EndpointAddr::new(node.endpoint().id());
    for sock in loopback_sockets(node.endpoint()) {
        at = at.with_ip_addr(sock);
    }
    at
}

/// One lends read by `reader`: its lists counted, its wall and processor
/// time, and the group's wire it cost. `asks` is the computers it dialled,
/// one per other key standing (node.rs `lends_in`); `answered`, those in
/// no list.
async fn lends_read(nodes: &[Node], reader: usize) -> (serde_json::Value, Lends) {
    let (w, c, t) = (wire(nodes), cpu_secs(), Instant::now());
    let lends = nodes[reader].lends().await;
    let (wall_s, cpu_s, after) = (t.elapsed().as_secs_f64(), cpu_secs() - c, wire(nodes));
    let u = &lends.unlisted;
    let standings = nodes[reader].rail().standings().unwrap_or_default();
    let asks = (standings.iter()).find_map(|(ns, m)| (ns == GROUP).then(|| m.len() - 1));
    let unlisted = u.unanswered.len() + u.unheard.len() + u.refused.len() + u.older.len();
    let read = serde_json::json!({
        "asks": asks,
        "answered": asks.map(|a| a - unlisted),
        "unheard": u.unheard.len(), "unanswered": u.unanswered.len(),
        "unanswered_people": u.unanswered,
        "refused": u.refused.len(), "older": u.older.len(),
        "lent": lends.lent.len(),
        "bytes": after.0 - w.0, "conns": after.1 - w.1,
        "wall_s": wall_s, "cpu_s": cpu_s,
    });
    (read, lends)
}

/// Whether `s`, a step of computer `who`'s round alone, reached fewer
/// awake computers than it dialled: its reached and refused, each an
/// answer, short of every one but `who` up in `awake`. How an asleep one
/// stopped is not read: a computer just woken holds no address for one it
/// has not heard since (iroh.rs `endpoint_addr_for`, `NoPath`), so its dial
/// stops unreached, not asleep (W2's "admitter back", train/1 89946704:
/// reached 19, unreached 5). A dial past its bound (dial.rs DIAL_WITHIN,
/// 4 s) on a loaded host is a miss, and leaves that computer without what
/// the round carried, so a claim on it after that step is not judged.
fn dials_missed(s: &serde_json::Value, awake: &[bool], who: usize) -> bool {
    let up = (0..awake.len()).filter(|&i| i != who && awake[i]).count() as u64;
    let answered = ["reached", "refused"].map(|k| s[k].as_u64().unwrap_or(0));
    answered.iter().sum::<u64>() < up
}

/// [`dials_missed`] judges by whom the round reached: a woken computer's
/// dials to the asleep stopping unreached are no miss; an awake one
/// unreached, or late, is.
#[test]
fn a_round_misses_only_an_awake_computer_it_did_not_reach() {
    let awake = [true, true, true, false, false];
    let at = |reached: u64, asleep: u64, late: u64, unreached: u64| {
        serde_json::json!({"reached": reached, "refused": 0, "asleep": asleep,
            "late": late, "unreached": unreached, "failed_here": 0})
    };
    assert!(
        !dials_missed(&at(2, 2, 0, 0), &awake, 0),
        "the asleep asleep"
    );
    assert!(
        !dials_missed(&at(2, 0, 0, 2), &awake, 0),
        "the asleep unreached, as from one woken"
    );
    assert!(
        dials_missed(&at(1, 2, 0, 1), &awake, 0),
        "an awake one unreached"
    );
    assert!(
        dials_missed(&at(1, 2, 1, 0), &awake, 0),
        "an awake one late"
    );
}

/// One step: the rounds of `who`, all at once, as each computer's own clock
/// would run them; what they cost together, and how many computers but the
/// joiner (the last) hold its admission after it, `holders`, of which
/// `holders_awake` are up.
async fn step(nodes: &[Node], awake: &[bool], who: &[usize], name: &str) -> serde_json::Value {
    let joiner = actor_of(&signing(nodes.len() as u8));
    let (w, c, t) = (wire(nodes), cpu_secs(), Instant::now());
    let outs = n0_future::join_all(who.iter().map(|&i| nodes[i].round())).await;
    let (wall_s, cpu_s, after) = (t.elapsed().as_secs_f64(), cpu_secs() - c, wire(nodes));
    let sum = |f: fn(&RoundOutcome) -> usize| outs.iter().map(f).sum::<usize>();
    let holds = |i: &usize| nodes[*i].rail().standing_anywhere(&joiner).is_some();
    let holders: Vec<usize> = (0..nodes.len() - 1).filter(holds).collect();
    serde_json::json!({
        "who": name, "rounds": who.len(),
        "reached": sum(|o| o.peers_reached),
        "refused": sum(|o| o.peers_refused),
        "asleep": sum(|o| o.peers_asleep),
        "late": sum(|o| o.peers_late),
        "unreached": sum(|o| o.peers_unreached),
        "failed_here": sum(|o| o.failed_here),
        "acts_moved": sum(|o| o.ops_pulled + o.ops_pushed),
        "holders": holders.len(),
        "holders_awake": holders.iter().filter(|&&i| awake[i]).count(),
        "bytes": after.0 - w.0, "conns": after.1 - w.1,
        "wall_s": wall_s, "cpu_s": cpu_s,
    })
}

/// How many times a read is asked while an awake computer it asked is
/// `unanswered`, before the claim that read stands for is said
/// could-not-judge.
const READS: usize = 3;

/// Whether `lends` heard from every awake computer it asked: each it names
/// `unanswered` is asleep. An awake computer slower than node.rs
/// `ANSWER_WITHIN` (3 s), as one is now and then on a loaded host, is
/// named `unanswered` as an asleep one is, so that read judges nothing of
/// it. Whether it answered, and how, is an answer: `unheard`, `refused`
/// and `older` are, and a read naming them is judged.
fn heard_awake(lends: &Lends, awake: &[bool]) -> bool {
    let asleep =
        |x: &svrngs_node::node::Named| (0..awake.len()).any(|i| !awake[i] && x.person == person(i));
    lends.unlisted.unanswered.iter().all(asleep)
}

/// [`lends_read`] by `reader`, asked again, up to [`READS`] times, while an
/// awake computer is `unanswered` ([`heard_awake`]): the first read that
/// heard from every awake one, or the last one read, as `Err`, when none did.
async fn judged_read(
    nodes: &[Node],
    awake: &[bool],
    reader: usize,
) -> Result<(serde_json::Value, Lends), serde_json::Value> {
    let mut last = serde_json::Value::Null;
    for read in 1..=READS {
        let (mut r, lends) = lends_read(nodes, reader).await;
        r["read"] = read.into();
        if heard_awake(&lends, awake) {
            return Ok((r, lends));
        }
        last = r;
    }
    Err(last)
}

/// Every reader asks the whole group, but W3 and W4 judge what it learns
/// about one computer. A silent third computer cannot undo that answer.
async fn reads_about(
    nodes: &[Node],
    readers: &[usize],
    subject: usize,
) -> Result<Vec<Lends>, Vec<usize>> {
    let who = person(subject);
    let actor = actor_of(&signing(subject as u8 + 1));
    for &r in readers {
        assert!(
            nodes[r].rail().standing_anywhere(&actor).is_some(),
            "reader {r} must know {who} to ask it"
        );
    }
    let reads = n0_future::join_all(readers.iter().map(|&r| nodes[r].lends())).await;
    let (mut judged, mut unjudged) = (Vec::new(), Vec::new());
    let silent = |lends: &Lends| lends.unlisted.unanswered.iter().any(|n| n.person == who);
    for (&r, mut lends) in readers.iter().zip(reads) {
        for _ in 1..READS {
            if !silent(&lends) {
                break;
            }
            lends = nodes[r].lends().await;
        }
        if silent(&lends) {
            unjudged.push(r);
        } else {
            judged.push(lends);
        }
    }
    if unjudged.is_empty() {
        Ok(judged)
    } else {
        Err(unjudged)
    }
}

/// [`step`], then the joiner's read ([`judged_read`]), which the step
/// carries as `read`; whether the join has arrived: every other awake
/// computer answered it, so none is unheard and none awake is unanswered.
/// `None` when no read heard from every awake computer, so whether it
/// arrived is not judged.
async fn step_and_read(
    nodes: &[Node],
    awake: &[bool],
    who: &[usize],
    name: &str,
) -> (serde_json::Value, Option<bool>) {
    let mut s = step(nodes, awake, who, name).await;
    let others = awake[..nodes.len() - 1].iter().filter(|&&a| a).count();
    let heard = match judged_read(nodes, awake, nodes.len() - 1).await {
        Ok((read, _)) => {
            s["read"] = read;
            Some(s["read"]["answered"] == others)
        }
        Err(read) => {
            s["read"] = read;
            None
        }
    };
    (s, heard)
}

/// A group of `n - 1` converged members (`stand_up`), the last `k` of them
/// asleep (endpoint closed, as `scale`'s asleep) and never member 0, and
/// member `n - 1`'s computer, the joiner: holding the group's seed, knowing
/// every member's address and known by each, standing nowhere yet. Whether
/// each is awake.
async fn ring_of(n: usize, k: usize) -> (Vec<tempfile::TempDir>, Vec<Node>, Vec<bool>) {
    let (mut dirs, mut nodes) = stand_up(n - 1, 0).await;
    dirs.push(tempfile::tempdir().unwrap());
    let joiner = start_node(n - 1, dirs[n - 1].path()).await;
    joiner.stop_sync();
    joiner.rail().set_seed(GROUP, &founded()).unwrap();
    for (i, node) in nodes.iter().enumerate() {
        know(&joiner, i, node);
        know(node, n - 1, &joiner);
    }
    nodes.push(joiner);
    let mut awake = vec![true; n];
    for i in n - 1 - k..n - 1 {
        nodes[i].endpoint().close().await;
        awake[i] = false;
    }
    (dirs, nodes, awake)
}

/// Member 0 lets the joiner in, and the joiner syncs once from it, as
/// join.rs `join` does after its redemption: what that exchange moved, and
/// `stop`, why it stopped, when it did (its dial past its bound on a loaded
/// host): then nothing after it is judged.
async fn admit_joiner(nodes: &[Node]) -> serde_json::Value {
    let j = nodes.len() - 1;
    let person = format!("p{}", j + 1);
    svrngs_core::tests_support::let_in_by(GROUP, &signing(j as u8 + 1), &person, |act| {
        let said = nodes[0].rail().commit(GROUP, &Batch(vec![act]));
        said.unwrap().unwrap().lines()[0].id.clone()
    });
    let synced = nodes[j].host().sync_with(GROUP, &addr_of(&nodes[0])).await;
    let stop = synced.stop.as_ref().map(|why| format!("{why:?}"));
    serde_json::json!({"pulled": synced.pulled, "pushed": synced.pushed, "stop": stop})
}

/// Member `i` back: its node dropped and started again over its own data
/// dir, every awake computer told its new address and it theirs, its own
/// loop stopped so that its round on starting is the step that follows.
async fn wake(dirs: &[tempfile::TempDir], nodes: &mut Vec<Node>, awake: &mut [bool], i: usize) {
    drop(nodes.remove(i));
    let back = start_node(i, dirs[i].path()).await;
    back.stop_sync();
    nodes.insert(i, back);
    awake[i] = true;
    for k in (0..nodes.len()).filter(|&k| k != i && awake[k]) {
        know(&nodes[i], k, &nodes[k]);
        know(&nodes[k], i, &nodes[i]);
    }
}

/// Whether a join arrived: `Ok(Some(step))` at that step, `Ok(None)` not
/// yet, `Err(step)` not judged after that step, its read never hearing
/// from every awake computer ([`step_and_read`]).
type Arrival = Result<Option<usize>, usize>;

/// Steps of every awake computer's round, the joiner's included, each with
/// the joiner's read after it, until the join has arrived, a read could
/// not judge it, or [`RING_STEPS`] are spent; steps counted in `steps`.
async fn until_heard(
    nodes: &[Node],
    awake: &[bool],
    steps: &mut Vec<serde_json::Value>,
) -> Arrival {
    let everyone: Vec<usize> = (0..nodes.len()).filter(|&i| awake[i]).collect();
    for _ in 0..RING_STEPS {
        let (s, heard) = step_and_read(nodes, awake, &everyone, "all").await;
        steps.push(s);
        match heard {
            Some(true) => return Ok(Some(steps.len())),
            Some(false) => {}
            None => return Err(steps.len()),
        }
    }
    Ok(None)
}

/// The last `k` of `nodes` put to sleep, their endpoints closed (as
/// `scale`'s asleep): whether each is awake.
async fn asleep_last(nodes: &[Node], k: usize) -> Vec<bool> {
    let n = nodes.len();
    for node in &nodes[n - k..] {
        node.endpoint().close().await;
    }
    (0..n).map(|i| i < n - k).collect()
}

/// Close every endpoint still open.
async fn close_awake(nodes: &[Node], awake: &[bool]) {
    for (node, up) in nodes.iter().zip(awake) {
        if *up {
            node.endpoint().close().await;
        }
    }
}

/// Reading 1, a join reaching the group (the module docs, "The ring").
#[tokio::test(flavor = "multi_thread", worker_threads = 12)]
#[ignore = "an instrument, not a check: run by hand (see the module docs)"]
async fn ring_join() {
    let _alone = ONE_AT_A_TIME.lock().await;
    let (n, k) = ring_settings();
    let away = setting("SVRNGS_RING_AWAY", 0) == 1;
    let (reading, _dirs, nodes, awake) = join_reading(n, k, away).await;
    println!("RING {reading}");
    close_awake(&nodes, &awake).await;
}

/// [`ring_join`]'s reading at `n` computers, `k` of them asleep, its
/// admitter `away` right after the join or not, and the group as it left
/// it: its dirs, its nodes and whether each is awake.
async fn join_reading(
    n: usize,
    k: usize,
    away: bool,
) -> (
    serde_json::Value,
    Vec<tempfile::TempDir>,
    Vec<Node>,
    Vec<bool>,
) {
    let (dirs, mut nodes, mut awake) = ring_of(n, k).await;
    let (w, t) = (wire(&nodes), Instant::now());
    let sync = admit_joiner(&nodes).await;
    if away {
        nodes[0].endpoint().close().await;
        awake[0] = false;
    }
    let after_sync = lends_read(&nodes, n - 1).await.0;
    let mut steps = Vec::new();
    // The admitter's write wakes its own round at once (node.rs
    // `on_write`): the first step is that round alone, when it is up.
    // Step 0 is the joiner's sync: when it stopped, nothing is judged.
    let mut arrived: Arrival = if sync["stop"].is_null() {
        Ok(None)
    } else {
        Err(0)
    };
    if !away && arrived == Ok(None) {
        let (s, heard) = step_and_read(&nodes, &awake, &[0], "admitter").await;
        let missed = dials_missed(&s, &awake, 0);
        steps.push(s);
        arrived = match missed {
            true => Err(1),
            false => heard.map(|h| h.then_some(1)).ok_or(1),
        };
    }
    if arrived == Ok(None) {
        arrived = until_heard(&nodes, &awake, &mut steps).await;
    }
    let mut back_at = None;
    if away && arrived == Ok(None) {
        // Does it ever arrive? The admitter comes back; its round on
        // starting is the next step, then every awake computer's.
        let bytes_before = wire(&nodes).0 - w.0;
        wake(&dirs, &mut nodes, &mut awake, 0).await;
        let (s, heard) = step_and_read(&nodes, &awake, &[0], "admitter back").await;
        let missed = dials_missed(&s, &awake, 0);
        steps.push(s);
        back_at = Some((steps.len(), bytes_before));
        arrived = match (missed, heard) {
            (false, Some(true)) => Ok(Some(steps.len())),
            (false, Some(false)) => until_heard(&nodes, &awake, &mut steps).await,
            _ => Err(steps.len()),
        };
    }
    let total = |f: &str| steps.iter().map(|s| s[f].as_u64().unwrap()).sum::<u64>();
    let reading = serde_json::json!({
        "reading": "join", "members": n, "asleep": k,
        "admitter": if away { "away" } else { "stays" },
        "sync": sync,
        "after_sync": after_sync,
        "steps": steps,
        "arrived_at_step": arrived.ok().flatten(),
        "unjudged_at_step": arrived.err(),
        "admitter_back_at_step": back_at.map(|b| b.0),
        "rounds": total("rounds"), "exchanges": total("reached"),
        "step_bytes": total("bytes"),
        "wall_s": t.elapsed().as_secs_f64(),
    });
    (reading, dirs, nodes, awake)
}

/// Reading 2, the cost of one lends read at N with k asleep, and of a page
/// asking every `SVRNGS_RING_EVERY_S` (the module docs, "The ring").
#[tokio::test(flavor = "multi_thread", worker_threads = 12)]
#[ignore = "an instrument, not a check: run by hand (see the module docs)"]
async fn ring_lends() {
    let _alone = ONE_AT_A_TIME.lock().await;
    let n = setting("SVRNGS_RING_MEMBERS", 3);
    let k = setting("SVRNGS_RING_ASLEEP", 0).min(n - 1);
    let every = Duration::from_secs(setting("SVRNGS_RING_EVERY_S", 5) as u64);
    let ticks = setting("SVRNGS_RING_TICKS", 4);
    let (_dirs, nodes) = stand_up(n, 0).await;
    let awake = asleep_last(&nodes, k).await;
    let mut reads = Vec::new();
    for _ in 0..3 {
        let r = lends_read(&nodes, 0).await.0;
        assert_eq!(
            (r["unanswered"].as_u64(), r["answered"].as_u64()),
            (Some(k as u64), Some((n - 1 - k) as u64)),
            "could not judge: every asleep computer unanswered, every awake one answered: {r}"
        );
        reads.push(r);
    }
    // A page asking on a timer that never waits for its last answer: each
    // read's start and end from the first tick, and the most in flight.
    let t = Instant::now();
    let spans = n0_future::join_all((0..ticks).map(|i| {
        let reader = &nodes[0];
        async move {
            tokio::time::sleep(every * i as u32).await;
            let s = t.elapsed().as_secs_f64();
            reader.lends().await;
            (s, t.elapsed().as_secs_f64())
        }
    }))
    .await;
    let in_flight = (spans.iter())
        .map(|(s, _)| spans.iter().filter(|(a, b)| a <= s && s < b).count())
        .max();
    // Every awake computer's page asking at once: the group's tick.
    let (w, c, t) = (wire(&nodes), cpu_secs(), Instant::now());
    let burst = n0_future::join_all(nodes[..n - k].iter().map(|node| node.lends())).await;
    let (wall_s, cpu_s, after) = (t.elapsed().as_secs_f64(), cpu_secs() - c, wire(&nodes));
    let complete = burst
        .iter()
        .filter(|read| {
            let u = &read.unlisted;
            u.unanswered.len() == k
                && heard_awake(read, &awake)
                && u.unheard.is_empty()
                && u.refused.is_empty()
                && u.older.is_empty()
        })
        .count();
    let wall = |r: &serde_json::Value| r["wall_s"].as_f64().unwrap();
    let cpu = |r: &serde_json::Value| r["cpu_s"].as_f64().unwrap();
    println!(
        "RING {}",
        serde_json::json!({
            "reading": "lends", "members": n, "asleep": k,
            "reads": reads,
            "wall_s": median(reads.iter().map(wall).collect()),
            "cpu_s": median(reads.iter().map(cpu).collect()),
            "every_s": every.as_secs(), "polled": spans, "in_flight_max": in_flight,
            "group_tick": {
                "readers": n - k, "asks": (n - k) * (n - 1),
                "complete": complete,
                "bytes": after.0 - w.0, "conns": after.1 - w.1,
                "wall_s": wall_s, "cpu_s": cpu_s,
            },
        })
    );
    close_awake(&nodes, &awake).await;
}

/// [`ring_of`]'s group with the joiner let in and the admitter's round
/// run, so every awake computer has heard the join and the first of the `k`
/// asleep, member `n - 1 - k`, has not: the group, the admitter's step, and
/// the joiner's read then, every awake computer answering it.
async fn slept_through_a_join(
    n: usize,
    k: usize,
) -> (
    Vec<tempfile::TempDir>,
    Vec<Node>,
    Vec<bool>,
    Vec<serde_json::Value>,
    serde_json::Value,
) {
    let (dirs, nodes, awake) = ring_of(n, k).await;
    let sync = admit_joiner(&nodes).await;
    let steps = vec![step(&nodes, &awake, &[0], "admitter").await];
    // Not judged when the sync stopped or the admitter's round missed an
    // awake computer ([`dials_missed`]), as when no read heard from every one.
    let carried = sync["stop"].is_null() && !dials_missed(&steps[0], &awake, 0);
    let before = match judged_read(&nodes, &awake, n - 1).await {
        Ok((read, _)) if carried => read,
        Ok((mut read, _)) | Err(mut read) => {
            read["judged"] = false.into();
            read
        }
    };
    // A read that never heard from every awake computer is the caller's to
    // say could-not-judge (`judged` false); one that did names none unheard.
    assert!(
        before["judged"] == false || before["unheard"] == 0,
        "could not judge: every awake computer heard the join before the sleeper wakes: {before}"
    );
    (dirs, nodes, awake, steps, before)
}

/// Reading 3, a computer that slept through a join coming back (the module
/// docs, "The ring").
#[tokio::test(flavor = "multi_thread", worker_threads = 12)]
#[ignore = "an instrument, not a check: run by hand (see the module docs)"]
async fn ring_wake() {
    let _alone = ONE_AT_A_TIME.lock().await;
    let (n, k) = ring_settings();
    let k = k.max(1);
    let (dirs, mut nodes, mut awake, mut steps, before) = slept_through_a_join(n, k).await;
    let sleeper = n - 1 - k;
    let p = Person::parse(&format!("p{}", sleeper + 1)).unwrap();
    let t = Instant::now();
    wake(&dirs, &mut nodes, &mut awake, sleeper).await;
    let woke_s = t.elapsed().as_secs_f64();
    // Each reader reads after each step until the sleeper is in no list
    // of its: read 1 before any round, read 2 after the woken computer's
    // round on starting, each after that after a step of every awake one.
    let mut reads: BTreeMap<&str, Vec<serde_json::Value>> = BTreeMap::new();
    let mut listed: BTreeMap<&str, usize> = BTreeMap::new();
    for r in 0..2 + RING_STEPS {
        if r == 1 {
            steps.push(step(&nodes, &awake, &[sleeper], "woken").await);
        } else if r > 1 {
            let everyone: Vec<usize> = (0..n).filter(|&i| awake[i]).collect();
            steps.push(step(&nodes, &awake, &everyone, "all").await);
        }
        for (of, reader) in [("member", 0), ("joiner", n - 1)] {
            if listed.contains_key(of) {
                continue;
            }
            let (mut read, lends) = lends_read(&nodes, reader).await;
            read["since_wake_s"] = t.elapsed().as_secs_f64().into();
            let u = &lends.unlisted;
            let lists = [&u.unanswered, &u.unheard, &u.refused, &u.older];
            let named = lists.iter().any(|l| l.iter().any(|x| x.person == p));
            let theirs = reads.entry(of).or_default();
            theirs.push(read);
            if !named {
                listed.insert(of, theirs.len());
            }
        }
        if listed.len() == 2 {
            break;
        }
    }
    println!(
        "RING {}",
        serde_json::json!({
            "reading": "wake", "members": n, "asleep": k,
            "before": before, "woke_s": woke_s,
            "reads": reads, "steps": steps,
            "listed_at_read": listed,
        })
    );
    close_awake(&nodes, &awake).await;
}

// ── The group of 25: the gate's workflows and counts ──
//
// svrn-docs rings/current/RING_OF_25.md §3, held by scripts/check.sh's
// `group of 25` step, in release, by name: the ring's helpers above, at a
// group's core size, fixed here and never read from the environment, so
// every run asserts the same counts. Each test is a workflow that fails
// when the workflow breaks; the counts beside it (C1 to C4) are counts,
// never times or bytes, which each prints as a reading in its `RING {json}`
// line and none asserts. Every round runs as a step the test starts, each
// computer's own loop stopped (`stand_up`, `ring_of`): so a count of
// exchanges is the rounds the test ran, not the rounds a write wakes in the
// product (node.rs `on_write`, which an ingest that stores an act wakes
// too). A wait is the product's own (a read's ANSWER_WITHIN, a round's
// dials): none is a claim, and a read whose awake computer did not answer
// within it is read again, then could-not-judge (`judged_read`). A home page on a group of 25 (W6) needs a
// browser, so it is the browser step's (browser/group_of_25.rs).

// N and the asleep, in one home with the browser's home page on this
// group (common/ring_of_25.rs).
#[path = "common/ring_of_25.rs"]
mod ring_of_25;
use ring_of_25::{ASLEEP_IN_IT, GROUP_OF};

/// A [`judged_read`] as its reading, `judged` false when no read was.
fn judged_json(read: &Result<(serde_json::Value, Lends), serde_json::Value>) -> serde_json::Value {
    match read {
        Ok((r, _)) => r.clone(),
        Err(r) => serde_json::json!({"judged": false, "last": r}),
    }
}

/// Whom `lends`, a read by some computer, named as not saying what they
/// lend, by any of its four lists.
fn unlisted_names(lends: &Lends, p: &Person) -> bool {
    let u = &lends.unlisted;
    [&u.unanswered, &u.unheard, &u.refused, &u.older]
        .iter()
        .any(|l| l.iter().any(|x| &x.person == p))
}

/// Member `i`'s person, as `stand_up` lets them in.
fn person(i: usize) -> Person {
    Person::parse(&format!("p{}", i + 1)).unwrap()
}

/// W1, with C3 and C4: a join, the admitter staying up. After the joiner's
/// one sync from its admitter (join.rs `join`) and the admitter's one round,
/// every awake computer answers the joiner (its read names none unheard and
/// none awake unanswered). C3: that round's exchanges are one per awake
/// computer but the admitter, 19, counted as the test runs it, every
/// computer's own loop stopped (the section's note). C4: a step of every
/// awake computer's round after it moves no act.
#[tokio::test(flavor = "multi_thread", worker_threads = 12)]
#[ignore = "the group of 25: run by name, in release, by scripts/check.sh"]
async fn a_join_is_heard_by_every_awake_computer_after_its_admitter_s_round() {
    let _alone = ONE_AT_A_TIME.lock().await;
    let (mut reading, _dirs, nodes, awake) = join_reading(GROUP_OF, ASLEEP_IN_IT, false).await;
    let everyone: Vec<usize> = (0..GROUP_OF).filter(|&i| awake[i]).collect();
    let idle = step(&nodes, &awake, &everyone, "idle").await;
    reading["idle"] = idle.clone();
    println!("RING {reading}");
    close_awake(&nodes, &awake).await;
    if let Some(at) = reading["unjudged_at_step"].as_u64() {
        return unjudged::unjudged(&format!(
            "W1: at step {at} (0 the joiner's sync, which stopped) the admitter's round \
             reached fewer awake computers than it dialled, or the joiner's {READS} reads after \
             it each had an awake computer unanswered, so whether the join arrived there is not \
             judged"
        ));
    }
    let others = everyone.len() - 1;
    assert_eq!(
        reading["arrived_at_step"], 1,
        "W1: every awake computer admits the joiner after its admitter's one round \
         (`arrived_at_step` 1): {reading}"
    );
    assert_eq!(
        reading["exchanges"], others,
        "C3: a join reaches everyone in one exchange per awake computer but the admitter, \
         {others}: {reading}"
    );
    assert_eq!(
        idle["acts_moved"], 0,
        "C4: a step of every awake computer's round, the join heard, moves no act: {idle}"
    );
}

/// W2: a join, the admitter's computer closed right after the joiner's one
/// sync from it. A join is carried by its admitter's round, which in the
/// product starts as the join is stored (node.rs `on_write`); here the
/// admitter leaves before it runs. While it is away, [`RING_STEPS`] steps
/// of every awake computer's round, the joiner's among them, each move 0
/// acts, and after each no awake computer holds the join (`holders_awake`
/// 0). The admitter back, its one round on starting carries the join to
/// every awake computer: the joiner's read after it names none unheard and
/// none awake unanswered (`arrived_at_step` is that step, `RING_STEPS` + 1).
#[tokio::test(flavor = "multi_thread", worker_threads = 12)]
#[ignore = "the group of 25: run by name, in release, by scripts/check.sh"]
async fn a_join_with_its_admitter_away_reaches_every_awake_computer_in_its_round_on_return() {
    let _alone = ONE_AT_A_TIME.lock().await;
    let (reading, _dirs, nodes, awake) = join_reading(GROUP_OF, ASLEEP_IN_IT, true).await;
    println!("RING {reading}");
    close_awake(&nodes, &awake).await;
    if let Some(at) = reading["unjudged_at_step"].as_u64() {
        return unjudged::unjudged(&format!(
            "W2: at step {at} (0 the joiner's sync, which stopped) the admitter's round \
             reached fewer awake computers than it dialled, or the joiner's {READS} reads after \
             it each had an awake computer unanswered, so whether the join arrived there is not \
             judged"
        ));
    }
    let steps = reading["steps"].as_array().unwrap();
    let away = &steps[..steps.len().min(RING_STEPS)];
    let still = |s: &serde_json::Value| s["acts_moved"] == 0 && s["holders_awake"] == 0;
    assert!(
        reading["admitter_back_at_step"] == RING_STEPS + 1 && away.iter().all(still),
        "W2: with its admitter away, {RING_STEPS} steps of every awake computer's round each \
         move 0 acts and leave no awake computer holding the join, the admitter back after \
         them: {reading}"
    );
    assert_eq!(
        reading["arrived_at_step"],
        RING_STEPS + 1,
        "W2: the admitter back, its one round carries the join to every awake computer \
         (`arrived_at_step` {}, the step it came back): {reading}",
        RING_STEPS + 1
    );
}

/// W3: a computer asleep through a join wakes. After its own one round on
/// starting, every awake computer, the joiner included, lists it: its read
/// names it in none of the four lists.
#[tokio::test(flavor = "multi_thread", worker_threads = 12)]
#[ignore = "the group of 25: run by name, in release, by scripts/check.sh"]
async fn a_woken_computer_is_listed_by_every_awake_one_after_its_round() {
    let _alone = ONE_AT_A_TIME.lock().await;
    let (dirs, mut nodes, mut awake, mut steps, before) =
        slept_through_a_join(GROUP_OF, ASLEEP_IN_IT).await;
    let sleeper = GROUP_OF - 1 - ASLEEP_IN_IT;
    wake(&dirs, &mut nodes, &mut awake, sleeper).await;
    steps.push(step(&nodes, &awake, &[sleeper], "woken").await);
    let woken_missed = dials_missed(steps.last().unwrap(), &awake, sleeper);
    let readers: Vec<usize> = (0..GROUP_OF)
        .filter(|&i| awake[i] && i != sleeper)
        .collect();
    let reads = reads_about(&nodes, &readers, sleeper).await;
    let p = person(sleeper);
    let missed: Vec<usize> = (readers.iter().zip(reads.as_deref().unwrap_or_default()))
        .filter(|(_, l)| unlisted_names(l, &p))
        .map(|(&r, _)| r)
        .collect();
    println!(
        "RING {}",
        serde_json::json!({
            "reading": "woken, the group of 25", "members": GROUP_OF, "asleep": ASLEEP_IN_IT,
            "before": before, "steps": steps, "readers": readers.len(), "missed": missed,
            "unjudged": reads.as_ref().err(),
        })
    );
    close_awake(&nodes, &awake).await;
    if before["judged"] == false {
        return unjudged::unjudged(&format!(
            "W3: before the wake, the joiner's sync stopped, the admitter's round reached \
             fewer awake computers than it dialled, or the joiner's {READS} reads each had an \
             awake computer unanswered, so whether every awake one heard the join is not judged"
        ));
    }
    if let Err(readers) = reads {
        return unjudged::unjudged(&format!(
            "W3: {READS} reads by each of {readers:?} had the woken computer unanswered, so \
             whether they list the woken computer is not judged"
        ));
    }
    if woken_missed && !missed.is_empty() {
        return unjudged::unjudged(&format!(
            "W3: the woken computer's round reached fewer awake computers than it dialled, \
             and {missed:?} do not list it, so whether its one round is enough is not judged"
        ));
    }
    assert!(
        missed.is_empty(),
        "W3: every awake computer, the joiner ({}) included, lists the woken computer \
         ({sleeper}) after its one round; these did not: {missed:?}",
        GROUP_OF - 1
    );
}

/// The lend W4 declares on the computer over `dir`: a port's, to the group,
/// with the fixed approval a test writes (node tests_support `approved`).
/// What answers on its port, nothing here, changes only whether it is
/// said held (door.rs `answering`), never whether it is listed (`lends`).
fn lend_film(dir: &std::path::Path) {
    let at = svrngs_node::lend::lends_dir(dir);
    std::fs::create_dir_all(&at).unwrap();
    let body = serde_json::json!({
        "port": 9, "kind": "app", "limit": 3, "groups": [GROUP],
        "approved": svrngs_node::node::approved(),
    });
    std::fs::write(at.join("film.json"), body.to_string()).unwrap();
}

/// W4, with C1 and C2: member 1 lends, then stops. After the lender's one
/// round, each other awake computer's read shows the lend; after it stops
/// and its one round, none shows it, each having heard the lender answer.
/// Before the lend, one cold read by member 0: C1, the computers it asks,
/// counted from the transport's line for each request (iroh.rs `kept`), N -
/// 1; C2, the connections it opens, both ends counted, 2 an awake computer
/// and none an asleep one (the readings, svrn-docs
/// RING_OF_25_READINGS_2026-11-30.log).
#[tokio::test(flavor = "multi_thread", worker_threads = 12)]
#[ignore = "the group of 25: run by name, in release, by scripts/check.sh"]
async fn a_lend_and_its_end_are_read_by_every_awake_computer_after_one_round() {
    let _alone = ONE_AT_A_TIME.lock().await;
    count_folds();
    let (dirs, nodes) = stand_up(GROUP_OF, 0).await;
    let awake = asleep_last(&nodes, ASLEEP_IN_IT).await;
    let awake_others = awake.iter().filter(|&&a| a).count() - 1;
    take_asks();
    let (cold, cold_lends) = lends_read(&nodes, 0).await;
    let cold_judged = heard_awake(&cold_lends, &awake);
    let asks = take_asks();

    let lender = 1;
    let key = actor_of(&signing(lender as u8 + 1));
    let readers: Vec<usize> = (0..GROUP_OF).filter(|&i| awake[i] && i != lender).collect();
    let shown =
        |l: &Lends| (l.lent.iter()).any(|x| x.key == key && x.offered.name.as_str() == "film");
    lend_film(dirs[lender].path());
    let lent = step(&nodes, &awake, &[lender], "lender").await;
    let reads = reads_about(&nodes, &readers, lender).await;
    let unseen: Vec<usize> = (readers.iter().zip(reads.as_deref().unwrap_or_default()))
        .filter(|(_, l)| !shown(l))
        .map(|(&r, _)| r)
        .collect();
    let name = svrngs_node::lend::LendName::parse("film").unwrap();
    assert!(
        svrngs_node::lend::withdraw(dirs[lender].path(), &name).unwrap(),
        "could not judge: the lend was declared to take back"
    );
    let unseen_unjudged = reads.err();
    let lent_missed = dials_missed(&lent, &awake, lender);
    let ended = step(&nodes, &awake, &[lender], "lender").await;
    let ended_missed = dials_missed(&ended, &awake, lender);
    let reads = reads_about(&nodes, &readers, lender).await;
    let p = person(lender);
    let unheard: Vec<usize> = (readers.iter().zip(reads.as_deref().unwrap_or_default()))
        .filter(|(_, l)| unlisted_names(l, &p))
        .map(|(&r, _)| r)
        .collect();
    let still: Vec<usize> = (readers.iter().zip(reads.as_deref().unwrap_or_default()))
        .filter(|(_, l)| shown(l))
        .map(|(&r, _)| r)
        .collect();
    println!(
        "RING {}",
        serde_json::json!({
            "reading": "lend, the group of 25", "members": GROUP_OF, "asleep": ASLEEP_IN_IT,
            "cold": cold, "dialled": asks, "steps": [lent, ended],
            "readers": readers.len(), "unseen": unseen, "still": still, "lender_unlisted": unheard,
            "unjudged": [unseen_unjudged, reads.as_ref().err()],
        })
    );
    close_awake(&nodes, &awake).await;
    // C1 and C2 are the cold read's counts, judged when it heard from every
    // awake computer: a dial past its bound on a loaded host opens no
    // connection, and is named unanswered.
    if !cold_judged {
        return unjudged::unjudged(&format!(
            "W4: C1 and C2: the cold read named an awake computer unanswered, so its asks \
             and connections are not judged: {cold}"
        ));
    }
    assert_eq!(
        asks,
        GROUP_OF - 1,
        "C1: one lends read asks every other computer once, N - 1: {cold}"
    );
    assert_eq!(
        cold["conns"],
        2 * awake_others,
        "C2: one cold lends read opens 2 connections an awake computer it asks, both ends \
         counted, and none an asleep one: {cold}"
    );
    if lent_missed || ended_missed {
        return unjudged::unjudged(&format!(
            "W4: a lender's round reached fewer awake computers than it dialled (lend {}, \
             end {}), so what every reader reads after it is not judged",
            lent, ended
        ));
    }
    if let Some(readers) = unseen_unjudged.or(reads.err()) {
        return unjudged::unjudged(&format!(
            "W4: {READS} reads by each of {readers:?} had the lender unanswered, so \
             whether they show the lend, or its end, is not judged"
        ));
    }
    assert!(
        unseen.is_empty(),
        "W4: every awake computer's read shows the lend after the lender's one round; these \
         did not: {unseen:?}"
    );
    assert!(
        unheard.is_empty(),
        "could not judge: every awake computer heard the lender answer after it stopped \
         lending; these did not: {unheard:?}"
    );
    assert!(
        still.is_empty(),
        "W4: no awake computer's read shows the lend after it stopped and the lender's one \
         round; these did: {still:?}"
    );
}

/// W5: member 0, the group's keeper, removes member 1. Every awake computer
/// answered member 1 before; after the remover's one round, none does:
/// member 1's read names every other awake computer unheard or refused.
#[tokio::test(flavor = "multi_thread", worker_threads = 12)]
#[ignore = "the group of 25: run by name, in release, by scripts/check.sh"]
async fn a_removed_member_is_answered_by_no_awake_computer_after_the_remover_s_round() {
    let _alone = ONE_AT_A_TIME.lock().await;
    let (_dirs, nodes) = stand_up(GROUP_OF, 0).await;
    let awake = asleep_last(&nodes, ASLEEP_IN_IT).await;
    let (remover, removed) = (0, 1);
    let others: Vec<usize> = (0..GROUP_OF)
        .filter(|&i| awake[i] && i != removed)
        .collect();
    let before = judged_read(&nodes, &awake, removed).await;
    let removal = svrngs_core::Removal {
        person: person(removed),
        joined: None,
    };
    let cut = nodes[remover].rail().commit(GROUP, &removal).unwrap();
    assert!(
        cut.is_ok(),
        "could not judge: the keeper's removal is written: {cut:?}"
    );
    let s = step(&nodes, &awake, &[remover], "remover").await;
    let remover_missed = dials_missed(&s, &awake, remover);
    let after = judged_read(&nodes, &awake, removed).await;
    let lends = after.as_ref().map(|(_, l)| l.clone()).unwrap_or_default();
    let u = &lends.unlisted;
    let named =
        |l: &Vec<svrngs_node::node::Named>, i: usize| l.iter().any(|x| x.person == person(i));
    let answered: Vec<usize> = (others.iter().copied())
        .filter(|&i| {
            ![&u.unheard, &u.refused, &u.unanswered, &u.older]
                .iter()
                .any(|l| named(l, i))
        })
        .collect();
    let silent: Vec<usize> = (others.iter().copied())
        .filter(|&i| named(&u.unanswered, i))
        .collect();
    println!(
        "RING {}",
        serde_json::json!({
            "reading": "removal, the group of 25", "members": GROUP_OF, "asleep": ASLEEP_IN_IT,
            "before": judged_json(&before), "step": s, "after": judged_json(&after),
            "answered": answered, "silent": silent,
        })
    );
    close_awake(&nodes, &awake).await;
    if remover_missed && !answered.is_empty() {
        return unjudged::unjudged(&format!(
            "W5: the remover's round reached fewer awake computers than it dialled ({}), and \
             {answered:?} still answer, so whether its one round is enough is not judged",
            s
        ));
    }
    let (Ok((before, _)), Ok(_)) = (before, after) else {
        return unjudged::unjudged(&format!(
            "W5: {READS} reads by the removed member, before or after its removal, each had an \
             awake computer unanswered, so who answers it is not judged"
        ));
    };
    assert_eq!(
        before["answered"],
        others.len(),
        "could not judge: every awake computer answered member 1 before the removal: {before}"
    );
    assert!(
        answered.is_empty(),
        "W5: no awake computer answers a removed member after the remover's one round; these \
         did: {answered:?}"
    );
    assert!(
        silent.is_empty(),
        "could not judge: every awake computer answered the removed member's ask, refusing it; \
         these did not answer at all: {silent:?}"
    );
}

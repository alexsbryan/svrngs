# The group of 25: a baseline

What check.sh's `group of 25` step read on its first passing runs: 25
computers, 5 of them asleep, each workflow a test in
`crates/svrngs-node/tests/scale.rs` (docs/CHECKS.md, "The group of 25").
The counts are asserted on every run. The readings, wall seconds, bytes
on the wire, connections opened and processor seconds, are printed in each
test's `RING {json}` line and asserted nowhere: compare against them, never
hold a run to them.

- **Machine:** an Apple Silicon Mac, one test at a time.
- **Build:** release (`cargo test --release`).
- **Date:** 2026-11-30.
- **Commit:** W1, W3, W4 and W5 ran in one run on 6657f6ba's tree, one
  at a time, and passed in 73.35 s. W2 ran alone earlier that day, before 6657f6ba, as the test
  it replaced, which printed the same reading (`join_reading`, admitter
  away); its log names no commit. It took 32.88 s.

Bytes and connections are the whole group's, both ends counted (scale.rs
`wire`). A step is the rounds of the computers named, all at once; a read is
one computer's lends read, which waits its 3 s for the asleep. Seconds are
rounded to hundredths.

## W1: a join, its admitter staying up

Asserted: every awake computer answers the joiner after the admitter's one
round (`arrived_at_step` 1); C3, that round's exchanges, 19; C4, the idle
step after it moves 0 acts.

| phase | wall s | bytes | conns | cpu s |
|---|---:|---:|---:|---:|
| the joiner's read after its sync | 3.00 | 407,737 | 36 | 0.23 |
| the admitter's round | 4.01 | 3,187,005 | 38 | 0.62 |
| the joiner's read after it | 3.00 | 3,164,322 | 36 | 0.59 |
| idle: every awake computer's round (20) | 4.23 | 59,272,094 | 684 | 9.13 |

The join, its sync to the joiner's last read: 10.09 s wall. The sync
pulled 73 acts.

## W2: a join, its admitter away right after it

Asserted: three steps of every awake computer's round (19) each move 0
acts and leave no awake computer holding the join; the admitter back, its
one round carries the join to every awake computer (`arrived_at_step` 4,
the step it came back).

| phase | wall s | bytes | conns | cpu s |
|---|---:|---:|---:|---:|
| the joiner's read after its sync | 3.00 | 495,897 | 36 | 0.21 |
| step 1, every awake round | 4.21 | 48,157,546 | 648 | 6.59 |
| the joiner's read after it | 3.00 | 23,629,515 | 36 | 3.73 |
| step 2, every awake round | 4.03 | 4,620,352 | 36 | 0.82 |
| the joiner's read after it | 3.00 | 414,516 | 36 | 0.34 |
| step 3, every awake round | 4.02 | 4,647,596 | 36 | 0.78 |
| the joiner's read after it | 3.00 | 421,073 | 36 | 0.36 |
| step 4, the admitter's round, back | 0.10 | 3,389,760 | 38 | 0.54 |
| the joiner's read after it | 3.00 | 2,209,065 | 38 | 1.50 |

The join, its sync to the joiner's last read: 27.51 s wall.

## W3: a computer asleep through a join wakes

Asserted: after its own one round, every awake computer (20) lists it.

| phase | wall s | bytes | conns | cpu s |
|---|---:|---:|---:|---:|
| the admitter's round, the join | 4.01 | 3,342,712 | 38 | 0.69 |
| the joiner's read before the wake | 3.00 | 3,521,893 | 36 | 0.68 |
| the woken computer's round | 0.05 | 1,551,859 | 38 | 0.25 |

The 20 reads after the wake: absent, not printed.

## W4: a lend and its end

Asserted: after the lender's one round every awake computer's read (19)
shows the lend; after it stops and one round more, none does; C1, a cold
read asks 24 computers; C2, it opens 38 connections.

| phase | wall s | bytes | conns | cpu s |
|---|---:|---:|---:|---:|
| member 0's cold read | 3.00 | 1,969,207 | 38 | 0.51 |
| the lender's round, the lend | 4.02 | 3,938,930 | 38 | 0.78 |
| the lender's round, its end | 4.00 | 35,930,494 | 0 | 7.05 |

The 19 reads after each round: absent, not printed.

## W5: a removed member

Asserted: after the remover's one round, none of the 19 awake computers
that answered member 1 before answers it.

| phase | wall s | bytes | conns | cpu s |
|---|---:|---:|---:|---:|
| member 1's read before | 3.01 | 1,933,454 | 38 | 0.48 |
| the remover's round | 4.01 | 4,466,664 | 36 | 0.82 |
| member 1's read after | 3.00 | 1,511,968 | 0 | 0.35 |

## Refreshing it

From the checkout, under the gate lock, the step's own command:

    lockf -k /tmp/svrngs-gate.lock cargo test --release --quiet -p svrngs-node --test scale -- --ignored --exact --nocapture --test-threads=1 a_join_is_heard_by_every_awake_computer_after_its_admitter_s_round a_join_with_its_admitter_away_reaches_every_awake_computer_in_its_round_on_return a_woken_computer_is_listed_by_every_awake_one_after_its_round a_lend_and_its_end_are_read_by_every_awake_computer_after_one_round a_removed_member_is_answered_by_no_awake_computer_after_the_remover_s_round

Record its `RING` lines in a new dated folder beside this one. Times,
bytes and processor seconds move with the machine's load, so only the
counts are held; a reading far from these is a question to look into, not
a failure.

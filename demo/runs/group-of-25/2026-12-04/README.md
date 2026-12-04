# The group of 25: the V1.18.0 release candidate

The readings from check.sh's `group of 25` step, against
[2026-11-30](../2026-11-30/README.md), taken as that README's "Refreshing
it" says.

- **Machine:** the same Apple Silicon Mac, one test at a time. The other
  programs that load it were paused.
- **Build:** release.
- **Date:** 2026-12-04.
- **Commit:** 5b0efc12. Its tree differs from ff73515f's only in uid.rs's
  accept wait, which reads no ring.
- **Result:** the five tests passed in 108.91 s.

The step also passed in both release checks: in the Mac's at baa94f7b
(109 s), and in the Fedora box's gate image at e267f673 (95 s).

Every count matches the baseline: who answers, at which step, the
exchanges, the acts pulled, the connections. Every phase's wall seconds
are within hundredths of the baseline's. Bytes and processor seconds are
lower in every phase, 35% to 75%. Seconds are rounded to hundredths.

## W1: a join, its admitter staying up

`arrived_at_step` 1, 19 exchanges, 73 acts pulled: as before.

| phase | wall s | bytes | conns | cpu s | 11-30 bytes |
|---|---:|---:|---:|---:|---:|
| the joiner's read after its sync | 3.00 | 410,579 | 36 | 0.13 | 407,737 |
| the admitter's round | 4.01 | 2,059,876 | 38 | 0.42 | 3,187,005 |
| idle: every awake computer's round (20) | 4.11 | 25,334,283 | 684 | 3.78 | 59,272,094 |

The join, its sync to the joiner's last read: 10.14 s wall (10.09).

## W2: a join, its admitter away right after it

`arrived_at_step` 4, the step it came back: as before.

| phase | wall s | bytes | conns | cpu s | 11-30 bytes |
|---|---:|---:|---:|---:|---:|
| the joiner's read after its sync | 3.01 | 454,961 | 36 | 0.12 | 495,897 |
| step 1, every awake round | 4.07 | 28,699,863 | 648 | 3.34 | 48,157,546 |
| step 2, every awake round | 4.06 | 2,446,486 | 36 | 0.67 | 4,620,352 |
| step 3, every awake round | 4.06 | 2,436,303 | 36 | 1.05 | 4,647,596 |
| step 4, the admitter's round, back | 0.07 | 2,016,788 | 38 | 0.25 | 3,389,760 |

The join, its sync to the joiner's last read: 27.40 s wall (27.51).

## W3: a computer asleep through a join wakes

All 20 awake computers list it after its round: as before.

| phase | wall s | bytes | conns | cpu s | 11-30 bytes |
|---|---:|---:|---:|---:|---:|
| the admitter's round, the join | 4.00 | 2,045,692 | 38 | 0.35 | 3,342,712 |
| the joiner's read before the wake | 3.00 | 1,781,443 | 36 | 0.41 | 3,521,893 |
| the woken computer's round | 0.03 | 1,272,570 | 38 | 0.23 | 1,551,859 |

## W4: a lend and its end

The cold read dials 24 computers over 38 connections, and 19 readers
answer: as before.

| phase | wall s | bytes | conns | cpu s | 11-30 bytes |
|---|---:|---:|---:|---:|---:|
| member 0's cold read | 3.00 | 1,094,000 | 38 | 0.30 | 1,969,207 |
| the lender's round, the lend | 4.00 | 1,907,113 | 38 | 0.53 | 3,938,930 |
| the lender's round, its end | 4.00 | 8,874,617 | 0 | 2.33 | 35,930,494 |

## W5: a removed member

Member 1 is answered by 19 computers before, and refused by 19 after:
as before.

| phase | wall s | bytes | conns | cpu s | 11-30 bytes |
|---|---:|---:|---:|---:|---:|
| member 1's read before | 3.00 | 1,129,735 | 38 | 0.28 | 1,933,454 |
| the remover's round | 4.00 | 2,680,883 | 36 | 0.56 | 4,466,664 |
| member 1's read after | 3.00 | 727,373 | 0 | 0.32 | 1,511,968 |

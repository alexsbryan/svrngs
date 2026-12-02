# How big a group works well?

**25 computers is the tested baseline. 50 is the largest size in this run
that consistently met the replication bar and the right size for a field
pilot.** At 50 the join, wake and single-reader discovery probes also met
their bars; simultaneous discovery returned incomplete results on one host.
75 delivered all five new acts but exceeded the 10 s bar in its one measured
trial. 100 missed the one-round delivery bar twice on Fedora; 150 was not
judged. These are node counts, not headcounts or shared-app concurrency.

## Replication

Release-mode builds of `836670ab`, before packaging, on a 12-core Apple
Silicon Mac and 32-logical-CPU x86-64 Fedora. Each run put all nodes in one
process, reached them over direct loopback, and filled each copy with about
10,000 acts plus membership history. Replicas were converged before timing.
The next round pushed five new signed acts; the asleep probe closed one
fifth of the endpoints. Bars: [PREDICTIONS.md](PREDICTIONS.md).

| Computers | Five-act push, wall | Idle round, CPU | With 20% asleep, wall | Verdict on this setup |
|---:|---:|---:|---:|---|
| 25 | 2.03–2.08 s Fedora; 2.31 s Mac | 6–8 ms Fedora; 32 ms Mac | 4.00 s | Passed, all three trials |
| 50 | 4.63 s median (4.56–5.01 s) Fedora; 5.62 s Mac | 22 ms Fedora; 76 ms Mac | 4.00–4.01 s | Passed, all four trials |
| 75 | 10.62 s | 61 ms | 4.01 s | 370/370 deliveries, over 10 s; one reading, teardown timed out afterward |
| 100 | No complete one-round push reading | — | — | Two Fedora runs reached all 99 peers on the second round but still had 260 and 75 deliveries to make. A heavily loaded Mac run also fell short. |
| 150 | — | — | — | Could not judge: the first Fedora trial hit the shared process's 1,024-file limit; raising it to 65,536 allowed another attempt, but no reading arrived before the guard. |

At 50, each push logged 245/245 deliveries and each asleep round found the
expected 39 awake and 10 unreachable peers. At 100 the second-round work
was observed with both the default and raised file limits, so the initial
file limit alone does not explain the miss. Single-host CPU contention and
socket limits make the upper runs poor evidence for a real-world maximum.
At the measured 25, 50 and 75 points, the idle round had ample margin; the
cost to look at next is a round that actually moves acts. Its account reads
the offer and membership register anew for the peers that receive the write.

## Journal length and size, apart

One reading each on Fedora, the same executable as the diagnostic rerun, a
fifth of the computers asleep for the asleep round only
([fedora-journal-length.jsonl](fedora-journal-length.jsonl),
[fedora-sweep.jsonl](fedora-sweep.jsonl)):

| Computers | App acts held | Five-act push, wall | Push, CPU | One commit (`append_s`) | Delivered |
|---:|---:|---:|---:|---:|---|
| 50 | 1,000 | 1.35 s | 12.7 s | 0.085 s | 245/245 |
| 50 | 3,000 | 1.97 s | 14.8 s | 0.117 s | 245/245 |
| 50 | 10,000 | 5.41 s | 33.8 s | 0.326 s | 245/245 |
| 50 | 30,000 | 14.98 s | 88.2 s | 0.543 s | 235/245, 2 of 49 not reached |
| 25 | 1,000 | 0.26 s | 1.3 s | 0.016 s | 120/120 |
| 75 | 1,000 | 4.58 s | 50.3 s | 0.278 s | 370/370 |
| 100 | 1,000 | 12.93 s | 141.2 s | 0.722 s | 395/495, 20 of 99 not reached |

At 50 computers the wall follows journal length across the four lengths.
With a short journal the processor time still rises about as the cube of
the computers, so the miss at 100 is not journal length. In both rounds
that fell short every computer was up: the round counted peers that
answered late as not reached. The offer is read whole once on the writer
and once on the receiver for each peer, and the register is refolded after
each ingest; the instrument stops every computer's own round
(`stop_sync`), so the rounds a receiver's ingest wakes in the product are
not in any reading here. The 75 and 100 processes printed their readings
and then did not exit before the 300 s guard.

## What the group does after a change lands

The instrument stops every computer's own round, so the readings above are
the writer's round alone. In the product each computer that takes a change
wakes its own round (`crates/svrngs-node/src/node.rs`, `on_write`). With
[react.patch](react.patch) and `SVRNGS_SCALE_REACT=1`, every other
computer's round runs at once after the push, none asleep, one reading each
on Fedora ([fedora-react.jsonl](fedora-react.jsonl)):

| Computers | App acts held | Rounds | Exchanges | Acts moved | Folds rebuilt | CPU | Wall |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 25 | 1,000 | 24 | 576 | 0 | 0 | 3.0 s | 1.4 s |
| 50 | 1,000 | 49 | 2,401 | 0 | 0 | 14.1 s | 6.4 s |
| 50 | 10,000 | 49 | 2,401 | 0 | 0 | 32.2 s | 24.7 s |
| 75 | 1,000 | 74 | 5,476 | 0 | 0 | 60.3 s | 31.4 s |

Nothing was left to move and no fold was rebuilt, and the step still cost
more processor time than the push it followed. Run a second time in the
same process, with every connection kept and nothing changed since
([fedora-react-twice.jsonl](fedora-react-twice.jsonl), one reading each):

| Computers | App acts held | Exchanges | First step, CPU | Again, CPU | Again, wall | Idle process after, CPU a second |
|---:|---:|---:|---:|---:|---:|---:|
| 25 | 1,000 | 576 | 2.6 s | 0.19 s | 0.04 s | 0.11 |
| 50 | 1,000 | 2,401 | 19.7 s | 2.29 s | 0.43 s | 0.34 |
| 50 | 10,000 | 2,401 | 32.5 s | 1.21 s | 0.28 s | 0.19 |
| 75 | 1,000 | 5,476 | 55.9 s | 5.29 s | 1.09 s | 1.65 |

So nine tenths of the first step is paid once: by a computer's first round
after its journal changed, and by first contact, since the instrument
converges its fixture without dialling and these rounds open every
connection. The two are not told apart here. What a group pays again on
every change is the second column: every computer exchanging digests with
every other. The last column is the whole process with no round running,
once every computer holds a connection to every other; before any of these
rounds it read 0.01 to 0.04. The wall is one process on one host.

## Bytes on the wire

The same second pass with every endpoint's sent bytes read before and after
it, then over ten quiet seconds at once and again 40 s later
([fedora-bytes.jsonl](fedora-bytes.jsonl), one or two readings each; the
patch is [react.patch](react.patch)):

| Computers | Digest, encoded | Bytes an idle exchange, both ways | Twice the digest | Quiet, 40 s on: bytes a second a kept connection |
|---:|---:|---:|---:|---:|
| 25 | 4,069 | 8,790 and 8,835 | 8,138 | 132 |
| 50 | 8,120 | 17,161 and 17,154 | 16,240 | 130 |
| 75 | 12,170 | 43,115 | 24,340 | not read |

At 25 and 50 an idle exchange is the two digests and about 650 to 920
bytes more. The 75 pass ran over a second, so what the endpoints send
between exchanges is in its figure. With no round running and no connection
opened, each kept connection still sends about 130 bytes a second each way:
3.2 and 6.3 kB a second a computer at 25 and 50. In the first ten seconds
after the pass the same reading was 31 to 93 kB a second a computer; what
that settling is was not traced.

## Join, wake and discovery

One probe per host/size where shown. No apps were lent in these probes;
the discovery test checks that each awake peer answered its inventory query.
It does not open an app or measure a lender's concurrent users.

| Computers (asleep) | Join known to all awake, Mac | Woken computer found by joiner, Mac | One discovery read, both hosts | Complete simultaneous discovery reads |
|---|---:|---:|---:|---|
| 25 (5) | 10.09 s, one admitter round | 9.11 s, after its first round | 3.00 s | 20/20 Fedora, 20/20 Mac |
| 50 (10) | 10.90 s, one admitter round | 9.30 s, after its first round | 3.00 s | 40/40 Fedora, 25/40 Mac |

Both 50-computer discovery bursts returned in about 3.04 s. Timing alone
would have called both a pass: the Mac returned incomplete inventories at
the deadline. The burst made 1,960 peer queries at 50 versus 480 at 25.
The Mac had other work running; its one-minute load averaged 33 at the
start of the 50-computer burst versus 5 on Fedora. This is a measured miss
on that host, not a rate of misses on users' networks.

## Repeat it

Use a separate checkout and `git submodule update --init`. The measurement
change that counts complete discovery results is the only diff for the test
file in `ee528885` relative to `836670ab`:

```sh
git diff 836670ab ee528885 -- crates/svrngs-node/tests/scale.rs | git apply -
cargo test --locked --release -p svrngs-node --test scale --no-run
```

On Fedora without clang's C headers, the build used
`BINDGEN_EXTRA_CLANG_ARGS="-isystem $(cc -print-file-name=include)"`. Use
`ulimit -Sn 65536` in that shell for the larger single-process trials. Give
[run.py](run.py) the built test executable and `scale 25 50`, or
`ring_join 25 50`, `ring_wake 25 50`, `ring_lends 25 50`, one at a time.
The Mac readings are in `first-scale.jsonl` and `mac-*.jsonl`; the Fedora
readings are in `fedora-*.jsonl`. The diagnostic Fedora rerun additionally
used [retain-push.patch](retain-push.patch) to preserve the push account if
the idle sample is unavailable. Its recorded 75-computer stage finished
before the test process timed out. The final two 120 s guard exits are in
[fedora-high-scale.log](fedora-high-scale.log).

For a public “works well up to 50 people” claim, run 50 participants or
distributed clients on the published release, across separate hosts, with
phone browsers using the relay, some laptops asleep, and a real shared app.
Measure complete discovery, successful opens and when users see each other's
writes, including a simultaneous open. Until then: **“Designed for groups
of around 25; 50 is our next pilot size.”**

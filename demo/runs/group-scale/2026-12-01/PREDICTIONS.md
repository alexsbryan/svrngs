# Group scale validation: bars before the run

The question is whether a group larger than 25 still feels responsive. Use
the scale instrument on the current committed source (`836670ab`), built in
release mode. The latest release tag is `v1.15.0` (`fbd03504`); this instrument
measures the current checkout, not the published artifact. Start with 25 as
the control, then 50, 100 and 150. Keep journal length fixed at 10,000 app
acts plus membership history, and close 20% of the peers for the asleep
round. Measure each point three times and report the median and range.

## Local replication bars

- Five new acts reach every other computer in one round, with no refusal,
  unreachable peer, or missing copy. An idle round moves zero acts and
  reaches all peers. With 20% asleep, only those peers are unreachable.
- The settled idle round costs less than 0.6 CPU-seconds (1% of a core at
  one round per minute). A five-act push takes at most 10 seconds wall
  time; an asleep idle round takes at most 10 seconds. Report misses and
  explain which part the sample can judge. These are one-machine bars.
- Prediction: 50 will pass the replication bars. The older idle fit gives
  about 0.03/0.12/0.35 CPU-s at 50/100/150 respectively; expect that order
  of growth, not a new fit. The older 25-computer post-view-removal push
  took 1.40 s once; expect 50 to take longer. Neither reading predicts the
  online/offline state of peers on real networks.

## Workflow bars

Use `ring_join`, `ring_lends` and `ring_wake` from the same instrument.
Begin with 25 and 50 computers, one fifth asleep, and expand where the
evidence warrants it. Require that the admitter's first round makes a
single join known to all awake peers, that a returned computer is found
after its own first round, and that all awake computers are accounted for
on a cold lends read and when every awake computer starts a lends read
at once. Median user-facing cold read at most 5 s, whole awake-group read
burst at most 5 s, and join known throughout the awake group within 15 s
of admission. Expect 25 to pass; predict 50 will pass the single-reader
and join bars, with simultaneous discovery the first likely miss.

A public claim also needs a field run on a supported release: 50 real
participants or representative distributed clients, including phone
browsers, a relay and sleeping laptops. Check that people can join, find
and open a shared app and see a new change. The local instrument does not
judge those Internet/phone/service-capacity conditions.

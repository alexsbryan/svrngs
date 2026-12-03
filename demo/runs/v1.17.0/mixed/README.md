# V1.17.0 candidate — mixed-release scene

**Passed** on macOS on 2 December 2026. Ana and Cy ran the V1.17.0
candidate (`2c71bb1d`), and Bo began on V1.13.3 (`7effd03a`).

```sh
sh crates/svrngs/tests/scenes/last-release.sh
lockf -k /tmp/svrngs-gate.lock \
  cargo test -p svrngs --test scenes mixed::mixed::chromium -- --ignored --nocapture
```

All three exchanged journal entries before and after Ana and Cy edited
Magnets. Ana and Cy each finished five rounds and asked Bo for the database
once in each round. Bo had no database until he restarted on the candidate,
then picked up both edits. When Cy added a column and wrote a note, Ana's
version 1 could move the magnet without losing that note on any copy.

The first run failed at enrollment: the test's current-build CLI client
refused V1.13.3's proof because it did not name a build. The passing run used
the existing app client for the pinned old node; it proves the connection
without requiring the server to be the CLI's build.

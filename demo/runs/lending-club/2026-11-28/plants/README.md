# The proof's three plants, rerun on the scene

Each file is the transcript of one run, with that plant in place:

```sh
cargo test -p svrngs-node --test door club::scene -- --nocapture
```

It was run on the commit that brought the scene
(`crates/svrngs-node/tests/door/club/scene.rs`), with Cargo's own build
lines left out. Each plant was put back before the next run, and the same
command then printed `LENDING_CLUB=passed`. See
[demo/lending-club.md](../../../../lending-club.md), "How to judge the run".

| File | Plant | The bar it fails |
|---|---|---|
| `ring-binding.txt` | `door.rs` `listed`: `keys.iter().find(\|k\| k.key.as_str() == pass.person)?` became `keys.first()?`, so any listed entry is taken for the signer's | C1: Film Club's account `Some(40)`, expected `Some(25)`, because Nora's ask under Waller Block was charged to Film Club |
| `check-then-start.txt` | `apps/club/server.mjs`: `take` hands out the slot and `run` adds the charge to the reservation 500 ms later | C2: "two 60s against 100 both started (answers 200 and 200)" |
| `live-check.txt` | `door.rs` `withdrawn`: the `Watched::Vouched` arm answers `true`, "still let in" | C3: "Film Club's live answer carries on past 2 s" |

The bars after the failing one inherit its state. Under the ring binding,
C2 fails on Film Club's account and C3 and C4 are could-not-judge. Under
the skipped live check, C4 is could-not-judge, because Film Club's jobs
still hold its one live slot.

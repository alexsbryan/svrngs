# The lending club, the fixture's run of 2026-11-28

The run of [demo/lending-club.md](../../../lending-club.md), on the fixture
backend. Its transcript is [transcript.txt](transcript.txt), as printed,
with Cargo's own build lines left out. The proof's three plants, each seen
failing, are in [plants/](plants/README.md). The same allocator in front of
a real model is reported apart, in its own record, [model/](model/README.md).

## Verdicts

| Bar | Verdict |
|---|---|
| C1 · One model, two agreements | passed |
| C2 · An allowance is a cap | passed |
| C3 · Remove a ring while it uses the model | passed |
| C4 · Removal stays local to the club | passed |

The run printed `LENDING_CLUB=passed`. This is one run, not a rate.

## What ran

```sh
cargo test --offline -p svrngs-node --test door club:: -- --nocapture
```

`test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 17 filtered
out; finished in 6.89s` (`club::rings`, `club::one_connection`,
`club::scene`).

- **svrngs:** `e8147fea247db5cc2675520857bf06af586315fc`, branch `club`, a
  clean tree.
- **Eudoxia:** `33fb5c883be241529fca07f5498c7f2a224bd4d7`, branch
  `club-vouch`, through the workspace's `[patch]` to `../eudoxia`
  (`Cargo.toml:44-46`). It holds `lend::vouch`.
- **The computer:** macOS 27.2.1 on arm64, rustc 1.95.0, Node v24.22.3.
  Every node is a scratch one, on loopback and direct iroh connections.

## Keys, redacted

The allocator names a key by its first eight characters
(`apps/club/server.mjs:79`); the record keeps only those. Every key is a
disposable one the test makes.

| Who | Key |
|---|---|
| Film Club's vouching key | `a87b8a99` |
| Waller Block's vouching key | `5b8649c0` |

## Debits and the queue

From the allocator's own `club|` lines. Each window is 100 units a key.

| Bar | Film Club (`a87b8a99`) | Waller Block (`5b8649c0`) | Queue and slots |
|---|---|---|---|
| C1 | Nora 25, Mei 10: 35 of 100 | Nora 15: 15 of 100 | One job at a time. Kim twice and Mei twice refused at the door: no start, no line. |
| C2, first fresh window | 60 reserved; a second 60 refused `429` while it held; settled at 40; another 60 reserved and settled: 100 of 100. A retry while it ran: `409`. A 10 refused `429`, `retry-after 3600`. | The Film Club retry under its pass: `409`, nothing charged. Then 100 reserved, settled at 30. | Both slots free when the two 60s were sent; one started. |
| C2, the next window | 10 reserved, settled at 5 | — | — |
| C3 | Mei's job live in slot 0 (30 reserved); Nora's ask in line, 0 ahead. At the cut: charged all 30, 30 of 100. Nora's ask left the line before it started. | Eli's job live in slot 1 (30 reserved), settled at 10; another job settled at 10: 20 of 100 | Slot 0 held "until the model says it stopped", then freed. The backend's starts stayed at 9 with a slot open. |
| C4 | Trusted again; a new ask settled at 10: 40 of 100 | — | Nothing that waited or was open came back. |

C4 also saw 11 jobs reach the model with no `x-svrngs-*` header, no
`authorization` and no `cookie`.

## The cut

```
$ svrngs unshare model --key "Film Club"
```

Reason for removing Film Club (the library's, written here; svrngs stores
no reason): the proof's C3, to end one ring's enrollment while both rings
use the model, and see the other ring's open answer go on.

On a monotonic clock from the moment that command returned:

- Mei's live Film Club answer ended at **961.5 ms**, with a chunk the model
  wrote after the removal.
- Nora's place in Film Club's line ended at **992.2 ms**.
- Eli's already-open Waller Block answer carried a chunk written after the
  cut, and Waller Block started another job.

The bar is 2 s.

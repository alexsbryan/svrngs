# The lending club, a real model's run of 2026-11-28

The same door, rings and allocator as [the fixture's run](../README.md), in
front of a real model instead of the fixture backend. It is reported apart
from the fixture's verdicts. Its transcript is
[transcript.txt](transcript.txt), as printed, with Cargo's own build lines
left out and the home folder written `~`.

## Verdicts

| Bar | Verdict |
|---|---|
| C1 · One model, two agreements | passed |
| C2 · An allowance is a cap | passed |
| C3 · Remove a ring while it uses the model | passed |
| C4 · Removal stays local to the club | could-not-judge |

- **C3 passed:** the door cut Mei's live Film Club answer and Nora's
  waiting Film Club ask in one pass, 412.4 ms after
  `svrngs unshare model --key "Film Club"` returned: Nora's place in line
  ended 667 ns after Mei's answer. Mei's answer was cut mid-answer, with no
  usage and no `[DONE]`. Eli's already-open Waller Block answer carried
  4096 more bytes after the cut. The allocator held Film Club's slot until
  the model's `/slots` said the job stopped, then left it idle: Nora's ask
  left the line before it started. Mei was refused at the door on the
  connection she held and on a new one, and Waller Block started another
  job.
- **C4 could-not-judge:** llama-server does not say what headers came with
  a job, so this run cannot see what reached the model. The fixture's C4
  judges that, and the rings' own records need no model.

This is one run, not a rate.

## What ran

```sh
cargo test --offline -p svrngs-node --test door club::model -- --ignored --nocapture
```

`test result: ok. 1 passed; 0 failed` (the test fails unless C1 to C3
pass), finished in 7.21s.

- **svrngs:** `db1cde5a579c08bc9c792cdcfb029a409b8c96ff`, branch `club`, a
  clean tree.
- **Eudoxia:** `33fb5c883be241529fca07f5498c7f2a224bd4d7`, branch
  `club-vouch`, through the workspace's `[patch]`, as in the fixture's run.
- **The model:** Qwen2.5-0.5B-Instruct Q4_K_M (`~/models/qwen2.5-0.5b.gguf`)
  under llama-server 10180 (`11b068d06`), Homebrew's, started by the test:
  `-np 2 -c 8192 --metrics --no-webui`, on loopback.
- **The computer:** macOS 27.2.1 on arm64, rustc 1.95.0, Node v24.22.3.
  Every svrngs node is a scratch one, on loopback and direct iroh
  connections.

Fixture values, the run's and not a product's: 1000 tokens a key a window
of an hour, two slots, a line of four, and a longest pass of 120 s.
`max_tokens` is the most a job may charge. A long answer asks for 900
with `ignore_eos`, so it still has output to give when it is cut.

## Keys, redacted

As in the fixture's run, the allocator names a key by its first eight
characters, and every key is a disposable one the test makes.

| Who | Key |
|---|---|
| Film Club's vouching key | `a87b8a99` |
| Waller Block's vouching key | `5b8649c0` |

## Debits and the queue

From the allocator's own `club|` lines. Each settlement equals the
`completion_tokens` the model reported in the answer the asker read.

| Bar | Film Club (`a87b8a99`) | Waller Block (`5b8649c0`) | Queue and slots |
|---|---|---|---|
| C1 | Nora, 48 reserved, settled at 2 | Nora, 48 reserved, settled at 2 | Kim with no pass, and Kim replaying Mei's pass: refused at the door, and the model's `tokens_predicted_total` did not move. |
| C2, a fresh window | Two 600s sent together: one ran and settled at 600; the other refused `429`. 401 with 400 left: `429`, `retry-after 3598`. 400 ran and settled at 2: 602 of 1000. | The same ask retried under Waller Block's pass: `409`, nothing charged, nothing predicted. Then its whole 1000 reserved, settled at 2. | Both slots free when the two 600s were sent. |
| C3, the allocator started again with one live job a key | Mei's 900 live in slot 1; Nora's 48 in line, 0 ahead. At the cut: charged all 900, 900 of 1000. Nora's ask left the line before it started. | Eli's 900 live in slot 0, settled at 900; another job reserved 48 and settled at 2: 902 of 1000. | Slot 1 was held until the model's `/slots` said it stopped, then freed, and stayed idle. |

## The cut

```
$ svrngs unshare model --key "Film Club"
```

Reason for removing Film Club (the library's, written here; svrngs stores
no reason): the proof's C3, to end one ring's enrollment while both rings
use the model, and see the other ring's open answer go on.

Nora's waiting ask came 407.0 ms after Mei's answer's head. The removal
came 50 ms past a whole second from Nora's head, so the door's watches of
Mei's answer and Nora's place rechecked it on the same instant. On a
monotonic clock from the moment the command returned:

- Mei's live Film Club answer ended at **412.4 ms**.
- Nora's place in line ended in the same pass, at **412.4 ms**.

## What this run changed

Its first run, on the allocator as it was, failed C1 and C2: llama-server's
last event nests `prompt_tokens_details` inside `usage`, which the
allocator could not read, so every answer was charged all it reserved.
The allocator now reads the model's own `completion_tokens`
(`apps/club/server.mjs`, `usageIn`), with a law holding llama-server's
event as it wrote it (`apps/club/server.test.mjs`).

The run before this one, at `56707fbd`, failed C3: "Film Club's waiting
ask started after its key was removed". Each open answer's watch at the
door rechecked its key on its own timer, phased from that answer's head,
so the door cut Mei's answer (532.7 ms after the removal returned) before
its recheck of Nora's place. The model confirmed Mei's stop at once, and
the allocator started Nora's ask in the freed slot (`reserved 48`). That
failed run is this bar's plant. Every watch now rechecks on one instant,
each whole sweep of the clock (`crates/svrngs-node/src/door.rs`,
`withdrawn`), so a removed key's answers are cut in one pass.

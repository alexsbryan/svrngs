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
| C3 · Remove a ring while it uses the model | failed |
| C4 · Removal stays local to the club | could-not-judge |

- **C3 failed:** "Film Club's waiting ask started after its key was
  removed". The door cut Mei's live Film Club answer 532.7 ms after
  `svrngs unshare model --key "Film Club"` returned. The model confirmed
  that job stopped, and the allocator took Nora's waiting Film Club ask
  from the line (`reserved 48`). The ask ran to its end, settled at 2, and
  Nora's answer ended 666.7 ms after the removal. The fixture's C3 holds
  the model's stop until the test confirms it, so it never meets this
  order of events.
- **C4 could-not-judge:** llama-server does not say what headers came with
  a job, so this run cannot see what reached the model. The fixture's C4
  judges that, and the rings' own records need no model.

This is one run, not a rate.

## What ran

```sh
cargo test --offline -p svrngs-node --test door club::model -- --ignored --nocapture
```

`test result: FAILED. 0 passed; 1 failed` (the test fails unless C1 to C3
pass), finished in 6.04s.

- **svrngs:** `56707fbd40f2cbe51b9cd9007c783301d0b0f04f`, branch `club`, a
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
| C3, the allocator started again with one live job a key | Mei's 900 live in slot 1; Nora's 48 in line, 0 ahead. At the cut: charged all 900. Then Nora's 48 reserved and settled at 2: 902 of 1000. | Eli's 900 live in slot 0. | Slot 1 was held until the model's `/slots` said it stopped, then freed; Nora's ask took it. |

C3 stopped at its first failed assertion, so the rest of that bar was not
judged in this run: that Mei's answer was cut mid-answer, that Eli's
already-open answer carried on after the cut, the refusals of a new Film
Club ask, and Waller Block's next job.

## The cut

```
$ svrngs unshare model --key "Film Club"
```

Reason for removing Film Club (the library's, written here; svrngs stores
no reason): the proof's C3, to end one ring's enrollment while both rings
use the model, and see the other ring's open answer go on.

Nora's waiting ask came 407.4 ms after Mei's answer's head. The removal
came 50 ms after the door's last check of Nora's place before it. On a
monotonic clock from the moment the command returned:

- Mei's live Film Club answer ended at **532.7 ms**.
- Nora's waiting ask started after that, and her answer ended at
  **666.7 ms**.

## What this run changed

Its first run, on the allocator as it was, failed C1 and C2: llama-server's
last event nests `prompt_tokens_details` inside `usage`, which the
allocator could not read, so every answer was charged all it reserved.
The allocator now reads the model's own `completion_tokens`
(`apps/club/server.mjs`, `usageIn`), with a law holding llama-server's
event as it wrote it (`apps/club/server.test.mjs`).

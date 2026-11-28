# Club

A library lends one model to whole rings, each under its own key and
allowance, without holding any ring's record or roster. svrngs lets in a
request whose pass a listed key signed, and tells the app only which key
vouched for it; this app keeps each key's slots, allowance and queue in
front of the model.

- **Shape:** lent. A program on the library's computer, in front of a
  model; svrngs holds the door.
- **Now:** `server.mjs`, the allocator, in front of `backend.mjs`, a
  fixture model whose jobs a test starts, holds, feeds and ends.

## The allocator

```
node apps/club/server.mjs --port 8090 --backend http://127.0.0.1:8091 \
  --slots 2 --per-key 1 --queue 4 --allowance 100 --window 3600
```

Lend its port. Each chat must come through svrngs, let in by a key the
library trusts: the allocator keys everything by `x-svrngs-vouched`, and
refuses a request without it. It never learns a person.

- A chat says `max_tokens`, the most it may use. In one step the allocator
  takes a free slot and reserves that much of the key's allowance, then
  starts the job in that slot (`id_slot`). Reserved plus spent never
  passes `--allowance`.
- When the job ends, the reservation goes and the completion tokens the
  model reported are spent. An answer that ends with no usage is charged
  all it reserved.
- Spent up: refused `429`, with the reset time in the body and
  `retry-after`.
- A key runs at most `--per-key` jobs at once. A streamed chat with no
  slot it may take waits in a line of at most `--queue`, first come first
  served. Its head is answered at once, `200` and the event-stream comment
  `: waits in line, <n> ahead: <why>`, so svrngs watches it while it
  waits: when svrngs cuts it, it leaves the line and never starts. The line
  full, or a chat that is not a stream: `503`. One whose turn comes when it
  no longer fits its allowance ends with an `error` event, status `429`.
- A closed connection stops its job. The slot frees only when the model
  says at `GET /slots` that it no longer runs that slot (the allocator asks
  every 100 ms), so a stop still under way holds its slot.
- A retry is not a second job. svrngs tells a marked ask's mark
  (`x-svrngs-ask`, from the holder, the lend and the client's
  `Idempotency-Key`), the same whichever ring's pass the retry comes
  under. The allocator keys each ask by that mark alone, so a retry of an
  ask that runs, waits or was answered is refused `409`: it starts nothing,
  and nothing is charged to its ring or another. An answered ask is
  remembered until the window it was charged in ends. One that never ran
  (it left the line, or the model did not take it) may be asked again. To
  ask again on purpose, send a new `Idempotency-Key`; an ask with none is
  always new.
- Each key's spending starts again every `--window` seconds, counted from
  the allocator's start.
- The model gets the body, `content-type` and `accept`; nothing of svrngs.

`--slots`, `--per-key`, `--queue`, `--allowance` and `--window` are the
library's to choose, so each is required.

### The test clock

A test that must open a fresh window from outside the process starts the
allocator with `--test-clock`. Then a line `step <seconds>` on its standard
input moves its clock forward, and it says so. Without the flag, standard
input is never read, so nothing reaching its port can move the clock.

## The fixture backend

```
node apps/club/backend.mjs --port 8091 --slots 2 --usage 40
```

It speaks the part of llama-server's protocol the allocator uses, so the
same allocator runs against it and against a real `llama-server`:

- `POST /v1/chat/completions` with `id_slot` starts a job in that slot and
  streams it. A busy slot is refused, so an allocator that starts more
  jobs than it has slots shows.
- Closing the job's connection is its stop. `GET /slots` saying the slot is
  no longer processing is the confirmation.
- `/fixture` is the test's: the start, stop and refusal counts, each job's
  state, and the routes that set the usage, hold stops, and write, end or
  confirm a job (the head of `backend.mjs` lists them).

`--slots` and `--usage` are the test's own values, so both are required.

## Its tests

```
node --test apps/club/backend.test.mjs
node --test apps/club/server.test.mjs
```

They run in svrngs's gate with every app's (`node web/tests/run.mjs apps`).

# Club

A library lends one model to whole rings, each under its own key and
allowance, without holding any ring's record or roster. svrngs lets in a
request whose pass a listed key signed, and tells the app only which key
vouched for it; this app keeps each key's slots, allowance and queue in
front of the model.

- **Shape:** lent. A program on the library's computer, in front of a
  model; svrngs holds the door.
- **Now:** `backend.mjs`, a fixture model whose jobs a test starts, holds,
  feeds and ends. The allocator in front of it comes next.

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
```

They run in svrngs's gate with every app's (`node web/tests/run.mjs apps`).

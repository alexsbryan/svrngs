# airlock-sim

A pretend 3D printer, P, for trying exact commands at the door. It is a
simulator: nothing heats. It is also an example to copy when a lent
program must run one approved piece of work once, and never anything
else.

It runs two ways.

- **A printer** (the default): `set_temperature` up to 260 °C and
  `list_files`, each dropped on the spot when its sensor file reads
  260 °C or more, or has no fresh reading.
- **A step controller** (`--state`): P takes registered work steps by
  number alone, `POST /ops/v1/run_step {"step": 17}`, and never a raw
  temperature.

## Run it

```
cargo run -p airlock-sim -- --listen 4410 --sensor ~/p/sensor --log ~/p/effects.jsonl
```

The sensor file holds `<celsius> <unix seconds>`, and a reading older
than 5 seconds is none. As a step controller, add
`--state ~/p/state --device ~/p/device`. The state folder is the
controller's own: it makes it open to you alone (`0700`) and its journal,
`journal.jsonl`, the same (`0600`), and it won't start on a folder or
journal that is anyone else's or open to others. The device folder is P
itself, its one queue slot and its own log of what it ran (`ran.jsonl`).

Lend it as a governed lend (`docs/guide/build.md`, "Say what it counts
and takes"): it says its one command, `run_step`, in its `/svrngs.json`.

## The step controller

The printer's owner sets up the work on the same computer, never
through the door:

| Ask | Body | What it does |
|---|---|---|
| `POST /issuer/v1/fund` | `{"units": 100}` | the funds every step draws on, set once |
| `POST /issuer/v1/register` | `{"step": 17, "order": "J", "revision": 1, "celsius": 240}` | a work step, under a number past every one given before; never changed or given again |
| `POST /issuer/v1/reserve` | `{"step": 17, "units": 80}` | holds funds for a step, only from what is free |
| `POST /issuer/v1/cancel` | `{"step": 17}` | before its claim, the step never runs and its hold is released once; after, it stands |
| `GET /ledger` | | funds set, spent, held by each step, and free |

A group then approves step 17 by its number. When a request for it
arrives, the controller runs it only if it is registered and holds
funds, its heat is under the owner's ceiling (260 °C), P's queue holds
that work or nothing, and P's own reading is fresh and cool. It writes
its claim to the journal before P is told anything, then the outcome
beside the work P says it ran and the approval the door named
(`x-svrngs-approval`).

A step runs once. A retry, after a restart too and under a new request
ID, gets the first outcome. A claim with no outcome written is settled
from P's own log, or kept uncertain with its hold, and never run again.
A cancel and a claim go into the same journal, and whichever is written
first wins.

One controller owns a journal at a time: it takes the journal's
exclusive lock before reading it, and a second copy is refused. Each
claim and cancel names the journal's head it was judged at, and is
taken only while that is still the head, when written and when read
back. A claim also records the funds it holds and a digest of its use,
so a use changed afterwards is refused when the journal is read.
Every line is judged against the journal before it is written, so a
line the journal could not take back is never written.

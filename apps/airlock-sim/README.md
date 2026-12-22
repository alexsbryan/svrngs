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

On first start the controller also makes two tokens in its state
folder: `door.token` and `issuer.token`. It runs a step only for a
request whose `Authorization` is `Bearer ` and the door token, and takes
the owner's asks below only with the issuer token. Lend it with the door
token as its password, so svrngs sends it on every request it lets in
and nobody it lends to sees it:

```
svrngs share 4410 --program printer --group <group>
```

Where it asks for what the program takes in its Authorization header,
paste `Bearer ` and the contents of `~/p/state/door.token`. The lend is
governed (`docs/guide/build.md`, "Say what it counts and takes"): the
controller says its one command, `run_step`, in its `/svrngs.json`.

Why the token: svrngs strips any `x-svrngs-` header a person sends and
sets its own, but anything else on this computer can reach the port
directly and type `x-svrngs-approval` itself. Without the door token
such a request runs nothing.

## The step controller

The printer's owner sets up the work on the same computer, never
through the door, each ask with `Authorization: Bearer ` and the issuer
token:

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

## What holds the journal

Only this controller adds to its journal, and the printer stops taking
work the moment anything else does.

- **Its own key.** On first start the controller makes an ed25519 key,
  `key` in its state folder (`0600`). Every journal line is signed by it
  at its place in the journal (the line and the hash of every line
  before), and every line is checked when the journal is read. A line
  anything else wrote, or one changed afterwards, fails that check.
- **Its own folder.** The state folder and everything in it are open to
  the user the controller runs as and no one else; on a folder or file
  that is looser or someone else's, it won't start.
- **One copy at a time.** The controller takes the journal's exclusive
  lock before reading it, so a second copy is refused. The lock keeps
  copies of this program apart; the key keeps everything else out.
- **Caught, never carried on.** If the journal grows under a running
  controller, it claims and releases nothing more, keeps every hold,
  and says why on each request. Started again, it refuses a journal
  with a line it didn't sign, naming the line, and changes nothing in
  it. A person looks, takes the line out, and starts it again.

What this doesn't cover: anyone who can read the key, which is you and
an administrator of the computer, can sign lines as the controller. Run
one controller per printer, as its own user if the computer has others
you don't trust with the printer. On Windows the folder check is not
made: keep the state folder in your own user folder, where Windows
gives others no access, and the key and the lock hold as above.

Each claim and cancel also names the journal's head it was judged at,
and is taken only while that is still the head, so of a cancel and a
claim the first written wins. Every line is judged against the journal
before it is written, so a line the journal could not take back is
never written.

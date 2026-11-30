# club — a lend can name a key it trusts

The operator, 2026-11-27: "a lend can name a key it trusts, instead of a
group it is in; anyone holding an unexpired pass signed by that key gets
in, and removing the key puts them all out".

The design is svrn-docs `rings/current/LENDING_CLUB_BUILD.md` (`799ccc4`):
§1 the model, §3 the declaration and commands, §4 admission, carry, watch
and cut, §5 the sentences that change, §6 the invariants I1–I15, §7 the
units. The proof is `LENDING_CLUB_FIRST_PROOF.md`, bars C1–C4. Each row
below names its unit and invariants there; read them before the row.

## Baseline

Branched from main at `c4efe078`. Lean: core 3,529 of 3,529, all code but
JavaScript 28,908 of 28,908, JavaScript 8,877 of 8,877. `apps/`, tests and
Eudoxia are uncounted.

After club-economize (-11, all in "all code but JavaScript"): core 3,529 of
3,529, all code but JavaScript 28,897 of 28,897, JavaScript 8,877 of 8,877.
CHARTER's envelope is counted from these: at most 29,197, 3,529 and 8,887.

## Estimates

Counted lines as `scripts/lean_check.py` counts them, from the design's §7.
"Measured" is the spike's figure (`TRUSTED_KEY.md`).

| Row | Counted in svrngs | Basis |
|---|---|---|
| club-economize | −4 to −30 | estimated |
| club-forward-move | +13 | measured |
| club-keys | +25 | 10 measured, 15 estimated |
| club-commands | +65 | estimated, the likeliest to run over |
| club-admit | +103 | 105 measured, less what moves to Eudoxia |
| club-cut | +4 | measured |
| club-removed | +8 | estimated |
| club-words | +8, +8 JavaScript | estimated |
| every other row | 0 | tests, `apps/club`, Eudoxia, `demo/runs/` |

About +226 and +8 JavaScript, against CHARTER's envelope of +300, 0 core
and +10 JavaScript over what club-economize leaves.

Landed so far: club-forward-move +7 (28,904), club-keys +37 (28,941),
club-commands +147 (29,088, e3a49b46; estimated +65, the refusals' words
and the open-to sentence uncounted), club-admit +98 (29,186, a581b6d2;
estimated +103, with club-cut's watch arm), club-removed +5 (29,191,
8ec0cb5c; estimated +8). 6 of the envelope remain against about 8
estimated for the rows left (club-words +8): a row that would cross it stops with
`needs-human`, as CHARTER says, and is not trimmed to fit.

## Rows

`door` below is `cargo test -p svrngs-node --test door`.

- [x] club-economize b4c4933f1 — depends [] — ONE UNIT, behaviour kept (design §7 E0):
  an economizing pass where this queue is about to add: `lend_for`'s
  constructions of `Asker`, `forward`'s identity block, the sites that
  name `Audience::`, and cli.rs's parsing of `share` and `unshare`.
  - Each cut is its own commit and changes no behaviour.
  - The last commit lowers each cap in `scripts/lean_check.py` to one past
    where the cuts land, and writes the counts it leaves into this file's
    "Baseline".
  - No cut is made by joining lines or by loosening a test.

  check: `python3 scripts/lean_check.py`; `door`;
  `cargo test -p svrngs-node --lib`.

- [x] club-origin b0fd3ca35 — depends [] — ONE UNIT, tests only (F1): a door-test
  origin whose numbered chunks the test releases, one at a time, so a
  stream can be held open with output still to give.

  check: `door origins::`, planted first: the origin emits on a timer.

- [x] club-rings aff76ef0c — depends [] — ONE UNIT, tests only (F2; I13): a fixture
  of two real ring records on computers that are not the library's. Nora
  is in both, Mei only in Film Club, Eli only in Waller Block, Kim in
  neither. The library holds neither record and neither names its key.

  check: `door club::rings`, planted first: the library's key in a roster.

- [x] club-one-connection 7182afe83 — depends [] — ONE UNIT, tests only (F3): a
  helper that sends two requests on one held QUIC connection and asserts
  they shared it.

  check: `door club::one_connection`, planted first: it dials again for
  the second.

- [x] club-backend c388126ac — depends [] — ONE UNIT (`apps/club`, A1): the fixture
  model backend. Two slots, a start count, jobs the test holds open and
  releases, a settable usage, a stop signal and its confirmation.
  `apps/club/README.md` says what the app is and how to run its tests;
  `apps/spot` is the nearest shape.

  check: `node --test apps/club/backend.test.mjs`, planted first: it
  confirms a stop before the job stopped.

- [x] club-allocator a3d488321 — depends [club-backend] — ONE UNIT (`apps/club`, A2;
  I10): the allocator. It keys an allowance by the vouching key it is
  told, reserves a slot and the most a job may charge in one step, starts,
  settles to the usage, and resets at the window. Its clock is injected.
  - The scene (club-scene) must open a fresh window from outside this
    process. Give the allocator one way for a test to step its clock that
    cannot be reached in ordinary use, say how in the README, and test
    that it is off unless asked for at start.
  - Fixture values (100 units a window, two slots) are the test's, labeled
    so; the allocator has no default nobody chose.

  check: `node --test apps/club/server.test.mjs`, planted first: check,
  then start, with a wait between (the proof's second plant).

- [x] club-queue 7ca84a249 — depends [club-allocator] — ONE UNIT (`apps/club`, A3;
  I9, I12): a queued request's head is answered at once, with a line
  saying it waits; a bounded queue; one live job for each key; a closed
  connection cancels its job; a slot frees only when the backend confirms
  the stop.

  check: the same command, each planted first: the head held until the
  job starts; the slot freed on disconnect.

- [x] club-retry 75bc5d2ac — depends [club-allocator] — ONE UNIT (`apps/club`, A4;
  I11): a retry is not a second job. One ask mark is one job and one
  charge, whichever key a retry arrives under.

  check: the same command, planted first: jobs keyed by key and mark.

- [x] club-vouch 9677507dc — depends [] — ONE UNIT, in `~/dev/eudoxia` on branch
  `club-vouch` (X1; I4, I5, I7's read-and-send, I8's fact): `lend::vouch`
  beside `lend::admit`. It decides, with no I/O, from the facts svrngs
  states: the signer is listed, the pass names this lend as its app, no
  link carries it, its end is within the longest the lender accepts, the
  ask is a read or a declared send, and no listed or holding key was
  removed. It answers when the admission lapses, or one named refusal.
  - Eudoxia's own AGENTS.md and checks apply (CHARTER, "Eudoxia").
  - Then, in svrngs, its own commit: the `[patch]` to that path.

  check: in Eudoxia's `community/`, `cargo test --test lend`, each rule
  dropped in turn first; in svrngs, `cargo test -p svrngs-node --lib door::`.

- [x] club-forward-move 3675de8b6 — depends [club-economize] — ONE UNIT, a move (D1):
  `forward` takes the headers it tells the service, not the `Asker`, and
  read, send and write are sorted in one place. No behaviour changes.

  check: `door` and `cargo test -p svrngs-node --lib door::`, every test
  unchanged.

- [x] club-keys 864b7fc5f — depends [club-economize] — ONE UNIT (D2; I14; design §3):
  the declaration holds the keys a lend trusts beside its groups. An
  entry has the key, the lender's words for it, the longest pass accepted,
  and a stamp set in the locked change that adds it. Nothing is written
  when there is no key, so such a file is byte for byte today's; a file
  with a key is refused by an older build. A lend with no group and no
  key is paused.

  check: `cargo test -p svrngs-node --lib lend::`, each planted first:
  `keys: []` written when empty; the stamp a constant.

- [x] club-commands c00c88988 — depends [club-keys] — ONE UNIT (D3; design §3):
  `svrngs share <port> --no-group`, `svrngs trust <lend> <key> --name
  <words> --longest <seconds>`, and `svrngs unshare <lend> --key <key or
  name>`. Each returns once its change is committed. Each refusal says
  what stopped, a short why, and the fix. `trust` has no default for
  `--longest`, and refuses a lend the key path cannot carry.

  check: `cargo test -p svrngs trust`, planted first: `unshare --key`
  leaves the entry.

- [x] club-admit d62e2262a — depends [club-forward-move, club-keys, club-vouch] — ONE UNIT (D4; I1–I5, I7; design §4): admission by a listed key, through
  `lend::vouch`, and the carry as nobody.
  - How a request was let in is one closed set chosen at admission, by a
    group or by a key, and what the service is told follows from it alone.
  - By a key: the service is told which key vouched, the ask mark where
    the client sent one, and the lend's label; no person, no key of the
    holder, no secret of the lender's; a read, or a send the lend
    declares.
  - By a group: exactly as today, on a lend that also lists keys.
  - `docs/DESIGN.md`, `docs/LENDING_SCOPE.md` and `docs/PROVIDER_LENDING.md`
    change in this commit, in the words the design's §5 gives.
  - Every branch traces at debug, the refusals included.

  check: `door key::`, each planted first: any listed entry taken for the
  signer's (the proof's first plant); the pass check skipped; the app rule
  dropped; the link rule dropped; the longest rule dropped; the group path
  tried first for a listed signer; the lend's secret passed to the key
  path. Then `door`, every earlier test unchanged.

- [x] club-cut 400d355f5 — depends [club-admit] — ONE UNIT (D5; I6; design §4): an
  open answer is watched by the entry that let it in. Removing the key
  ends it at the next sweep while another key's goes on; a lapsed pass
  ends it at its end; adding the key back revives none.
  - The arm, `Watched::Vouched(lend::Key)`, landed in club-admit
    (a581b6d2, door.rs `withdrawn`), since its lapse test needed it. This
    row writes `key::cut` and runs its plants against that arm; it counts
    0 unless the test finds the arm wrong.

  check: `door key::cut`, timed on a monotonic clock from the removal's
  return while the origin still has chunks, each planted first: the arm
  answers "still let in" (the proof's third plant); the watch compares the
  key alone.

- [x] club-removed 69ef103d5 — depends [club-admit, club-cut] — ONE UNIT (D6; I8):
  removal wins on the key path. A key a group held here removed is
  refused there, as signer and as holder, at admission and in the watch.

  check: `door key::removed`, planted first: the removal fact not stated.

- [x] club-words d2fc8ddd0 — depends [club-keys] — ONE UNIT (D7; I15): the home
  page's row and `svrngs` status say who a lend is open to, for groups
  only, keys only, both, and neither. The row is native elements with
  names a screen reader gets; nothing is shown only on hover.
  `share`'s closing lines (`Said::Shared`, "to the groups you chose …
  they can open it now") say who it is open to through `cli::open_to`, so
  `share --no-group` no longer claims groups (design §3 gives D7 that
  sentence; left by club-commands).

  check: `node web/tests/run.mjs unit`; `cargo test -p svrngs status`,
  planted first: the row says "paused" for a lend with a key.

- [x] club-scene 0724cee14 — depends [club-origin, club-rings, club-one-connection, club-queue, club-retry, club-commands, club-cut, club-removed] — ONE UNIT, tests and `demo/` (S1): bars C1–C4 as the proof's table has them,
  through the real door and the allocator on the fixture backend, driven
  by the real commands. One verdict a bar: passed, failed, could-not-judge
  or never-ran. The proof's three plants are rerun here and their failures
  kept. `demo/lending-club.md` is the run of show, as
  `demo/provider-lending.md` is for its scene, which it now says this
  replaces.

  check: `door club::`, with the three plants.

- [x] club-record 9a85072b5 — depends [club-scene] — ONE UNIT, evidence (S2):
  `demo/runs/lending-club/<date>/`. The commands, both revisions, redacted
  keys, queue and debit counters, the measured cut time, and the reason
  the run gave for removing Film Club beside its `unshare --key` line. No
  prompt and no roster.

  check: the record is in the commit, and each bar's verdict is in it.

- [x] club-model 7773471c2 — depends [club-scene] — ONE UNIT, evidence (S3): the
  same allocation path against the real model (PROMPT.addendum, "The real
  model run"), `max_tokens` as the most a job may charge. Reported apart
  from the fixture's verdicts, in its own record under the same folder.

  check: every case passed, failed, could-not-judge or never-ran, named.

- [x] HUMAN-eudoxia-push 33fb5c8 — depends [club-vouch] — the seat: push Eudoxia's
  `club-vouch` commit, then say its rev here. Pushed to Eudoxia's main:
  `33fb5c8` (`git ls-remote origin main`), after `scripts/check.py` passed. The whole check builds Eudoxia
  from its public repository, so the audit needs it pushed. No worker
  ticks this row or pushes.

- [x] club-pin 5d94b54f4 — depends [HUMAN-eudoxia-push, club-admit] — ONE UNIT, a
  move (X2): re-pin `eudoxia-community` to the pushed rev and remove the
  `[patch]`. Each `Cargo.lock` is regenerated, not edited by hand.

  check: `cargo test -p svrngs-node --lib door::`; `door key::`.

- [x] REVIEW-audit-club 98b101d94 — depends [club-pin, club-record, club-model, club-words] — the unchanged full `scripts/check.sh`, under the gate lock
  (PROMPT.addendum), exit 0. It
  also checks:
  - the trust floor and CSP are unchanged;
  - the counts are within CHARTER's envelope;
  - `ARCHITECTURE.md` and `docs/PLAN.md` §1 say what landed.

## Not in this queue

CHARTER, "What this queue does not build".

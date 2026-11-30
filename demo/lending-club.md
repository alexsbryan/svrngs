# The library lends one model to two rings

Local run of show and acceptance contract, 2026-11-28. It replaces
[provider-lending.md](provider-lending.md): there the library approved each
holder by hand. Here a lend can name a key it trusts: anyone holding an
unexpired pass signed by that key gets in, and removing the key puts them
all out. The design is in [DESIGN.md](../docs/DESIGN.md) §3 ("A lend opens
only to who its lender listed") and
[PROVIDER_LENDING.md](../docs/PROVIDER_LENDING.md). The allocator is
[apps/club](../apps/club/README.md).

Two scenes play it. **The borrower's side** is the acceptance scene: the
librarian and each group work on their home pages in a real browser, with
a real model, and a group's key is the link the library sends it
([docs/guide/borrow.md](../docs/guide/borrow.md)). **The library's side**,
after it, is the door and the allocator driven by hand, with no browser.

## The borrower's side, by the home pages

### Run it on one Mac

From the svrngs checkout, with Node, Playwright's Chromium
(`web/node_modules`), `/opt/homebrew/bin/llama-server` and
Qwen2.5-0.5B-Instruct Q4_K_M at `~/models/qwen2.5-0.5b.gguf`
(`SVRNGS_CLUB_MODEL` names another `.gguf`):

```sh
lockf -k /tmp/svrngs-gate.lock cargo test -p svrngs --test scenes borrow:: -- --nocapture
```

`scripts/check.sh` plays it in its "scenes" step. Each person is a
`svrngs` of this build with a `HOME` of its own under
`target/scenes/borrow-chromium/`, met at a relay on 127.0.0.1, each in a
Chromium of their own (crates/svrngs/tests/scenes/borrow.rs, its driver
borrow.mjs). Without the model or llama-server the scene is **never-ran**,
said with what was missing, and the gate fails on it. Nothing is
downloaded.

The printed lines are the transcript: `L1:` to `L5:` lines are what each
bar saw. The scene ends with one verdict for each bar: **passed**,
**failed** (with the assertion that failed), **could-not-judge** (a wait
that ran out on a host past the load bar, or a bar after one that did not
pass) or **never-ran**. It prints `BORROW_SCENE=passed` only when all five
passed.

### Who is in it

- **Lin** keeps Elm Street Library's computer. She is in one group of her
  own, Library staff, which her home page needs before it looks for what
  runs there. llama-server runs on her computer with two slots, so two
  answers stream at once, and ignoring the end of its answer, so an answer
  ends only when it is cut: the fixture's choice, not a product's.
- **Mei** is in Film Club and **Eli** in Waller Block, each a group of
  their own computer's. Neither group has the library in it.
- **Kim** is in no group and has no link.

### Run of show

| Bar | What happens | What is observed |
|---|---|---|
| **L1 · The librarian lends to two groups, a link each** | Lin looks for programs on her home page, names llama-server's `model`, lends it to Library staff and says yes. On its row she types Film Club and Elm Street Library and presses **Lend to a group**, then Waller Block. | Before anything is lent to a group, the row says what they can and cannot do, and that anyone they pass the link to can use it. Each group gets a link of its own; the library's name stays typed. |
| **L2 · Each member pastes the link, opens the model and types** | Mei pastes Film Club's link into the box under **Join a group from a link**; Eli pastes Waller Block's. Each presses **Open model** and types into llama-server's own chat page. | Nothing is asked. Each page says "model, lent to “Film Club” by “Elm Street Library”. Open it below." and never names the other group. Both answers stream from the real model. Lin's row, opened again, says "Film Club: used from 1 computer, in use now" and the same of Waller Block, and names no one. |
| **L3 · The librarian stops Film Club while both use it** | With both answers streaming, Lin presses **Stop lending** on Film Club's line, then **Yes, stop lending**. Each member's page is read every 100 ms from 1.5 s before the press to 6 s after. | Lin's row says "Film Club can no longer use model. 1 answer was stopped. Waller Block is unaffected." Mei's page stops changing within **2 s** of the press, on the driver's clock; Eli's still grows after that. |
| **L4 · A stranger with no link gets nothing** | Kim pastes a link that names the library's computer, `model` and Film Club, with a secret the library never made, and presses **Open model**. | Her page listed nothing before. Her tab says "The library this link names, “Elm Street Library”, does not take it for “Film Club”: it was stopped, or never lent. Ask them for a new link." No chat page opens. |
| **L5 · Film Club's link after the stop says who stopped it** | Mei's model tab is loaded again. Mei pastes Film Club's link again on her home page. | The tab, the words below the box and the link's row each say the sentence above, and no **Open model** is offered. |

The one page error the scene lets pass is llama-server's own: its chat page
starts its service worker, which reads `FetchEvent`, a name a page's worker
has not got. The chat goes on.

### How to judge the run

The scene is watched failing on its plant: **the stop not reaching the
door**, the door's sweep answering a listed key's use still listed
(`crates/svrngs-node/src/door.rs` `withdrawn`). L3 fails: Mei's answer goes
on past 2 s, and L4 and L5 are could-not-judge after it.

This is an automated engineering run with no human participants. One run
is not a rate. Phones do not borrow; a real library's trial needs its own
evidence. The run of 2026-11-28 is recorded in
[runs/lending-club-borrow/2026-11-28/](runs/lending-club-borrow/2026-11-28/README.md).

The changelog's pictures of this scene (`docs/pictures/borrow/`, shown in
`RELEASES.md`) are its own pages, captioned, from one run of
`sh crates/svrngs/tests/scenes/borrow-pictures.sh`.

## The library's side, through the door

### Run it on one Mac

From the svrngs checkout, with Node on the path and the Rust dependencies
already in Cargo's cache:

```sh
cargo test --offline -p svrngs-node --test door club:: -- --nocapture
```

Nodes use temporary data directories, disposable keys, loopback ports and
real, direct iroh connections. There is no relay, no website, no browser
and no installed svrngs. The allocator (`apps/club/server.mjs`) and its
fixture model (`apps/club/backend.mjs`) run as `node` processes on
loopback. The printed lines are the transcript: `$` lines are what the
library did, `club|` lines are the allocator's own, `model|` lines are the
backend's, and `C1:` to `C4:` lines are what each bar saw.

The scene is `door club::scene` (`crates/svrngs-node/tests/door/club/scene.rs`).
`club::rings` and `club::one_connection` are its fixtures, each tested on
its own. The scene ends with one verdict for each bar: **passed**,
**failed** (with the assertion that failed), **could-not-judge** (what the
bar needs could not be set up) or **never-ran** (the allocator or the model
could not start). It prints `LENDING_CLUB=passed` only when all four
passed, and the test fails otherwise.

### Who is in it

- **The library** holds no ring. It lends `model`, the allocator's port,
  as `svrngs share <port>` with no `--group` declares it, plus a credential of
  its own for the model that no key-vouched request may carry.
- **Film Club** (Mei and Nora) and **Waller Block** (Eli and Nora) are two
  real ring records, each on its founder's computer. Nora is the only
  person they share. Each ring has a key made to vouch for its people,
  which stands in neither roster.
- **Kim** has the same reference and belongs to neither ring.

Fixture values, the proof's and not a product's: 100 units a key per
one-hour window, two slots and a line of four. Each pass lasts as long as
the one a member's computer signs, the longest svrngs accepts from a key it
trusts. The allocator keeps each key to one
live job, except in C1 and C2: it is started with `--per-key 2` there, so
that in C2 Film Club can use both slots. It is then started again with
`--per-key 1`, and approved again as `svrngs approve` approves a program
that has restarted. `--test-clock` lets the scene open a fresh window from
outside the allocator's process.

### Run of show

| Bar | What happens | What is observed |
|---|---|---|
| **C1 · One model, two agreements** | `svrngs trust model <key> --name "Film Club"`, then the same for Waller Block. Nora asks once under each ring's pass. Mei asks under Film Club's, with a forged header naming Waller Block's key. Kim asks with no pass and with Mei's; Mei asks with Nora's Waller Block pass and with a pass her own key signed. | Both of Nora's asks reach the one model, and the allocator's settlement lines charge Film Club 25 and Waller Block 15. Mei's ask is charged to Film Club. Each refused ask gets a `403` with `x-svrngs-refused: pass`, the backend's start count does not move, and the allocator prints no line. |
| **C2 · An allowance is a cap** | A fresh window. Two 60-unit asks against Film Club's 100, sent together with both slots free. The first settles at 40 and another 60 runs under an `Idempotency-Key`. It is retried while it runs, then retried under Waller Block's pass. Then a 10-unit ask. Waller Block reserves its whole 100. The clock steps a window. | One of the two 60s starts; the other gets a `429` with its reset time. After 40 settles, a 60 starts. Both retries get a `409` and start nothing, and Waller Block is charged nothing. At 100 spent, the 10 gets a `429` with `retry-after`. Waller Block's 100 starts. After the step, Film Club's next ask starts. |
| **C3 · Remove a ring while it uses the model** | Mei's Film Club job and Eli's Waller Block job are live and streaming. Nora's Film Club ask waits in line (its head is answered at once, so the door watches it). The backend holds stops until the scene confirms them. `svrngs unshare model --key "Film Club"`; the timer starts when it returns. The model writes another chunk to Mei's job. | Mei's answer and Nora's place in line both end within **2 s**, on a monotonic clock, while the model still had output to give. Eli's already-open answer carries a chunk written after the cut. Film Club's slot frees only after the backend confirms the stop, and nothing starts after that. Mei is refused on the connection she held and on a new one. Waller Block's next job starts. |
| **C4 · Removal stays local to the club** | `svrngs trust` Film Club's key again. Mei asks again. The library's allocator, model and computer stop. Each ring appends an act. | Nothing that waited or was open comes back. Under the fresh entry, Mei's new ask starts. No job of the scene reached the model with an `x-svrngs-*` header, `authorization` or `cookie`. The library held no ring's record. With the library stopped, each ring reads its own new act, the other ring's computer holds none of it, and neither roster names the library. |

### How to judge the run

The scene is watched failing on the proof's three plants. Each failure is
kept in [runs/lending-club/2026-11-28/plants/](runs/lending-club/2026-11-28/plants/):

- **The ring binding dropped:** the door takes any listed entry for the
  signer's (`door.rs` `listed`, `keys.first()`). C1 fails: Nora's ask under
  Waller Block is charged to Film Club.
- **Check, then start, with a wait between:** the allocator reserves the
  charge 500 ms after it hands out the slot (`apps/club/server.mjs`). C2
  fails: both 60s against 100 start.
- **The live check skipped:** the watch's arm for a listed key answers
  "still let in" (`door.rs` `withdrawn`). C3 fails: Film Club's live answer
  carries on past 2 s.

Under a plant, the bars after the one that failed may also fail or be
could-not-judge, because they inherit its broken state. The saved runs keep
those lines as they were.

This is the fixture's run. The same allocator in front of a real model
(Qwen2.5-0.5B under llama-server, `max_tokens` as the most a job may
charge) is reported apart, in its own record under the same folder:
`door club::model` (`crates/svrngs-node/tests/door/club/model.rs`), run by
hand with `cargo test --offline -p svrngs-node --test door club::model --
--ignored --nocapture`, its record
[runs/lending-club/2026-11-28/model/](runs/lending-club/2026-11-28/model/README.md).
The fixture's run record (commands, revisions, redacted keys, queue and debit
counters, the measured cut time) is
[runs/lending-club/2026-11-28/](runs/lending-club/2026-11-28/README.md).

This is an automated engineering run with no human participants. Who
inside a ring holds its key, listing a key from the home page, phones,
relays, other networks and a real library each need their own evidence.

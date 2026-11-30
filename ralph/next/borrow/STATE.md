# borrow — a group uses what a library lends it

The operator, 2026-11-28: "a group key per external lend that you consume
where you take it (or however many the lender allows) and have to put it
back when you're done", and, of how the key reaches a group's members:
"Let's go with the paste link".

The design is svrn-docs `rings/current/LENDING_CLUB_BORROW.md`
(`ce1ce32`): "The model", what the librarian and the borrower each do,
"What is reused, and what is new" (new 1 to 6), "What must stay true"
(B1 to B9), "What was dropped, and why" and "What the trial found". The
trial is `lending-club-diligence/BORROW_SPIKE.md` and its diff, of which
Q1 and Q5 still stand. Each row below names its part there; read it
before the row.

## Baseline

Branch `borrow`, from `club` at its audited head. borrow-economize writes
the counts it leaves here; CHARTER's envelope is counted from them: at
most +300 of all code but JavaScript, 0 of the core, +70 of JavaScript
(the seat, 2026-11-28: +200 at first; the 100 it had held back of the
operator's raise of +300 are given to the queue, when borrow-limit
found none left).

The operator, 2026-11-28, when borrow-review-words found none left: a
further +100 of all code but JavaScript and +80 of JavaScript, for that
row and borrow-home-borrower, each landing only what it uses. The
ceilings are now the core 3,529, all code but JavaScript 29,597,
JavaScript 9,034. A worker still does not edit the caps: it parks its
patch and the seat lands it.

borrow-economize left, as `python3 scripts/lean_check.py` prints them:
the core 3,529, all code but JavaScript 29,197, JavaScript 8,884 (from
3,529, 29,201 and 8,885 at `a84efa87`). The envelope's ceilings are
therefore the core 3,529, all code but JavaScript 29,497, JavaScript
8,954.

## Estimates

Counted lines as `scripts/lean_check.py` counts them. "Measured" is the
trial's figure, split afterwards by putting files back one at a time.

| Row | Counted in svrngs | Basis |
|---|---|---|
| borrow-economize | below zero | estimated |
| borrow-commands | below zero | estimated: two flags and a paragraph go |
| borrow-send-alpn | +5 | estimated |
| borrow-link | +106 | measured at 18909bc0 (estimate was +25) |
| borrow-reach | +75 | measured at 53b7d75b (estimate was +65) |
| borrow-stopped | +15 | estimated |
| borrow-limit | +23 | measured at d919b617 (estimate was +20) |
| borrow-home-library | +15, +30 JavaScript | estimated |
| borrow-home-borrower | +15, +30 JavaScript | estimated |
| every other row | 0 | tests, terms, `demo/`, docs |

About +160 and +60 JavaScript before the pass's cuts, against an envelope
of +300, 0 core and +70 JavaScript over what borrow-economize leaves. A
row that would cross the envelope stops with `needs-human`, as CHARTER
says, and is not trimmed to fit.

After borrow-link (18909bc0, 29,295 of the envelope's ceiling 29,397):
102 left for rows that estimate 130. The seat raised borrow-link's cap
inside the envelope (CHARTER, "Each counted row raises a cap only by
what it lands"). A later row that would cross 29,397 stops with
`needs-human`, as above.

After borrow-reach (53b7d75b, 29,370 of 29,397): 27 left for rows that
estimate 65 (borrow-stopped +15, borrow-limit +20, borrow-home-library
+15, borrow-home-borrower +15). The seat raised borrow-reach's cap inside
the envelope, as for borrow-link. A row that would cross 29,397 stops
with `needs-human`, saying what is over and why; it is not trimmed.

After borrow-limit (d919b617, 29,420 of 29,497): 77 left for the two
home rows, which estimate 30 and +60 JavaScript (borrow-home-library +15,
+30 JavaScript; borrow-home-borrower +15, +30 JavaScript). The seat raised
borrow-limit's cap inside the envelope, as for borrow-reach. A row that
would cross 29,497 stops with `needs-human`, saying what is over and why.

After borrow-home-library (cd4c3bc9, 29,491 of 29,497; JavaScript 8,954
of 8,954): the seat landed the worker's parked patch and raised its caps
inside the envelope, as for borrow-limit; the worker's own cap edit was
refused as a cap change, which is the seat's to land. The row needed +71
and +70 JavaScript against its estimate of +15 and +30, after an
economizing pass its commit's `Size:` paragraph names. 6 lines and no
JavaScript are left, so borrow-home-borrower (estimated +15, +30
JavaScript) will cross the envelope: it builds and parks its patch as
this row did, then stops with `needs-human` saying what is over and why,
for the operator's raise. It is not trimmed to fit.

After borrow-review-refusals (1bda8b82, 29,497 of 29,497; JavaScript
8,954 of 8,954): the seat landed the worker's parked patch and raised the
all-code cap to the envelope's ceiling, as for borrow-home-library; the
charter's envelope covers it, so it is not the operator's. Reproduced
before landing: `git apply --check` on fedd49d1; the three new `door
borrow::stopped_*` tests failed with the patch's src files put back to
fedd49d1, and with the patch `--test door` 32 passed, `--lib` 255
passed; `lean_check.py` 29,497. Nothing is left in the envelope:
borrow-review-words and borrow-home-borrower each build and park their
patch, then stop with `needs-human` for the operator's raise. The
director, 2026-11-28, borrow-review-words attempt 1: reproduced its parked
patch at de7746ec, 29,513 of 29,497 (+16); sent to the operator with
`ctl/parked/borrow-review-words.operator.md`, recommending +16 and a pool
of +100 and +80 JavaScript for borrow-home-borrower. The
worker's private notes (the 240 s pass, a crafted link's first open, the
carried-app variant) are filed in svrn-docs
`rings/current/lending-club-diligence/BORROW_SECURITY_REVIEW.md`.

Carried from borrow-reach: a pasted link goes before the group path when
the library is also in a group held here (`origin::serving`; tested by
`reach_by_the_link_first_when_the_library_is_in_a_group_here`).

Carried from borrow-link to the rows after it:
- The library's name is typed (`trust --from`): a library in no group
  has no name svrngs keeps. borrow-home-library's "Lend to a group"
  asks it beside the group's name, or keeps the one typed last.
- `trust --from` writes the build's relays into the link
  (`RelayConfig::build`), since the command reads no running node. The
  home page's route runs in the node and writes the relays it is
  reached at; borrow-home-library uses those, not the build's.

## Rows

`door` below is `cargo test -p svrngs-node --test door`.

- [x] borrow-economize 0c79e7e71 — depends [] — ONE UNIT, behaviour kept: an
  economizing pass where this queue is about to add: `origin.rs` (`reach`,
  `own_pass`, `carried`, `serving`), `lend.rs`'s key entries, `cli.rs`'s
  `trust` and `unshare`, `home.rs`'s lend routes, and the home page's
  lend rows and link box (`lent-row.js`, `what-you-lend.js`,
  `running-here.js`, `link-box.js`, `open-link.js`).
  - Each cut is its own commit and changes no behaviour.
  - The last commit lowers each cap in `scripts/lean_check.py` to one past
    where the cuts land, and writes the counts it leaves into this file's
    "Baseline".
  - No cut is made by joining lines or by loosening a test.

  check: `python3 scripts/lean_check.py`; `door`;
  `cargo test -p svrngs-node --lib`; `node web/tests/run.mjs unit`.

- [x] borrow-commands aba6907b9 — depends [borrow-economize] — ONE UNIT (design,
  "What was dropped" 4, 5 and 8; the trial's Q1 "Found"): what `club`
  built loses what only added friction.
  - `trust` loses `--longest`. svrngs sets the longest pass a key's entry
    accepts itself, from the one constant the member's computer signs
    with (`OWN_PASS_FOR`), which keeps its one home.
  - `share` loses `--no-group`: a lend is shared, and who it is open to is
    added after. A lend open to nobody yet says so, with the command and
    the home page's control that open it.
  - `trust`'s help loses its how-it-works paragraph. It says what
    borrowers can and cannot do.
  - Club's scene, its run of show (`demo/lending-club.md`) and the guide
    change in this commit to the commands as they now are.

  check: `cargo test -p svrngs --test verbs share::`; `door key::`; `door
  club::`, planted first: a key added with a longest shorter than the
  pass a member's computer signs (every request is refused as outlasting).

- [x] borrow-send-alpn 1bf23531e — depends [borrow-economize] — ONE UNIT, a move
  (Q1, "A real build must"): `Net::send` takes the ALPN, in both `Net`
  implementations, and every caller passes the one it used. No behaviour
  changes.

  check: `door`; `cargo test -p svrngs-node --lib`, each passing unchanged.

- [x] borrow-link 18909bc0 — depends [borrow-commands] — ONE UNIT (new 1; B1, B2,
  B8, B9): the library makes the link. One act draws a link
  (`invite::draw`), lists the key it carries (`Token::key`) on the one
  lend under the name the librarian typed, with `lend::trust`, and gives
  the link. Nothing is kept of the link's secret at the library but the
  key's public half, as for any key it lists.
  - The link says it is a borrow link, and carries the lend's label and
    the two names the borrower's page shows (the library's, and the
    group's as typed), so the borrower's computer asks nobody what it is.
    A group's link and a guest's still read as before, and each of the
    three kinds pasted where another belongs is told so in a sentence.
  - No route, listener or ALPN is added: nothing is presented to the
    library or claimed from it.
  - A second link for the same name is refused with what to do (stop the
    first, or New link).
  - `svrngs` has the command for it, for scripts, printing the link and
    nothing else of the key. Each branch traces at debug, and no trace
    carries the link or its secret.

  check: `cargo test -p svrngs --test verbs trust`; `door borrow::link`,
  planted first: the key listed on a second lend as well (B9: a pass
  under the link opens only the lend it was made for). A link decodes
  back to its label and names.

- [x] borrow-reach 53b7d75b — depends [borrow-send-alpn, borrow-link] — ONE UNIT
  (new 2 and 3; B2, B3; Q1): a member's computer keeps a pasted borrow
  link and opens the lend with it.
  - Keeping: the link goes into a file of svrngs's own on that computer,
    readable by that person alone, in no group's record and no line an
    app or a program is handed. Pasting it again changes nothing.
  - `serving` gains the borrowed case as a closed set's variant, read
    before the case that needs the lender in a group held here; `reach`
    signs the pass with the link's key, this computer the holder; the
    request goes on one held connection on the lend's ALPN, not a fresh
    one each time.
  - The library is told the key, a mark and the lend's label, never a
    person.
  - When the library is also in one of the member's groups, the row
    decides the order, says why in the commit, and tests it.
  - `svrngs` has the command to keep a link, for scripts.

  check: `door borrow::reach`, planted first: the origin signs with the
  computer's own key (403). Read and a declared send pass, a write is
  refused in the lend's words, a label nothing was borrowed as is 404,
  two requests share one connection, two computers holding one link both
  get in, and no debug trace or `/v1/rail/log` line carries the link.

- [x] borrow-stopped 3395bf107 — depends [borrow-reach] — ONE UNIT (B5, B6): the
  stop, said on the borrower's side, and a new link. The cut itself is
  club's and is not changed. A request under a key the library took away
  is refused by the door as it is today; the borrower's computer, which
  knows which library and group the link named, says "Elm Street Library
  stopped lending this to Film Club", asks no more under that link, and
  keeps saying so for a link pasted after. The library's door remembers
  nothing of a key it removed. A new link is a stop and a fresh link in
  one act; pasting it replaces the stopped one. `svrngs` has both, for
  scripts.

  check: `door borrow::stopped`, planted first: the borrower's computer
  asking again after the refusal. The open answer ends inside 2 s on a
  monotonic clock, another key's answer goes on, and the stopped link's
  next open says the library's name and the group's.

- [x] borrow-limit cb037ac84 — depends [borrow-reach] — ONE UNIT (new 6; B4): a
  limit the librarian may set for a group, of computers at once. A key's
  entry may carry it; nothing sets it unless the librarian does. The door
  counts the computers with an answer open under the key, by the people
  limit it already has (`door/limit.rs`) wherever that fits, so one
  computer's several requests are one. Over the limit the door refuses
  with svrngs's busy kind of refusal, and the borrower reads "Everyone Elm
  Street Library lets Film Club have at once is using model. Try again in
  a moment." Nothing waits in a line and nothing asks again by itself.

  ANSWERED (the seat, 2026-11-28): the envelope's ceiling is now 29,497
  ("Baseline"). Land `ctl/parked/borrow-limit.patch` as built, with the
  DESIGN.md line its note names.

  check: `door borrow::limit`, planted first: requests counted (one
  computer's second request is refused under a limit of 1). A second
  computer is refused under a limit of 1 and let in when the first's
  answer closes; a key with no limit is never refused as busy.

- [x] borrow-chat ca18d0401 — depends [borrow-reach] — ONE UNIT (new 5; Q5):
  llama-server's own chat page works through a lend to a borrowing
  group, with nothing written by hand. Its terms
  (`programs/llama-server.txt`) gain the chat request for a key-admitted
  use. If the terms cannot say that without also opening chat to every
  app on a group's path, stop with `needs-human` and say what the terms
  would need. `/slots` and the model-loading routes stay kept back, and
  the page's handling of that refusal is checked.

  ANSWERED (the seat, 2026-11-28): A. Add the one terms line. An app a
  member opened and ticked may then chat as that member, who can already
  chat by hand, after the lender's yes at share and the member's for that
  app. No key-only send is built.

  check: `door borrow::chat` on the real model (PROMPT.addendum), planted
  first: the terms as they were (the chat request is refused). Never-ran,
  said with what was missing, if the model or llama-server is absent.

- [x] borrow-home-library cd4c3bc9 — depends [borrow-link, borrow-stopped, borrow-limit, borrow-chat] — ONE UNIT (design, "What the librarian does" 1 to 4; B7): the home page's row for a lend gains, in the design's words:
  - "Lend to a group": the group's name, the link to copy, and before
    anything is lent what they can and cannot do, the sentence about
    passing the link on among it;
  - a line for each borrowing group ("Film Club: used from 6 computers,
    last used 3 minutes ago"), with Stop lending and New link. Never a
    person's name;
  - Stop asks once, then says what stopped, how many answers ended, and
    who is unaffected;
  - the limit, on the group's line, empty until the librarian fills it.

  check: `node web/tests/run.mjs unit`; the home page's browser test for
  the row, planted first: a computer's key or address shown on the row.
  The a11y output names every control, and the row holds at the large
  fixture.

- [x] borrow-home-borrower 70db0a070 — depends [borrow-reach, borrow-stopped, borrow-limit, borrow-chat, borrow-review-words] — ONE UNIT (design, "What the borrower does" 1 to 4; B7): the borrower's home page.
  - A borrow link pasted into the box that already takes a link is kept,
    and the page says "model, lent to Film Club by Elm Street Library."
    No question is asked.
  - The lend is on the home page from then on; they open it and type.
  - At the library's limit, and when the library stops: the design's two
    sentences, and nothing asked again by itself.
  - The page never says key, pass or another group's name.

  ANSWERED (the seat, 2026-11-28): landed from the parked patch, inside
  the operator's raise, caps at 29,556 and 9,010. Confirm it at the head
  and report done.

  check: `node web/tests/run.mjs unit`; the home page's browser test for
  the flow, planted first: a pasted borrow link treated as a group's
  (the page asks to join). The a11y output names every control.

- [x] borrow-guide 35e7e36de — depends [borrow-home-library, borrow-home-borrower] — ONE UNIT, docs: `docs/guide/` says how a librarian lends to a group and how a group borrows, by the home page, with the commands after for scripts. It says once, plainly: anyone the link is passed to can use the lend until the library stops it, someone a group removes among them, and New link is the cure; and phones do not borrow yet. `ARCHITECTURE.md` and `docs/PLAN.md` §1 say what landed.

  check: `scripts/check.sh --fast` in the commit hook; every command the
  guide gives is run on a scratch node and its output is as written.

- [x] borrow-review-refusals 0c151a8d8 — depends [borrow-stopped] — ONE UNIT (the seat's review, svrn-docs `rings/current/lending-club-diligence/BORROW_SECURITY_REVIEW.md` finding 1; B5, B6): a member's computer marks a link stopped only when its library says the key is no longer listed. Read the finding whole first, and reproduce it before changing anything.
  - The door answers a pass from a key that is still listed, and refused
    for another reason (a clock apart, a pass too long, a clock it cannot
    read), with a refusal kind of its own, never the kind a removed key
    gets. The member's computer marks nothing on it and says what
    happened and what to do, in the link's names.
  - The borrowed pass is signed well short of the longest its library
    accepts (about a minute), so two clocks a few seconds apart are not a
    refusal.
  - Finding 2: a link marked stopped no longer goes before the group's own
    path when its computer is a contact here, so a crafted link cannot
    take a friend's lend away.

  check: `door borrow::` gains a test of each case, planted first: a
  member's clock a few seconds ahead of its library's, with the key
  listed, marks the link stopped (red at this row's start).

- [x] borrow-review-words 65022273b — depends [borrow-review-refusals] — ONE UNIT (the same review, findings 3, 4, 5 and the first two lines of 7):
  - a link's two names are parsed as names are everywhere else (their
    length, and no character that hides or reorders text), and are said as
    what the link claims until its library has answered;
  - a link cut short is refused without being printed back whole;
  - the help's sentence about what the library is told says what it is
    told: this computer's key and its address, and no name. The member is
    told the link is a secret, and that the page it opens is served by
    whoever made the link;
  - a kept file that cannot be read is said, not passed over, and a mark
    that could not be written is traced where a person sees it.

  ANSWERED (the seat, 2026-11-28): the operator raised the envelope
  ("Baseline"). The seat landed the parked patch as built; confirm it at
  the head and report done.

  check: focused tests of the parse and of the words, each planted first.

- [x] HUMAN-borrow-review — depends [borrow-reach, borrow-stopped] — the
  seat: the written security review of the link and the borrower's file
  (CHARTER, "Landing"), filed in svrn-docs
  `rings/current/lending-club-diligence/`, and what it asks for fixed or
  sent back as rows. No worker ticks this row.

- [x] borrow-remove f180bff58 — depends [borrow-home-borrower] — ONE UNIT (the operator, 2026-11-28: "add the basic remove (crud in a UI is kind of table stakes for UX)"): each row of the borrower's "Lent to your group" list has a Remove, on a working link and on a stopped one.
  - Remove takes the kept link and its stopped mark off this computer;
    the row goes from the list at once, and the lend no longer opens from
    here. Pasting the link again keeps it as before. Nothing is told to
    the library.
  - It is a native button, named with what it removes ("Remove model,
    lent to Film Club"), reachable by keyboard, never shown only on
    hover. No dialog: the link is still in the group's chat.
  - The home page only; no command. If `docs/guide/` describes the list,
    its sentence says Remove too.
  - Size: inside what the operator's raise leaves (ceilings 29,597 and
    9,034; "Baseline"). If it does not fit, park the patch and stop with
    `needs-human`; it is not trimmed to fit. A worker does not edit the
    caps.

  ANSWERED (the director, 2026-11-28): it fit, +23 and +15 JS, to 29,579
  and 9,025 under the ceilings 29,597 and 9,034. The seat landed the
  parked patch as built in c81dd12a with the caps at those counts;
  `door borrow::` (13 passed) and `borrowed.test.mjs` (7 passed) rerun
  green at that head.

  check: a page test (a row removed is gone and its link no longer kept)
  and `door borrow::` (a removed link's lend no longer opens from this
  computer; a stopped link's mark is gone with it), each planted first.

- [x] borrow-scene b3255515a — depends [borrow-home-library, borrow-home-borrower] — ONE UNIT, tests and `demo/` (design, "Size and order" 2): the acceptance scene on three scratch computers, by the home pages in a real browser. The librarian lends the model to Film Club and to Waller Block, a link each; a member of each pastes theirs, opens the model and types; with both using it the librarian stops Film Club, whose answer ends inside 2 s while Waller Block's goes on; a stranger with no link gets nothing, and Film Club's link pasted after the stop says who stopped it. One verdict a bar: passed, failed, could-not-judge or never-ran. It is in `docs/seams.tsv` with what it asserts, and `demo/lending-club.md` is its run of show.

  check: the scene under the gate lock, with its plant: the stop not
  reaching the door (Film Club's answer goes on).

- [x] borrow-record 00bbc850c — depends [borrow-scene] — ONE UNIT, evidence:
  `demo/runs/lending-club-borrow/<date>/`. The steps taken, the revision,
  redacted keys and links, the measured cut time, each bar's verdict.
  One run is not a rate, and the record says so.

  check: the record is in the commit, and each bar's verdict is in it.

- [x] borrow-pictures 8bfdb518a — depends [borrow-scene] — ONE UNIT (design, "Size
  and order" 3): the changelog's pictures. The librarian's story in about
  40 seconds from the scene's real pages, and the borrower's, told as a
  person's story; `RELEASES.md` able to carry them. No release is cut and
  nothing is published.

  check: the captures are in the commit, made by a command the commit
  names, and `RELEASES.md` renders them.

- [x] borrow-contain 4306d38d — depends [borrow-scene, borrow-remove] — ONE UNIT, tests and `scripts/gate/` (the operator, 2026-11-28: "These tests should have better containment. It's unacceptable to be this context dependent and call yourself an e2e test suite"): the tests that need a model run wherever the gate container runs, and name no computer.
  What was seen: the closing check could exit 0 on neither machine. `scene borrow` never ran in svrngs-gate on Fedora ("not on this computer: /home/gate/models/qwen2.5-0.5b.gguf, /opt/homebrew/bin/llama-server"), and `keeper e2e` never runs on the Mac outside that container. Reproduce the first before changing anything.
  - No test names a path on somebody's computer. `scene borrow`
    (`crates/svrngs/tests/scenes/borrow.rs`), `door borrow::chat`
    (`crates/svrngs-node/tests/door/borrow.rs`) and `door club::model`
    find llama-server and the model through one home: one function or
    one script that says where each is, read by all three.
  - `scripts/gate/Containerfile` provides both, pinned as everything else
    there is: a llama.cpp release by its version and hash, the model file
    by its sha256. Open code only (the ggml family); no Docker, no
    Ollama. `scripts/gate/README.md` says so in the commit that does it.
  - In the gate container, `scene borrow` and `door borrow::chat` run and
    pass; they are not `ignored`, and not never-ran. Where the server or
    the model is absent, the verdict is never-ran with what is missing
    and how to get it, and the check fails on it as it does on any
    never-ran: an absence is never a pass.
  - A test that asserts what a real model said asserts only what the
    door did with it (bytes carried, a refusal, a count), never the
    model's words or a time on a clock under load.
  - `docs/CHECKS.md` says, in one place, what the whole check needs and
    that the gate container is where it is whole; `docs/seams.tsv` has
    the rows.
  - Rebuild the image on the Fedora box (`ssh alexbryan@fedora`,
    `podman build -t svrngs-gate -f scripts/gate/Containerfile
    scripts/gate`) and show `scene borrow` passing in it. Focused runs
    only; the whole check is REVIEW-audit-borrow's.
  - Not this row: `keeper e2e` outside the container. Say in the row's
    report what it would take for the Mac to run the whole check in the
    same container with podman.

  check: in svrngs-gate on Fedora, `scene borrow` and `door borrow::chat`
  pass; planted first: the model's file moved away, and the verdict is
  never-ran naming it, with the check's exit 1.
  Seat, 2026-11-28: the +1 for check.sh's never-ran branch landed by the
  seat inside the operator's +100 raise (4306d38d); the Mac-in-podman
  path is in the worker's report (target/contain/PACKAGE.md), not built.

- [x] REVIEW-audit-borrow 281a49f27 — depends [borrow-guide, HUMAN-borrow-review, borrow-review-words, borrow-record, borrow-pictures, borrow-remove, borrow-contain] — the unchanged full `scripts/check.sh`, under the gate lock (PROMPT.addendum), exit 0. It also checks:
  The seat, 2026-11-28: the check is whole in svrngs-gate on the Fedora
  box, one run there, exit 0 on the head; a run on two machines added
  together is not a verdict. Send the tags with the head.
  The operator, 2026-11-28: main is merged in (d2067c69) for its upgrade
  journeys (`crates/svrngs/tests/upgrade/journey.rs`,
  `web/tests/upgrade-journey.mjs`); they are part of this check. Run
  them as they are. If one fails, find the cause in the code under test
  and fix that; never weaken, skip, `ignore` or reroute a journey, and
  if it cannot run in svrngs-gate, make the image able to run it, as
  borrow-contain did. A fault in a journey itself stops with
  `needs-human`, saying what and where.
  - the trust floor and CSP are unchanged, and no route was added;
  - the counts are within CHARTER's envelope, the core's unchanged;
  - B1 to B9 each have a test that names it;
  - `ARCHITECTURE.md` and `docs/PLAN.md` §1 say what landed.

## Not in this queue

CHARTER, "What this queue does not build".

# borrow — a group uses what a library lends it

The operator, 2026-11-28: "a group key per external lend that you consume
where you take it (or however many the lender allows) and have to put it
back when you're done".

The design is svrn-docs `rings/current/LENDING_CLUB_BORROW.md`
(`a7ab705`): "The model", what the librarian and the borrower each do,
"What is reused, and what is new" (items 1 to 6), "What must stay true"
(B1 to B9), "Decided" (1 to 5) and "What the trial found". The trial is
`lending-club-diligence/BORROW_SPIKE.md` (Q1 to Q5) and its diff. Each
row below names its part there; read it before the row.

## Baseline

Branch `borrow`, from `club` at its audited head. borrow-economize writes
the counts it leaves here; CHARTER's envelope is counted from them: at
most +300 of all code but JavaScript, +40 of the core, +90 of JavaScript.

## Estimates

Counted lines as `scripts/lean_check.py` counts them. "Measured" is the
trial's figure, split afterwards by putting files back one at a time.

| Row | Counted in svrngs | Basis |
|---|---|---|
| borrow-economize | below zero | estimated |
| borrow-commands | below zero | estimated: two flags and a paragraph go |
| borrow-send-alpn | +5 | estimated |
| borrow-reach | +50 | measured (Q1), less the fresh connection it replaces |
| borrow-at-once | +44 | measured (Q4) |
| borrow-link | +135 | measured (Q2), plus the link's kind and its two sentences |
| borrow-entry | +40, all of it the core's | estimated (Q3, the plain entry) |
| borrow-open | +25 | estimated |
| borrow-stopped | +15 | estimated |
| borrow-home-library | +15, +45 JavaScript | estimated |
| borrow-home-borrower | +15, +45 JavaScript | estimated |
| every other row | 0 | tests, terms, `demo/`, docs |

About +340 and +90 JavaScript before the pass's cuts, against an envelope
of +300, +40 core and +90 JavaScript over what borrow-economize leaves.
The pass and borrow-commands are what bring it under; a row that would
cross the envelope stops with `needs-human`, as CHARTER says, and is not
trimmed to fit.

## Rows

`door` below is `cargo test -p svrngs-node --test door`.

- [ ] borrow-economize — depends [] — ONE UNIT, behaviour kept: an
  economizing pass where this queue is about to add: `origin.rs` (`reach`,
  `own_pass`, `carried`, `serving`), `redeem.rs` and the guest link's
  claim, the door's count task (`Using`), `lend.rs`'s key entries,
  `home.rs`'s lend routes, and the home page's lend rows (`lent-row.js`,
  `what-you-lend.js`, `running-here.js`).
  - Each cut is its own commit and changes no behaviour.
  - The last commit lowers each cap in `scripts/lean_check.py` to one past
    where the cuts land, and writes the counts it leaves into this file's
    "Baseline".
  - No cut is made by joining lines or by loosening a test.

  check: `python3 scripts/lean_check.py`; `door`;
  `cargo test -p svrngs-node --lib`; `node web/tests/run.mjs unit`.

- [ ] borrow-commands — depends [borrow-economize] — ONE UNIT (design,
  "Assumptions dropped" 4, 5 and 8; the trial's Q1 "Found"): what `club`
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

- [ ] borrow-send-alpn — depends [borrow-economize] — ONE UNIT, a move
  (Q1, "A real build must"): `Net::send` takes the ALPN, in both `Net`
  implementations, and every caller passes the one it used. No behaviour
  changes.

  check: `door`; `cargo test -p svrngs-node --lib`, each passing unchanged.

- [ ] borrow-at-once — depends [borrow-economize] — ONE UNIT (new 4; B4;
  Q4; "Decided" 3): so many at once for each key. A key's entry may carry
  how many of its answers may be open at once; the door's count task
  keeps how many are out for each lend and key, and gives a turn back
  when the answer's body drops. With every turn out the door refuses with
  svrngs's busy kind of refusal, in the library's words ("All 2 of Film
  Club's turns on model are in use"), so a page can word it and a
  computer knows to ask again. No line is kept in the door. Each branch
  traces at debug.

  check: `door borrow::at_once`, planted first: the count skipped (200
  where the busy refusal is wanted); and a turn is free again once the
  first answer closes.

- [ ] borrow-reach — depends [borrow-send-alpn] — ONE UNIT (new 3; B3;
  Q1): a member's computer reaches a lend its group borrows. `serving`
  gains the borrowed case as a closed set's variant, read before the case
  that needs the lender in a group held here; `reach` signs the pass with
  the group's key, this computer the holder; the request goes on one held
  connection on the lend's ALPN, not a fresh one each time. The library
  is told the key, a mark and the lend's label, never a person. When the
  library is also in one of the member's groups, the row decides the
  order, says why in the commit, and tests it. Until borrow-entry lands,
  the key and the library's address come from the test's own fixture.

  check: `door borrow::reach`, planted first: the origin signs with the
  computer's own key (403). Read and a declared send pass, a write is
  refused in the lend's words, a label nothing was borrowed as is 404,
  and two requests share one connection.

- [ ] borrow-link — depends [borrow-at-once] — ONE UNIT (new 1; B6, B9;
  Q2): the library makes a link for one lend, the group's name as the
  librarian typed it and how many at once; it works once, within a day.
  - The route sits beside `/visit` on the redeem router, and the link is
    the guest link's pattern: kept as a file, claimed as it is read, in
    no record. No listener, ALPN or trust-floor line is added.
  - The opener presents the ask the guest link already checks, the new
    key's public half, and that key's signature over the link and the
    dialer, so nobody adds a key they don't hold or a person's own key.
  - A key that stands in a group held here is refused.
  - The link is marked as a borrow link, so the opener's page knows what
    it is without asking.
  - A link is spent only once its key is added; a failed add leaves it.
  - A used link and a lapsed one get one sentence: "this link was used or
    ran out; ask the library for a new one". A forged one gets redeem's
    own.
  - `svrngs` has the command for it, for scripts, printing the link and
    nothing of the key.

  check: `door borrow::link`, planted first, each seen failing: the link
  not removed when claimed (a second opener is let in; assert the file is
  gone and the lend lists one key); the consent signature unchecked; the
  link spent on a failed add. A forged and a lapsed link add nothing.

- [ ] borrow-entry — depends [borrow-economize] — ONE UNIT (new 2; B1,
  B2; Q3; "Decided" 1), the core: a kind of its own in the group's
  record holding one borrow: the key, the library's address, the lend's
  label and the library's name for it. It folds to the borrows a group
  holds; a later entry for the same borrow replaces it, and one says it
  is ended.
  - svrngs alone reads it. `/v1/rail/log`, `svrngs ask` and every other
    read an app or a program has leave lines of this kind out, and a
    carried app never sees it. The filter has one home, and a test walks
    every such read.
  - It reaches every member and a joiner, by the record's own sync.
  - The core's part is the kind and its fold, no I/O, at most +40.

  check: `cargo test -p svrngs-core`; `cargo test -p svrngs-node --lib
  rail`, planted first: the filter dropped from one read (the key is in
  what a program gets). A joiner's computer holds the borrow after sync.

- [ ] borrow-open — depends [borrow-link, borrow-entry, borrow-reach] —
  ONE UNIT (new 2 and 3; B1, B2): opening the link. The opener's computer
  makes the key, presents its public half to the library, and on the
  library's yes writes the borrow into the group the opener chose. Every
  member's computer then serves the lend from its own record, and one
  that joins later does too. An ended borrow is served by nobody. A link
  opened for a group the opener is not in is refused before anything is
  made. The key is never printed, traced or shown.

  check: `door borrow::open`, planted first: the entry not written (a
  second member's computer gets 404 for the lend). Two members of one
  group each reach the lend; a computer in neither group does not; no
  trace line at debug carries the key.

- [ ] borrow-stopped — depends [borrow-open] — ONE UNIT (B5, B7; Q4
  "Found"): stopping and a new link. The library's door remembers a key
  it took away, so a request under it is told "Elm Street Library stopped
  lending this to Film Club" and not the group path's words; the
  borrower's computer does not ask again, marks the borrow ended in the
  group's record, and each open answer ends within about a second. A new
  link is a stop and a fresh link in one act; the group's new key
  replaces its old one. `svrngs` has both, for scripts.

  check: `door borrow::stopped`, planted first: the door forgetting the
  key it removed (the group path's words come back). The open answer ends
  inside 2 s on a monotonic clock, another key's answer goes on, and the
  stopped key's next request is refused in the library's words.

- [ ] borrow-chat — depends [borrow-reach] — ONE UNIT (new 6; Q5;
  "Decided" 2): llama-server's own chat page works through a lend to a
  borrowing group, with nothing written by hand. Its terms
  (`programs/llama-server.txt`) gain the chat request for a key-admitted
  use. If the terms cannot say that without also opening chat to every
  app on a group's path, stop with `needs-human` and say what the terms
  would need. `/slots` and the model-loading routes stay kept back, and
  the page's handling of that refusal is checked.

  check: `door borrow::chat` on the real model (PROMPT.addendum), planted
  first: the terms as they were (the chat request is refused). Never-ran,
  said with what was missing, if the model or llama-server is absent.

- [ ] borrow-home-library — depends [borrow-link, borrow-stopped, borrow-chat] — ONE UNIT (design, "What the librarian does" 1 to 5;
  B8): the home page's row for a lend gains, in the design's words:
  - "Lend to a group outside yours": the group's name, how many at once
    (2 filled in), the link to copy, and before anything is lent what
    they can and cannot do;
  - "Try it as they would", which opens the lend exactly as a borrower
    gets it;
  - a line for each borrowing group ("Film Club: 1 of 2 in use, last used
    3 minutes ago", and when its link was opened), with Stop lending and
    New link. Never a member's name;
  - Stop asks once, then says what stopped, how many answers ended, and
    who is unaffected.

  check: `node web/tests/run.mjs unit`; the home page's browser test for
  the row, planted first: a member's computer named on the row. The
  a11y output names every control.

- [ ] borrow-home-borrower — depends [borrow-open, borrow-stopped, borrow-chat] — ONE UNIT (design, "What the borrower does" 1 to 5; B8;
  "Decided" 3): the borrower's home page.
  - Opening a borrow link asks which of the opener's groups it is for,
    naming the library and the lend. A used or lapsed link says its one
    sentence.
  - Every member finds the lend on their home page, with who lends it and
    how many at a time, and opens it.
  - With every turn out: "Both of Film Club's are in use. You're next."
    The computer waits and asks again, and it starts by itself when a
    turn is free.
  - When the library stops: its words, and nothing asked again.
  - Whoever removes a member is told, at that moment, that they still
    have the group's key and how to shut them out.

  check: `node web/tests/run.mjs unit`; the home page's browser test for
  the flow, planted first: the wait not asking again (the page stays on
  "You're next" after a turn is free). The a11y output names every
  control.

- [ ] borrow-guide — depends [borrow-home-library, borrow-home-borrower] — ONE UNIT, docs: `docs/guide/` says how a librarian lends to a group
  outside theirs and how a group borrows, by the home page, with the
  commands after for scripts; that a removed member keeps the key until
  the library's new link; and that phones do not borrow yet.
  `ARCHITECTURE.md` and `docs/PLAN.md` §1 say what landed.

  check: `scripts/check.sh --fast` in the commit hook; every command the
  guide gives is run on a scratch node and its output is as written.

- [ ] HUMAN-borrow-review — depends [borrow-open, borrow-stopped] — the
  seat: the written security review of the link and the key's entry
  (CHARTER, "Landing"), filed in svrn-docs
  `rings/current/lending-club-diligence/`, and what it asks for fixed or
  sent back as rows. No worker ticks this row.

- [ ] borrow-scene — depends [borrow-home-library, borrow-home-borrower, borrow-commands] — ONE UNIT, tests and `demo/` (design, "Size and
  order" 3): the acceptance scene on three scratch computers, by the home
  pages in a real browser. The librarian lends the model to Film Club and
  to Waller Block, a link each; a member of each opens it and types; with
  both using it the librarian stops Film Club, whose answer ends inside
  2 s while Waller Block's goes on; a link opened twice and a stranger
  get nothing. One verdict a bar: passed, failed, could-not-judge or
  never-ran. It is in `docs/seams.tsv` with what it asserts, and
  `demo/lending-club.md` is its run of show.

  check: the scene under the gate lock, with its plants: the stop not
  reaching the door (Film Club's answer goes on), and the link claimable
  twice.

- [ ] borrow-record — depends [borrow-scene] — ONE UNIT, evidence:
  `demo/runs/lending-club-borrow/<date>/`. The steps taken, the revision,
  redacted keys and links, the measured cut time, each bar's verdict.
  One run is not a rate, and the record says so.

  check: the record is in the commit, and each bar's verdict is in it.

- [ ] borrow-pictures — depends [borrow-scene] — ONE UNIT (design, "Size
  and order" 4): the changelog's pictures. The librarian's story in about
  40 seconds from the scene's real pages, and the borrower's, told as a
  person's story; `RELEASES.md` able to carry them. No release is cut and
  nothing is published.

  check: the captures are in the commit, made by a command the commit
  names, and `RELEASES.md` renders them.

- [ ] REVIEW-audit-borrow — depends [borrow-guide, HUMAN-borrow-review, borrow-record, borrow-pictures] — the unchanged full
  `scripts/check.sh`, under the gate lock (PROMPT.addendum), exit 0. It
  also checks:
  - the trust floor and CSP are unchanged;
  - the counts are within CHARTER's envelope;
  - B1 to B9 each have a test that names it;
  - `ARCHITECTURE.md` and `docs/PLAN.md` §1 say what landed.

## Not in this queue

CHARTER, "What this queue does not build".

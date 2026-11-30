# borrow: a group uses what a library lends it

## Direction and authorization

The operator, 2026-11-28:
- of what `club` built, tried by hand: the demo "wasn't actually
  actionable from the borrower side". No command or page let anyone hold
  a trusted key or use a pass from one; only the tests did;
- of the model: "a group key per external lend that you consume where you
  take it (or however many the lender allows) and have to put it back
  when you're done? Like the restaurant key just hanging on a spoon for
  the bathroom";
- of who it is for: "as end user delightful as possible for the both the
  lightly technical librarian who is trying this new model lending
  program suspiciously and the borrower";
- of the work: "Let's get it in the queue -- it's essential for
  delivery", and, to the raise, "Yes to the raise, draft the queue";
- of the first draft, which kept the key in the group's record: "I'm
  still smelling unneccesary complexity and an end user experience that
  would be less than delightful and encumbered by friction points that
  were invented rather than necessary";
- of the second read that followed: "Let's go with the paste link".

The design is svrn-docs `rings/current/LENDING_CLUB_BORROW.md` at
`ce1ce32`. Beside it in `rings/current/lending-club-diligence/` are the
second read (`BORROW_SIMPLICITY_REVIEW.md`) and the trial of the first
draft (`BORROW_SPIKE.md`, with its diff); the design's "What the trial
found" says which of the trial's parts still stand. What must stay true
is the design's B1 to B9, unchanged. Where a row and the design disagree, the
design wins: correct the row in a commit to this queue's STATE.md, citing
it.

In short:
1. **The link is the key.** The library makes a link for one group and
   one lend, and lists the key the link carries with the `trust` club
   built. Nothing is presented to the library and nothing is claimed.
2. **Each member pastes it once,** into the box on the home page that
   already takes a link. The computer keeps it in a file of svrngs's own.
   It is in no group's record, and no app or program is handed it.
3. **Taking the key is opening the lend.** A member's computer reaches
   the library with a pass it signs with the link's key. No other
   computer has to be on.
4. **Stopping the key** is club's code, unchanged: each open answer ends
   within about a second, and another group's go on. Both sides are told
   what stopped. A new link is a stop and a fresh link.
5. **No limit unless the librarian sets one,** and then it counts
   computers, not requests.
6. **The home page is where both sides work.** Commands stay, for
   scripts.

The demo this moves: the librarian lends the model to Film Club and
Waller Block from the home page, by a link each; members of both paste
theirs, open the model and type; the librarian stops Film Club while both are using it, and
Waller Block's answer goes on.

## Budget

At club's audited head, the counts are those `python3
scripts/lean_check.py` prints (at `db094fa4`: the core 3,529 of 3,529,
all code but JavaScript 29,201 of 29,201, JavaScript 8,885 of 8,885).
`apps/`, tests and Eudoxia are uncounted.

- **The economizing pass comes first** (borrow-economize). Its preserving
  cuts are their own commits and lower the caps to where they land.
- **The envelope:** over the counts the pass leaves, at most **+400 of
  all code but JavaScript, 0 of the core, +150 of JavaScript**. The
  operator's raise, 2026-11-28 ("Yes to the raise"), was +300, +40 of the
  core and +90 for the first draft; the design as approved needs less,
  and the rest is given back. The trial measured +50 for the reach; the
  rest is estimated.
- Each counted row raises a cap only by what it lands, with a `Size:`
  paragraph in its commit: the counts, what the pass cut, and why the rest
  can't be found in the code there is (AGENTS.md "Done").
- A row that would cross the envelope stops with `needs-human`. It never
  raises past it, and it never trims the design to fit: say what is over
  and why.
- **Tests aren't budgeted.** Write what a change needs.
- **No trust-floor line, no CSP change, no new route** (B8). A row that
  finds it needs a listener, an ALPN, a route another computer can call,
  or a policy change stops with `needs-human`.
- **Nothing in the core.** A row that finds it needs a line there stops
  with `needs-human`.

## Eudoxia

Eudoxia decides authority; svrngs carries bytes and does effects. The
trial needed no change to `lend::vouch` or to anything else of
Eudoxia's. A row that finds a decision of authority it would have to
write in svrngs (who a key admits, what a removal means) stops with
`needs-human` and says which; no worker edits `~/dev/eudoxia` in this
queue.

## Reuse

- **Inventory first** (AGENTS 11). A link and its key (`invite::draw`,
  `svrngs-core` `link.rs` `Token::key`), the origin's reach (`origin.rs`
  `reach`, `own_pass`, `carried`, `serving`), `lend::trust`, `untrust`
  and `lend::mutate`, the door's people limit (`door/limit.rs`), the home
  page's link box (`home/page/link-box.js`, `open-link.js`), and club's
  door tests and scene are what this builds on.
- **The trial is the reference for the reach** (`BORROW_SPIKE.md` Q1 and
  Q5, and those parts of its diff, `borrow::keep` among them). It is
  ported by hand, each part with its plant seen failing; it is not
  applied as a patch. Q1's "A real build must" list is part of the rows.
  Its Q2, Q3 and Q4 are not built.
- **The home page's rows** for a lend (`home/page/lent-row.js`,
  `what-you-lend.js`, `running-here.js`) are where the new rows go.

## What this queue does not build

Phones (a phone has no way to reach a library today; the guide says so);
a lend that appears on a member's computer by itself, or any entry in a
group's record; a link that is claimed, or works only once; a count of
requests, a line kept in the door, or a retry; a warning at removal; a
per-member limit or cutoff at the library; metering by use beyond club's allocator, which stays for a
library that wants it; Canon rules; a real library's trial.

## Landing

The branch is `borrow`, from `club` at its audited head, in club's tree.
`club` lands first, by its own pull request. The link is a key a person
can forward: it is security-reviewable work, it gets the written review HUMAN-borrow-review names, and the
branch lands by a pull request the seat opens only on a whole check that
exited 0 on its head, rebased onto main (linear history, never a merge
commit). No worker pushes, opens a pull request, or publishes.

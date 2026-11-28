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
  delivery", and, to the raise and the decisions put with it, "Yes to the
  raise, draft the queue".

The design is svrn-docs `rings/current/LENDING_CLUB_BORROW.md` at
`a7ab705`. Its trial is `rings/current/lending-club-diligence/`
(`BORROW_SPIKE.md`, with its diff beside it). What must stay true is the
design's B1 to B9, unchanged. Where a row and the design disagree, the
design wins: correct the row in a commit to this queue's STATE.md, citing
it.

In short:
1. **The library gives the group a key.** It is made for this one borrow,
   kept in the group's record, and read by svrngs alone: never handed to
   an app, a program or `svrngs ask`, never shown or printed.
2. **One link does it.** The librarian types the group's name and how
   many may use the lend at once, and sends a link that works once,
   within a day. Whoever in the group opens it picks the group.
3. **Taking the key is opening the lend.** A member's computer reaches
   the library with a pass it signs with the group's key. Nothing is
   asked of anyone else, and no one computer has to be on.
4. **So many at once** is the library's to say, and its door counts it.
   When every turn is out the door refuses as busy; the borrower's
   computer waits and asks again.
5. **Stopping the key** ends each open answer within about a second, and
   both sides are told what stopped. Another group's answers go on.
6. **The home page is where both sides work.** Commands stay, for
   scripts.

The demo this moves: the librarian lends the model to Film Club and
Waller Block from the home page, by a link each; members of both open it
and type; the librarian stops Film Club while both are using it, and
Waller Block's answer goes on.

## Budget

At club's audited head, the counts are those `python3
scripts/lean_check.py` prints (at `db094fa4`: the core 3,529 of 3,529,
all code but JavaScript 29,201 of 29,201, JavaScript 8,885 of 8,885).
`apps/`, tests and Eudoxia are uncounted.

- **The economizing pass comes first** (borrow-economize). Its preserving
  cuts are their own commits and lower the caps to where they land.
- **The envelope** (the operator, 2026-11-28, "Yes to the raise", to the
  ask as put): over the counts the pass leaves, at most **+300 of all
  code but JavaScript, +40 of the core, +90 of JavaScript**. The core's
  lines are counted inside the +300 wherever `lean_check.py` counts them
  in both. The trial measured +230 of the first for the reach, the link
  and the at-once count; the rest is estimated.
- Each counted row raises a cap only by what it lands, with a `Size:`
  paragraph in its commit: the counts, what the pass cut, and why the rest
  can't be found in the code there is (AGENTS.md "Done").
- A row that would cross the envelope stops with `needs-human`. It never
  raises past it, and it never trims the design to fit: say what is over
  and why.
- **Tests aren't budgeted.** Write what a change needs.
- **No trust-floor line and no CSP change** (B9). The link's route sits
  beside `/visit` on a listener that already serves any dialer. A row that
  finds it needs a listener, an ALPN or a policy change stops with
  `needs-human`.

## Eudoxia

Eudoxia decides authority; svrngs carries bytes and does effects. The
trial needed no change to `lend::vouch` or to anything else of
Eudoxia's. A row that finds a decision of authority it would have to
write in svrngs (who a key admits, what a removal means) stops with
`needs-human` and says which; no worker edits `~/dev/eudoxia` in this
queue.

## Reuse

- **Inventory first** (AGENTS 11). The origin's reach (`origin.rs`
  `reach`, `own_pass`, `carried`, `serving`), the guest link whole
  (`invite::VISIT_LINKS`, `claim_visit`, `/visit` on the redeem router),
  the door's count task (`Using`), `lend::trust` and `lend::mutate`, and
  club's door tests and scene are what this builds on. `BORROW_SPIKE.md`
  names each function that changed.
- **The trial is the reference,** in `BORROW_SPIKE.md` and its diff. It is
  ported by hand, row by row, each with its plant seen failing; it is not
  applied as a patch. Its "A real build must" lists are part of the rows.
- **The home page's rows** for a lend (`home/page/lent-row.js`,
  `what-you-lend.js`, `running-here.js`) are where the new rows go.

## What this queue does not build

Phones (a phone has no way to reach a library today; the guide says so);
a line kept in the door; a per-member limit or cutoff at the library; a
sealed entry; metering by use beyond club's allocator, which stays for a
library that wants it; Canon rules; a real library's trial.

## Landing

The branch is `borrow`, from `club` at its audited head, in club's tree.
`club` lands first, by its own pull request. The link lets a stranger
holding it add one key to a library's computer: it is security-reviewable
work, it gets the written review HUMAN-borrow-review names, and the
branch lands by a pull request the seat opens only on a whole check that
exited 0 on its head, rebased onto main (linear history, never a merge
commit). No worker pushes, opens a pull request, or publishes.

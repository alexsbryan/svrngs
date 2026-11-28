# club: a lend can name a key it trusts

## Direction and authorization

The operator, 2026-11-27, in one conversation:
- of the proof (svrn-docs `rings/current/LENDING_CLUB_FIRST_PROOF.md`):
  "The goal would be able to extend this to institutions like libraries who
  could lend resources to rings without becoming part of them, and could
  revoke the resources on a ring basis";
- of the model: "a lend can name a key it trusts, instead of a group it is
  in; anyone holding an unexpired pass signed by that key gets in, and
  removing the key puts them all out" — "That's the mental model";
- of the choices that followed: "Go with the simplest solution", "I want the
  simplest mental model", and, for the workers, "Opus 5.5 medium".

The design is svrn-docs `rings/current/LENDING_CLUB_BUILD.md` at `799ccc4`.
Its diligence is `rings/current/lending-club-diligence/` (`SURVEY.md`, and
`TRUSTED_KEY.md` with the spike's diffs and plants quoted in full). The
proof's bars C1–C4 are the contract, unchanged. Where a row and the design
disagree, the design wins: correct the row in a commit to this queue's
STATE.md, citing it.

In short:
1. **A lend has one list of who can open it:** groups its lender is in, and
   keys its lender trusts. A lend may have both.
2. **The evidence is an ordinary pass,** signed by a listed key, naming this
   lend as its app, ending no later than the longest the lender accepts for
   that key. No new signed statement and no enrollment object.
3. **What differs is per request, chosen once at admission as a closed
   set.** Let in by a group, a request is carried as that person, as today.
   Let in by a key, it is carried as nobody, and the service is told only
   which key vouched, a per-request mark and the lend's label.
4. **Removing the key is the revocation.** The door's sweep ends its open
   answers; another key's go on.
5. **Slots, allowances, the queue and settlement are an app's,**
   `apps/club/`, which links no svrngs crate.
6. **Eudoxia decides** (`lend::vouch`); svrngs carries bytes and does
   effects.

The demo this moves: the library runs one model; Film Club and Waller Block
each open it under their own key and allowance; the library removes Film
Club while both are using it, and Waller Block's open answer goes on.

## Budget

At `689a4985` (`scripts/lean_check.py`): the core 3,526 of 3,526, all code
but JavaScript 28,805 of 28,805, JavaScript 8,851 of 8,852. `apps/`, tests
and Eudoxia are uncounted.

- **The economizing pass comes first** (club-economize). Its preserving
  cuts are their own commits and lower the caps to where they land.
- **The envelope** (the operator, 2026-11-27, "Sure", to the ask as put):
  over the counts the pass leaves, at most **+300 of all code but
  JavaScript, 0 of the core, +10 of JavaScript**. The design estimates
  about +226 and +8, of which 132 were measured in the spike.
- Each counted row raises a cap only by what it lands, with a `Size:`
  paragraph in its commit: the counts, what the pass cut, and why the rest
  can't be found in the code there is (AGENTS.md "Done").
- A row that would cross the envelope stops with `needs-human`. It never
  raises past it, and it never trims the design to fit: say what is over
  and why.
- **Tests aren't budgeted.** Write what a change needs.
- **No trust-floor line and no CSP change.** Listing a key is a command;
  no listener, route or policy is added. A row that finds it needs one
  stops with `needs-human`.

## Eudoxia

`lend::vouch` is Eudoxia's.
- The work is in `~/dev/eudoxia`, on branch `club-vouch` from the rev
  svrngs pins (`fdc96b1`; fetch first, the local checkout is behind it),
  under Eudoxia's own AGENTS.md and its own checks. Its tracked files and
  commits name no svrn-docs path, quote or date.
- svrngs uses it on this branch through a
  `[patch."https://github.com/alexsbryan/eudoxia"]` to that path.
- Before the audit the seat pushes the Eudoxia commit (HUMAN-eudoxia-push).
  A worker then re-pins svrngs to the pushed rev and removes the patch
  (club-pin). No worker pushes.

## Reuse

- **Inventory first** (AGENTS 11). The door's pass check
  (`holder_of`, `svrngs_core::authority::resolve`), the declaration's locked
  change (`lend::mutate`), the sweep (`door/udp.rs`) and the door tests'
  counting origin and live-answer fixture are what this builds on; the
  design's §4 names each function that changes.
- **The spike is the reference,** quoted in `TRUSTED_KEY.md`. It is ported
  by hand, row by row, each with its plant seen failing; it is not applied
  as a patch.
- **`apps/spot`** is the nearest app to the allocator (a Node server in
  front of a model, with its own tests).

## What this queue does not build

Who inside a ring holds its key; a button on the home page for listing a
key; a per-person grant; a second resource or meter; phones, relays and
cross-network reach; Canon rules; a real library's trial. Each waits for
its own evidence (the proof's last paragraph).

## Landing

The branch is `club`, from main at `689a4985`. Door admission is
security-reviewable work: it lands by a pull request the seat opens only
on a whole check that exited 0 on its head. Whichever branch lands second
rebases onto main (linear history, never a merge commit). No worker
pushes, opens a pull request, or publishes.

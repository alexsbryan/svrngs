# Give

A group keeps an app on one member's computer at a time. It runs in
rootless Podman, from the app's own published image, and copies of its state
go to the other members (svrn-docs `rings/current/GIVE.md`). Give is its own
small package on svrngs's public surface. It links no svrngs crate
(`tests/surface.rs`), and it reaches svrngs through four things: the record
API, `svrngs share` and `svrngs unshare`, the synced folder, and its own
carried page.

This much has landed: the runtime on the computer that keeps an app, an
author's check of a card, the one fold of who keeps what, Give's program for
computers, and the carried page with the shelf, "Start it for the group",
"Open", "Move it to…", "Keep it here?", "Start instead", "Stop running and
keep a copy" and "Start again on this computer", Give's scenes in the gate,
and its program as an option of svrngs's line.

## A card

An app is a folder holding:

- **`compose.yaml`**: the app's own compose file with an `x-svrngs` block of
  five fields: `title`, `about`, `door` (a port, and http, tcp or udp),
  `state` (the named volumes to keep), and `asks` (each with a link, and the
  environment its yes sets).
- **`nouns.txt`**: the app's words, which svrngs's code never uses.
- **`README.md`**.

`cards/minecraft` and `cards/factorio` are the first two cards. Health is
compose's own `healthcheck`. Give refuses five fields, each by name:
`build`, `privileged`, a custom network, host networking, and a bind mount
from the host. Any field of compose that give does not run is refused too,
never dropped.
Mount targets are parsed absolute container paths, with no option delimiters
or climbing parts, and emitted as explicit `type=volume` mounts. Neither a
mapping's target nor a volume name can introduce a host bind at serialization.

## Checking a card

    cargo run -p give -- check [--agree] apps/give/cards/<card>

The check pulls the card's image by digest and starts the app. It waits for
the app to be healthy, snapshots it, and stops it. Then it restores the
snapshot, compares the restored state with the snapshot file by file, and
starts the app again until it is healthy. Last, it removes everything it
made. If a step fails, the check names it. `--agree` is your yes to the
card's asks, once you have read them. On a Mac, if Podman's machine is
missing or stopped, the check makes it or starts it, sized for the card,
and a machine it makes has Rosetta on. A card that runs an amd64 build, as
Factorio's does, needs Rosetta on a Mac with Apple silicon: where the
machine has it off, the check, `give keep` and the page each refuse to
start it and say to turn it on.

## Keeping an app

A computer keeps apps for its groups when it has rootless Podman and runs
Give's program beside svrngs. Where Podman runs as root, `give keep` says
so and how to make it rootless, and starts nothing. svrngs's own line gets the program with `--give`,
and it is the line Give's page gives a computer that can't keep yet, from
the page your group's links are on, ours where it keeps none:

    curl -fsSL https://group.svrnme.sh/install.sh | sh -s -- 'https://group.svrnme.sh/' --give

A group on a page host of its own (`svrngs link --origin`) is given that
page in both places.

It checks the program against the page's `SHA256SUMS`, puts `give` beside
svrngs, and keeps `give keep` running whenever you log in
(`web/install.sh`; `scripts/build-release.sh` builds it with svrngs's
release). By hand, the same two commands:

    give page <group>     # once, by anyone: brings Give to the group
    give keep             # on each computer that keeps apps; leave it running

`give page` puts Give's page in the group's folder, so every member can open
it from their home page with nothing to install. The page lists the shelf.
**Start it for the group** asks what the app's makers ask of whoever runs
it, and the app is then kept by the computer the page was open on. Each row
says who keeps the app: "kept by your computer", or "kept by Cy’s computer".

`give keep` says in each group that this computer can keep apps. It keeps
each app the group's record names this computer for, and only those. It
lends the app through svrngs (`svrngs share`) once it is healthy, copies
its state into the group's folder every 5 minutes and as it stops, and
keeps this computer's 3 newest copies of each app. Each copy is said in
the group's record, so everyone can see when the app was last copied.
When the record names another computer, it stops lending the app, stops
it and copies it one last time. That last copy is kept apart and never
removed. Ctrl-C stops everything it keeps, each with a last copy. Each
last copy is taken once the app has stopped, so whatever it saves as it
stops is in it.

**Open.** A card whose door is a page has **Open <its title>** while it
is kept. It opens the app in a tab of its own on the computer keeping it now, as you,
through your own svrngs (`/svrngs-to` at Give's origin, which asks svrngs
for that one computer's lend by its key and the card's name). After a move
it opens the new computer's, never an address from before. Until that
computer lends it, the card says "Starting on Cy’s computer…", or "Cy’s
computer did not answer", with **Try again**. A card whose door is a port
keeps its own instructions.

**Move it to…** on an app your computer keeps offers it to another computer
that runs `give keep`. That computer's person is asked what the app's makers
ask of whoever runs it, and nothing moves without their yes. On the yes,
your computer stops lending the app, stops it, copies it to the group one
last time and writes the move. The other computer starts it from that
copy, and only once its own copy of it is whole. If a step fails before
the move is written, your computer starts the app again where it stopped,
lends it again, and tries the move again a minute later.

**Stop running and keep a copy.** The person whose computer keeps an app
has this on its card, from any of their computers, with "Stops this app
for the group. Its data stays in the group’s shared folder." Nobody else
can stop it. It is a stop the computer keeps to, not an unlend: until it
is done, nothing moves, takes over or starts the app, and the keeping
computer carries it out across its own restarts. That computer says it
began, stops lending the app, stops it and sees its pod gone, copies its
stopped state, its card's bytes among it, to
`give/<app>/<computer>/stopped/<time>/` in the group's folder, where no
pruning reaches, and says it stopped naming that copy and its sum. Every
page says how it goes: "Waiting for Sam’s computer to stop it.",
"Stopping and keeping a copy…", which step failed (the app may still be
running; it tries again by itself every minute, and never starts it again
on its own), "Stopped here, but the final copy could not be saved: …", and
at last "Stopped. A copy is saved in the group’s folder on Sam’s
computer." and "Other computers receive it when they are online." A
stopped app has no Open. Only the keeping computer's word counts, never a
page's. A stop needs Give 0.2.0 or later on that computer, which says so
in its `ready`; where it hasn't, the card says "Update Give on Sam’s
computer to stop it here." A stop asked while the app is moving is
refused, "Already moving."; a stop asked first ends a waiting offer.

**Start again on this computer.** Any member whose computer runs a Give
that stops apps can start a stopped app again, from exactly that copy, by
its path and sum, with the card's asks. Their computer waits until the
copy has fully arrived, checks the card it keeps, and never starts the
app fresh. The copy stays in the folder after.

**Keep it here?** If the computer keeping an app goes 15 minutes without
copying it, everyone's page says when that computer last answered. Anyone
whose computer runs `give keep` is offered the newest copy, with the
app's makers' terms again. On their yes, their computer starts the app
from that copy once the copy has fully arrived. If the copy doesn't
become healthy, or stops within a minute, their computer stops it and
says so. The page then offers the copy before it. A copy that didn't
start is never tried again unless a person chooses it.

**Back after a restart.** When `give keep` starts again, or the computer
comes back after losing power, and the record still names it for an app,
it starts the app from its own data on the port it lent it from, so the
lend stands as it was. If something else holds that port now, it starts
the app on another port and moves its own lend there. It never takes a
name lent from anywhere else, such as one you share yourself. A Give from
before it wrote that port down moves its lend only from a port nothing
answers on, so a share of yours that is running stays yours.

**Start instead.** When a computer that kept an app comes back after
another took it over, it starts nothing and lends nothing: svrngs keeps a
lend across its own restart, so Give unlends the app there first. It
copies the state it had to the group, and every page lists that copy as "Minecraft
as Cy’s computer had it at 14:10". Anyone whose computer can keep may
start that copy instead, which is the same yes as above. Nothing is
merged and nothing is thrown away: the state the app had before is
copied too, and listed the same way.

Only the computer that kept an app lists a copy as it had it, and an app
is kept elsewhere only from a copy listed: the record holds every
computer to that, not only the page. Each Give says in its `ready` that
it reads the record so; until every computer that can keep in a group
has said it, an older Give there reads those copies and takeovers as it
always did, and so does every other, so all of them agree on who keeps
each app. Once every one has said it, the group's record reads so from
then on, whatever a later `ready` says.

Any member's computer that runs `give keep` may keep an app (the operator,
2026-10-26, on `demo/runs/give/2026-10-26-keep/QUESTION.md`: "The first is
fine"). A successor the house names waits for a group that asks.

A lend reaches everyone in every group its person is in, under one name
(`svrngs share`), so one computer keeps one app by that name at a time.

## The files

- The card, the runtime, Podman's command line and machine, and the check
  of a card are svrngs-keeper's (`../svrngs-keeper`), and Give names them as
  it always did (`src/lib.rs`).
- `fold/`: who keeps each app, and whether it runs, stops or is stopped,
  from give's acts in the record's order; the
  program links it, and the page runs `page/vendor/fold.js`, the same code
  built to JavaScript by `build.sh` and pinned in `page/vendor/README.md`.
  `fold/cases.json` is run against both builds (`fold/tests/cases.rs`,
  `fold.test.mjs`).
- `src/keep.rs`: `give keep`, its `plan` decided apart from doing it,
  and its `halt`, a stop with a copy;
  `src/record.rs`, `src/lend.rs`: the record API and `svrngs share`, all of
  svrngs it reaches; `src/shelf.rs`: give's own cards and any `--card`.
- `src/page.rs`, `page/`: Give's page, and `give page`, which brings it.
- `src/main.rs`: the three commands.
- `tests/`: the stand-in card (busybox's httpd) and the tests;
  `page.test.mjs`, the page in Chromium; svrngs's scenes of Give,
  `crates/svrngs/tests/scenes/give.rs` (a start), `give_move.rs` and
  `give_gone.rs` (a computer gone, then back), play it with real svrngs;
  `demo/give.md` is the run-of-show for people. The tests that
  need Podman name their pods and volumes `svrngs-test-*`, and remove them.
  Where Podman does not answer, each of those tests fails as never-ran and
  gives its reason.

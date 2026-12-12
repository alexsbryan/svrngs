# Give

A group keeps an app on one member's computer at a time. It runs in
rootless Podman, from the app's own published image, and copies of its state
go to the other members (svrn-docs `rings/current/GIVE.md`). svrngs keeps
it: a computer whose person switches on **Allow your groups to run apps on this computer** on
their home page keeps its groups' apps by the node's custody
(`crates/svrngs-node/src/custody`). Give's page is an app carried in the
group's folder, as any app is.

This much has landed: the runtime on the computer that keeps an app, the
one fold of who keeps what and the one plan over it, the node's custody,
and the carried page with the shelf, "Start it for the group", "Open",
"Move it to…", "Keep it here?", "Start instead", "Stop running and keep a
copy" and "Start again on this computer", and Give's scenes in the gate.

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

## The shelf

Give's shelf is `apps/give/cards.json` in the group's folder: each
entry a card's kind, its version and its compose file's text
(`crates/svrngs-node/src/custody/cards.rs` `entry`). Give brings its own
two cards with it. A computer keeps an app only by a card its person said
yes to: the yes pins the shelf's bytes, every image digest and version in
it, so a new card, or a new version of one, asks again before it runs
there. A card that doesn't read is refused by field, and a start that
fails is said in the group, with why.

On a Mac with Apple silicon, a card that runs an amd64 build, as
Factorio's does, needs Rosetta on in Podman's machine: where it is off,
the page says to turn it on and nothing starts.

## Keeping an app

A computer keeps apps for its groups when it has rootless Podman and its
person switches on **Allow your groups to run apps on this computer** on their home page. Give's
page says so, with a link to Podman, to a computer that can't keep yet.
Where Podman runs as root, it keeps nothing and says how to make it
rootless.

Anyone brings Give to a group once, from the home page's shelf, **Bring
the ticked ones to <group>**, so every member can open it from their home
page with nothing to install. The page lists the shelf.
**Start it for the group** asks what the app's makers ask of whoever runs
it, and the app is then kept by the computer the page was open on. Each row
says who keeps the app: "kept by your computer", or "kept by Cy’s computer".

A computer that lends says in each group that it can keep apps. It keeps
each app the group's record names this computer for, and only those. It
lends the app once it is healthy, copies
its state into the group's folder every 5 minutes and as it stops, and
keeps this computer's 3 newest copies of each app. Each copy is said in
the group's record, so everyone can see when the app was last copied.
When the record names another computer, it stops lending the app, stops
it and copies it one last time. That last copy is kept apart and never
removed. Switching lending off stops everything it keeps, each with a
last copy. Each last copy is taken once the app has stopped, so whatever
it saves as it stops is in it.

**Open.** A card whose door is a page has **Open <its title>** while it
is kept. It opens the app in a tab of its own on the computer keeping it now, as you,
through your own svrngs (`/svrngs-to` at Give's origin, which asks svrngs
for that one computer's lend by its key and the card's name). After a move
it opens the new computer's, never an address from before. Until that
computer lends it, the card says "Starting on Cy’s computer…", or "Cy’s
computer did not answer", with **Try again**. A card whose door is a port
keeps its own instructions.

**Move it to…** on an app your computer keeps offers it to another computer
that can keep. That computer's person is asked what the app's makers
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
whose computer can keep is offered the newest copy, with the
app's makers' terms again. On their yes, their computer starts the app
from that copy once the copy has fully arrived. If the copy doesn't
become healthy, or stops within a minute, their computer stops it and
says so. The page then offers the copy before it. A copy that didn't
start is never tried again unless a person chooses it.

**Back after a restart.** When svrngs starts again, or the computer
comes back after losing power, and the record still names it for an app,
it starts the app from its own data on the port it ran on before, so the
lend stands as it was.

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

Any member's computer that lends may keep an app (the operator,
2026-10-26, on svrn-docs `rings/demo/runs/give/2026-10-26-keep/QUESTION.md`: "The first is
fine"). A successor the house names waits for a group that asks.

A kept app is lent to the one group that keeps it, under its card's
name, so one computer keeps one app by that name at a time.

## The files

- The card, the runtime and Podman's command line and machine are
  svrngs-keeper's (`../svrngs-keeper`); svrngs's node keeps apps by them
  (`crates/svrngs-node/src/custody`).
- `fold/`: who keeps each app, and whether it runs, stops or is stopped,
  from give's acts in the record's order, and the plan of what a computer
  that keeps does about it; the node links it, and the page runs
  `page/vendor/fold.js`, the same code built to JavaScript by `build.sh`
  and pinned in `page/vendor/README.md`. `fold/cases.json` is run against
  both builds (`fold/tests/cases.rs`, `fold.test.mjs`).
- `page/`: Give's page, with `cards.json`, its shelf as Give brings it;
  `cards/`, the compose files and words of its two cards.
- `tests/standin`: the stand-in card (busybox's httpd); `page.test.mjs`,
  the page in Chromium; svrngs's acceptance scenarios of Give,
  `crates/svrngs/tests/acceptance/give*.rs`, and its scenes,
  `crates/svrngs/tests/scenes/give.rs` (a start), `give_move.rs` and
  `give_gone.rs` (a computer gone, then back, its choices the page's acts
  with no browser), play it with real svrngs;
  svrn-docs `rings/demo/give.md` is the run-of-show for people.

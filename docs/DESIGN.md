# svrngs — the design

> What svrngs is building, and the only design in force. It answers to
> `NORTH_STAR.md`; where they disagree, this file is rewritten. Where code
> and this file disagree, one of them is wrong: fix it in the same commit.
> What we build next, what waits and the operator's decisions are
> `docs/PLAN.md`; what exists is `docs/ARCHITECTURE.md`.
>
> Distilled on 2026-10-17. The same design with each measurement, run and
> row beside its rule is this file at `6c7b8296`. A citation made before
> then of DESIGN §8 is now PLAN §1 or §4, or the paragraph §3 or §5 here
> that took it in; of §9 PLAN §2, of §10 PLAN §3, and of §11 §8 here. The
> design before the fork is this file at tag `e0-bot`. The record of why is
> commonwealth-ai's `docs/RING_APP_LIBRARY.md`, cited as LIB §n. A path in
> backticks that is not in this repository is in commonwealth-ai.

## 1. What svrngs is

**The architecture, in one breath:** a mesh of nodes addressed by their
keys. A group's computers exchange signed entries and derive membership
from the record. They also sync folder bytes and, among the computers that
keep an app's database, exchange its changesets. A node answers authorized
requests from that state or forwards them to a local service its lender
approved. The group decides standing, the person grants use in their name,
and the lender sets the terms of their own service. A relay carries traffic
without making those decisions.

Every rule below follows from that. An entry's author is its signer;
replicas only carry: a phone signs its own acts and a computer its own
person's, and no computer writes as anyone else (§6). What can act as a
person is what they or their group chose, said by what it can do: know who
they are, reach an endpoint as them, read or append entries, or decide for
them (svrn-docs `rings/current/WHAT_CAN_ACT_AS_YOU.md` §2), never by what
kind of app it is. Both pages list what uses the person's access, and their
devices, under "Security"; This computer lists what is open to the network
under "On your network" (§3).
Sealing group entries to selected keys is not built yet (PLAN §2).
[`MODEL.md`](MODEL.md) explains the authority, state and serving contracts
through examples.

**For people:** *keep talking where you talk; keep what your group owns —
money, plans, files, the library — on your own computers, not a platform's.*
A group is a house, a team, a party: about twenty-five people who already
share a chat. Its story in 2026 is the browser on phones and the
computers that lend: *join once from the chat link; everything your group
lends has an address that never changes; bookmark it on your phone or your
laptop, and it opens* (svrn-docs `rings/current/IN_THE_BROWSER.md`; §3,
"Lent apps", call 1). Nothing is installed on a phone.
Twenty-five is the design point; the
group-scale run (svrn-docs `rings/demo/runs/group-scale/2026-12-01/README.md`) records the
measurements at 25 and above.

**For developers:** *anything you can run on localhost, you can share with
your group.* The group is the platform. An app gets three things and needs
nothing else: who asks, verified, in request headers: a person, or only
which key vouched; a shared
record that outlives the computer it runs on; and reach to every member's
computer. No login, no SDK, no bundle. A key is who someone is and a name is
a claim — canon's rule for its own ledger too (`~/dev/canon` `a6960fc`,
`docs/SIGNING_DESIGN.md`) — so an app keys on `X-Svrngs-Key`, shows
`X-Svrngs-Person`, which two people may share, and names an account by
`X-Svrngs-User`, which never collides (§3, "What an app gets").

**And the apps already exist.** Everything people self-host is a web app on
a port: Jellyfin and Navidrome for the library, Immich for photos,
Audiobookshelf and Calibre-Web for books, Nextcloud and Paperless-ngx for
files, HolyArrs for requesting additions to a library, Actual for money,
Mealie and Grocy for plans, Home Assistant, and
llama-server for a model. Run one on any member's computer, `svrngs share
<port> --program <name> --group <group>`, and everyone in that group can open it: no port
opened, no tunnel, nothing for them to install. An app that takes the
signed-in person from a request header lets each person straight in once
its lender names `X-Svrngs-User` in its settings; `svrngs share` knows
Navidrome (4533) and Calibre-Web (8083) by their ports and prints what to
set (`crates/svrngs-node/src/programs/`). An app that keeps its own
accounts asks each person once. Each serves its pages from its own root, so
on a phone it needs a page host that gives every app an address of its own,
as ours does. Which apps are named here, and why others are not yet, is the
catalogue run's (svrn-docs `rings/demo/runs/catalogue/2026-10-05/`), with HolyArrs's
request-to-play scene in svrn-docs `rings/demo/holyarrs.md`: ordinary application accounts,
the lender approving in HolyArrs, then its imported copy found through
Movie Night and played in Jellyfin. Its local fixture boundary and recorded
computer and phone-browser runs are svrn-docs `rings/demo/runs/holyarrs/2026-11-10/`.

**What we build:** the platform, and one small reference app per class of
app, for the next developer to copy and bend: Money, a group's shared book
(`apps/expenses/`); Events, a post and who came (`apps/events/`); the
grapevine, an ask carried from group to group by the people in both, where
a developer adds a kind of ask in one file (`apps/grapevine/`); House
rules, where a house decides its rules (`apps/canon/`); and Give, an app
the group keeps on one member's computer at a time, a carried page and a
program of its own beside svrngs (`apps/give/`). Never the finished
apps: the community builds those. Each example is a folder to use, open
up, change, or start your own from (PLAN §1, "Examples, a ladder"). Its
shape is where its code runs: *carried* (a page; state in the record),
*lent* (a process behind its door) or *yours alone* (a process asking
svrngs's API). A carried one is in the group's folder once brought; the
rest come with svrngs's source at the binary's version and need only
Node. The shelf and a checkout are ways a folder arrives, not kinds of
app. "The iOS of groups" is an analogy for
being the thing others build on. The iPhone app is a door beside the
group's page, never the way in: it adds only what a page can't (§7).

**Four rules for anything a person reads.**
1. *No universe to explain.* A person sees their group's name, people's
   names, apps' names, and *computer*, *phone*, *the chat* — never ring,
   member, key, sync, journal, node or relay. Whoever runs a relay is the
   one reader of that word: `svrngs relay` and `new --relay` speak to them
   of a name, ports and a certificate.
2. *The most general surface with the fewest features.* The system learns
   by adding apps, never by adding platform.
3. *Nothing imitates anything else.* A page brings what a browser does best
   — the system's own fonts and colours, its own elements, plain rules —
   and its warmth is colour, by the names the browser knows, never paper, a
   hand or a stamp. Both pages wear one look,
   `crates/svrngs-node/src/home/look.css`.
4. *Each line earns its look; the page stays clean.* A line a person reads
   to act is the short of it; the why and the example are one press away,
   behind a "?" (`Pop`, `ui/parts.js`); the rest is held in `look.css`.
   Rough edges are fine; a mess is not.
   - *Less, but better.* Every extra word competes with the one that
     counts, so a long explanation becomes a one-line tl;dr (Nielsen, *10
     Usability Heuristics*, no. 8, NN/g 1994; Rams, *Ten principles for
     good design*, no. 10).
   - *Depth on request.* The "?" opens the browser's own popover: pressed,
     never hovered; named; it takes the focus and ends with **Close**
     (Nielsen, *Progressive Disclosure*, NN/g 2006; WCAG 2.2, 1.4.13).
   - *Show, don't tell.* What the "?" holds leads with an example, not a
     definition (Stanford d.school, *Bootcamp Bootleg*).
   - *A place is a box.* Each place on a page sits in a heavy frame, so a
     page reads as places, not one long document (Palmer, "Common region",
     *Cognitive Psychology* 1992).
   - *One grid, one step.* Two columns from 60rem, one spacing step, one
     width for every name box, a number box as wide as its number
     (Müller-Brockmann, *Grid Systems in Graphic Design*, 1981).
   - *Words sit where they act.* A field's label over its box, its button
     on the same line; a tick box beside its words, in regular weight
     (Norman, *The Design of Everyday Things*, 2013, signifiers and
     mapping; WCAG 2.2, 3.3.2).
   - *Build for the edge.* Judge a page at the large fixture (28 people,
     40 things), by keyboard and by screen reader, every target 24px at
     least (IDEO.org, *Design Kit*, "Extremes and Mainstreams"; WCAG 2.2,
     2.5.8).

## 2. How we build — and the missteps that taught it

Each rule below cost us a day once. With `docs/principles/`, they are how a
choice gets made here.

1. **Take what exists; fork it and own it — never rewrite it.** We wrote a
   record from scratch while commonwealth-ai's `rail-core` already did the
   job, with a hundred tests and a measured browser dial; the rewrite is
   deleted. Before a new type or module, look here, then in commonwealth-ai's
   ring code.
2. **Take the slice you need, not the system around it.** We nearly shipped
   commonwealth's `cw-rails` as a sidecar: a 30k-line mesh daemon over nine
   crates, to use its 5k-line ring slice, with every fix waiting on a
   commonwealth release. We fork the slice instead (§4).
3. **Build what the next demo needs; everything else waits for its
   trigger.** We designed an app SDK, a wasm sandbox, signed manifests, TV
   casting and group compute in detail before one group had used anything,
   and the first change of direction made most of it moot. Design ahead
   only as far as it takes to keep a door open, and write the rest as a row
   of PLAN §2.
4. **A change of direction rewrites the design.** For a day this file
   carried a section that "overrides everything below it", over a thousand
   lines it contradicted. A design describes one thing; the old one lives
   in git, at a commit or tag this file names.
5. **Draw the line by what each side owns.** A group is not a mesh: the
   people in a group decide who is in it, not whose machines they are.
   App-specific code lives in the app. A chat is a door, not the core. Our
   library holds no integration code.
6. **Demos keep us honest.** No more than three units without a scene a
   future user would want to watch, recorded, with its run-of-show written
   before its first run (svrn-docs `rings/demo/README.md`). People bars are judged by
   strangers.
7. **Ship code, not prose.** A record is written when something lands,
   never for an attempt.
8. **The design says what is; the evidence lives with the run.** This file
   grew to 47,000 words as each landing wrote its measurements, rows and
   dates beside the rule they proved, until the rules could not be found.
   A rule here names the code that holds it. How it was measured is the
   run's README under svrn-docs `rings/demo/runs/` and the commit that landed it; what was
   built when is PLAN §4.

## 3. The shape

**A group** is a record and the computers and phones of the people in it.
Each member's computer runs a node that holds a full copy of the group's
journal and syncs it with the other nodes over iroh. There is no server; a
member's always-on computer, when there is one, keeps the group reachable
while the rest sleep, and is the meeting point a phone dials.

**An app is a localhost service** — an *rngapp*. A member lends one from
their home page, under "What you lend", or with `svrngs share
<port>`. Every other member opens it through the **member door**, tunnelled
over iroh to the lender's node, which strips any identity header the client
sent and adds the verified ones. A lent service — Jellyfin, a svrn daemon's
web UI — is an app like any other. What the group may do with it is its
*lend declaration*, kept as data on the lender's computer: a secret the
door injects and never lets out, in place of the client's own header of its
name (a lend with no secret leaves each browser's own), the paths it
refuses, how many people may use it at once (a request let in by a key is
nobody and is not counted there, but by computer under the key's own limit,
if its lender set one), and the groups it is lent to.
*A lend opens only to who its lender listed* (docs/LENDING_SCOPE.md):
groups the lender is in, by their stable ids in `groups`, and keys the
lender trusts, in `keys`, each with the lender's name for it, the longest
pass it accepts (the pass a member's computer signs, which svrngs sets),
and the revision of the change that added it. With neither
it is paused; a file with no key is written as before keys, and one with a
key is refused by an svrngs from before them. A declaration without
`groups`, written before groups could be chosen, is legacy and paused too,
never every group. Before a computer lends anything
it stamps each such file `"groups": null` under the lend's lock, which reads
the same, needing selection, while an svrngs before 5 refuses the file
rather than lend it to every group; a file it cannot stamp stays legacy
(`lend::stamp`). Joining a group never adds it. A pass a listed key
signed, a borrow link's among them, uses the lend as a member of a chosen
group does: every method and path but what its `keeps:` hold back and
svrngs's own sign-in, which signs in a person and the holder is none; as
nobody, and with none of the lender's credential (`door::carry_vouched`).
A lend that signs people in, such as Jellyfin, does so with an account its
lender made each of them.
Upgrading to 5 lends each lend a computer already had to the groups it
stands in then, so it opens as it did; a group joined later is not added, and
its lender pares it down on the home page or with `svrngs share --group`.
A carried app's group is its own and is not chosen (`Lend::reaches`). A
member is let in only through a chosen group both they and the lender
stand in now — the lender's own standing asked at each request
(`Door::reached`), and a selection naming a group the lender does not
stand in refused — and asks as the person that group names them; when two chosen
groups name one device as different people the door refuses rather than
pick one (`RingRail::standing_in`). A list of lends, `/lends` or
`/people/lends`, names each only to a member of one of its groups, and
tells them only the groups of its audience they share (`Offered::listed`);
the lender's own home page is told the whole audience. `svrngs share
<port> --group <group>`, once for each, names the groups by name or the
start of their id; with none it is refused with that command, never lent
to all. `svrngs unshare <lend> --group <group>` takes just those groups
away, its secret, sign-in and choices kept (on a legacy lend, lent to
no group yet, it is refused and says so); bare `unshare` stops lending
it, for good. *A lend is its lender's first* (svrn-docs LENDER_HOLD.md):
"I'm using it" on its row, or `svrngs mine <lend> [--for 1h | --done]`,
keeps a hold beside the declaration, `mine/<lend>.json`, never in it, so
groups, keys and limit are untouched; its end is the lender's pick, an
hour, a time or until they say, and once it passes the lend is shared
again with nothing to do, the door reading the hold at each request
(`lend::mine`). What it does is decided once, from the limit
(Eudoxia's `lend::Held::of`): with none, or 1, others wait, and what they had open
is cut 30 s (`WINDOW`) after the hold began; with more, the lender keeps
one place and others share the rest. Who waits is decided by how the
door resolved the request: the lender's own person never; a key's and a
guest's always (`door::mine`). With no hold the lender's own person is
counted on the lend as anyone is, and never refused by its limit ("Too many
at once"). A declaration written where none was
clears a hold left from a lend of its name before. Every change to a declaration — its groups, its limit, turning on
sign-in, stopping it, sharing it again — holds that lend's lock (`locks/<lend>.lock`, `File::try_lock`)
from its read to its write (`lend::mutate`), so no change writes back
what another narrowed; one made while another holds it is refused, busy
(409 on the home page), and changes nothing. The lock also protects a
per-name revision in `locks/<lend>.rev`. Withdrawal advances it even when
no declaration stands and leaves it behind. A confirmed plan can publish
its binding, grant, audience and limit in one declaration write only at
the reviewed revision. The audience keeps its selection order; its IDs
must match the ones reviewed, regardless of order. The executor
(`plan::run::confirm`) rebuilds the plan before publishing and returns the
current review on a token mismatch.
On the home page, `/running` reviews a new share and `/running/confirm`
publishes it with that same executor. The review binds the program and the
terms shown as well as the audience and listener; it never replaces a
share that already stands.
`svrngs share --plan` prints the terminal review; at a
terminal a yes is required before executing it. Sharing without a
terminal asks the svrngs running here and shares only its current run,
the password read from one line of standard input; with none running it
shares nothing and exits 3, starting no svrngs that would not return
(svrn-docs INTERFACE §15.7 row 14). `svrngs check <port>` prints its
report on standard output whatever it finds, its verdict the exit code. It
asks as a lend's door does, with a made-up person's headers, needing no
group, and reads what the service names in `x-svrngs-append` as the door
does (INTERFACE §15.6 (b)). A
listener
started by hand, or one another account runs, is shared while it runs,
and again each time the same program starts again on its port (its
approval follows it, below); sharing does not adopt, stop or copy it.
On Linux, an enabled unit pulled in by the login target is evidence for sign-in, not for unattended disk unlock. Running a program
with svrngs is separate from sharing it: `svrngs run <name> --port <port>
-- <command>` asks the sibling keeper to start it on Linux or macOS and
writes no share. Linux also takes `--card <compose.yaml>` for one volume-only
HTTP container, with `--port` matching the card. Starting before anyone
logs in on Linux needs linger, which changes the whole account, so it is
asked: at the terminal, a y/N after Enter; from the page, only the
person's explicit choice (`/run`'s `boot`). Without a yes it comes back
at login, and says so. On macOS the program starts
at sign-in; Stop takes its plist out of the login set until Start. Lifecycle
changes require the keeper's saved card and a regular live or parked plist;
a loaded agent must also match the live plist's path (`launchd.rs`). Run
verifies readiness with listeners in its active unit's cgroup subtree or
with holders descended from the active launch agent, within 30 seconds.
Otherwise nothing is kept: the keeper stops it, removes its unit or agent
and its card, and says why, with its exit status and what it last printed
(`native_run.rs`), so nothing unverified starts at boot or respawns.
Neither read approves sharing. What Run is given is checked first
(svrngs-keeper `given.rs`): one shape, a program, its arguments and an
absolute folder, run with no shell. A command a terminal's shell split,
after `--`, is shown with its folder and kept only once the person
presses Enter there. The page's line is split as a shell would, `~` read
as home, and what only a shell understands is refused, pointing to the
terminal. Nothing kept may be inside a folder this computer syncs
(`folder::synced`, passed as `--synced`), since anyone in the group could
change it, nor be a file or folder, through every link to the program,
that another account could change. Every file the keeper writes that can
hold the command is 0600, its folders 0700. On the home page a program is run from its lend:
a lend shared only while it runs (`plan::shared_while`: a port kept to no
job's restarts, so not one whose approval follows the keeper's copy)
offers to keep it running. svrngs never reads how a running program was
started, since its arguments can hold a secret and no program's are read
the same way on every computer: the person gives it. First, the line to
put in front of their own command in the terminal they started it in,
`svrngs keep <port> --`, whose shell does the quoting, `~`, `$VAR` and the
folder; `svrngs keep` finds the lend on that port and runs it as the page
does, then approves what answers only as the job svrngs keeps it as
(`job::kept_as`), with that job's grant, and otherwise approves nothing and
says why. Then, for anyone who didn't
start it in a terminal, Keep it running asks the command and folder, which
the person types, and off a Mac when it comes back. Start posts
`/run` with the lend's own name and port; the keeper parses quoting
without running a shell, and refuses a port another program holds. A
found listener's row only lends it. Once Run verifies the program, the
lend is held for what now answers; the page asks the lender's approve
route, by the token `/lent` listed, to approve it only as the job svrngs
keeps it to through restarts (`"keep": true`), and the route takes it only
with that grant (`share::kept`: on Linux one unit's job; on macOS the
keeper's launch agent for the lend's name, every process approved that
agent's, as Share keeps it). Else it approves nothing and says why, and the
row leaves Keep sharing it to press beside what answers: the page never
approves by itself what the person didn't see. One rule holds every
approval, with one decider (`share::granted`, its `Keeping` the closed
set of what an approval asks): one its person was shown — Keep sharing
it, `svrngs approve` on a y or by a list's token — makes the grant where
what answers has one; one nobody was shown — Keep it running's, `svrngs
keep`'s — is taken only with the grant, and for `svrngs keep` only of
the job it kept the lend as.
The page's Start and Stop controls use only the keeper's observed jobs
and leave sharing alone.
A program svrngs keeps running takes what its person isn't using, up to
what they gave it, and whatever already owns a resource decides both:
svrngs keeps no meter of its own. Three rules say it, and each works with
nothing set: its person's own work comes first (on: it has the least
weight on the processor and the disk, and is the first to stop when
memory runs short; off, for one program, it competes evenly), the most
cores it may use (none), and the most memory it may hold (none; set, it
is stopped at that size, with no swap). `svrngs rules <name>` shows them,
and with `--first`, `--cores` or `--memory` sets them, through the
keeper's `rules`, which alone reads a core count or a size and keeps what
was set beside the program's card (apps/svrngs-keeper/README.md, "A
program's rules"). The program's row under What you lend says
each one set, and when memory was why it stopped: more than the size its
person gave it, or this computer short, and what to do. Rules, folded
under that row, has a box for each rule its person can set there and one
button that saves them (`POST /run/rules`). A program run
directly on a Mac has none, since macOS has nothing that holds one
program back or to a number, and says so.
When Share would grant a running service, it
dials without sending bytes and checks the listeners and connection taker against
that service and the reviewed approval before the conditional save
(svrn-docs `rings/current/KEEP_IT_RUNNING_RELEASE.md`).
A group taken away is
refused at the next request, and what already streams to its people is
cut within two seconds: every second the door re-reads the declaration
for each answer still streaming to a member or pass holder and each
upgraded connection (a WebSocket) of theirs, and once the asker stands in
no group the lend reaches it drops the service's answer, ending the
asker's body in an error, or closes that upgraded connection
(`door::withdrawn`, `cut_by`, `splice`); the connection to their
computer, other lends and the group's sync carry on. Measured at 0.97 s
for an answer and about 1 s for a socket on loopback (at 5e20d0b3
`tests/door/scope.rs`, now `tests/door/live.rs`). A guest's streams are
watched by the decision that let them
in (`guest_admitted`, `guest_of` asked again): once the visit's group no
longer reaches the lend, or the visit ends or is stopped, they are cut
within the same bound. What a pass let in, directly or through a link
(`holder_of`), is watched by its time as well: it is cut at the first
sweep after the earlier of the pass's and the link's `until`, read on the
clock the door read it on (0.35 to 0.86 s after the lapse in three runs on
loopback, at 5e20d0b3 `tests/door/scope.rs`, now `tests/door/live.rs`).
A request a key the lend lists vouched for (`carry_vouched`), a borrow
link's among them, is held to its pass's time only as it starts: the pass
is judged in time when the request is let in, and the answer then open is
watched by no time. It ends when its key's entry is no longer listed, or
its signer or holder is removed by a group held here, at the next sweep,
so Stop lending ends it within the bound above; a new request on a lapsed
pass is refused as before. A borrower's computer signs each request a pass
of four minutes (`origin::BORROWED_PASS_FOR`), which would otherwise end
every answer longer than that. A link's key takes a pass of up to twelve
hours (`borrow::LINK_PASS_FOR`), a phone's open: whoever holds the link
signs a fresh pass at will, so a shorter one bounds nothing.
A member's own page's pass only names
its app (`own_app`); the member stands by dial, and is watched so. An
owner's are never watched: the owner never loses their own lend. What already reached the app, or an app's own
sessions, is not undone. *Lends are asked,
not stored:* each computer
answers what it lends when asked, so an asleep computer's lends are absent,
never stale. A lend's links are the one thing kept: pointers its
lender's svrngs read through the lend's check at its person's yes and dates,
never a description, which svrngs neither keeps nor serves. The lender's own lend, opened on their own computer, goes
through their own door's rules too, its secret injected and its limit
counted (`door::Who::Own`).

**A share is kept to what its lender approved on its port** (svrn-docs
`rings/current/SHARE_BINDING.md`). Whatever answers on a share's port
receives who asks, the lender's credential and what people send, and
answers as the program. So sharing a port approves what answers there then:
the share's declaration keeps it as `approved` (`binding::Approved`), and
only a person's approval, a kept unit's renewal and svrngs's own (below)
change it. On Linux that is each socket on the port, by
its cookie, which no later socket gets while the computer runs, and the
cgroup it was made in, both read by sock_diag, with the boot they belong
to; a TCP port's sockets are those listening and those bound to it and not
listening, which may listen again. On a Mac, for TCP, it is each socket on
the port by its generation count (`insi_gencnt`, read by libproc), which no
later socket gets in the boot, with that boot (`kern.bootsessionuuid`;
`kern.boottime` moves when the clock is stepped) and every holder beside
it, by its pid and start, which judge what accepts a connection: so a
listener the same program makes again, as Podman's gvproxy does for each
new container, is not the one approved. For UDP it is the process that
last used each socket, by its pid and start, as ntstat
(`com.apple.network.statistics`) lists this account's sockets from the
kernel's record of each, while its pid still names that process by its
unique id, a read that holds the share when its canary or its form is not
as expected. The
approval also names where the door reaches the share: 127.0.0.1 when a
socket on the port takes what is sent there, bound to it, to every IPv4
address, or to every IPv6 address without `IPV6_V6ONLY` (sock_diag says
which on Linux, libproc on a Mac), else ::1 (a UDP share only at
127.0.0.1); a program listening only on another address is refused, with
the fix. On a Mac, approving a UDP socket on every address that lets
others bind beside it (`SO_REUSEPORT`), beside which XNU's `in_pcbbind`
lets another account bind (in_pcb.c:1016-1031), is refused, with the fix:
listen on 127.0.0.1 for svrngs. A Mac's read lists this account's sockets
alone, and this is asked at approval. On Linux every account's socket
there is read. Only the sockets that take what is sent there are approved
and judged: one on another address gets none of the door's traffic. `svrngs
share --pid <pid>@<start>`, and the home page's lend of a program it
showed, approve only when each of those sockets is held by that process or
a child of it, and refuse one that started since. What the person is
shown, each holder's program and folder or another account's, comes from
the same read and is never compared. On a held lend's line, through the
approve route and in `svrngs approve`, it is exactly what is approved: the
entries of the sockets the approval covers, each of which must have one,
so a socket of this account whose program's files can't be read, or a
Mac's whose holder exited, is refused (`share::approve`). The home page's
first lend of a program shows that program and approves the sockets it and
its children hold, and `svrngs share` says what it approved once it has. The door writes
to a share's port only through a `door::bound::Bound`, made by the check
(`binding::check`): every socket that takes what is sent to the address it
dials approved, at least one there, and what took the connection the approved cgroup (Linux, cgroup v2
alone), an approved process or one it started (a Mac), or, for a server
that waits on the first bytes (`TCP_DEFER_ACCEPT`), the listener its
handshake reached, among those read. That covers each HTTP request, a
WebSocket, each raw TCP connection, and the key or account its lender sends
to it. A UDP share's datagrams go through a `door::bound::Flow`, which
checks the port's sockets before each batch of datagrams it sends and
after it (a batch is what queued while the one before went out), and
before each answer is carried back, keeping an answer read across a check
that is cut short. Each UDP check, a flow's and the lender's list's, names
the flows open on the lend by their own sockets' addresses (`Took::Flow`),
so a socket a server makes on the port for one of them, connected to that
flow's socket alone, is admitted where it was made in an approved cgroup,
as rootless Podman's pasta makes one for each flow. A flow that closed is
still named while a read of the port finds a socket connected to it, as
pasta's outlives the flow, and no longer once none is. A socket read as
connected to nothing in an approved cgroup, as pasta's is between its bind
and its connect, makes a flow's check unjudged while a flow opened within
a second (`udp::AWAITED`) still awaits its server's socket, one such socket
for each such flow: that batch, or that answer, is carried nowhere, and the
flow stays open with its socket, so a game sees the same friend, and
nothing is held in the lend's file. Past those, and beside no new flow, it
is another's, as the approved program made again in its cgroup is. A flow
whose opening check is unjudged opens all the same, carrying nothing until
a check judges it, its friend told why once. Linux's reader gives a
socket's peer, what it is connected to or that it is connected to
nothing, only where it is this account's and svrngs runs in a cgroup v2 of
its own, not the root one (uid.rs `peer`), the same reading the TCP cgroup
check asks for; elsewhere it is read as unknown, which no flow names.
Clippy refuses every other way to dial or send to an address, and to
build an HTTP client, where `door/tests.rs` doesn't name it. For a
UDP share, a program not approved seen there, by any check or by the
lender's list, that svrngs does not approve afresh (below) holds the share
in its file until its lender approves again,
through the program going and svrngs starting again, and each flow open on
it stops within a second. A TCP connection is judged alone; a read that
fails, a socket there whose holder can't be read, or nothing there, holds
only that connection or datagram. A held share is refused 502, its asker
told it is closed for now, and its lender's line says what answers now with
one button, Keep sharing it (`POST /v1/lends/<name>/approve` with the
token its list gave for what it showed, refused once that changed, and a
`pid` without its `start` or the reverse refused 422), which changes only
`approved` and the grant it makes. With `"keep": true` the route approves
only where that grant keeps the lend to its job through restarts, and
otherwise approves nothing, refused in words. `svrngs approve <name>` says
what answers now at a terminal and approves it on a y, by that read's
token, so what took the port while its person read is refused; without
a terminal it approves only with `--token`, and is refused otherwise.
The list gives that token only where approving it would be taken,
decided by `share::approve`, the one decider. The home page offers the
button by the token alone; the panel offers it by the token too, but not
for a port or program on its own deny list. Nothing answering, no
reader, a read that failed, and a socket whose program can't be read are
each refused, and so given none. A port that
couldn't be read is said so, its reason a closed set (`unread`,
`uid::Unread`), never as nothing answering (`answers: []`). A share of a
name already shared from another port or protocol is refused unless it is
given `--replace`; a lend file from V1.12.2 written again keeps what
V1.12.2 wrote.
**svrngs keeps a share approved without a step for anyone, where it can
tell its lender would** (the operator, 2026-12-05: disrupt a person only
with a known, quick fix). Two cases, each approved through
`share::approve`, the one decider, from a read of what answers made just
after the read that held it, only where the new approval carries the
connection judged, and only over the lend as it was judged
(`lend::mutate`), so a person's approval made meanwhile is never written
over (`door::bound::adopted`); each write is kept in `events.jsonl` with
the code that made it and its approval `added` or `changed`. A share made
before approvals, which shared whatever answered there, is approved for
what answers on its port when it is first judged, by a request or a
list; with nothing there it is away, not held, and the first program to
answer is approved. And an approval follows its program through
restarts: each approval records what it follows (`Terms::follows`,
`uid::follows`), read with it and compared, unlike what is shown: the one
executable file, by its path, the account running it, and its command
line, that holds every socket on the port (on Linux only where the file
at that path is the one the process runs, by device and inode, so neither
a file replaced since nor a sandbox's own file at that path is taken for
it; on a Mac an app of the same account, sandboxed, running that same
executable is followed as it, UDP as TCP, as the operator accepted on
2026-12-05, svrn-docs `LEND_FOLLOWS_REVIEW.md` §2 2b). The command line is each argument after the executable, one naming a
file or folder by a relative path made absolute against the folder the
process runs in, hashed so no argument is kept (`uid::command`, read from
`/proc/<pid>/cmdline` and `cwd` on Linux, `KERN_PROCARGS2` and
`PROC_PIDVNODEPATHINFO` on a Mac): `node server.js` started again is
followed, and `node other.js` on the same runtime is another program;
or, where every socket is another account's, whose programs this account
can't read, that account and, on Linux, the systemd service its sockets'
cgroup lies in (`job::service`: the deepest service that is no user
manager, found under `/sys/fs/cgroup` by sock_diag's cgroup id), so a
program of a shared account such as `nobody` follows only its own
service, and one in no service only another in none. None is recorded where they differ, can't be
read, or off Linux and macOS. An approval (Keep sharing it, `svrngs
approve`) records it; a share's review only
for a program started by hand or another account's whose lender keeps
sharing it, and its review says so (`Plan::follows`: "Each time the same
program starts again on its port, the share follows it", its button
Share <name>), and `svrngs share` with no terminal, which shares this
run, as a script's share follows as a typed one does (`plan/run.rs`
`execute`; the operator, 2026-12-10); svrngs's own approval records it
and makes no grant.
An approval made before svrngs recorded this has it recorded as svrngs
starts, and a lend approved for nothing is approved then: each such lend is
judged once in the background, as a list judges it, waited on by nothing
(`door.rs` `judge_at_start`), so both are recorded while the program approved is
still the one running. Missed there, it is recorded from the first
request, UDP check or list that carries it: the door reads what answers then and
records what it follows only where that read carries the approval too,
or, where nothing can be followed, `Follows::Nothing`, so it is read once
(`door/bound.rs` `followed`, the same compare-and-set write, kept in
events.jsonl). Its program's next restart is then followed; one before
either stays held until its lender shares it again.
Where a share following a program, TCP or UDP, is held as another's, the
door reads what answers and approves it afresh only when it is not held,
what it follows is the same, and it answers at the address approved
before, and it is not the job svrngs keeps the lend's program as
(`job::kept_as`), which stays held for its lender to approve as that job
(Keep it running, below; `door/bound.rs` `keepers_copy`); a lend kept to a
unit renews as that unit instead. Both are tried
before a UDP share is held in its file, and never once it is (ruling
can-d1d1e715a03f, B). Any other program stays held: its lender's line says a program they haven't chosen took
its port, so svrngs closed it, names what answers now, and offers one
button, Share this program instead, the approve route above; friends are
told it is closed for now. svrngs never adds to an approval from traffic
otherwise. An approval from an earlier boot meets an empty port as one of
this boot does: away, not held, as no program was seen there, so a game
stopped across a reboot is followed or renewed once it runs again
(`door/bound.rs` `checked`). A bundled lend (GIVE §6.1), a game's second
port, keeps its own approval and follows its own program as any lend
does: what svrngs writes of it is judged against its file as read, with
its main's groups and limit (`door/bound.rs` `written`).
**A lend kept to a unit is renewed through its restarts** (svrn-docs
`rings/current/SHARE_BINDING.md` §11; ruling can-d1d1e715a03f, reviewed in
`LEND_FOLLOWS_REVIEW.md`). On Linux a holder that runs
in a service of this account's user manager is handed to the front ends as
that job (its name and `Description`, `job.rs`), not its executable. The
home page uses the job's description or name without the manager's terms
(`running-look.js`, checked by `vocab_check.py`). Approving one unit's
job alone, by `svrngs share`, `svrngs approve` or Keep sharing it, grants
it (`Terms::keep`: the unit and a hash of the files that decide what it
runs). Every file systemd names for the unit
has one of four places (`job::Place`, decided in `job::files`): its
person's under `~/.config` is hashed; where the unit is generated from
such a file, as a Quadlet container's is, the unit the generator made in
the user manager's runtime folder is hashed with it; the system's under
`/usr` or `/etc` is passed over; and a unit with a file anywhere else is
never granted or renewed, as a transient unit, one whose files its manager
has not read since they changed, and one with no file of its person's
never are. Hashing the generated unit costs this: a lend of a Quadlet
container is asked again when an update of Podman words the command it
generates differently. The approval binds what runs, not how much of the
computer it may take: the hash leaves out the six lines svrngs-keeper adds
to a unit for a program's rules (`job::Added`: its slice, what goes first
when memory is short, its most cores and memory), each only where it
stands as a setting of its own, joined to no line above it by systemd's
reading or Podman's, and where no earlier line of its file sets the same
key (`job::runs`), so a rule set or changed asks nothing again and one of
the six never takes the place of a line its person wrote above it. A grant the last release made, a hash of the files under
`~/.config` whole (a Quadlet container's source without its generated
unit), stands while they are as they were (`job::Now::grants`), once: the
renewal it lets through writes the grant made now in its place, so a lend
approved before an update is renewed after it with nothing asked. What
svrngs keeps is written by the node's one controller, which writes a
program's unit again whenever its rules or its card change and starts it
again only while it runs (svrngs-keeper `keep.rs` `plan`), so its lends are renewed with
nothing asked.
Where a kept lend's request, its listing or UDP check is held as another's,
the door reads the unit now (`/usr/bin/systemctl`, never `PATH`) and
approves afresh from that same read with `Chosen::Cgroups`, its subtree's
cgroups this boot: only when the lend isn't held, the unit's files hash to
the grant (else `Hold::Changed`, and its lender is asked again), a TCP
connection's taker was read (a listing reads through its own probe's,
`door/bound.rs` `listed`; a read without one names no taker), every socket there and that taker are the
unit's (a datagram has no taker, so a UDP port's every socket alone), at
the address approved before, and only over the revision and approval it
judged (`lend::mutate`). Never on unjudged or away; a stopped lend stays
stopped. On Linux a Quadlet container's UDP lend, Give's, renews so: pasta
holds its port in the unit's cgroup.
On macOS, Share and an approval (Keep sharing it, `svrngs approve`) look
for the keeper's exact label from the lend's name, and grant renewal by
one check (`job::mac::kept`): the lender keeps sharing it through restarts
(Share's Keep, or an approval), the app's regular plist is registered in the GUI domain, set to
start at sign-in and not disabled (`job/mac.rs`), and every process the
approval names, one at least, descends from that agent's current PID and
start time. Share grants it only with the svrngs door's own login
registration verified too; an approval does not ask that. The CLI parses the
door's login plist and checks that its `EnvironmentVariables.SVRNGS_DIR`
names the same canonical data directory; only a parsed plist without that
key may use `~/.svrngs` (`login.rs` `kept_over`). The grant pins
the label and plist hash. The same door check at Share and renewal requires
every listener holder and the connection taker (for UDP, every holder) to
trace to the current agent PID and start time. The name alone never confers access. Mac
containers and other launch agents share only the current run, but for
Give's: gvproxy, which no agent starts, holds a container's port, so a
held UDP lend of an app Give keeps is approved again by svrngs's record of
what it started (ruling can-fbff7f52417d). gvproxy is known by the pid
in the `gvproxy.pid` Podman keeps beside its machine's API socket (`podman
machine inspect`), never by its name. svrngs approves again only where one
socket, at 127.0.0.1, is held by that process alone, a process the held
approval didn't name, so a hold another program made while gvproxy ran
stays; where its executable is the one the approval followed; and where
`podman inspect` shows the container custody labelled publishing the port
over UDP at 127.0.0.1 (`custody::run` `forwarded`, `bound::adopted`
`Vouch::Started`).
The pure decisions are Eudoxia's (`eudoxia-community`'s `binding`); the
readers are `uid.rs`.

**A port, not a page.** A program that speaks UDP or TCP is lent with
`svrngs share <port> --udp --program <name>`, or `--tcp`: its declaration says
`"raw": "udp"` or `"raw": "tcp"`, and the door carries it on a protocol of
its own (`Alpn::Port`), never as a page. A member's computer opens one
connection for one lend, naming the lend and how it travels. Each use is
let in by its person's standing and the lend's limit, which counts people,
not flows or connections, and a person past the limit is told so in the
door's words. While the connection is open the lender asks the dialer's
standing again every second, and once they no longer stand it closes the
connection, every flow and stream on it: a removed member is cut within
seconds, whatever their own computer does (`door::udp::serve`).

- **UDP.** Each program sending to the member's socket is a flow. The
  lender gives each flow a socket of its own on 127.0.0.1:0, connected to
  the lent port alone; it closes after a minute idle. Packets cross as QUIC
  datagrams. One larger than a datagram is cut and made whole on the far
  side, and a fragment lost loses that packet alone, as on the open
  internet (`crates/svrngs-node/src/door/udp.rs`).
- **TCP.** Each program's connection to the member's listener is a QUIC
  stream of its own, and the lender connects it to 127.0.0.1:<port>. A
  stream has flow control of its own, so one connection stalled holds back
  no other, nor the record's sync. A side's close is its stream's finish,
  so a half-close crosses (`crates/svrngs-node/src/door/tcp.rs`). A TCP
  port is lent only when something answers on it, as a page's is.
- **Play.** On a member's home page a port's row offers Play, not a tab.
  The page's word for it is **Connect**, kept in one file,
  `crates/svrngs-node/src/home/page/connect.js`: the page's buttons and
  svrngs's messages (`play.rs` `word`) and their tests read it there, so a
  new word is one edit and the guide's prose. Code and this document keep
  the name Play.
  Pressed, the member's computer listens on `127.0.0.1` at the port the
  person entered in **Local port (optional)**, or at the lend's usual
  port (`room::port_of`, by its label, the same each time). It uses UDP
  or TCP as the lender's computer says the lend travels. The row says
  "Connect to 127.0.0.1:<port>." with the address copied, or why the port
  could not be opened. Which lends have Play on and any ports chosen are
  kept in `play.json`, so they open again as svrngs starts. Each is
  open only while the member and its lender stand in a group held there
  together, read every 5 s. While Play is on and the lend is away, lender
  gone or its computer off, svrngs keeps the port bound and carries
  nothing, so no other program on the computer takes the address a
  program was given and answers in the lend's place: a raw port idle,
  from that read on (`play.rs` `Idle`), a lend at an address still
  served, the door refusing there. Nothing listens while it is off
  (`crates/svrngs-node/src/play.rs`, its owner on the room's model). A raw
  port carries no token, so any program on that computer reaches the lend
  as its person while Play is on: each Play on is a row under "On your
  network", "<lender>’s <name>" and where a program here connects, whose
  Stop is the row's own.
- **Play at an address.** Another computer's lend at an address, an app
  on a port such as a model, has Play too, in its Address popover; a carried
  app has none. A lend its lender says is for programs (`for_programs`,
  ticked on its page under What you lend) is drawn as a port is: its name,
  then its Play, under the caption that says what Play does, and its
  Address after; its name opens no tab. What it is for is the lender's to
  say, never read from its kind: a model's own chat page answers at its
  root as any page does, so what answers there can't tell a page meant for
  a person from one a program came for, and people who came for its
  address pressed its name (the group page's A/B, 0 of 4 copied it). While it is on, svrngs serves the lend at a port of its own,
  `http://127.0.0.1:<port>/`, by its label from 20000 to 24999, below the
  ports every system gives outgoing connections (`room.rs`
  `page_port_of`), which its row says and copies: a browser gets a
  name, a program a port, since Python, Node, Go and PowerShell on Windows
  and any program behind a public name server can't look up a name ending
  in `.localhost` (svrn-docs `rings/demo/runs/connect-ports-spike`). The port answers only
  a request whose `Host` is that address itself, so no name pointed at
  127.0.0.1 reaches it (`room/owner.rs` `asked_for`, `play.rs` `at_port`).
  It is held on ::1 too, answering `[::1]:<port>` alone, so no other
  account's program answers one given `localhost:<port>` there;
  the lend's own origin, `http://<label>.localhost:<port>/`, lets the same
  program in while it is on, for those that were given it. Either way the
  request has no key. It must not be
  a page's, so no `Origin` and no `Sec-Fetch-Site`, which a browser sends
  with every request here, by the record API's own decider (`api.rs`
  `page_of`; Node's `fetch` sends `Sec-Fetch-Mode` alone); and its socket
  must be of the account svrngs runs as, read as an open's is (`uid.rs`),
  so a program of that account is let in even in a container or a sandbox
  that can't read its files.
  A key it sends in a header a client sends one in, `Authorization`,
  `X-Api-Key`, `Api-Key` or `X-Goog-Api-Key` (`play.rs` `KEYS`, read from
  OpenAI's, Anthropic's, Azure OpenAI's and Google's clients), is never
  read, and is taken off before the lend is asked, since a program that
  insists on a key sends any text. It reaches the lend alone: what
  svrngs answers at a lend's address in the lend's place, the lends its
  page reads (`/svrngs-reads`, whose read addresses outlive Play), its
  stop, `/svrngs-to`, `/svrngs-lend` and a read's address, is refused to
  it, saying so (`origin.rs` `lent`, `play.rs` `Unplayed::Svrngs`).
  Another account's program, and one whose account can't be read, are
  refused, saying why; a page goes on to a browser's
  way in (`play.rs` `shown`, `ours`). The lender's terms, the door's
  rules and the browser's session are as for any asker, and the program
  writes no entry as its person (`origin.rs` `Unconsented::Played`). Off,
  the address is as it was. So opencode, aider or an OpenAI client uses a
  friend's model given the address and any key, and the token is never
  pasted into an app. It is listed under "On your network" as a raw
  port's is.

**The person's own programs are the trust boundary.** A program on this
computer asks the record API as its person with a code its token makes for
one connection, never with the token itself (the operator, 2026-11-21:
"Never send the key"). The token is the data dir's `token` file, beside
`api`, owner-only. On one connection to the address in `api` the program
posts a fresh 32-byte challenge to `POST /v1/proof`, with nothing else;
svrngs answers HMAC-SHA256 under the token over `svrngs proof v1`, the
challenge and that connection's two ends, and a nonce, 32 fresh bytes kept
for that connection alone, which a later proof on it replaces. The program
checks the proof against what it makes over its own ends, in constant
time, and only then asks on that same connection with `Authorization:
Svrngs <code>`, HMAC-SHA256 under the token over `svrngs ask v1`, the nonce
and the same ends (`crates/svrngs-node/src/api.rs` `proof`, `ask`,
`proved`, `asked`; `apps/client/svrngs.mjs` and the Omarchy helper's,
each held to the same vectors). svrngs takes a code only on the connection, and after the
proof, it was made for, at the record and at a lend's address alike, and
refuses one sent twice (`as_whom`, `Bearer::asked`); with none, every
record route refuses 401, saying how to ask (`holds_the_token`,
`Unasked`). The token itself, sent as a key, is refused 401 wherever it
is shown, before any route runs: anywhere in `Authorization`, with a
scheme in any case or none, or in any other header Play takes a key off
(`X-Api-Key`, `Api-Key`, `X-Goog-Api-Key`; play.rs `KEYS`), compared in
constant time; so its bytes reach no route and no log. At a lend's
address the words lead to Play, and to the client the guide shows. Any
language asks through `svrngs ask <route> [<json>]`, which prints
svrngs's answer whole, or through the client the guide shows. Loopback
alone was the boundary until give-token, and it is not one: a container
on a Mac running podman reaches the Mac's `127.0.0.1` (svrn-docs
`rings/current/GIVE.md` §5). A program the person runs reads the token as
it could read their key, so it speaks as its person, and only as its
person: the record API writes a body naming this computer's person as its
own act, and refuses one naming anyone else (`not_yours`), whose entries
are signed on their own devices. Sign-in's routes keep their client's own
secret. A lend's address lets a program in without a code only while its
person has Play on there (above). So a program holding svrngs's address
while svrngs is down, of any account, in a container or not, running
svrngs's own file or not, or carrying the challenge to svrngs on a
connection of its own, is sent a challenge, and at most a code good for
no other connection, never the token, and the person is told what to do.
This guards who holds svrngs's address; it is no private channel against
a program that can watch or change the connection itself. When what
answers there has no proof to give (404) while a svrngs holds the data
directory's lock, the command takes it for a svrngs older than itself,
as an update leaves one running: it restarts that svrngs once, as
`svrngs restart` does (below), and asks again as it comes back (the
operator, 2026-11-21: "Restart automatically"); if it is too old to be
asked to stop, or is still older, the person is told what runs there and
what to do. That is a judgment
of when to restart, not a proof of who answers: a held lock says a
svrngs runs over the data directory, not that it is what answers at the
address, and either way what answers is sent the challenge alone. A 404
where no svrngs holds the lock is refused as something else at svrngs's
address, and nothing is restarted for it; nor where the lock can't be
looked at, which the command says. Give says to restart it. The asker waits up to
10 s for the whole proof, its head and its body (`PROVE_WITHIN`), since svrngs holds its
address before it takes a connection there, so a svrngs starting is
waited for, never refused. Any process on the lender's computer
can still reach a lent port and type an identity header, as it can
reach any localhost service. A tie between the node and each process it
lends to waits in PLAN §2.

**A browser comes in through an open.** The home page and each lend's
origin answer a browser only with a fresh proof from that exact origin,
including its port, and a program only asking as you with its
connection's code, or at a lend's address by Play (above) (`crates/svrngs-node/src/session.rs`). An open's
code is single-use and gone in a minute. Its GET serves fixed bootstrap
code; an own-origin POST
redeems it, and the bootstrap imports the returned HMAC key as a
nonextractable key in that origin's IndexedDB. `svrngs open`, the opener
svrngs puts in place and the home page's `/to` mint these opens. Cookies authorize nothing:
a different port on the same hostname shares cookies, not origin storage.

**An open's code lets in only a browser this account runs.** Any account
on a computer can read the arguments a program runs with (`ps`, Linux's
`/proc/<pid>/cmdline`), and `svrngs open` hands the program that opens
addresses the open itself, its code in it. Reading it lets nothing in: the
code is redeemed only on a connection whose far end is a socket of the
account svrngs runs as, read before the code is spent (`Sessions::ours`,
`crates/svrngs-node/src/uid.rs`), so another account's program that posts
it is refused and the code stays for the browser. A browser in a snap or a
flatpak, which can't read a page in the data dir, opens it as any does.
`svrngs open --print` shows the address on the person's own terminal. `/to`
and the home page's opens of an app hand theirs by a redirect inside the
browser.

The origin's authentication worker proves host, port, method, path/query,
write intent and, for home-page writes, the body's SHA-256. Each proof is
fresh for less than a minute, has a single-use nonce, and names a random
boot challenge. Restart keeps the enrolled key but invalidates old proofs.
Only an existing own-origin client or a user/typed top-level read may use
the worker; a foreign frame or form gets no signature. WebKit shows the
worker no navigation's `Origin` or client, so there a navigation is the
origin's own only when its referrer is; withheld, it is not. A foreign
navigation the worker forwards keeps its true `Origin`, which outweighs the
worker's `Sec-Fetch-Site` at the node. A same-origin redirect's onward request
carries the proof that asked for it, taken once at the address the answer
named, through at most 20 redirects. A proved fetch mints
a one-use, path-bound open for a browser WebSocket. The worker and a small
page shim carry an app's sockets (`home/session*.js`). The worker runs
svrngs's code alone, under a policy of its own (`session.rs` `POLICY`, in
scripts/trust_floor.txt): no `eval`, no wasm, this origin alone. An app's
own service worker runs in a realm of its own: the shim's `register` starts
a dedicated worker at the app's script, which loads through svrngs's worker
like any request and so under the policy the app's pages get, with a short
svrngs prelude first (and, for a cross-origin isolated page, `require-corp`
where the script names no embedder policy, which a dedicated worker needs
and a service worker does not). svrngs's worker hands it, over a port, only
the subresources the page that started it asks (a fetch, a script, a style,
an image, media and the like), and takes its answer as a stream, each
piece passed on as the app's worker sends it and read no faster than its
asker reads (whole, where a browser hands no stream across a port). Every document and
worker, a navigation, a frame or a worker's script, comes from the lend,
under the policy svrngs serves it with and with the session's client in
it, since an answer's headers set a document's or a worker's policy. The
client goes in a whole page alone: a part of a page, a 206, is passed on
as it came, so the bytes it names are the bytes it holds (`wholePage`). With
no page open the lend answers everything, and the realm's stand-ins for
`clients`, `registration` and `skipWaiting` do nothing (`home/session.js`
`realmKept`, `SUBRESOURCES`). svrngs's worker keeps its realms in memory,
which a browser stopping it idle takes: started again, it asks each page,
which hands its realm anew to the worker it already runs (`realmsAsked`),
and only the request that woke it goes to the lend. A phone's lend worker does the same, its
shim in each page, holding the pass under its own policy
(`web/vercel.json`).
An absence says "Open svrngs from your computer", naming the opener.
Neither request proofs nor a program's code reach the lent service. Upgrading
from cookie sessions requires each browser origin to be opened again.

**A lent app writes as whoever asks by naming the act.** Its answer names,
in `x-svrngs-append`, a JSON array of acts, each `{group, op}` or `{group,
corrects, op}` as a carried app's route takes one. The asker's own side
reads it before the page sees the answer, shapes each under the kind the
lend declares (`grant::app_act`), signs it as the person and carries it to
the lender (`POST /carry`), so the app's next read holds it. A computer's
origin (`crates/svrngs-node/src/origin.rs`, `appended`) signs as its own
person, in a group both it and the lender stand in and the lend is lent
to, never another both stand in. A phone's worker
(`web/lend.js`, `appended`) signs with the pass's holder, in the group it
was opened from, under a second pass the group page signs at the open,
whose app is that kind's part of the group (`Label::carried`), so the
fold's `Grant` lets the holder write that part alone. A correction of an
act outside that kind, or a group the two do not share, withholds the
answer and says why; nothing of it is written. A lend's kind that names a
folder in that group (`Runs::brought`) writes nothing there, as it would
void that app's entries: the part is the folder's, and a computer refuses
it (`appended`, `Unwritten::OtherPart`). A phone holds no such check yet:
its write pass is the group page's (`web/page/hand.js` `writesOf`), the
known gap until the phone's own step. A browser request must have
an own-origin client authorized to write; a navigation alone authorizes no
entry. A program must explicitly accept the lend's kind in the request's
`x-svrngs-append: <kind>`; its token alone grants no response-driven signing.
A read capability grants reach, never signing a target's reply. The response
header never reaches the page.

On a computer, `Writes` supplies the current standing, declared audience,
folder ownership and original correction target to the pinned Eudoxia
community profile. Its `app::write` judges both `Through::Answer` and
`Through::Route`. A carried app's recorded reader history is checked
again under the journal lock after the body arrives. Stop leaves that
history in place. A program's explicit append, a version Yes and the host's
visit Stop each have their own `rail::Purpose`. The command checks the
requested part or target against that same locked record. Give makes a
record under its own prefix and consumes the typed `Append` result.

`RingRail::commit_many` takes group journals in namespace order. Each
group's entries stay in request order. Every group must pass before
the first append. A refusal leaves every journal unchanged. A disk fault
can leave a prefix, so the error names saved IDs and the uncertain IDs to
check. The journals are the durable account. After releasing the locks,
the origin carries the saved lines in request order. Only a successful
reply counting that exact ID confirms delivery. A lost reply leaves
local writes in place for replication. Never resend a service request
to infer its result. A crash between appends can leave a partial answer.

**Or a device that runs iroh.** `svrngs share <ticket> --alpn <alpn>`
lends a device, such as a lamp on an ESP32, as a page. The running node
dials it outward by the ticket's key on the device's ALPN, with this
computer's key, and the device serves HTTP there and lets in that key
alone (`crates/svrngs-node/src/device.rs`, `Source::Device`). The lend file
names the device by its ticket and ALPN beside a port; `Offered` carries
neither, so to every other computer and phone it is a page lend like any
other, and its door lets people in by the same standing, limit and holds.
The invariant: a device lend's bytes go only to the endpoint its file
names, over a connection the node dialled, whose QUIC handshake proves
that key. The door reaches it there and never through its port, reads no
program on that port, and records no approval, follow or hold for it
(`door/bound.rs` `bound`, `Lend::program_port`), so no process holding a
port can stand in for a device. The port is the device's pipe: a listener
on 127.0.0.1 the node holds while it runs, each connection one stream to
the device, bytes untouched, for a program of this computer (`svrngs
check`).
The node accepts no stream a device opens, and its key stands in no group.
The key changes only when its lender shares it again. After a restart the
node binds each pipe at its recorded port, or a fresh one written in its
place, and dials on the first request. An older svrngs reads `device` as
an unknown term and refuses that one lend, lending the rest. A device that
refuses the key, or is off, is a closed lend that says which; `share`
prints the key to let in, and says once if the device lets in anyone who
has its ticket.

**A program writes as its person,** at `POST /v1/rail/append`: unprefixed
and outside an app's budget, but in no folder app's part. A record whose
kind's first segment names a folder of the group, or a correction of an
act in one, is refused `closed`, `not_its_part`, and so is a yes to an
app's files (`runs`), which its person says on their home page. One
function decides the part an act writes in, for this way and a lent app's
(`carried::part_of`), so an app's part holds only what its page and its own
lent program wrote.

**Or a folder the group carries.** A lend goes with its lender; a carried
app stays with the group. It is a folder `apps/<kind>/` holding an
`index.html` in one of the group's synced folders, so its files are already
on every member's computer by hash. Each computer that keeps the folder in
step lends the app as its own, to that group alone, named `<kind>-<the
group id's first 16 letters>` so two groups' apps of one name have two
origins (`crates/svrngs-node/src/lend.rs`, `Source::Carried`). It opens on
any of them while that one is on, and on a phone through any of them; both
pages show one copy of each, and list every computer that carries it. svrngs
runs none of its code: the door answers it from the store
(`crates/svrngs-node/src/carried.rs`) — each file by its hash in the version
that runs as the person asking (below, "What runs as you"), fetched from
another of the group's computers when this one never held it — and from
**its route**,
`/svrngs/acts` at its own origin:
- `GET` answers the app's own acts — each whose `kind` begins `<kind>/`,
  the prefix taken off — and each correction of one, voided ones too, in
  the shape `/v1/rail/log` gives, so an app's fold reads them as it reads
  the record. Beside them: `you`; the group's id as `group`; `page`, the
  page its https links print on, as `svrngs link` prints them, null where
  none is kept (Give's install line names it); its `people`
  now; and `spans`, each person's stretches in the group, `{person, joined,
  left, person_key}`, so a house's rules count a past act with whoever stood
  when it was written (`Membership::spans`, the one decider of who stood
  when), and a page tells two of one name apart by their first key.
  Their times are stamps on acts, never a computer's clock, so every copy
  says the same; `joined` is null for whoever started the group, `left`
  while they stand, and one who leaves and comes back does so by a new key,
  with two stretches. `spans` is null when the group's record cannot be
  read here, never empty. The route answers every act each time, from no cursor, since a
  round may place an act before one already read.
- `POST {op}` records one act; `{corrects, op}` corrects one of its own,
  `op` null to void it. svrngs puts the prefix on (`grant::app_act`, one
  copy for the door and the phone) and signs it on the person's own
  device: a computer's own person's by that computer, and a phone's by the
  phone's worker, with the pass's holder under the pass, carried to the
  lend's computer unchanged (`POST /carry`). A computer writes nothing as
  anyone another device holds. A correction of another app's act is
  refused. A line the phone signed and no computer took yet is kept beside
  the pass and goes, the same bytes, with the next write.
  An app writes up to `WRITES_AN_HOUR` entries (200) as one person at once,
  then one every 18 seconds (3600 / 200, the one number), so a loop's long
  run is still 200 an hour and a mistaken stop costs seconds: a refill, as
  GCRA walks it in integers over that person's entries of that app in the
  record, so a restart forgets nothing and no store is added. The fold
  keeps each person's due time per app and steps it as an entry extends
  the fold (`budget.rs`, `Admission::writes_wait`, the number's one home);
  a stamp ahead of this computer's clock counts as now, since nothing
  refuses one, so the record is walked again at the clock: counted
  under the group's write lock for this route, a new phone line at
  `/carry`, or the entire group of entries in a lent answer to a page.
  A verified ID held here spends no second slot. The reply still says
  whether the record counts it now. Replication takes no local slot.
  A program with the token speaks for the person on its computer and
  is exempt from the app limit there. A lender seeing only the signed
  line still paces a new `/carry`. If delivery stops, ordinary replication
  can carry the saved entries. Past the limit the app is refused `limit`,
  429, with `Retry-After` and words naming the limit and the seconds. A
  phone rewinds only a first attempt refused as `limit`, alone in the queue
  and still the chain tip (`web/lend.js`, `carried`). A lost answer leaves
  the same signed bytes pending even if a second computer refuses them.
  An app writing past this
  computer's data lines for the hour is refused `limit` the same way
  (`rail.rs` `failed`). A correction that only voids is
  an entry every member keeps and is counted too, read by what it voids
  (`of_kind`, `Admission::app_of`).

**What it reads beside its own.** A carried app reads its group's lends of
the kinds its `reads.txt` names, a file beside its `index.html`, each kind
apart by spaces or lines. It is read from the files that run as the
person, so a new version reads only what that person accepted; an app with none, as the shelf's, reads nothing; and a
word in it that is not a kind leaves the app off every list, said at warn,
never read as reading less (`carried.rs`, `Folders::reads`). Its page may
connect to its own origin alone, so svrngs carries each read there:
`/svrngs-reads` answers each lend's address as `/svrngs-lend/<label>/` at
the app's own origin, and a request there from the app's own page goes to
that lend as the person, as a lent page's read does ("Lent apps", call 6;
`origin.rs`, `routed`). It reaches only a lend of a kind it declares, lent
to its group by a computer standing in it, else `closed`; and only on the
person's yes, which opening it from the home page says, else `unasked`,
before the yes and after its Stop. The yes names particular lends, the ones
its open showed and left ticked (`Choice`'s `lends`; `left`, those the
person unticked, so their next open draws them unticked), so a lend new
since then is `unasked`, and `/svrngs-reads` lists it apart, under `new`,
with no address, for the app to tell its person to open it from the home
page; the next open from there names it, and needs no extra click, the Open
button posting what its line shows. A yes from before this named kinds,
under `reads`, and parses as naming none: `unasked` until the next open.
This computer's own app needs no yes and reads what its person declared. On
a phone the group's page keeps the same yes: the open, its line naming each
lend it reads (`readLine`, with no ticks), writes the lends it named
beside the group, and the pass names only those, so one lent since then
waits for the next open, a pass signed afresh meanwhile keeping the last
list (`web/page/hand.js`). The app's origin, not a capability, says which
app asks: a capability in an address is something the page could read.

At this origin a lend's answer is `'self'` to the browser, so `routed` does
the job the origin's wall does elsewhere, by what it builds rather than what
it filters (svrn-docs CARRIED_APP_READS). The request is made anew: GET or
HEAD, no body, the page's `Accept` alone, but for a send, below. The answer is made anew (`inert`):
its status, a body under a `Content-Type` that is svrngs's own constant from a
closed set of data types (`DATA`), and `sandbox`, `nosniff` and `no-store`.
Another type is refused `closed`; no header of the lend's arrives. And once a
person has said yes to an app reading lends, it writes nothing to the record
for them, through a Stop or a later version, as what it read may be in its storage: its class, a reader's, is part of
the app's identity, refused by Eudoxia's kernel before any rule
(`carried.rs` `Door::open_app`, `eudoxia-community` `app::writes`). What it can still send is what a read's address holds,
to lenders of the kinds it declared in its group, and the open says so, and
what a send carries, below. On a
phone the lend's worker makes the answer anew by the same rule (`inert`,
`web/lend.js`), `DATA` and `INERT` written there too and held alike by a test
(`origin_tests.rs`); a request is the page's as it was, so a POST goes
as far as the door's `admit` allows.

**A send, where a lend's terms say** (svrn-docs `rings/current/CONTRACTS.md`
§7). A program's terms may hold `sends: <method> <path>` (`share::fits`): POST,
PUT, PATCH or DELETE, and a path of `/`-led segments of `[A-Za-z0-9._~-]`, none
empty, `.` or `..`, to no path its `keeps:` holds back (`lend::SendRow`).
llama-server ships `POST /v1/embeddings`, and `POST /v1/chat/completions`, where
its own chat page sends each question, so an app a member opens can chat
with it; a pass a link's key signs is held to no row (`door::carry_vouched`).
A lend keeps its rows only on its lender's yes: `svrngs share` asks y at a terminal and, with none, keeps none
and says so (`cli.rs`, `sends_said`); the home page's first Lend of a
program whose terms send lends nothing and says where apps would send, and
the press after is the yes (`home.rs`, `drawn`). A lend made before its
terms named a row, or on a no, lacks it (`share::unsent`): its row says
apps can't send to it yet, and Let them send, its lender's yes, adds the
rows in place, its keys and so its links kept (`home.rs`,
`LendChange::Sends`). A carried app sends to a
kind its `sends.txt` names, a file beside `reads.txt` in the same form, each
word read too (`Folders::words`), as its files run as the person, never as
another computer lists it. The open shows a tick apart under each such lend
that keeps a row, "Sends to Sam’s llama-server at /v1/embeddings. Sam can
see what it sends.", never ticked but by the last yes that named it, and
posted only with its read's tick (`Choice`'s `sends`; a yes from before names
none). `surface::reaches` lets a carried app's non-GET through only when that
yes names the lend to send to, else `unasked`, by the community profile's
rule (`eudoxia-community` `lend::reach`); `routed` builds it anew, its method, the
page's `Accept`, a body read whole under `SEND_MAX`, 1 MiB, before anything
is dialed, and `Content-Type: application/json` for a body, any other type
refused `closed`; the answer comes back through `inert`. The lender's door decides
the rest by the profile's `lend::admit` rule: a send is a method and path that a
row of its own lend names byte for byte (`SendRow::is`, never `covers`'s
decoded spelling), no query and no upgrade (`Asked::Send`), from an app its
group carries, never from a pass's holder, and goes as the readers' account
or as no one; anything else from another app is refused before the service
is asked, the refusal naming the row. A lent app and a phone never send.

**How often it reads.** An app reads one lend as one person up to
`READS_A_MINUTE` times (600) at once, then ten a second: a refill, as the
write budget is, so a number set on thin evidence costs seconds when it is
wrong. It is counted at the lender's door (`door/limit.rs`, `Reads`, the
number's one home; `door.rs`, `lend_for`), which every app's read reaches:
a page's on a computer by the pass that computer signs for it, a phone's by
the pass it holds. A person opening the lend, and a program asking as the
person, are not an app's reads. Reads leave no entry, so the
count is the door's own, in memory: a restart forgets it, and each app may
read a whole burst again. Past it the read is refused `limit`, 429, with
`Retry-After` and words naming the lend, the rate, whose computer serves
it, the seconds, and what to change. `inert` keeps svrngs's refusal's kind
and `Retry-After`, on a computer and on a phone, and nothing else of the
lend's headers. A lent app named after a folder the
group lists gets no writing pass (`web/page/hand.js` `writesOf`, §6's bar 8
of the plan: what a computer reads from the record, a phone from the
group's listing, so a lender who hides a folder from it can hide that too).

Each act stays its signer's: its `person` says whose device wrote it, and
its `person_key` whose person, the same from each of their devices. An act
an older svrngs signed for another person (`on_behalf_of`) is nobody's (§6):
the interpreter counts no line said for another (svrngs-core
`authority/evidence.rs`, `delegated`), so admission hands it to no app, and
names it a gap (`admit.rs`, `NotAMember`). A name says whom it meant, never
that they agreed. Money's, Events' and the grapevine's folds still keep `by`
and `via` apart, a path no admitted entry takes. Money and Events keep each person by that first key, `key`, and
say them by name: two people of one name are two balances and two who are
coming, told apart by when each joined, and one person's computer, phone
and older entries are one (`who`, `apps/expenses/expenses.js`,
`apps/events/events.js`); an answer from an older svrngs, which names no
key, is kept by name. A correction counts only from the person whose entry
it changes, by key where both acts carry one, so two people of one name
stay two (`voids`). Every answer carries the containment floor's headers: the page
may load from and connect to its own origin only; no camera, microphone or
location; no DNS prefetch (`scripts/trust_floor.txt`). The floor keeps out
code from anywhere but the app's own files, and reach nobody chose: a CDN,
a tracker, a fetch elsewhere. It does not stop an app the person chose
from sending out what it reads, since a page that navigates carries what
it holds, and a browser has other ways out. What protects what a carried
app reads is that its people chose it: its files are pinned, each version
runs as a person only on their yes, the record says who brought or
changed it, and it reads its own kind and, on each person's yes, the lends
its files declare, the trust a person already
gives the programs on their computer (svrn-docs
`rings/current/WHAT_CAN_ACT_AS_YOU.md` §5). A sandbox earns its cost once
code arrives from outside a person's rings (PLAN §2). A carried app comes to a group from the shelf
(below, "The home page") or as any folder dropped into the group's folder
under `apps/`.

**A phone database write** uses the same transaction as synchronization.
A sync mark says a position was counted. A positive receipt needs the
exact signature and an applied disposition at that position. A retained
refusal stays a refusal (422), even after restart. A counted position
without that evidence, including after pruning, is unconfirmed (503).
The phone retains the bytes. When sending a backlog, the worker settles
a permanent refusal for its own set and continues to the new one.
Ordinary sync still asks for missing twins and advances its marks as before.

**House rules** is the carried app where a house decides its rules
(`apps/canon/`, brought as `House-rules`; `apps/canon/README.md`).
canon-core, built to plain JavaScript, decides every answer on it: what is
a rule, what waits, who has a say. svrngs carries its entries and vouches
for who wrote them, and enforces one thing only: a lend rule the house agreed
as a value (`svrngs.lend-terms/1`, pinned by its rule), which narrows what a
lend lets through that house and never more than its lender offers (svrn-docs
`rings/current/HOUSE_DECISIONS_SET_LENDS.md` §7). Every proposal, answer
and setting the house holds, and what a use through it may do, are
eudoxia's lean engine's (`group::fold`, `layers`, `check`): the door links
it (`door/house.rs`), and the page runs the same build as plain JavaScript
(`apps/canon/vendor/decide/`, pinned), its only calls. Each turns the
record into canon's acts and asks it; neither reads, narrows or orders a
refusal itself. Its reasons and states are closed sets, said in each
surface's own words; the door keeps only its count of people at once
(`door/limit.rs`), fed by the limit decided, and each group's owner keeps
its record between requests, each entry converted once by its op id: where
only other apps' lines moved at its end, eudoxia reads on from its last fold
(`group::advance`, the answer a fold anew gives), else folds it whole; a
request reads who stands where once (`door::Here`). Both reproduce eudoxia's
vectors from the one pinned copy (`door/house_vectors_tests.rs`,
`apps/canon/lends.test.mjs`). The house's people
are the house: from `spans`, every computer builds canon's own grants of a
say in memory — a `house:<group>` grant at each `joined`, a withdrawal at
each `left` — and records none of them. canon's actor for a person is
`human:<first key>`, never their name, which a leaver frees for a newcomer.
An entry signed for someone else never reaches House rules, which admission
counts as nobody's (above, and §6); the page and the door read one only
as older records did, for the one person of that name who had joined by
its time, a path no admitted entry takes. Ids are canon's, made at each
read and never stored. An entry the page writes now says so (`refs: 2`),
and the ids it names are canon's ids now. An older entry may name another by
the id a page before keys made (its writer's name as actor): each such
reference names the one entry it can, by either id; one that could name two
is folded as its act under every reading. Where every reading
answers a question alike it is answered; where they differ that question is
unknown, and only it: a lend whose answer differs waits, the rest open, and
an answer that could be the house agreeing to set limits may hold every lend.
Nothing is picked by when it arrived, and no reading is dropped.
A correction never erases an entry. It says no why, so page and door
read it as its writer taking the entry back then: the voided entry stays,
and canon gets the corrector's undoing (a `revert` at the correction's
time) and judges it by its own rule. canon removes a proposal undone
before it was agreed, keeps an agreed rule, and today still counts a yes
its writer took back or changed even before the rule was agreed; that
an entry never validly happened can't be said yet. A gap between verified
entries (`SequenceHole`, `WrongPrevious`, or a writer's newest act held
here now gone) is evidence an act is missing; a tail not seen yet is no
signal at all. The door holds a gap as its caution says (`Caution`, a
closed set; no house can choose yet). Light, the default, so a group that
never wrote House rules isn't closed by one slow phone, holds a house
with a sign of House rules: a rule of its own in the record,
or a gap in the record of anyone ever seen here writing House rules,
which any agreement to set limits needs, so a lost one still counts.
Strict holds any. Light's limit is
stated, not relabelled: on a first copy whose House rules all sit in a
tail not seen yet, it can let in a use the house's whole rule withholds;
the promise covers agreements verified here only. What was verified
here (each writer's newest entry, and who writes House rules) is kept in
`<data>/house/<group>.json` once anyone was seen writing House rules, and
before anything read from it is told; a group with no such writer keeps
nothing, as what it learned decides nothing. Beside the file, a mark
(`<group>.kept`) commits to it independently: the group, a version and a
digest of what was learned, with its own copy. Each keep writes the mark
first, then the file, each synced and its folder synced
(`declared.rs` `write_whole`). Neither file is a first use; a file
missing, unreadable, unmarked, or not what its mark commits to is
continuity lost, read unread whatever the record holds, cold or warm, and
never replaced by what a first use learns. It ends only where the record
holds every newest entry the mark and the file each name: then a
checkpoint covering both and the record is kept, mark first, never older
evidence over newer, and the next read goes on from it; otherwise nothing
is written, and nobody's word for a shorter record clears it. The claim
reaches only as far as that folder lasts: rolling back every local anchor
together, the file and its mark, is undetectable here and reads as a
first use. A newest entry proves a chain moved on only where it never
branched, so each fork seen is kept too, every line of it whole
(eudoxia's `Learned::forks`): a later copy holding one branch alone, and
no fork, is read with the other put back and the fork told again, as
undecided as it was, and an answer that decides it either way still does.
A fork, one writer's lines at one place in their chain (`SequenceFork`),
is told whole only when there are exactly two House rules acts there and
nothing after: each is a reading. Otherwise, with no ancestry to place
branches, each act of that writer from the fork on may be absent, so
whatever any of them could decide waits and the rest stays open; an
undoing of one of those acts is already its absent reading. A fresh
answer by the writer is one more such act and settles nothing alone;
others' answers can make the outcome the same either way. No house
procedure for settling a fork exists yet. The page sees no chain, so
holes and forks are the door's alone, and it says its limits are a
preview of what reached this computer, and of each agreed one, "The
lender hasn’t confirmed this change", until the lender's own report exists.
Only canon's own reference fields, and a lend value's `about`, are read so. The first person to open it answers
"How does your house decide its rules?", and that answer is itself a rule
the house can change.

A lend may name what its app lets a house govern (`governed` in its head,
svrn-docs `rings/current/APP_CONTRACT.md` v1): each `POST /ops/v1/<verb>`
with at most one whole-number amount, the range's top the lender's offer
to houses. The door reads such a request exactly or refuses it, judges it
by eudoxia's `check` through one house (the one named, `x-svrngs-house`, else
the one where the person holds, by its settings now, a job that makes the change,
else they are asked to choose) before the app sees it, never retried through
another, and attests what it ruled and sent (`door/governed.rs`). Handoff is
the final check: the lend read again, the asker still let in, the house asked
again, after every wait and just before the write. A withdrawal the door has installed before its final
check at handoff stops the change; one installed after it does not, and a
lost answer after handoff is said unknown, never retried. The lender's own
use is judged by no house and capped by no offer: the app keeps its own
range. Others' are judged against each office the house keeps the
operation for (eudoxia `Terms::office`), the house's ceiling and the
lender's (`Offer::operations`, from the range's top); over the lower,
nothing is sent and decide's most permitted, on the declared step, is
offered. By default (eudoxia `TakesUp::WithEachChange`) a role is taken up
for one command: the authenticated request selects it by name
(`x-svrngs-role: curator`, taken off before the app) and decide stands it on
the appointment, and where it takes effect on acceptance her acceptance
(`svrngs.accepts/1`), she holds it by when asked. The name is a selection,
never authority: decide checks the person, the house, the appointment and
the acceptance; it says nothing of a human click. A house may choose
"holding is enough" (`takes_up: holding`), where one holding exactly one
appointment needs to name nothing. At handoff the door asks again under
exactly the appointment and acceptance the admission stood on
(`Given::Standing`), never by the role's name alone, and sends nothing unless
the answer stands on the same: a command let in under one appointment never
goes out under a later one, while a new request is judged afresh. A role a
session took up (`Using`, gone when svrngs stops) is kept only as the seam
for a later once-a-session opt-in; the default needs none. A permission
standing on a role the door didn't send, by name or exactly, is never let
in.

**Give** is the app a group keeps: an app whose state is one directory runs
on one member's computer at a time, in rootless Podman from the app's own
published image, and copies of its state reach every member through the
group's folder (`apps/give/README.md`; svrn-docs `rings/current/GIVE.md`).
svrngs keeps it: a computer whose person switches on **Lend from this
computer** on their home page keeps its groups' apps by the node's
custody (`crates/svrngs-node/src/custody`), each card only once that
person said yes to it, the yes pinned to its bytes, and lends each to the
one group that keeps it, a page or a port. Give's page is an app carried
in the group's folder, as any app is. Who keeps what is Give's fact, not
the group's: one fold (`apps/give/fold/`), which custody links and the
page runs built to JavaScript, as House rules runs canon-core, and one
plan over it of what a computer that keeps does. An app is a card, its own `compose.yaml` with an
`x-svrngs` block of five fields: `title`, `about`, `door`, `state` and
`asks`. A web app kept now has **Open <its title>** on its card, which opens
it as the person asking on the computer the current keeping names, by
group, keeper's key and card kind, never a name, port or remembered
address; until svrngs there lends it the card says **Starting on Jo's
computer…** (or **Moving…**), or **Jo's computer did not answer**, with
**Try again**, and a port's card keeps its own instructions
(docs/APP_ACCESS_AND_STOP.md A4). The person whose computer keeps an app
may **Stop running and keep a copy**: a stop its computer keeps to across
restarts, which nothing moves, takes or starts past. It is done only when
that computer, and no other, says the app is unlent, stopped, and its last
copy, with its card's bytes, kept apart under `stopped/` where no pruning
reaches, by path and sum; until then every page says it waits, goes on,
or which step failed, and once stopped it has no Open. Anyone whose Give
carries a stop may **Start again on this computer** from exactly that
copy, never fresh. Running, stop pending and stopped are the fold's, not
svrngs's, and a stop is asked only of a computer whose latest `ready`
says its Give stops apps (Give 0.2.0; docs/APP_ACCESS_AND_STOP.md B).
Every move and every takeover is a person's yes, and a keeper that
comes back after another took over keeps its later state as a copy anyone
may start instead, never merged. A computer starts an app from a copy only from
bytes it holds itself: the copy is taken out of the group's folder, which
any member can change, into custody's own `copy/<app>`, its sum and card
checked there, and those bytes restored; a copy an act names by anything
but a path inside the group's folder is refused. The fold lists such a copy only from
the computer that kept it, and stands a takeover only from a copy it
lists, once every computer that can keep in the group
has said in its `ready` that its Give reads by that rule, so every keeper
reads the record alike, and from then on, whatever a later `ready` says.
Any member whose computer has rootless Podman
and lends from it may keep (the operator, 2026-10-26).

Keeper checks the program's current owner on every Give edit. A fresh
start reserves the name as stopped before resetting old volumes. A
personal edit or cleanup applies only to the program it read. A failed
reset can leave a stopped reservation. A failure to save the keeping
marker after Keeper accepts a start is reported separately. These are
local ownership checks. Isolated computers can still disagree.

**What runs as you is what your group brought, and each new version is your
own yes.** Bringing an app pins it: the folder acts that place its files
name their hashes, and each path under `apps/<kind>/` as the record first
placed it is the app as it was brought (`svrngs_core::Runs`, folded in
`crates/svrngs-core/src/synced.rs` alike on every copy). A member's change
to its files is a new version, by its files' hashes, and runs as nobody
until they say yes. Both pages ask without interrupting, under "What can act
for you": one line, "1 app changed. See what’s new", opening to "Money: kim
changed its files on 16 Oct." and "Open the new version". The yes (`POST
/runs`) records a `RailAct::Runs` naming the app's files, signed by the
person's own device: the home page's by this computer, and a phone's by
the phone's own key, the computer it reaches naming the act and carrying
the signed line back unchanged (`POST /carry`). A yes counts only from its
person's own device and only naming bytes a folder act placed at those
paths, so no other member's computer, and no file a member supplied
outside the folder, decides what runs as anyone. An app brought before the
pin is pinned at its first files, nothing migrated.
Until a person says yes, the version they last said yes to, else the one
brought, keeps running as them on their computers and phones alike, and
every computer keeps and serves each version someone runs (`Runs::of`, the
one decider). Whether a new version also waits for the house's agreement is
a house rule canon may configure; svrngs keeps the pin and each person's
yes. Not yet pinned: an inline `<script>`, bytes from the route, and reading
another app's acts.

**An unfamiliar app's first open names its boundary.** Beside Open, the computer
and phone use one wording (`home/question.js::agreed`): this app's own shared
entries, acting as the person, in the named group. The button itself stays Open;
there is no second permission ceremony. A creator tries the folder in a group of
their own, then copies only the finished app to their community's folder. Test
entries stay in the test group. Removing the published app folder withdraws its
routes after the removal is carried; shared history remains. The executable
creator-to-friend scene and the separate human-session bar are
svrn-docs `rings/demo/creator-to-friend.md`. App-publisher attribution must come from native
sources, never from whichever computer happens to serve the copy.

**What an app gets — the whole surface, for our apps and a stranger's
alike:**
- *Who asks*, in headers the door sets (`crates/svrngs-node/src/door.rs`,
  `Identity`):
  - `x-svrngs-key`: the person, by their first key in the group, the same
    from every device of theirs — an id, not a key to seal to;
  - `x-svrngs-person`: the name to show, their name in the register, never
    unique;
  - `x-svrngs-user`: the name of their account in an app that makes
    accounts — their name kept to ASCII letters, digits, `-` and `.`, and
    the first 16 hex of their person key (`user_name`), so a second `ana`
    is never Ana's account, and Ana's devices are one account;
  - `x-svrngs-device`: the device asking, by the key it stands in the group
    by, so an app that holds something to a device tells a person's devices
    apart under one account;
  - a guest (below, "A visit is folded beside membership") is told as their
    host's: `x-svrngs-person` `Sam (Kim's guest)`, `x-svrngs-key` and
    `x-svrngs-device` their visit's key, and `x-svrngs-user` `.guest` after
    `user_name`'s, which no member's account ends in; never as their host;
  - `x-svrngs-app`: when one app's page asks another lend, the app asking,
    read only from a pass, or on a computer from what the browser says of the
    page ("Lent apps", call 6); none for a key asking with no pass;
  - where it is lent, `x-svrngs-label`, the lend's label, and
    `x-svrngs-pages`, the group page of each group the lender's computer
    holds that the asker stands in and the lend is lent to, never another,
    `<group>=<page>` apart by a space (the
    page `none` when the group keeps none, `unread` when it cannot be read).
    From them an app writes a link into itself, `<page>#open=<label>&at=<path>`,
    which the group's page opens on a phone and a computer's home page opens
    pasted. That it opens for the group's people alone is the app's check of
    who asks, as on any request;
  - a request let in by a key the lender trusts names nobody:
    `x-svrngs-vouched`, the key that vouched; `x-svrngs-ask`, a mark of the
    ask, when the client sent an `Idempotency-Key`; and `x-svrngs-label`,
    and none of the headers above. It may be any request a member's may,
    and carries no credential. Never read a request with no `x-svrngs-key` as
    the owner's.
- *The people in the group*, one row per key, each key one an app may seal
  to, with its person's first key.
- *The record*, over a loopback API on the member's own node: append, read,
  live. Each live payload is drained with who sent it, the key that dialled
  in and its person's first key, so an app acts on who spoke without signing
  every payload. A live payload is offered to each member online now and
  kept nowhere.
- *A signature for an app*, checkable anywhere: `POST /v1/sign?app=<app>` on
  the same API has the computer's own key sign the body's bytes, and answers
  `{key, sig}` in hex. What is signed is `"svrngs-app:" || app || ":" ||
  bytes`, the app's name 1 to 64 of `a`-`z`, `0`-`9` and `-`
  (`crates/svrngs-core/src/app.rs`). That domain begins no other the core
  signs or hashes under (`sig.rs`), so an app's signature is never an
  act's, a link's, a pass's or another app's. Nothing says the key is a
  person's: to someone outside the group it is the computer's. A stranger
  checks one with the key, the app's name and the bytes alone
  (`apps/on-air/page/air.mjs`, with `@noble/curves`):

  ```js
  const signed = concatBytes(utf8ToBytes(`svrngs-app:${app}:`), bytes);
  const ok = ed25519.verify(hexToBytes(sig), signed, hexToBytes(key));
  ```

  A page in a browser is refused it, as it is the record.
- *Bytes by hash, with a lifetime*: `PUT /v1/blob?group=<id>&keep=<seconds>`
  puts the body in this computer's store and answers `{hash}`, its BLAKE3;
  `GET /v1/blob/<hash>?group=<id>` answers the bytes from that store, else
  fetched and verified from a computer of the group that holds them, named
  in `x-svrngs-holder` (`folder.rs`, `blob.rs`, the store and provider a
  group's folder uses). Each hash lapses `keep` seconds after its put on
  every computer that holds it: a computer asked for one asks the others
  what each holds and for how long, holds it no longer than they do, and
  serves it to the group meanwhile, so each member that asked carries it for
  the rest. A refused get says which in `refused`: `lapsed` (under
  `gone`, 410) if any computer asked says so, `never_held` (`unlent`, 404)
  only if every one does, else `unanswered` (`away`, 502) — never empty
  bytes. These bytes are neither the record nor a
  folder (§6). Carrying spends the carrier's upload, uncapped. A fetcher
  grants a holder 512 KiB at a time on each stream, so one fetcher leaves
  the holder's uplink about 100 ms of queue where 40 Mbit/s is the limit
  (`iroh.rs`, `BLOBS_RECEIVE_WINDOW`; svrn-docs `rings/demo/runs/swarm/2026-11-08/README.md`).
  A computer keeps its own uplink's queue within 60 ms, measured as delay
  (each connection's RTT over the least it has shown): it paces every
  write at a rate it learns from that delay, starting at 1 Mbit/s, and
  admits a get only while the queue is within the bound or it serves none,
  turning the rest away so the asker tries another holder (`pace.rs`;
  svrn-docs `rings/demo/runs/broadcast/2026-12-09/swarm/README.md`, v4).
- *The services the group's members lend*, each by name and an opaque kind
  the app interprets (`jellyfin`), and how many people use each now.
- *The share of the lender's upload* each request through the door may use
  right now ("Many people, one library").
- *Which contract answered*: every request svrngs carries to a lent
  service, each answer of svrngs's own at a lend's origin (a refusal, or a
  call `contract/svrngs.yaml` names) and each answer of a loopback route
  that file names carries `x-svrngs-contract`, its version. svrngs's own
  routes carry none, and a service's own copy is dropped. `/v1/contract`
  serves the file, and `/v1/proof` names the version, `contract`.
- *What is going*: a piece that file marks `deprecated` goes only with a
  new major, on the operator's named yes, never on a timer. Each answer to
  a route so marked carries `Deprecation`, the day it was marked, and a
  `Link` to its migration in the guide; `Sunset` only once that major is
  named. Each use is counted by who used it in the data directory's
  `going.json`, and sent nowhere (`going.rs`); the home page lists each
  under Security, with how to move off it, and `svrngs check` warns where
  a service's description names a piece going.
- *svrngs's word told from the lend's*: every answer svrngs makes in a
  lend's place — the door's refusals, the lend's worker's and the
  computer's — carries `x-svrngs-refused`, naming which, and a lend's own
  answer never does (`door::refuse`). The words, each with its one status
  (`contract/svrngs.yaml`, `Kind`):
  - `away`, 502: the lender's computer, or the lend's service on it, did
    not answer.
  - `pass`, 403: the pass does not open the lend now; its signer is no listed
    key, so a borrow link's library stopped it.
  - `unvouched`, 403: a key the lend lists signed the pass, and the pass itself
    was refused (its time, its app, a removal); the key is still listed, so
    a borrow link is not marked stopped on it.
  - `closed`, 403: not open to this asker, or not from where it asks.
  - `unlent`, 404: nothing is lent here by that name.
  - `path`, 400: a request svrngs cannot read, or a path no lend can be
    asked.
  - `full`, 503: as many people as the lend's limit are using it.
  - `fault`, 500: the computer that lends it cannot read its own state.
  - `unasked`, 403: the lend asks first, and its person has not said yes to the
    app asking.
  - `stopped`, 403: the lend asks first, and its person stopped the app asking.
  - `removed`, 403: the asker was removed from the group.
  - `ended`, 403: the asker's visit has ended: at its time, by its host's Stop,
    or as its host left.
  - `limit`, 429: an app hit its write budget or its read rate on a lend.
  - `share`, 429: the lender's computer has spent its share of our relay, so a
    large answer over it waits.
  - `using`, 503: its lender is using it whole for now.
  - `kept`, 403: a path the lend keeps back, or a file of its code its
    lender does not show.
  - `gone`, 410: what was asked is gone for good: a group an older svrngs
    made, or a file past its time.
  - `unproven`, 401: a program asked the loopback API without the code made
    for its connection (the gate's `no_bearer` and `no_code`).
  - `room`, 507: an app's database here is as large as an app's may be. Not
    503, which Magnets reads as no computer answering (its `index.js` `why`).

  A refusal with a finer word says it in `refused`, beside its word: the
  record's (`RecordWord`), the gate's (`GateWord`), `/v1/blob`'s
  (`BlobWord`) and the database's (`SqlWord`) are in the document, each
  under the word whose status it answers at.

  svrngs's own routes, the home page's and the lender's own, answer their
  400s and 409s as `{"error"}` in their own status, with no word: they are
  no app's, and the home page reads only `error`.

  Any of svrngs's refusals to a browser's tab, which asks
  `Accept: text/html`, is drawn as a page of its words; a program is given
  the JSON. A lend whose
  computer did not answer, `away`, is drawn as its person's window on the
  door, dark (`home/away.html`, which a phone's lend worker shows too,
  naming the lend): that their computer did not answer and so may be off,
  never that it sleeps, nor since when. Only a computer that was reached
  for and stayed silent is said so: a phone says no relay answering, a link
  naming no way in and a browser's refusal each in its own words, in one
  place (`question.js` `unreached`), and shows a lend's worker's plain words
  for them, no dark window. On a
  computer a page that reads a lend may read svrngs's answers at that lend's
  origin, which allow its origin alone, never `*`, and the lend's own answer
  only as far as that answer allows; any other page is allowed nothing
  (`origin.rs`, `readable`).
- *Only the apps its person said yes to*, for a lend that asks (`svrngs
  share --ask "<what an app receives>"`, the lender's words, carried in
  `asks` on every list and never read by svrngs). The lend's door keeps each
  person's yes and stop per app, beside the lend's declaration and never in
  the record, reads the one that applies and states it to the community
  profile's rule (`door/choices.rs`, `eudoxia-community` `lend::choose`). A lend asking nobody
  is carried as before, and its own pages are carried whatever was said; an
  app with no yes, or no app named, is refused `unasked`, and one stopped
  `stopped`. Only the person says
  yes (`POST /choices/<lend>` on the members' protocol); anything holding
  the access may say stop. A stop refuses every request after it; one
  already carried runs to its end. Each choice is keyed by the person the
  door resolves (`door::PersonKey`), so a yes on one device holds on every
  one; `svrngs unshare` takes the choices with the lend.
- *Reach for the devices in a room* ("The room").
- *Each person signed in as themselves with nothing typed*, for a lend
  signed in with svrngs ("The room", call 6).

An app that needs anything else is a decision, not a convenience.

**What an app asks of its own computer.** The node writes the loopback API's
address to `<data dir>/api` at each start (`crates/svrngs-node/src/api.rs`,
`API_FILE`), so an app it did not start finds it. `GET /v1/groups` answers
each group this computer holds: its id, the `namespace` every route names,
its name, and this computer's person in it, `null` when its seed or its
standing cannot be shown. `GET /v1/lends?namespace=<id>` answers what that
group's people lend now, this computer's own among them: each with its
lender's person and key, its name, kind, limit, how many use it, the upload
its lender declares (`upload_bps`, `null` when none), whether its program
took a connection on its lender's computer as it was listed (`answering`,
absent for a carried app, a UDP port, or an svrngs from before; the pages
say "Not running now."), since when its own page has said it can't serve
(`unready`, the time a person's own `GET /` first got the 503 Service
Unavailable it got last; the door watches what it carries and asks a lend
nothing itself, so nothing is said until someone opens it; dropped once
`GET /` answers otherwise, the lend is approved anew, as a restarted
program is, or svrngs restarts; absent while not running or held; the pages say "Wasn’t ready
when opened at 9:00 PM: open it to see why.", what was seen, never a
claim about now, so a program short a key or a model says so in HTTP's
own word and learns nothing of svrngs: `door::Using::unready`), why its lender's door
holds it and when that
door first judged it so, which it does only as the lend is listed or
asked (`closed`, `{"held": "unapproved", "first_judged": <unix>}`, absent
while it opens;
a field of its own, as an svrngs before V1.14.0 fails a whole list on a
`held` it doesn't know), the release its lender's computer runs
(`release`; never `version`, the protocol a page dials by, beside it), the
links its service gave on `/` when its lender said yes, and when (`links`,
`{"as_of": <unix>, "by": "service", "service-desc": "/openapi.json"}`, `by`
`svrngs` for the advice the table ships; absent where none was read, or
from an older svrngs; `described::keep`, each path read again by the
asker, `described::lenient`), and its `origin`,
where this computer's browser opens it — and the people whose computer did
not answer, named, their lends absent rather than stale
(`crates/svrngs-node/src/surface.rs`). `GET
/v1/lends/each?namespaces=<id>,<id>` answers each of those groups by its id
as `/v1/lends` answers it, or with that route's refusal, each computer
asked once however many of the groups it stands in: the home page asks it
once a round for every group it draws, and starts no round on coming back
to the page while one is read. Both are asked each time, nothing
kept. Each lender is asked for at most 3 s (`node::ANSWER_WITHIN`), and one
that has not answered by then is named as not answering, never dropped: the
same bound, in one function, on `/v1/lends`, a lent page's reads and a
phone's list. This computer's own lends are listed while the others are
asked, every port's dial at once and each given 300 ms
(`door::ANSWER_WAIT`), so the answer waits at most 3 s however many it
lends.

Bare `svrngs` at a terminal is someone opening svrngs: it does what
`svrngs open` does. With no terminal, as launchd, systemd and `restart` run
it, it starts the node when its data directory is free; if another svrngs
holds it, the command succeeds with the home address read from the kept API
port and says to run `svrngs open`, without launching a browser. A missing
or unreadable address is refused rather than guessed. `svrngs open` starts
svrngs where none runs, as `restart` does, and waits for it; so the one
line a person reads opening svrngs is their page's. The first time, a
svrngs that a package or the pasted line installed, with nothing keeping
it at login, keeps itself: it writes its LaunchAgent on macOS or its
`systemd --user` unit on Linux, naming the program as the person's PATH
has it, and the opener that runs `svrngs open`, loads the entry, and says
so (`login.rs`). An entry over this data directory that is not loaded, it
loads; one over another data directory it never writes over; and a build
someone runs by hand, with no package's marker and no record of the line,
keeps nothing. An entry runs the program it names, whichever, a
developer's own build too, while that is there; one in the older form
(the program first, kept alive on any exit), it lets go, writes again in
today's form for the same program, and loads. One whose program is gone
is never asked to start: launchd holds such an agent and never starts it,
and a `kickstart` of it never returns (macOS 27.2). The installed svrngs,
a package's or the one the person's PATH names `svrngs`, lets it go,
writes it for itself, loads it, and says so in one line; a build run by
its own path starts by hand and says which `svrngs open` puts it right.
An entry let go that cannot be written again refuses the command with the
file to delete, so the next `svrngs open` writes it new. The LaunchAgent runs the program only while it is
there and is started again only after an exit that is not 0, as the
systemd unit is; with the program gone, as after a package manager
removed it, launchd stops trying, and the opener offers to remove itself
and the entry, which only the person's yes does. The address
alone grants no session; `open` remains the authenticated way into the page.
A browser with none is refused with what that is and how to let it in:
`svrngs open --print` shows an open and launches nothing, for a browser that
is not the default one. An open is single-use and each browser keeps its own.
`svrngs restart` asks launchd or systemd to stop and start it, where either
keeps svrngs at login over this data directory, so it works on any running
build and closes as a logout does. Each ask of launchd or systemd says
every five seconds what svrngs waits on, and one not returned after two
minutes, past systemd's own 90 s to stop a service, is stopped and the
command refused with how to see why and let the entry go (`cli.rs`
`ask`). Where neither keeps it, it asks the svrngs
running there, if one, to stop: `POST /v1/stop`, as the person, behind the
token like every route of the record, so svrngs stops itself and only the
one whose lock and token are this data directory's, as on Ctrl-C, its node
closed and its lock let go; svrngs signals no program. Once the lock is
free it starts this program over the data directory apart from its
terminal, its words in `svrngs.log` as the login service's are. Either way
it says, once svrngs answers as this build, that it runs. A svrngs just
started is waited for by what it is doing, never by a clock alone
(`cli.rs` `up`): while it is alive and has not answered, the command says
every five seconds that svrngs is starting, with its log's last line; once
it has stopped, which a program started by hand says by exiting and a
login entry by what launchd or systemd says of it (`login.rs` `stopped`),
the command ends at once with that and the log's last lines. Only a svrngs
still alive and silent after five minutes ends the wait by the clock, and
the command says so. The pasted line waits by this alone. A svrngs too old
to take the ask, with no token or no such route, still holds the lock; the
command says the one step that stops it.

A command asks only a svrngs of its own build, but to stop it:
`POST /v1/proof` names the build that proves (api.rs `build`, which
`svrngs version` prints too), and any other is another build, as is one
too old to name it, or one whose data directory holds no token. Another build holding
the data directory, as an update leaves one running, the command restarts
onto itself, once, before it asks, as `svrngs restart` does (§3); a newer
one it asks nothing, and says to update this one. `svrngs update`, having
put a new svrngs in place, runs the new one's `restart`, which says in one
line that it runs.

**The home page**, `http://svrngs.localhost:<port>/`, at the same address each
time svrngs starts (§7): the person's own page on their computer, written for
someone a bit afraid technically, in §1's words
(`crates/svrngs-node/src/home.rs`). It says at its top whose it is and who
sees it, and no more: what a link lasts is said where one is made. With no
group yet it shows joining from a link first, then making a group, and
nothing else: what can act for you, a link from a group, lending and the
terminal's line wait for a group (the fifth xenia set: June read 80-119
words of her 40 there, and pasted Kim's link into the other box,
svrn-docs `rings/demo/xenia/findings/wordy-home.md`). A group's name and a person's name
in it are for good, as nothing renames them, so each form's label says
so, inside the label, read with its field (`home/page/make-form.js`,
`join-form.js`). Each group is shown as soon as its people are read, and what they lend
is added once each computer has answered or not, so a computer asleep holds
back only that list. After a write of its own, and when it comes back on
screen, a tab shown again or the browser's window in front again (the
Terminal a group's line was pasted in says no `visibilitychange` when it
only covered it), and every `AGAIN_EVERY` while it stays in view, so a door lit
"answered just now" still is (`ui/view.js` `whileShown`; a hidden tab reads
nothing), it reads your groups again and draws what changed where it is,
saying it reads them meanwhile; nothing reloads it (`home.js` `again`,
`visible`; §5, "The pages draw one way"). Each group is headed by its name, who made it and since
when this computer has held it, so two of one name are told apart, in a colour
derived from its id, nothing to choose. Under it, what is in the group
first, then who is in it (the operator, 2026-10-26: Money found first):
- **the door**: each person once, a cell in a grid, in the order they
  joined, like the doorbells of a large building, lit when someone is home:
  lit, "on now", while their computer answers; drawn off, "did not
  answer", when it did not; "in from a phone" when their only keys are a
  browser's. Yellow means "do this" everywhere else on the pages, a form's
  own button; the doorbell is the one other place it stays (`look.css`).
  Presence is only "on now", never when last seen. Two of one name are told
  apart by which joined first, "Ana (1st)" and "Ana (2nd)", true however
  close they joined, and a person's popover says the day (`ui/door.js`
  `people`). On the home page a cell is one line, the name with those
  words beside it, so 28 people are four rows (`look.css`
  `body:not(.screen) #home ul.door`), and the person looking is "you"
  there (`question.js` `called`); the screen and the phone's page keep the
  taller cell.
- **the index**: what is in the group, on any port, as grids of cells, the
  door's own look. What a group shares has no bound, so no word outside a
  cell grows with it: each grid is under the one sentence true of everything
  in it, which names only the group, in one short line read at a glance (a
  newcomer reads 20 to 40 words a step): where its things are, so when they
  open, since both kinds sit under one heading, then what opening one lets
  it do, as you in that group — the group's own apps ("On every computer
  in the group. Each opens as you in Garden, reading and writing only its
  own entries."), what people's computers lend that opens in a tab ("On
  its lender’s computer, while it’s on. Each opens as you in Garden, and
  may write its own part of the record."), and ports ("Play opens one on
  this computer, for a program here to connect to."), each said of one
  thing and of many alike. A grid with nothing in it is not drawn. Beside one open the consent is said
  whole (`question.js` `may`). A cell is a
  thing's name as its way in, a link that opens it in a tab, so it reads as
  the app's way in and never its files; a port by its name with its Play;
  its kind in its lender's word when it differs, never one of svrngs's own
  (`scripts/vocab_check.py` reads the pages' scripts too). The name says
  whose ("Kim’s navidrome", and yours "your navidrome", by key), and cells
  sort by person, so one person's things sit together. A cell has one way
  in, its name, drawn heaviest. A cell says more only where it differs: a
  group's own app is named and described in its own words, the `<title>` and
  `<meta name="description">` its page declares, as any web page does, read
  from the version that runs as the person looking, as plain text, at most
  32 and 90 characters, and nothing where it says none or says more
  (`carried.rs` `own`, `said`), but that a page with no line, as the shelf
  placed its apps before each said its own, is described in the line the
  shelf's app of that name says now (`shelved`), so a group made earlier
  keeps its lines; its line is in quotes, so it reads as the
  app's and never svrngs's, before svrngs's own sentence of what opening it
  allows. Its cell then says who brought it and when, "Brought by Ana on
  3 Oct.", from who first placed its files in the record (svrngs-core
  `Runs::brought_by`), by first key, so "you" to the one who did: a group's
  own apps are few however much its people lend, and a friend's name is how
  one is found without a notification. A lent thing's name says whose
  already, so when it was first lent is in its Address, which keeps the
  forty cells of a large house their length. The app that also opens your friends' things its
  sentence on a row of its own, with "Open" on its button, since that press
  is the yes (`home/page/index.js`, `lend-name.js`; the law that draws 8
  things and 40 and holds the words outside the cells equal is
  `web/tests/pages/home.test.mjs`'s). That a thing is on and opens in a tab
  is the usual and is not said; a cell says a port
  is this computer's own, and "Full now." What is for other devices and programs is about one
  thing and no part of deciding to open it, so it is behind **Address** in
  that thing's cell, a button that opens the browser's own popover
  (`popover`, `popovertarget`; no script of ours opens or closes it). It
  says first the thing's name, so a wrong press shows at once, and when it
  was first lent, where its lender's declaration says (lend.rs
  `Terms::since`, written with a new lend and kept through each change, so
  one from before says none, never today), then a line
  for each place a person wants it, named by where they are, and only the
  ones that differ for that kind of thing: "For this browser", its address
  to bookmark; "For a program on this computer", its Play, only for
  another computer's lend no folder carries and whose cell has no Play, since its address lets no
  other program in while Play is off ("Play at an address", above) and
  Play copies the address as it is turned on; "For a TV or phone on this
  WiFi", opened to this WiFi, or closed (the operator, 2026-10-26), under
  the sentence saying it opens as you there (`home/page/wifi.js`
  `Address`). Only detail about one thing goes in a
  popover; a consent sentence, or a state that needs the person, never does.
  The button is always there to be seen: nothing a person can press waits
  for a hover or a focus to be painted. The door's second use of a popover:
  on the home page a person's name is a button, named with how they stand
  ("Kim, on now"), and pressing it says what the page already holds of that
  one person and no more — how they stand and when they joined; what they
  share here, each a jump to that thing's own way in under its caption,
  never a second way in, so what opening it agrees to stays beside it; or
  that what they lend is not listed; of yourself, that it is you. Removing
  them is there too, two presses since no press undoes it: a fold, closed,
  that says what it does, and in it the button, which asks the node what
  `svrngs remove` asks (`POST /v1/removals`), naming the person and when
  they joined, so never one of two namesakes by guess. From whoever keeps
  the group's order of removals it removes; from anyone else it asks the
  keeper, and the words say which. Every answer the route gives is said in
  the popover, in a line a screen reader is told of; removed, it is said by the
  door in the command's words ("Sam is no longer in House. …"), the person's
  cell goes with the groups' next read, the line of it is under the door,
  and nothing on the page is left to a terminal (`home/page/people.js`
  `Person`, `leaving.js`; `ui/door.js` draws the
  name alone unless a page gives it `about`, so the phone's page and the
  screen are as they were). The group on a screen is under
  **Manage this group**.

  The index is built for someone who cannot see where a thing sits, too.
  Each grid is a list named by its caption, and each way in, a link, a
  yes's button or a Play, is described by that caption and by what its own
  cell says (`aria-describedby`): reached from a screen reader's list of
  links, "Kim’s navidrome" still says what opening it lets it do, which is
  the consent wording said without sight. Each button is named with what it
  acts on ("Address of Kim’s navidrome", "Play Sam’s minecraft"), and each
  lend's form on its page is a group named by its lend, so no
  list of buttons reads one word forty times. A popover is named, takes the
  focus as it opens, ends with a **Close** of the browser's own
  (`popovertargetaction="hide"`), and the browser gives the focus back to
  its button as it closes. Cells are read and tabbed in the order they are drawn. A
  group's page and This computer each have one first heading, an h1, where
  the page's own is hidden, and their headings step from it. "did not
  answer" is in the page's ink, with a dashed border, the system's gray on
  white being 3.9 to 1; text follows the size the person set in their
  browser; and a button is 24px tall at least (`look.css`; the laws are
  `web/tests/pages/home.test.mjs`'s 'each way in is described by its
  caption, …' and the keyboard walk in `web/tests/grouped.mjs`). In the index and the page's top they were words
  read before Money (the fifth xenia set, Kim's Home 90 of her 30). The computers that did not say what they lend are one line
  under the grids, a sentence for each why, each naming whose, every one
  ("Ana’s and Eve’s computers did not answer, so what they lend is not
  listed."), so nothing is stale, nobody is left out, and many asleep are
  not a line each — among them one
  running an older svrngs, whose answer is not read field by field
  (`crates/svrngs-node/src/version.rs`).

On its page, each HTTP lend shows the shared requests its
door has recorded since this computer began keeping usage, the errors or
unanswered requests, and request and response body bytes as decimal MB.
The count is local to the lender, kept across restarts, and independent of
the program on the port; a model, Jellyfin and any other HTTP service use
the same counter. An unreadable count is said as such. It does not claim a
rate, count the lender's own requests, or infer media bytes from headers.

The row's counts and the **activity feed** are one instrument: the door
makes one event as it begins to carry an ask and again as that ask ends,
and both read it. `GET /v1/activity` streams those events as they are
made, a line of JSON each, to a program asking as this computer's person
and never to a page: the token's routes, so the home page does not serve
it. A line says who asked (name and key, or `null` where the door cannot
say), their group, which lend, when, how it ended (`answered` with its
status, `refused` with the door's own kind, `cut`, or `unreached` and
why), the body bytes this computer received and sent, and how long. It
has no field for a path, a header or a body, so it cannot say what was
asked. Both directions are said: asks of this computer's lends, and this
computer's asks of others' (`you-asked`, by the lend's label). A refusal
the door gave before carrying an ask is one `ended` line and is not in
the row's counts. Events are kept in memory only, the last 256 for a
listener that reads slowly; one that falls further behind is told how
many it missed (`{"missed":14}`) rather than handed a gap. Saying an
event never waits and never fails a request. An upgraded connection
(WebSocket) ends when its socket does, with the bytes that crossed it.
Raw TCP and UDP lends, this computer's asks of its own lends, and the
route an ask this computer sent took are not said. Another computer's
door's refusal of this computer's ask is said `refused` with the kind
that door marked its answer with, read back from the one spelling a kind
is said in; a mark that is no kind this svrngs knows stays `answered`
with its status, never a guessed kind.

**What is kept of a lend's story** (`events.rs`), so why a lend stopped
opening can be told after the fact, where no debug trace was kept: one
line of JSON each, with its Unix time, in `events.jsonl` in the data
directory, which becomes `events.1.jsonl` past 1 MiB, the one before it
dropped; every writer, in any process, holds `events.lock` as it does, so
none writes to a file another turned over. Each start, with which
svrngs (the data directory is the file's own): its release as `svrngs version` says it, its
pid and its program file (the start's own line on stdout says the
release too). Each write of a lend's declaration, made only by
`lend::write`, and each lend taken back (`lend::withdraw`): which svrngs,
so a command's own process (`svrngs share`, `approve`, `unshare`,
`trust`) is told from the running node and a stale binary shows; and for
a write, the code that asked for it, `file:line:col` of the call outside
the writer (`code`, carried through every function between by
`#[track_caller]`, which no async fn carries, so a lend taken back names
none) and what became of its approval (`added`, `kept`, `changed`,
`dropped` or `absent`).
What the door decides for a lend of its own (`open`, `held` and why, or
`away`, nothing there) and what a friend's lend answered this computer
(`opened`, `refused` with its kind, or `unreached`), each kept only as it
changes: the usage thread (`door/usage.rs`) holds the last of each, read
back from the file as it starts, so a lend judged a thousand times the
same is kept once. A friend's lend is kept by its label and, where a
listing or a borrow link here said them, its name and its lender's. A
line that can't be written is said at warn and fails nothing. The file
is read as it is, oldest first, `~/.svrngs/events.jsonl` by default:
each line is whole in itself, naming its event and its lend or label,
so `grep jellyfin ~/.svrngs/events.jsonl` finds a lend's story, a
friend's by its name or label too.

The home page's one layout, at `/`, gives the capabilities three places:
an overview of groups, one group's workspace, and **This computer**. Each
group is linked by its stable id, with maker and joining date still saying
which namesake it is. Ordinary links, Back and refresh keep the selected
destination; a join, a make or a leave lands on the overview, and Stop
lending on a lend's page lands on **This computer**, each saying once what
was done, and the address with it, replaced in place, not added
(`home.js`), so refresh keeps that too. No browser preference or membership is changed. The overview is
the heading, the one privacy line, the group cards and one row of actions:
Join a group, Make a group, Open a link and Groups you left. In no group
yet, the overview leads with what a newcomer came to do: joining from the
link someone sent them, then making a group, the destinations after them
(`home/page/grouped.js` `newcomer`; the operator, 2026-10-26: a first look
starts at the link's box). Who the person
is in their groups is said once above the cards when it is the same in
every one, and on a card only where it differs or cannot be read
(`home/page/grouped.js` `GroupLinks`). A card says, from what the group's
hidden section last read, one line: how many are on now, how many apps are shared, and
versions to review; nothing before that read, and "cannot read" when a read
failed, never an older count (`home/page/grouped.js` `Live`). Every other page's
navigation is only **All your groups** and **This computer**, the two roots,
and under them a breadcrumb says which root the page is under and the
page's own name, the root a link back (`home/page/grouped.js` `trail`); a
group's own banner is its page's heading. The first layout, **A**, the groups on one
page, went on 2026-12-04 (the operator); an old `/?ui=a` or `/?ui=b`
bookmark opens this one (`home/page/home-reading.js` `first`,
`home/page/grouped.js`).

A group's workspace is what is, then what is done. Under the banner, first what
needs the person: a new version to review (`home/page/grouped.js`
`Notice`). Then what a person opens the page for: **Shared apps**, the app
index. Then **People**, the door and any removals, drawn whole at any
size under its own heading, never folded or said as a count: a lit cell
says who is on at a glance. Then **Shared files**: **Open shared files
in Finder**, or "in your file manager" off a Mac, opens the group's folder
in a window of its own, each of several folders named by its own name, and
**Folder location**, closed at first, says where it is
(`home/page/group-folder.js`). After those, what is done now and then: who
you have over, with who else is visiting, and every invitation and
device-link control, unfolded, one row of buttons that wraps. Last the folds: **Add an
app** opens on what an app here is, a folder under `apps` in the group's
shared files that anyone in it can put there, and where that folder is
opened from: the thing a group extends leads. Under it the shelf, whose
apps are said to be examples, to use or to change, never the list of what
a group may have: what is in the group already is one line by name; the
legend of the boxes says how to bring one and what comes of it; after the
boxes, never in their legend, a link to how they're made and changed
(`docs/guide/examples.md`); the answer
to a bring is told to a screen reader; and last, on the home page alone,
the other way to add something, a program running here lent from **This
computer** (`home/page/grouped.js` `GroupPlaces`, `home/ui/shelf.js`,
`home/page/shelf.js`); **Manage this group** holds the
presentation screen, handover and leave (`home/page/grouped.js`
`GroupPlaces`).
**This computer** is what a person opens it for, in four places, the
rest a press away or gone (the operator, 2026-12-04, #25). **What you
lend**, with **Lend apps** beside its heading and the same look as a
link in words under it, which looks for programs running here, TCP and
UDP, and lists what it finds: a UDP port is lent as a port, and a TCP one
svrngs doesn't know asks whether it is a page or a port (`running-here.js`
`Found`); each lend one line: its name, Closed or Not running where
friends can't open it, a group badge for each group it is lent to and
how many use it now, svrngs's Start of it where it is stopped and svrngs
runs it, then **Configure**, a link to the lend's own page, which reads
**Needs you** where it waits on its lender (`home/page/lent-row.js`
`undone`), and beside it **I'm using it**, shown and not offered where
nobody can open the lend; under the lends, the permission for groups'
apps to run here (`running-here.js` `LendHere`); a program svrngs runs that is not lent is a line too, with its
Lend and Stop (`home/page/what-you-lend.js`). Each lend has a page, as
each group has (`/?view=computer&lend=<name>`, `home/page/grouped.js`
`lendShown`), so This computer stays four short lists however many
settings a lend has: headed by its line, it holds every setting
unfolded, one wide column, and says so plainly when the name is not lent
here, as an old bookmark's may not be (`home/page/lent-row.js` `LendPage`).
A lend bundled with another (GIVE §6.1) says so there, in place of
who can open it and how many at once, with Unbundle under More
settings; a lend alone has Bundle with there, and each says what changes
before its yes (`GoesWith`). **What you can use**: each
group a cell linking to its page, with how many apps it shares once its
section has read, and what was borrowed by a link (`home/page/join-form.js`
`Using`). **On your network**: one list of each app exposed to this WiFi
and each with Play on, each with its Stop; where to put one on a TV;
direct connections for phones on this WiFi, on or off; and **Check the
connection**, whose answer, a state (Connected, Reconnected, Backup, Not
connected), lands beside it and takes the focus (`home/page/acts.js`
`Network`). Last **Security**, closed: apps using your access, each with
Remove access, and your devices; it opens for a version to review and
when a Remove access's answer comes back (`home/page/acting.js`). That
every app you open sees your name is said once, in `docs/guide/apps.md`,
not on the page. Then the page's address. Joining, making a group, opening a link and groups left
each have a destination from the overview. How this computer reaches a
group the public way is said after the group's controls, under
**Connection details**, closed at first (`home/page/group.js`);
a group that cannot be read is said under its heading, where it stops the
person. Hidden groups and home places stay mounted,
so the computer-wide access view still receives every group's reads.

A group's available app versions get a factual review link beside that
workspace; current versions keep running until the existing yes. Review
opens **This computer** with **Security** and its changes expanded,
labelled by group. A focused native welcome offers **Continue to
<group>** as well as **All your groups**; management and
terminal instructions are absent from the welcome. The phone page is unchanged.
The navigation proof is `web/tests/grouped.mjs`, run by
`browser/grouped.rs`.

On the home page a person can:
- open each thing lent ("Sam’s llama-server"), in a tab of its own, or
  copy its address for a program, such as a chat program pointed at a
  friend's model;
- open a link to a lent app someone sent in the chat, pasted under "Open a
  link from your group", once in a group;
- join a group from a link someone sent, make one, and make a link to invite
  someone or to add their phone or another computer;
- open the group's folder in the computer's file browser, **Open shared
  files in Finder** (docs/APP_ACCESS_AND_STOP.md A2);
- once in a group, lend what runs on their computer, under "What you lend": only when
  they press "Lend an app", never as the
  page loads, since a look is seconds of the computer's work: every port
  from 1024 to 49151 that answers on 127.0.0.1, less svrngs's own, what it
  lends already and what signs people in to a lend. A kind the
  well-known table knows is named, with what it needs first, and lent by one
  button; any other once the person gives it a name and says what it is.
  Who can open it is an explicit set of the person's groups, one box a
  group, ticked by the person and never everyone by default: with no group
  ticked the lend is refused, so joining a group later never widens it, and
  two groups of one name are told apart by who made each; and any key the
  person trusts, added by `svrngs trust` and named on the row
  (`svrngs share <port>` with no `--group` lends to no one yet, and says
  how to open it; on a lend already made it keeps the groups it has, so a
  forgotten flag closes nothing);
- bring things to the table: the shelf, svrngs's own apps (Money, Events,
  House rules, Movie Night), listed as data in `crates/svrngs-node/src/shelf.txt` and
  embedded at build so svrngs's code names none, each saying what it is in
  its own page's line, as every app does (`carried.rs` `shelf`), each brought into the
  group's own folder by one button, never over one there already: the
  folder of the group's name (or that name and `-<id8>` where it was
  placed apart), never another folder shared in the group, and refused
  when this computer keeps none of its own (`carried.rs` `brought`). Its boxes
  start unticked, and for a group just joined it is folded as "Bring more
  to <group>": a newcomer read the ticked boxes as a grant asked of them
  (the operator, 2026-10-26; svrn-docs `rings/demo/xenia/findings/
  after-join-reads-as-permissions.md`);
- change how many people at once may use what their computer lends, a number
  or everyone; change who can open it, the groups it is lent to, shown as
  the selected groups, "Paused" when none and "Choose which groups" when a
  lend from before the change has none chosen yet, saved apart from every
  other setting; say it is for programs, so friends see its address first;
  or stop lending it;
- say yes to an app, or stop it;
- show a group on a screen — a TV, a spare laptop, a projector — at
  `/?screen=<its id>`, opened in a tab of its own from "Show <group> on a
  screen" at the group's foot: its door alone, big, each person's lends in their window, read
  again a second after each read began, since back to back a 25-computer
  group's founder spent 180% of a core
  (svrn-docs `rings/demo/runs/twentyfive/2026-10-17/README.md`); and beside it who joined
  and what was lent since the screen opened, the newest marked, kept by the
  page alone. Who went off is never a line: the door says only who is on now;
- leave a group: "Leave <group>" says first what stays on this computer,
  what stops, that coming back needs a new invitation and that this
  computer cannot come back yet; the keeper is offered the hand-on beside it.
  A group they left is listed under "Groups you left".

Each is the command's own act, by the same code — a group made as `svrngs
new` makes one (the node's `group.rs`), joined as `svrngs join` joins
(`join.rs`), a link as `svrngs link` (`invite.rs`), a lend as `svrngs share`
decides it (`share.rs`) — so a computer whose svrngs runs from login needs
no terminal: `svrngs join` joins through the svrngs running there, asked
as `room` and `leave` ask it, and so does `svrngs link`, `--relay` and
`--device` included, at `/v1/links`, the page's own `link` behind the
token, so a keeper changes where a group meets with one command; and so
does `svrngs new`, at `/v1/new`, `--relay` and `--origin` included, the
page checked by the command before it asks. `link --origin`, whose route
takes no page, is the page's alone while it runs.
A group's folder goes where a joiner's does (`Folders::place`, one home for
`new`, `join` and the page); a place another group's folder holds already,
by its name or, on a disk that ignores case, a name differing only in case,
stays its, and this group's goes beside it with its id's start after its
name, which the folder's name between computers leaves off, so it is still
everyone's folder of the group's name (`synced.rs`, `folder_of`). A name one of their groups already has makes another
group all the same, said as the command says it — "You’re already in Trip
(Sam’s, since 3 Oct). This makes a second group called Trip." — by one rule
(`group::namesakes`). What the page cannot do it names under "Done in a
terminal", with the one line to type: removing someone (`svrngs remove`).

The page answers only itself, from its own origin (§7), is never framed, and
never runs an app's code. Its only writes are the person's: a yes or a stop,
what runs here lent, a change to a lend, a link, the folder opened, a group
made or joined, what it brings to the table, a new version said yes to, a
leave or a hand-on.

**The group's page on a phone** leads with "You’re in <group>" and the
index, then draws the same door and shelf, folded as the home page folds
it for someone who has just joined, from
the same lines (`question.js`), judged by the answer of the computer it
reached, and brings through that computer, whose door asks that the phone
stands in the group. One version check, the node's `version.rs` compiled into
the page, says a computer the page reaches runs an older svrngs, and draws
nothing of its answer. Its heading says only "You’re in <group>, as
<name>"; who made the group and since when the phone joined it heads its
people, so two of one name are still told apart. Its index is a line each,
the open and what opening it does, and "Full now." when it is: whose it is
the open names, and everything opens in that tab, so no column says
either. The maker in the heading and a head of four columns were words the
fifth xenia set's Ana read before her first tap, 60-70 of her 20
(svrn-docs `rings/demo/xenia/findings/wordy-the-group-s-page.md`).

**Asking for a yes.** An app sends its person to a page no app runs at: on a
computer the home page, `…svrngs.localhost:<port>/ask?lend=<label>&app=<label>`,
and on a phone the group's page at `#ask=<lend>&app=<label>&at=<path>`.
`/svrngs-reads` at the app's own origin gives each lend that asks its
words, `asks`, an `ask` address, to which the app adds `&back=<its path>`,
and `stop`, where it posts its own stop. Either page asks "Let Sam’s night
use Ana’s taste?" around the lender's words, in one wording both load
(`question.js`), posts the yes to the lender's door as the person, and sends
them back to the app at its path. Both pages list each yes under "What
can act for you", with its Remove access ("Lent apps", call 6).

**Joining: the client first, the browser a door a group opens.** `svrngs new
<name>` makes a group and prints its link, `svrngs://join/<token>`. On a
computer `svrngs join <link>` redeems it, and the computer is a member:
running the client is the way in, and nothing depends on a hosted URL. A
group that wants phones without an install names a page origin, one it
hosts or ours, and its links carry the same token as `<origin>#<token>`. On
a phone that link opens in the browser and the person is in: the page makes
the person's own key and reaches the group by dialling over iroh in wasm,
relay-only. A phone holds no copy of the record; it reads and writes through
the computers it dials.

A person admitted at one computer is known at another after a round of the
group's sync, which the admitting computer starts as soon as it writes the
`Admit`. A computer that has not heard of them yet says so — "has not heard
of this computer yet" — never that it did not answer. A lender's door
meeting a pass it does not know asks the group once, for at most 10 s,
before it answers; the round dials every member at once, and the door
answers as soon as one that knows them has.

A phone joins by five calls:
1. *The page holds the key's bytes, sealed.* The person's key is 32 bytes,
   sealed by a non-extractable WebCrypto AES-GCM key, both kept in
   IndexedDB. It cannot be a non-extractable signing key: iroh signs its
   handshake synchronously, and the issuer redeems only for the key that
   dials it.
2. *A browser's key dials and is never dialled.* The redemption names
   whether its new key is a computer's or a browser's (`Device`), and the
   round, the live fan-out and the list of what members lend skip a
   browser's key, since a phone's endpoint lives only while its page runs.
3. *The page holds the person's key; each lend's worker holds a pass.* The
   page's service worker keeps only the shell (`web/sw.js`). A lend opens at
   an origin of its own, where its worker (`web/lend.js`) dials with the
   fresh key a pass names ("Lent apps", call 6), and the lend's start page
   (`web/open.js`) hands the pass over. One tab of the page at a time holds
   the person's endpoint for a group, by a lock named for it, since a second
   endpoint of one key sets the first aside at the relay; a tab opened beside
   it says the group is open in another tab.
4. *The phone dials whoever lends a service*, directly by key, since it stands
   in the group. The issuer, the computer the link names, only redeems and
   answers what the group's people lend, each with its lender's key and the
   relay its group's record names for it, and the page dials the lender
   through that relay, else the link's. It dials only the relays its link and
   its group name, and a link naming none is refused in a person's words
   (`web/src/lib.rs`, `bind_for`). No computer proxies another's lend. The
   page dials the issuer and those lenders at once — the issuer within 10 s
   (`dial::LINK_WITHIN`), each lender within 4 s — asks the first to answer,
   and says through whose computer it reached the group. When that answer
   fails, it asks the next to answer, and stops only once every one has been
   asked. A member who lends nothing is not among them.
5. *One body for the link.* The command and the page parse a token and sign
   the ask and the redemption with the same code, in svrngs-core: bytes and
   keys in, bytes out.

*On an iPhone, join from the Home Screen.* A web app added to the Home
Screen keeps a storage of its own, so the person's key kept by Safari is
not there: opened from the Home Screen after joining in Safari, the page
joins again, as a second person of the same name, and a phone cannot make
the device link that would join as the first (measured on the operator's
iPhone, iOS 18.7, 2026-10-30). So before the name is asked, in iPhone
Safari alone, the page says to add it to the Home Screen first and join
from there; it knows Safari by `navigator.standalone`, false there, true
in a Home Screen web app and undefined in every other browser, never by
its user agent (`web/page/join.js`). The link's token stays in the
page's address, which the Home Screen copy keeps.

*The page asks the browser to keep its storage.* Each time it opens a group
the browser does not keep the storage of already, a join's first open among
them, the page asks it to (`navigator.storage.persist`; `web/store.js`,
`persist`): a Home Screen web app never asked forgot its person within some
ten hours, its `groups` store empty, and iOS keeps a web app's storage when
asked (measured on the operator's iPhone, iOS 18.7, 2026-10-31:
`[false, true, true]` for persisted, persist, persisted). It never waits on
the answer, and where the browser offers no asking, its trace says so and
the group opens regardless. A guest's visit, never kept as a group, does
not ask (`web/page/visit.js`).

*A name binds once where a stranger gives one.* A key is who someone is, a
name is a claim, and a claim on a name someone already holds counts only
with that someone's key. A link lets no one in under a name a standing
person of the group goes by, compared case-blind: the issuer refuses it
before anything is written (`crates/svrngs-core/src/register.rs`,
`NameTaken`), not the fold, where "first in order binds" would let any
member's computer evict a person by a backdated `Admit` under their name.
The joiner is told who goes by it, how to add this device if it is theirs,
and how to join under another name. A removed person's name is free again.
Squatting a name before its person joins stays possible; the keeper can
remove the squatter.

*A person's other device joins by a link of theirs.* `svrngs link <group>
--device` on a computer makes a device link, an `Invite` naming that
computer's person (§6). Whoever opens it joins as that person, asked no
name, so the command says to send it to nobody else. A computer or phone
already in the group on its own stays as it joined, and a phone that lost
its key joins again by a device link. Only a computer makes one, as only a
computer redeems a link.

*Native short-invitation publication* (`crates/svrngs-node/src/publication.rs`)
uses the home page's existing origin-proof boundary: `GET /publication?group=…`,
`POST /publication {group,id?}` and `POST /publication/close {group,id}`.
The host keeps `publication.json` owner-only beside the group's journal,
before any resolver request, and reads status locally after reload or restart.
An explicit retry reuses its invitation, id and expiry. A replacement needs
the old id; a close names exactly the publication it closes. After the resolver
acknowledges closure, the host supersedes that invitation with an undisclosed
ordinary invitation before reporting closed, leaving earlier admissions intact.
A stale close never supersedes a newer ordinary or device invitation.

Network I/O holds no invitation lock. A late response rechecks both the
receipt and `RingRail::current_invite`, whose core projection reads the last
counting invitation by this issuer rather than the last for an old link key.
Any resolver refusal, unreadable answer or timeout leaves a recoverable
pending publication or withdrawal and says "joining is temporarily
unavailable" with retry guidance. The shared HTTP/TLS builder is used with
redirects and automatic retries disabled, a ten-second whole-response bound
and an 8 KiB response ceiling. The browser never receives the record API
token. While the invitation admits, pending or open, the status carries its
long link, the https link `/link` already gives this same page
(svrngs-core `https_link`'s spelling), and that link's QR code, an SVG path
of Nayuki's `qrcodegen` encoding (`publication.rs` `qr`); so both work while
the resolver is unavailable and survive reload and restart, and a closing,
closed or ended invitation's link is never shown again. The resolver's native mutation contract and
fake-resolver proof are in svrn-docs `rings/demo/runs/onboarding/2026-11-04-native/README.md`.
The resolver endpoint is the one the host's `join-resolver` file names, else
svrngs's own, `https://join.svrnme.sh/` (`publication.rs` `resolver_at`):
batteries included, never the only choice, and a file there that cannot be
read is said, never passed over for ours. The native status includes the short address at that resolver's
origin; the browser never constructs a distribution origin from it. The
**Join a group** box on a computer accepts the full invitation, the short
address on svrngs's resolver or the one configured here, and the address
the short link opened (with `&native`). Only the short address needs a
resolver lookup, through the same bounded client. The box submits the
resolved invitation when the person confirms, so a short address
changing after review cannot change what they join.

The group's link machine and view (`home/page/group-link.js` and
`group-links.js`) offer **Invite people**: one invitation, shown three ways,
its link to paste in a chat and the large short address to read aloud, each
with Copy, and the link's QR code, named for a screen reader, which a phone
scans without asking the resolver; then its expiry, the guidance to keep this
computer on and awake until everyone's in, and **Close joining**. They read
the local receipt on mount and after an uncertain mutation; pending
publication and closure offer explicit retries, with no automatic network
retry, and a failure the receipt says itself is not said twice. The page
makes no other ordinary link (`svrngs link` still does). A device link,
**Add your phone or another computer**, rereads publication status because it
supersedes the invitation (one open invitation per issuer and group, which
admission keeps); while the invitation admits, its first press says that it
ends the invitation people are using to join and makes nothing, and its
second makes it. Reload and restart recover these controls from the native
receipt. The public resolver
is provisioned; the people scene remains the onboarding queue's work (`ONBOARDING.md`).

*The short-address resolver* (`resolver/handler.mjs`, at `join.svrnme.sh`) maps three
words and a four-digit number to that ordinary invitation. The words are EFF's
short list pruned as it loads so no two are within one edit, and the address
is read forgivingly before any store call: case, separators and one slip in a
word, each request still one lookup of one phrase. Native mutations
verify the existing key's `svrngs-app:onboarding:` signature over exact bytes;
the hosting edge supplies the trusted ingress IP. The Vercel Node adapter
(`resolver/api/join.mjs`) reads the platform-overwritten ingress header and
server-side token and pepper; missing configuration refuses service. There is no directory
or client-header fallback. One Upstash Redis EVAL owns generation checking,
shared quotas, immutable owner/id/phrase reservations and closure. The store
keeps no phrase and no invitation: a reservation is found by an index, and
its invitation and page sealed under a key, derived from the phrase and a
pepper only the hosting's environment holds, so the store alone opens
nothing and a resolver without the pepper refuses service
(`resolver/README.md`, "What the store holds"). A pending
reservation fixes the binding before a capacity slot and expiring secret are
written; only the final open marker exposes the capability. Closure deletes
the secret before its final closed marker. Interrupted operations are unavailable
until an explicit retry reconciles the same binding, never falsely ended or
reopened. Absolute expiry erases secrets; reservations remain without TTL.
Missing/mismatched generation refuses every operation without reseeding.
The approved paired phrase/limits are in `ONBOARDING.md` §5 and held in
`resolver/store.mjs`. Guessing is bounded by misses, lookups of a phrase never
issued, per network (an IPv4 address or an IPv6 /56) and globally; a spent
budget refuses hits too, from the counters alone, and a test holds the worst
case a month at one in a million or less. New allocation stops conservatively on capacity, and
leaves two mutation attempts per active-secret slot for close/recovery near the
monthly ceiling. A slip is said as a slip: an address that cannot be read names
the part that is wrong, and a phrase never issued says no invitation has it;
ended stays ended. Provider errors and limits produce 503 with retry guidance
and the way around the resolver, a link in a chat or its QR code.
No installed member operation depends on the resolver. Its JSON lookup remains
the program boundary. A browser navigation receives a no-store, no-referrer 303
to the invitation's canonical page, with the token and `native` mode in the
fragment. Every other navigation receives plain, script-free HTML;
unavailability asks for a manual retry after a minute. A missing canonical page
refuses the native handoff, never substitutes the short-address host.

*Native arrival* reuses `web/page/join.js`'s name form and `computer.js`'s copyable
installation command. `/ask?native=true` wraps the ordinary ask's answer with
the issuing computer's current person's name; `/ask` without that option keeps
its existing wire shape. The page believes the seed as before and shows who
invited the attendee and which group it is, then quotes the chosen name as one
literal shell argument. It makes no browser redemption or persisted browser
membership. `computer.js` `lines` offers the Unix installer on a computer
with a fine pointer. On Windows with a signed release, a chat link and a
short address both show the inviter, group and name box, with a PowerShell
command and a separate browser join button. The command carries the name
and invite as UTF-8 data. Copying the command does not join anything.
A phone or a Windows browser without a signed release can join in that
browser or hold its existing group (`enter.js` `addressed`).
The installer keeps the existing identity and join idempotence, restores a
previously stopped service on failure or interruption, and retains its refusal
exit status. Its optional `--at` is carried by `svrngs open <local destination>`
to the existing `/v1/open {at}` boundary. At `/#group-<id>`, HOME reads the
stable id once and draws a focused **Welcome to <group>**, the node's actual
folder paths and existing **Open shared files** controls, including nondefault
destinations. It explains how files reach the group and suggests a first hello;
the host's optional `WELCOME.txt` stays ordinary group content, never presumed
present. Other groups and management controls wait behind **All your groups**,
an ordinary navigation to `/` that clears the arrival destination. Refresh
preserves that choice, and subsequent group reads cannot reenter the welcome.
Loading, unread groups, an unavailable target and unknown/absent folders say
what is missing with refresh/help guidance; names never select a substitute.
Ordinary `/` retains the full home page. Proofs are in
svrn-docs `rings/demo/runs/onboarding/2026-11-04-arrival/README.md` and
svrn-docs `rings/demo/runs/onboarding/2026-11-04-welcome/README.md`. The public native lifecycle
proof and its limits are in svrn-docs `rings/demo/runs/relay-meet/2026-11-04/README.md`.

*The phone's app joins by the same link* (designed, not built; §7). On our
page host the chat link is a universal link, so with the app installed it
opens in the app in place of the page, by the
`apple-app-site-association` file the host serves beside it, and on Android
by `/.well-known/assetlinks.json` (`web/.well-known/`), naming the app and its release key.
Until Play, the page's `get/` offers that app too: `scripts/release.sh` copies the signed
`svrngs-android.apk` and `android.json`, its version, from svrngs-mobile beside it on the Mac,
and the app reads that version on each opening to offer the newer one. A group on a page host of its own
gets none: its link opens the page, and the app's "Paste a link" takes it.
The app asks the name as the page asks it, in the page's words
(`web/page/join.js`, `NameForm`), and makes the same two calls to the issuer,
`/ask` and `/redeem` (`join`), over svrngs-core's `joining`, with a key of
its own kept in the Keychain. Its redemption names `Device::Browser`
(call 2). A device link opened in the app joins as that link's person,
asked no name, as on the page. A person already in through the page who
joins from the app is in twice, told apart by when each joined. Joining as
their page's self waits for a phone that makes a device link (PLAN §2).

**Lent apps, as they come.** North star 2 holds for the apps people already
self-host: `svrngs share 8096` lends Jellyfin as it comes, and someone who
never used it opens it from the list, plays and seeks, on a computer or a
phone. A friend's model is lent the same way: `svrngs share <port> --program
llama-server`, its chat page opened from the list and its OpenAI-compatible
API given to a program. Which program a lend is, is its lender's word
(`--program`, `--kind` kept as its older spelling, and every byte on the wire
and in the record still spells it `kind`), never guessed from a port the
well-known table does not name — 8080 is many programs' — and `share` on a port
it does not know names the programs it does. A name the table has no row for is
still lent, and said at share time, a slip naming the row it likely meant
(`share::unrecognized`), since a typo otherwise drops every protection silently. What a lend keeps
back is the table's, its lender typing none (`keeps:`, `share::kept_of`):
for llama-server, the routes that would show one person's chats to the others
or change the server for everyone (`/slots`, `/v1/stream`, `/v1/streams`,
`/v1/chat/completions/control`, `/lora-adapters`, `/metrics`, `/tools`,
`/cors-proxy`, `/models`). The door refuses a path for every method alike,
and never changes an answer: llama-server's `/props`, which its chat page
reads, shows everyone where the model's file is on the lender's disk. A
request it changes only where a header would have the service do what is
kept back: a `drops:` row's header (`share::dropped_of`, one
`lend::DropHeader` a row) is taken off every request, its lender's own too;
the table's read as each request is, so a lend made before a row holds to
it too, and a group's own copied into the lend as it is lent. A drop is
never a header svrngs sets or relies on: its `x-svrngs-` headers, the pass
and the link among them, `host`, `cookie`, `content-length` or a hop-by-hop
one, the list a header its lender adds is held to (`share::key_header_fits`). llama-server's is `x-conversation-id`,
which its chat page sends and which keeps the model decoding after its asker
has gone, to be read again from `/v1/stream`, kept back: dropped, a hold's
cut, a closed tab or the page's Stop frees the model.
A group writes its own terms as a file in its folder, `programs/<word>.txt`,
in the table's form (svrn-docs `rings/current/CONTRACTS.md` §2). A lend
under that word, from `svrngs share` or the home page, has svrngs running
here read it through each group's record, never the disk (one reader,
`Folders::agreed`), and refuse it by name when it is still being fetched,
has two copies in conflict, was written by someone no longer in the group,
or says anything the door can't enforce (`share::fits`); two groups a lend
goes to must say the same. The home page draws a group's terms, and who
wrote them, before it lends; the press after posts back the text it drew,
and the lend keeps that, so a file edited in between changes nothing. How
apps read a lend on the home page follows its groups' terms read then, or
says why they can't be read. For a word
svrngs ships, a group's file may only add `keeps:`, `sends:` and `drops:`,
never take away the table's. Its `accounts:` and
`header:` are advice, not terms, and `share` says them as the words of the
member who wrote the file, in that group. Its port column is not read:
the file is found by its word, so a port can't name it before the word is
known, and the word a lend goes under is its lender's, never another
member's file's. The lend copies what is
kept, so its door reads its own file alone, and a changed `programs/` file
changes nothing until it is lent again. A word svrngs ships no terms for
asks its lender one question, which paths friends can't reach
(`share::asks_paths`, can-73253e18435e), its answer the lend's own terms:
the group's `keeps:` and the paths this person's last lend of the program
kept (`last/<word>.json`, `lend::last_kept`, the one home, outlasting an
unshare) are what Enter keeps, a path the group's file dropped said with
who wrote it (`share::stronger`); `-` keeps none. Asked nowhere, as with
no terminal or `--plan`, the lend keeps that stronger set and says how to
keep more. The home page asks it with its review, the box filled with
that set, and its Yes posts the paths (`home.rs` `asked_paths`). The
answer is then offered as the group's file
(`folder::save_terms`): a group's file for such a word is a suggestion its
lender confirms. With svrngs stopped, `share` keeps
what ships and says so. For a program known to describe itself, the table also
ships where: `service-desc:`, `service-doc:` and `status:` rows, advice read
only where the service links none on `/` itself (`described::shipped`),
never a path a `keeps:` holds back. A group's file can't hold one, as an
older svrngs refuses a file with a clause it doesn't know (`share::fits`).

**A model or a tool is lent like any app.** A server that answers OpenAI's
`/v1/models` is a model, and one that answers MCP's `tools/list` over
Streamable HTTP, asked as revision 2026-07-28 or after `initialize`, is a
tool. `apps/pantry/`, an app on the person's own
computer, asks each lend its protocol, lists them with whose computer lends
them and the address to paste, and gives one OpenAI-compatible address that
routes each request by its `model` to the friend who lends it; nothing is
registered, and the pantry keeps no kind list. Every caller shows the separate,
owner-only `pantry-token` as its API key; the record's token is attached only
at the selected lend's fixed origin, never at an authority a request supplies,
and discovery follows no redirect. Behaviour is another app on
the consumer's computer — an OpenAI-in, OpenAI-out adapter that calls the
pantry — so every lend it reaches is reached as that person; the vision
bridge in `apps/pantry/examples/` is the worked example
(svrn-docs `rings/demo/runs/models/2026-10-22-run/`). A phone can't reach the pantry's
address, which is on its person's loopback, so on a phone a friend's model
is opened as any lend is, by the page it comes with: llama-server's own chat
page, or Spot's. A provider's model is one more lend (operator, 2026-11-17:
spotting is a svrngs lend, not isaura's, and an app, not platform): Spot
(`apps/spot/`), an example run from a checkout as `apps/doc/` is, answers
OpenAI's API on its lender's loopback and forwards each chat to the
provider with the key the door adds, the header its lender gave (call 4);
it keeps its own models, its end and its budget, and counts each person by
the door's key. svrngs learns no provider, no model and no token count. One
page listing every friend's model waits for a group that wants it (PLAN §2).

Seven calls:
1. *Each lend at an origin of its own.* A computer serves every lend at
   `http://<label>.localhost:<port>/`; a phone opens it at
   `https://<label>.<page host>/`. Each lend's root and storage are its own,
   at the price that the page's host and the phone's name lookups see which
   lend is opened. One shared origin let any lent page unseal the key of
   whoever opened it, and a shared path prefix carried none of five
   self-hosted apps, each asking for its own root. A group that does not
   trust our host runs on any static host that answers every name under it
   (§7). The service is still asked at its own address
   (`Host: localhost:<port>`), and the door tells a lend that signs people
   in with svrngs, or one its lender shared `--tells-origin` for an app's
   own sign-in callback (`Terms::tells_origin`), the browser's origin as a
   reverse proxy does, and any other lend none, so a service has one address for itself, which Rails's
   post check needs: `X-Forwarded-Host` the host the browser asked,
   `X-Forwarded-Proto` `http` for a `*.localhost` host or an address (the
   room's, "The room", call 3) and `https` for a page host's name, and any
   of either the client typed displaced (`door::tell_origin`). An app that trusts its proxy builds its pages on
   the lend's own origin, as Jellyfin's SSO plugin does once the lender
   sets its stock `KnownProxies` (svrn-docs `rings/demo/runs/oidc/2026-10-21-jellyfin-2/`).

   A lend's address is its bookmark, and never changes: its label is its
   lender's key and its name, and an app its group carries has one label in
   the group, its kind and group hashed under a key no computer holds
   (wire version 6, `Label::carried`), so it is one origin whichever
   computer serves it, the computer chosen as it is dialled (`origin.rs`
   `serving`, `lend.js` `lenderOf`). A computer below 6 lists and serves its
   copy at its own label, as before; a page kept at a copy's label from then
   is told its app's address moved (`unlent`, 404). Opened where its worker is not, a browser
   that never opened it or cleared it, the page's host answers with the
   group's page, which sends the browser on to the group's page at
   `#open=<label>&at=<path>&cold`: holding the group it signs a pass and
   comes back at the path, and holding none it says this browser hasn't
   joined. A tab is sent on at most once a minute, so a worker that never
   takes its pass is said, not bounced again (`web/page/among.js`, `cold`).
   Holding more than one group, the page opens `#open=`, a label or an
   alias, in the group whose lends name it, as the page last listed each
   (each group keeps its lends' labels and aliases, `addresses`, when its
   page lists them): in more than one, it says so and offers each, never
   picking one; in none, the group last opened says it is not lent there
   now, nor in the others when last opened (`web/page/among.js`). A
   path of the app's own, such as Jellyfin's `/web/`, is no file of the
   page's host, which answers it with the site's `404.html`, as Vercel,
   Netlify, Cloudflare Pages and GitHub Pages serve one for a missing path:
   `scripts/build-web.sh` makes it from `index.html`, its paths from the
   root and its policy the same, so at a lend's origin it sends the browser
   on as above, and at the group's own address it says there is no page
   there.

   On an iPhone each web app added to the Home Screen keeps a storage of
   its own, apart from Safari's. A lend's own address added there is a
   browser that has not joined: its first open lands on the group's page
   holding no group, which says so. The way to keep the house on a phone is
   the group's page added to the Home Screen and joined from there
   ("Joining").

   A lend also has an alias, its name at whose it is, opened on the group's
   page at `#open=films@Sam`, read as `URLSearchParams` reads a fragment
   (a space as `+` or `%20`), and after the group's link too,
   `#<token>&open=films@Sam&at=<path>`: the token joins or finds the group,
   then the alias opens. A part of a fragment the page cannot read, or a
   token svrngs-core cannot, is said in the page's words, never joined as
   a token. Whose is said as the page names people: two
   of one name told apart by when each joined, `films@Sam (joined 24 Oct)`,
   and two computers of one person lending one name by when each computer
   joined, `films@Sam (computer joined 25 Oct)`; an app the group carries
   is its kind, `#open=Money`, any copy. One decider for both pages
   (`question.js`, `alias`): an alias names one of what the group lends now,
   or it is said that it names none or more than one, never a nearest
   match. Every page reads the same record, so it names the same lend on
   each, and its day is UTC's, as two browsers' own days near midnight
   differ: the alias one person sends opens for another anywhere, and the
   name the page shows beside a lend says the same day. It is unique within a group
   only: across groups, or as a name of its own, it would need a centre.
   In a computer's browser each row of the group's page gives the address
   to keep, its alias, or its label where two lends share one, with one
   line in the same words as the home page gives a lend's
   `<label>.localhost` address (`ui/parts.js`, `Keep`): "Bookmark
   this." A phone's rows say none, as a Home Screen copy of the page made
   after joining joins again, as someone new. An address typed or tapped on the group's page is
   a new fragment the browser does not load, so the page loads again to
   open it. On a computer the group's page also says how it reaches you,
   from the chat link to the computer lending a thing, each link in the
   page's words (svrn-docs `rings/current/IN_THE_BROWSER.md` §3); on a
   phone it is left out of the first look, which is the group's things'.
2. *Jellyfin as it comes.* A lend serves stock jellyfin-web from the
   lender's Jellyfin; nothing in svrngs renders a library of its own.
3. *The infra learns no Jellyfin.* Anything that knows an app's API lives
   in `apps/<app>/`, whose nouns `scripts/vocab_check.py` keeps out of the
   infra (§5), and what the door gains for it is general: any app. An app's
   words and paths are the well-known table's alone
   (`crates/svrngs-node/src/programs/`).
4. *Sign in once, or none.* Lent as it comes, a lend carries no secret and
   each person signs in once with an account the lender made: `svrngs share`
   asks no password for a kind its table says keeps its own accounts, and
   prints how to make each person one (`share::accounts_of`); for a kind
   that takes the person from `x-svrngs-user`, it prints what to set. Zero
   sign-in is the lender's to choose, outside the infra: an app that speaks
   OpenID Connect names svrngs once in its own settings, and the door signs
   each person in as themselves ("The room", call 6). Another app reading a
   lend is not a person signing in, and it never has more than the person
   and has less (`eudoxia-community` `lend::admit`, its one home, which
   the door states its facts to): a request naming an app that
   is not this lend, by a GET or HEAD and no protocol switch, goes as the
   account its lender keeps for readers, if one is kept, signed in once as
   the table says, or the key its lender pasted (the home page's row for it
   or `svrngs share --readers`, `share::readers_of`, `share::key_of`), which
   is tried once as it is pasted, at the path its row names on the lender's
   own service and nowhere else (`share::tried`), and kept only if that
   service did not refuse it (`share::key_said`), and bare
   of every lender credential if not; anything else it sends is refused
   `closed` before the service is asked, and says whose it is. A
   reading page's one POST ended a Jellyfin token kept for all, and a
   secret sent on every request replaced each person's own sign-in. The
   person opening a lend and a lend's own page go on as themselves, with
   the lend's secret, writes included. That secret is any headers its
   lender gives for the door to add to each request it carries — most
   often an `Authorization` with a bearer token: one at `svrngs share`'s
   prompt, any in its row on the home page, asked of the same lends in both
   (`share::adds_headers`, the one decider), never of one that keeps its own
   accounts or signs in with svrngs. A header is added in place of the
   client's of its name, never under the door's own prefix, a hop-by-hop
   name, `host`, `cookie` or `content-length`, nor with a value no header
   carries (`share::key_header_fits`, asked as it is given and again as the
   door reads it), and dropped from any answer that echoes it; its value is
   never answered, only its name. svrngs starts no program, so it injects no
   environment: the request is where it stands. A program that wanted a
   header could be lent only from a terminal, which a lightly technical
   lender can't (`docs/guide/lend.md`).
5. *Measured before built.* What a stock app does through the door — its
   sign-in, its live socket, two people's plays through one lend, whether
   any byte carries a secret the lend holds — is measured before anything is
   built on it.
6. *The person's key never enters a lend's origin.* The page signs a *pass*
   — a fresh key may act as this person toward these lends until this time —
   for the lend it opens and the lends its lender declared it reads (`svrngs
   share --reads <kind>`). The lend's origin dials with the pass's key, and
   its worker keeps each lend's cookies apart, since a service worker sees no
   `Cookie`, and asks for gzip but for a range, unpacking it, since it sees no
   `Accept-Encoding` either and llama-server's chat page comes only in gzip. A lent page can use only its own pass. A pass names its app
   apart from the lends it reads, `Pass { app, reads }`, and the door tells a
   service the app from it alone (`crates/svrngs-core/src/pass.rs`). A pass
   names no method or path: at its own lend the page may do anything the
   person may, writes included; at a lend it reads, what the door lets it
   do is call 4's, whichever pass or address brings the request.

   A phone's holder is one key per lend's origin, kept there as a WebCrypto
   key that cannot be copied: the group's page hands its bytes only when
   the origin keeps none, `open.html` imports them as a key no script can
   export and drops them (`web/open.js`), and every pass after names the
   same holder, which the group's page keeps by the lend's label
   (`web/store.js`, `holder`), so the phone's acts in an app are one chain.
   Its pages can use the key while open, as they use what the lend reads,
   and are trusted the same way: the person chose the app, and its code is
   pinned to what they said yes to. They cannot carry it off. iroh's
   handshake needs an endpoint key as bytes, so each worker run makes its
   own, and the holder names it in a link, a short pass the door checks
   beside the pass (`x-svrngs-link`; `authority::resolve`). An origin holding no
   key its pass names asks the group's page for a new one (`#open=<label>
   &anew`), which a window another page opened is never given. Where the
   browser loses that key on its way to the origin's worker — Safari on an
   iPhone does, any CryptoKey, `messageerror` in its place
   (svrn-docs `rings/demo/runs/ios/2026-10-30-observe/keyprobe/`) — the start page hands the
   worker the bytes it was given, in memory alone, and the worker imports
   them; they are kept nowhere at the origin, so a worker the browser
   stopped holds no key, its start page asks for a new holder, and a request
   in flight as it stopped fails once (held by
   `web/tests/lend-worker.test.mjs`, its keys lost). A lend at a
   computer on an older svrngs, whose door takes no link, is opened as
   before, its holder's bytes kept at the origin for the worker to dial as,
   and the writes the worker signs wait until a computer on the new svrngs
   takes them, the page saying so (version 2, `version.rs` `links`).
   Measured: svrn-docs `rings/demo/runs/capability/2026-10-23-pass-key/` (`probe.mjs`,
   `idle.mjs`); held by `web/tests/ask.mjs` step 5.

   A lend's origin saves its shell as the group's page does, so a phone
   reopens with the public site gone (KEEP_GOING_AT_HOME 10): its worker
   keeps every file it needs (`SAVED`, the away page among them), whole or
   its install fails and an older worker goes on, under this build's cache,
   and answers a file only when its `?v=` is this build's, so no worker
   answers a newer build's request. Any request at its origin stamped with
   this build's `?v=` is the page's own file, answered from that cache or
   the page's host, never the lend: no lend's address carries the stamp,
   and the group's page, loaded there from its host when the browser takes
   a navigation past the worker, then runs and sends the tab on to the
   lend (`among.js` `cold`). The script's address is one whatever
   the build, so the browser finds a new worker itself. Activation drops
   older builds' caches by their name alone, since an app keeps its own on
   this origin, and reloads no page, since that page is someone's app at
   work. The app's own pages share the origin, so they can write in this
   cache as they can in the wasm's, the trust risk 5 already names; a pass
   it holds still lapses as ever, and only the group's page signs another.
   WebKit under Playwright keeps nothing in the Cache API in a context with
   a profile, so this is tested in Chromium (`tests/browser/keep_going.rs`).

   A phone counts as ready only by a check (KEEP_GOING_AT_HOME 29, 21):
   `store.js` `unready` says on the group's page what is not yet so. The
   group is kept (`opened` refuses first if it cannot be), each app's signer
   marked its origin holding the signer's own build whole when it opened, and
   the browser agreed to keep its storage.
   A new build asks each app again. The mark cannot see a browser clear that
   origin later, which the spec does not promise. Where the browser asks
   before reaching the home network, it says what that is for; what happens
   when someone says no is the real run's to record.

   So a lent page composes others: at its own origin, `GET /svrngs-reads`
   answers each lend it reads and its person's yes names ("What it reads
   beside its own") — its kind, name, lender and the address to ask it at,
   and under `new` a lend the yes does not name yet, with no address — and
   the people whose computer did not answer, never the pass
   or its key (`surface.rs`, `read_by`, one decider for a phone and a
   computer). On a phone, a page sent to such an address goes through the
   group's page, which signs that lend's pass, so a lend opens at a path on
   a phone that never opened it.

   On a computer, the lend's origin names the app asking from what the
   browser says of the page, which no script can set
   (`crates/svrngs-node/src/origin.rs`, `app_of`): a typed address or a
   request from the lend's own origin is the lend's own page, and so is the
   whole tab going there, a link the person follows, unless its `Origin`
   names another lend; a request from another lend's page is that page's,
   by its `Origin`, a frame's by its `Referer`, so a page's frame or form is
   held to what its fetch is; one from another page naming no lend, an
   `<img>`, is refused `closed`; and a WebSocket's handshake, which sends
   no `Sec-Fetch-Site`, is judged by its `Origin`. A program showing the
   token is the lend's own. A page's fetch of a lend it reads carries no
   origin key, as it is another origin, so `/svrngs-reads` answers that lend's
   address with a capability in its path,
   `http://<read>.localhost:<port>/svrngs-as/<cap>/`: the token's HMAC over
   the pair, the page's lend and the read lend. The door takes the prefix
   off before anything is decided, and lets the request in only when `app_of`
   names another lend whose capability it is; a link the person follows
   under it goes on to the home page's `/to`, so the home page's session
   decides. A capability is never a session: whoever holds one is that page
   toward that one lend, and the person's yes is still judged on every
   request; the capability never authorizes signing a reply. Only the app's
   own proved origin may discover its read capabilities. A carried app's
   own page opens one lend of its group by `GET /svrngs-to?lender=&lend=`
   at its origin (`surface.rs`, `to`): only a lend of a computer standing in
   that group, lent to it, as this computer's person is told it; followed,
   it is sent on to that lend's plain origin, which opens as a bookmark does,
   by the home page's `/to` and its session, any yes still asked there; asked
   `whether=true`, it says only whether it would open, 204. Its address
   carries no code, capability or proof, and a page cannot read where a
   redirect goes, so no script gets anything to open with; it is no
   registry, no frame and no read. A page's own fetch and its tab look alike
   at the origin, its session worker sending both, so the page says which.
   A page reaches its own lend and the kinds its lender
   declared it reads, in a group both lenders and this computer stand in,
   else `closed`. Another computer's app reaches them as this computer's
   person only on that person's yes, else `unasked`, "Open it from your home
   page first.", and so does a carried app, its group's
   code, not its person's ("What it reads beside its own"): per person and
   per app, never per
   version, since live code can't be pinned, kept beside the lends' yeses
   (`door/choices.rs`, `reaching`) and judged where the reach is
   (`surface.rs`, `reaches`). Opening the app from the home page is the yes:
   its button names the app, "Sam’s notes"; the line beside it says what
   it reads and writes, "It writes what you say there into House’s record,
   as you. It also opens your friends’ films as you, and they can see what
   it asks."; and pressing the
   button is the consent, posted before the app opens. On a phone the
   group page's open, the line beside it naming what it reads (`readLine`,
   as the computer's), is the yes, and the pass it signs names just that. An app this computer lends
   reads what its person declared. Beside the open of an app the group
   carries is first what it is for, in its own page's line, in quotes, or
   "its own part of the group’s record", then "Opening it lets it read and write that, as
   you." (or "read that, and never write it", where it reads lends), then
   what it opens of your friends', as a lent app's line says
   it, so its first version runs as a person once they open it so named
   (`question.js`, `named` and `agreed`). Led by "It reads and writes", a
   newcomer read it as done on her behalf without her yes (the fifth xenia
   set, svrn-docs `rings/demo/xenia/findings/said-too-much-the-group-s-page.md`). Each yes is
   listed under "Security", folded under its heading, a list to
   look at, never in the way,
   on both pages, with since when and a Remove access (`ui/acts.js`,
   `Acts`, which groups what acts for the person by what it can do: apps
   using your access, your devices, the last only the person's own
   devices, by key, then new versions to review). What every app does,
   seeing your name, and what an app saves for you are said once in
   `docs/guide/apps.md`, never as rows (#25). Each part is rows, not
   sentences: a name, a state in a badge (`ui/badge.js`: Group before a
   group's name, Closed, On, Off, a check's answer), and a button named
   whole for a screen reader (#25; the operator's rule: fewer words, not
   more). On a computer
   the Stop is kept as the yes is, and holds from the app's next request; on
   a phone it is kept with the group, and the next pass the page signs for
   the app names nothing it reads, so it holds within 12 hours, as the
   last pass lapses. A lender whose computer did not say what it lends is
   could-not-judge: `away`, or `unanswered` among the reads, never "nothing
   is lent here". The app is carried to this computer's own lend as the
   door's `Who::Own`, and to another computer's in a pass this computer signs
   for its page, its own key the person and the holder, five minutes long and
   signed for each request; that door refuses one not the dialler's own
   (`door.rs`, `own_app`).
7. *A group's folder, synced both ways onto its members' disks*, a mesh
   Dropbox. `new` and `join` keep one at `~/svrngs/<the group's name>`, said
   where beside the command and on the home page; `share --folder <dir>
   --group <group>` keeps another directory the same on every member's disk.
   Each scan's changes are one commit in that group's record alone, in as
   many acts as keep each line within `LINE_MOST` (below), in order, each
   change naming a path, its bytes by hash, and the entry it replaces. An entry no other
   replaces is a head; a path's second head is written beside it, named as a
   conflict with its writer's person. A path is parsed (`SyncPath`, of named
   parts), and incoming metadata, deletes, shelf writes and blob installs
   resolve through an opened directory capability (`folder::confined::Root`),
   so a symlink parent cannot carry an operation outside that root. A blob
   streams to a fresh exclusive partial, its length checked and bytes synced;
   installation rechecks local metadata before the capability-relative rename.
   Failure never marks a file as successfully exported. An app's plugin
   code is never synced: no copy sends, takes or deletes a path under a line
   of `svrngs-core/src/never_synced.txt` (Obsidian's plugins, themes and
   snippets first), at any depth, ignoring case (`SyncPath::never_synced`,
   applied once in a step to what it held, walked and was placed), since a
   member could plant code that runs on everyone's computer. Stopping a folder
   (`share --folder <dir> --stop`, or the home page) is this computer's
   alone: it takes the directory out of `synced.json` and ends its loop
   between steps, writes no act, deletes no file, and keeps the directory's
   kept state, so sharing again sends only what changed. A step whose
   directory is gone, or on another device than the one kept when it was
   shared (`synced-<group>-<folder>.device`, an empty mount point's), is
   refused, looked for again within 15 s, walked whole and watched again
   once back, and said on the home page
   (`vanished` in `/v1/groups`): an unplugged disk is not a delete of every
   file in it, whatever their number. A file leaves a disk only for a change
   that counts: while a writer's lines wait on lines this copy lacks (a cut
   that arrived ahead of them, `Admission::awaiting`), none of that writer's
   files is deleted there; during that lag, a copy beside that writer's
   version may hold the path until their lines arrive. A path's change
   goes once the path has stayed as found for a second (`STILL_FOR`), so a
   file still being written, in place or under a temp name renamed into
   place, is never recorded part-written and goes about a second after its
   last write. A version of a path taken in the last minute
   (`path_window_secs`) waits on the disk until that minute ends and goes
   as one, and a path never still for a minute goes anyway, so a file
   appended each second is at most 60 acts an hour (`folder::pacing`). A
   delete waits only to stay gone a second, never for the window, so a
   temp name recorded and renamed away leaves the others as soon; it follows
   a version that waited, so a path writes at most two lines a minute. A computer paced in the group
   (`Paced`, below) leaves every change on the disk and sends the folder's
   changes as one act when the hour allows; nothing is queued in the
   record. The folder's row on the home page says which (`waits` in
   `/v1/groups`), and This computer says when it writes there again
   (`paced`); Give skips a copy while paced. Emptying a folder leaves its
   directory, so it syncs as deletes. Every path with several versions is listed on the
   home page (`conflicts` in `/v1/groups`), whatever the file's type, with
   Keep this one and Keep both: one act this computer writes as its person
   (`Folders::keep_versions`), served on the home page's own origin alone, never
   on the members' protocol. Keep this one writes the chosen bytes at the
   path and deletes every other version; Keep both makes each copy beside
   it a file of its own. Nothing merges, and the conflict's name is
   unchanged, so every release's copies agree.
   The bytes move by iroh-blobs: a computer serves one blob per get, and a
   hash only to a dialer standing in a group whose folder, or an app, placed
   it there, never a get of many, and tells what it holds of a hash (an
   observe) only to whom it would serve it (`folder.rs` `provider`), and fetches
   what it lacks a part of 512 KiB at a time, from several members at once,
   each part from the least busy that holds it, passing over a holder that
   does not answer within 3 s (`swarm.rs`); who is taken as asleep is decided
   once (`ASLEEP_FOR`), and who stands where is the round's
   (`Host::standings`). A file no member gave waits, and the home page says
   whose computer it is still only on and how many (`waiting` in
   `/v1/groups`, `Folders::waiting_in`), a register that cannot be read said
   as that, never as nothing waiting; a disk's own failure is not counted.
   The index is the record, not
   iroh-docs, whose namespace would be a second decider of who reads. A
   group whose record cannot be read stops its folder by the group's name,
   never read as placing nothing; a kept state that cannot be read stops its
   directory the same. The store keeps what the folder's layout places and
   no more, made durable before the kept state names it. Watching a member's
   films stays their lent Jellyfin's: a folder is synced, not streamed.

**Many people, one library — first class, not an edge case.** Three friends
in three homes on Sam's library at once is the normal evening.
- *The upload is declared.* The lender states it (`svrngs share --upload
  <Mbit/s>`); the door divides it evenly among the people a lend counts,
  and tells each request its share in `x-svrngs-declared-share-bps`, as a
  declared figure. A lend that declares none is told no share.
- *The local network is guessed.* iroh says nothing of it, so a viewer whose
  path is a private, link-local or unique-local address is taken to be in
  the lender's home and not counted, and the trace says it guessed.
- *Transcoding is the app's.* Nothing in svrngs asks a service for less.
- *Too many at once.* How many a lend lets in at once is its lender's
  choice, and none chosen lets in everyone in its groups: no number stands in
  for one nobody chose. Its lender sets, changes or clears it on their home
  page or by `svrngs share --limit`, and the door takes it at its next
  request, with no restart. A person counts while a request of theirs is in
  flight or within 30 s of one (`door/limit.rs`, `WINDOW`); nothing queues.
  Past the limit the door refuses with its reason in a person's words, the
  figures, and that the number is the lender's to change. Its lender's own
  person is counted on it and never refused by it: they are let in past the
  limit, and others share what is left (`door::mine::ask`). While its lender
  keeps a hold on it ("I'm using it") with a limit above 1, the limit others
  share is one fewer, and a change that would make it a pause asks first.
  A house that agreed a lend rule narrows this through itself: a member it
  doesn't name and a guest it closed to are refused, and the lender's own use
  is never its to narrow (`door/house.rs`). Its number of people at once
  counts only those that house let in, on the lender's Wi-Fi too; the
  lender's own number still counts everyone away from it. Each use holds its
  place (whose, at home or away, through which house) until it ends, so one
  person's use through one house or at home never stands in for a place
  under another number (`door/limit.rs` `At`). A busy house can fill the
  lender's places, but not another house's. Someone refused by the house's
  number is told it is the house's rule and where to suggest a change
  (`door/limit.rs` `Bound`). A page, a raw port and a lend's
  part all ask it in one place (`door/mine.rs` `ask`). The house is read at
  the door's own clock: an entry dated after it is not yet in force. A house
  record canon can't read opens nothing, nor does one that has House rules
  entries while some author's chain is missing an act, which may be a vote or
  a rule; an older answer read two ways shuts only a lend its readings decide
  differently. A rule the house agreed that this computer can't read shuts the
  lend it names, or every lend through the house if it names none, and says
  so; it is never enforced in part or passed over. A visit's longest and a
  house's guests at once are read but not yet enforced.
- *The same room* counts as one person, whoever holds the remote ("The
  room").
- *A large answer that does not change is passed on by its hash.* A `GET`
  answered 200 or 206, 512 KiB or more, its whole length known, ranges
  allowed, and shown unchanging by a strong `ETag`, `Cache-Control:
  immutable` or a `Last-Modified` a second or more before its `Date`, is
  decided by that shape alone, never the app. Beside a member computer's
  first ask that takes a hash, the door reads that person's own answer whole
  into the store, one read at a time a lend, counted as one ask of an app's
  rate; that person's later asks carry a conditional on its validator, and
  an unchanged answer tells their computer the hash and size
  (`door/named.rs`). Two people share only bytes that are the same. The
  copy is held under a tag of its own, `lend/<lender>/<since>/<label>/<hash>`,
  which no group arm serves; a part of it goes, one part a get and never
  over the relay, only to a computer whose person the door would let in to
  that lend now (`named::admits`). The reader places the answer under the
  same tag, one lender to a hash and never one it holds for a group, asks
  only over a direct path to the lender (resting one without 5 s, doubling
  to 300 s), takes the last chunk first, and answers its player's ranges
  from its store (`lent.rs`). Its door names it its seeders: the computers
  it told the hash through the same group. The reader fetches the whole
  answer to the end from its lender and those seeders, each part from the
  least busy that holds it (`swarm.rs`), whatever its player does. A
  holder passes a part, or tells what it holds, by the record check alone,
  at each get: it holds the placement, the lend is listed in its lender's
  list as last read within 60 s, and the asker stands as a computer,
  unremoved, in a group of that listing that the holder stands in too. The
  lists are read every 50 s while a placement is held, never on a get's
  path; one left without the lend ends the placement, and one that did not
  answer keeps the bytes until the day lapses. A browser's key is never let
  on Blobs. A copy is let go 24 h after it was last
  asked, at once when its lend leaves the lender's list or is lent anew, and
  on the reader's when it and the lender stand together nowhere; a layout
  naming its hash keeps it only under that group's own tag. There is no
  size cap yet.

**The room: a lend opened to this WiFi, for any device's own app.** A film
from a library across town plays on the TV in the room, a phone there opens
a friend's llama-server, and svrngs gives the devices on this WiFi reach and
nothing more. Every lend can be opened to it, any app on a port; its words
assume no screen, a TV one device among others.
1. *A device's own app is the client; svrngs gives it reach.* A TV plays a
   lend through the app's own client for it — Jellyfin's own TV app —
   pointed at an address on this WiFi; a phone as the remote is the app's
   own, and a browser on any device is a client too. Nothing in svrngs knows
   AirPlay, Cast, DLNA, a TV, a player or what a lend serves. Old TV
   browsers are not supported.
2. *A computer in the room.* The address comes from a member's computer on
   the devices' network: not from a phone, since a browser cannot listen,
   and not from a public address per lend. Its hop to the library is
   computer to computer over iroh, which can go direct, where a browser's is
   relay-only.
3. *The room is the running node's, turned on per lend.* Its person exposes
   a lend to this WiFi or closes it with the button in that lend's line
   below its group's things on the home page ("Expose", "Stop"; "On your
   network", on This computer, lists what is exposed, each where it is
   served, with its Stop), or opens it with `svrngs room <name>...`, which asks the svrngs running
   here, else the one it starts, at the same loopback route (`/v1/room`):
   the room has one decider (`crates/svrngs-node/src/room.rs`). Each lend on
   is served at a port of its own on this computer's private address,
   decided by its label so it is the same every run, its root its own, in
   one body with the lends' origins on loopback, not a second. It reaches
   each lend as this computer's person, as this computer's own browser
   does: a device on this WiFi is this person's own, and no computer proxies a
   lend for anyone else. It carries what the origins carry: Range, both
   bodies streaming, a WebSocket. The address is the private one the
   outward route leaves from, else the one private address listed, else
   none, said so — never loopback, a wildcard, tailscale's or a public
   address. A lend is kept on across restarts, by its lender's key and its
   name, with the network it was turned on at, told apart by that
   network's router's hardware address; it is served only while this
   computer is on that network, read again every few seconds. A lend of
   this computer's own that it stops lending, by the home page's Stop or
   `svrngs unshare`, svrngs running or not, is turned off here first, by
   the room's owner (`room::withdraw`), so one lent again under its name
   starts off this WiFi until its person opens it again. The network
   is the one the devices beside this computer stand on: when a VPN
   carries its traffic, the one interface beside the VPN's tunnel that has
   a router, never the tunnel, so a café still reads as the café; two such,
   WiFi and a cable, are not told apart and not guessed. Served beside a
   VPN, the room says the VPN may refuse those devices, and to allow local
   network sharing in it; the VPN's settings stay its person's. On another
   network, or one that cannot be read, it stays closed and says why, and
   opens again on the network it was turned on at. Its listener is bound
   by its label alone, so the room opens as svrngs starts, before any
   lender answers; a lend whose lender is away keeps its address, answered
   "did not answer" within the dial's cap, and serves once they are back.
   What is on, when it cannot be read, is said, never taken for nothing:
   the room serves nothing and the page says why until a lend is turned on
   again, which writes it over.
   Anyone on that network reaches the lends on as this person, which the
   page says beside its button and the command when it turns one on; a
   request from off the network is refused, and so is one not addressed to
   the room by the address it says to type, `<address>:<port>` itself: a
   name could be pointed at it by whoever answers for that name. `/v1/room` answers each lend
   on, where it is served or why not, in the one wording the page and the
   command show.
4. *Measured, then told.* What an app's own client for a screen needs
   through the room door is measured before any of it is written. What the
   lender sets lives in `apps/<app>/` (`apps/jellyfin/ROOM.md`), never in
   the infra; anything the door would need is general, or a finding for the
   operator.
5. *The lender's door counts the room as one person*, and guesses its path
   as it does any other. Who in the room asked is the app's to know, by its
   own sign-in.
6. *Sign-in with svrngs; the door's own.* An app that speaks OpenID
   Connect names the lender's svrngs once in its own settings, and the door
   answers it with the person it already tells the app in its headers — no
   program per app, and no consent screen. Nothing is typed, because the
   claims are the door's own: `sub` the person's key, `preferred_username`
   their account, `name` their name, and `groups` `["member"]` or
   `["guest"]`. There is no `email` until mail is real (§ "Sign in once").
   - *One issuer string, exact*: `http://127.0.0.1:<api port>/oidc/<lend>`,
     with no trailing slash, byte-equal in discovery and in every ID
     token's `iss`. It is plain http on the lender's loopback: the traffic
     never leaves the computer, and a certificate for a loopback name would
     need a centre (north star 3).
   - *The front channel* is the lend's own origin,
     `http://localhost:<lend port>/.svrngs/oidc/authorize`. The door
     answers it itself, after the asker is known and after the lend's
     refusals and a person's yes (`--refuse`, `--asks`), and before its
     limit, and never carries it to the app. So a stranger, a removed
     member, or an app without its person's yes is refused before any code.
     It checks
     `response_type=code`, the lend's client, the app's own redirect — on
     its own address, `http://localhost:<lend port>` (or `127.0.0.1` or
     `[::1]`, the hosts by which the door also turns a service's redirect
     into a path), when it does not trust a proxy's headers, or on the
     lend's own origin when it does trust the door's `X-Forwarded-Host` and
     `-Proto` — the scope, `state`, `nonce` and PKCE, and mints a one-time
     code bound to that person, the group the door let them in through,
     the client, the redirect, the challenge and the nonce. The token route
     redeems it only while that group still reaches the lend by the door's
     own decision (`door::reached`: chosen, and the lender standing there) and a
     member's device still stands in it, so a group taken from its audience,
     or the person removed, inside the code's minute is `invalid_grant`; a
     guest's code only while `guest_of` would still let the guest in
     (`guest_admitted`), so a stopped or ended visit refuses it too.
     A guest's code names the guest, never their host. A
     redirect a browser would read as another host's, `//` or a `\` after
     the origin, or one holding a control character, is refused, as the
     door never makes such a service's redirect a path either: both read
     it through one type (`door::LendPath`).
   - *The back channel* is the record API's listener, which answers only
     this computer: discovery, the keys, the token and userinfo, behind the
     guard that lets no page ask it. No listener is added and the trust
     floor is unchanged. `client_secret_basic`, `client_secret_post` and a
     public client with no secret are accepted; PKCE S256 is checked when
     sent and not required; a nonce is echoed when sent and omitted
     otherwise; no PAR endpoint is listed.
   - *What is signed* is ES256 through `ring`, already in the lock: one key
     per lender's computer at `<data dir>/oidc/key.pk8`, 0600, never in the
     record and never synced, the same across a restart so the apps' cached
     keys hold. The JWKS answers the same `kid` that signed, so the key a
     client verifies is the key that signed.
   - *Nothing leaves the lender's computer.* The key stays in the data dir,
     each code in this run's memory and used once, and a token is on no
     wire but the app's and in no record.
   - *Turning it on* is the lender's: the home page, or `svrngs share`,
     creates credentials, not the app's configuration: it prints the issuer,
     a client id and a secret for the app's form, and
     the deviations in the lender's words (plain http on this computer,
     ES256, no email yet). A lend declares its one secret or its sign-in
     with svrngs, never two; a declaration's unknown field is refused,
     never ignored. The client id and secret are made from
     `[A-Za-z0-9-._~]` only, the declaration holding the secret is written
     0600, and the page shows it once (`lend::declare`, `oidc::client`).
     The page and command say app setup is still required, direct the lender
     to the app's OpenID Connect guide and any required plugin, and ask for
     a sign-in test through the group's app list. The issuer is reached by
     the app server on the lender, never the attendee's localhost; a container
     has its own loopback. App-specific setup stays in `apps/`, including
     Jellyfin's plugin fields and login button in `apps/jellyfin/README.md`.
     A saved client proves no successful app configuration or sign-in.
   - An app whose page script navigates to the authorize address itself is
     not served (SIGN_IN_WITH_SVRNGS §8 10): the address would be the
     viewer's own machine. No program per app stands beside a lend: the one
     the well-known table named retired with its row (`oidc-retire`), so a
     kind is a port or its lender's word alone.

**A chat's door is the group's link.** A person posts the link where they
talk, as they post any link, and it opens the same from Discord, iMessage,
WhatsApp, Slack or Signal. svrngs's part is the link previewing as an
invitation — a title and a description on the group's page — with the token
in the link's `#` part, which no chat's preview fetches, so the preview
names no group and carries no token. No package per chat, no bot, no
commands; the core never knows a chat exists.

**A relay anyone runs.** A phone's every byte crosses a relay, a browser's
iroh being relay-only, so a group need not lean on anyone's: `svrngs relay
<name>` serves iroh's own relay server from the svrngs binary — the one the
computers that dial it are built with — at `https://<name>/`, on TCP 443 and
80 and QUIC address discovery on UDP 7842 (`crates/svrngs/src/relay.rs`). Its
certificate is Let's Encrypt's, asked and renewed by the relay itself and
kept in `<data dir>/relay`; `--staging` tries a name first. HTTPS at a name,
never at a bare address: iroh-relay's ACME client orders DNS names alone. On
a local network with no internet, where no certificate can be had, an
unlisted `svrngs relay --at <address:port>` serves the same relay over plain
HTTP with no certificate, as the tests do; what crosses it is still iroh's
end-to-end encrypted QUIC, a phone's page cannot use it (a browser refuses
plain HTTP from an HTTPS page), and it admits as below. By default it
lets through only the computers and phones that stand in a group its
computer holds, read from the record on disk and asked again on each
connection, each refusal traced, and a lend's worker for the group's
lends (self-host). The worker dials from a key of its run, which stands
in no group and which the pass's holder names in a link ("Lent apps",
call 6), so the token it presents at the relay's handshake is the pass
and that link (`pass.rs` `presenting`); with no link it is the pass
alone, from a worker dialing as the holder itself. The relay admits the
pair by the call the lending computer's door makes, Eudoxia's
`authority::resolve`, for the pass's own app — the pass signed by the
person it names and live, held by the dialing key or by the holder whose
link, live and no wider, names it — and then the person stands in a
group held here, read as their own key's is (`relay.rs` `pass_holds`), or
is a guest there whom the lend's door would let in: the door's own
`door::as_guest`, a key no group held here removed and a visit held here,
live and opening that lend at its host, the computer the pass's label
names (`relay.rs` `guest`; "A visit takes one of its host computer's
slots", §6). A relay reads no lend's declaration, so whether the lend is
a port's and lent to the visit's group, as for a member's lend, is its
door's alone. So the relay and the door have one rule for a pass, a
group's own relay need not be `--open` for its members' lends or its
guests', and it lets through only keys the door would take as that
person. A computer in no group is refused the
verb, and one whose groups cannot be read is refused as that. `--open` lets
everyone through, each held to the share: 125,000 bytes a second, about a
megabit, with an 8 MiB burst (`SHARE_RATE` and `SHARE_BURST`). The numbers
come from measurement: an AI answer passes whole (0.057 Mbit/s), a first
open fits the burst (Jellyfin's 2.11 MB brotli, 5.66 MB decoded), and a
film (3.73 Mbit/s) is held once its burst is spent, by the shape of the
traffic alone, with no list of apps. A computer the relay held answers a
large request that came over it — a range, or a body over the burst —
with 429, `x-svrngs-refused: share` and words in the lender's name
(`door.rs` `over_share`, `spent_words`), and its home page says the day.
Nothing over a direct path or a group's own relay is refused, and the
refusal holds until the connection to the relay ends of itself: iroh
1.6.0 cannot remake one, and nothing may clear it silently. Only the
commons' relay is held; a group's own, and anyone's, is not. At a name the
relay serves its counters on loopback (`metrics_addr`) and logs at warn,
so a host's capped journal keeps what went wrong and never the debug
decisions' keys and addresses.

The stock iroh-relay 1.6.0 binary carries a group too, served over HTTPS
at a name whose certificate a public authority signed (computers trust the
public roots alone): `svrngs relay` is that server with group-only
admission and its own certificates; a bare one admits whoever finds it.

**Where a computer meets its groups.** A computer meets at its groups'
own HTTPS relays while they answer, at the build's fallback while they do
not (or when a group names none), and at n0's public relays, the emergency
behind ours, only while neither answers, decided in one place
(GROUP_RELAYS §7, the operator's "Tiers", 2026-11-02; the relay-fallback
charter: a browser with only the published page's policy reaches a
computer only through a relay it may take; RELAY_COMMONS 1-2; self-host:
a plain-HTTP own relay, which a page cannot take, stays behind the
build's). Every link carries the build's fallback beside the group's own,
so a phone can open the group whichever tier the computer was met at
when the link was made. Its own are the relays its keeper names in its
record by a `Meets` act (§6), made with `svrngs new <name> --relay <name
or url>`, once for each; `svrngs link <group> --relay <name or url>`
replaces them later, while svrngs runs or not, keeper only, and the new
link carries them. The build's are one of a closed set,
`cli::MeetAt`: n0's relays with n0's address lookup, or svrngs's relay at
`https://relay.svrnme.sh/` (`cli::DEFAULT_RELAY`) with no lookup. The
emergency is always n0's public relays, which the build names as it names
its own (`tiers::behind`, `relay::n0_relays`), so a build that names no
relay of its own has nothing behind it, and a relay of n0's is never a
group's own, a link's or a file's, a link minted before the operator's
switch included. The build ships one, `cli::SHIPPED`: svrngs's, since the
operator's switch (PLAN §2), and it is every group's fallback, named in no
record, so the switch moved every group at once. The three tiers are a
type, svrngs-core's `relay::Meeting`, made only by `Meeting::of`, which
always carries the build's; `Meeting::decide` is the one decision, and
svrngs-node's `tiers` the one place it changes the endpoint's relays.
svrngs asks the tier that comes first itself — the group's own HTTPS
relay when a group names one, else the build's fallback — every
`tiers::ASKED_EVERY`, 10 s, each within `ANSWERS_WITHIN`, 3 s, and moves
the endpoint on its answer, since iroh's report stops probing once a relay
answers and would never see one come back; at that tier, the answer is
whether the endpoint is registered there — its home relay connected,
iroh's `home_relay_status` — within `REGISTERED_WITHIN`, 5 s, since a
relay may take a connection and register no one, as a captive portal does;
at the others, it is whether the first tier answers the ask, since the
endpoint holds it not and a registration there says nothing of it. One
never registered at is left at the first ask that finds it so, the next
move there held off 1, 2, 4 asks and on, to `HELD_AT_MOST`, 30, until one
registers; one reached, once `LEFT_AFTER`, 3, asks in a row do, so a tier
that blinked is not left while iroh waits to dial it again.
"Check the connection" on the home page is for someone who cannot wait:
`POST /connection` asks the first tier once, leaves it at once when it does
not answer, fires a round and says on This computer what happened — which
tier answered, or which this computer moved to, once this endpoint is
registered at the one it left for; an answer moves nobody. The
door's line for each request let in names the relay that carried it, none when
it came direct, and `tiers` says at debug why this computer is at it. One
endpoint serves every group; when the first tier is silent svrngs asks
the other of ours, and holds n0's only while neither answers. A dial to a
member reaches the group's own tier and the build's, and the relay the
record names for it, whichever tier this computer is at, since iroh
dials a relay its endpoint does not hold (`crates/svrngs-node/tests/
relay_tiers.rs`); a member met at n0's is dialled at the relay its record
names for it. A link carries
at most two relays, the computer's home first, else the group's own
first, and beside it the build's first, or the group's own when the home
is the build's (`Meeting::carried`), so a phone's page dials them and asks
no lookup; n0's is never carried, since a link names the build's, which
every page may reach. `svrngs link` and the home page each wait for the home first, up
to `ONLINE_WAIT`, 10 s, so a link made as svrngs starts names the relay it
comes to be met at; one that reaches none in that time makes the link
anyway. The page takes every route the link carries that its own policy
allows — under `connect-src 'self' wss: https:` a plain-HTTP relay is none,
and is never tried — and dials the issuer through all of them at once, so
a route that is stalled or cannot reach it does not delay one that
answers; the connection that wins is the issuer's key, so a route is
chosen only after reaching it. A page no relay of which answers within
`dial::LINK_WITHIN` closes its endpoint and says the computer did not
answer, so no dial is left running, and its next dial, or a lend worker's,
binds again. Each change of tier and of home is traced,
and the home page says when, and why, a group is met the backup way — its
own HTTPS relay not answering, or naming none a page may take, or n0's
while none of ours answers. A computer that reaches none of its relays
in 10 s says which it tried, and goes on trying.

**At home a phone goes direct**, on a network the lender enabled. A
film's bytes need not cross a relay when the phone and its lender share a
Wi-Fi: the lend's endpoint offers the lender a WebRTC path on the dial it
already holds (`Alpn::WebRtc`, `webrtc.rs` `OFFER_ROUTE`), naming the lend
worker's fresh endpoint, and the window holds the channel, since a worker
has no `RTCPeerConnection`. That endpoint's key is made for the attempt and
named by the holder's link, so it presents the pass and that link at its
relays, as the run's own endpoint does (`web/src/lib.rs` `direct_start`):
a group's own relay admits it by them for the relay leg beside the channel
("A relay anyone runs", above). The offer is answered only to a dialer
holding a live pass for a lend this computer lends
(`door::holder_of_offer`), only while this computer is on a network its
lender turned direct connections on for from the home page
(`webrtc/direct.rs`, by the router's hardware address), and only with a
private address there (`network::pick`): the socket binds there, never at
the outward route's address, with host candidates alone, no STUN and no
TURN. Knowing the network guards against opening on another by accident;
it is no firewall. Else the offer is refused without a socket, and the
phone stays on the relay. At most four peers are set up at once, and a
socket closes on setup timeout, the session's end, 30 s with no
datagram, or a change of network. iroh takes the path with the relay as
backup, and nothing above iroh changes. A path is given up after 3 s of
silence with a 1 s keep-alive (`webrtc/paths.rs` `PATH_IDLE`), so a
phone that leaves the Wi-Fi falls back to the relay and a film finishes.
A page that loads once its path is given up offers another
(`web/src/lib.rs` `Direct::on`), so back on the Wi-Fi it goes direct again;
the old endpoint closes once nothing rides it.
Cellular is never direct, and meets the share.

## 4. Domains, and the fork

| Domain | What it owns | Meets svrngs by |
|---|---|---|
| **svrngs** | the record, the node, the doors, the command, plain words, reference apps, demos | — |
| **chats** | nothing of ours: a person posts the group's link where they talk (§3, "A chat's door is the group's link") | the link |
| **apps (rngapps)** | anything served on localhost; app-specific code lives only in `apps/<app>/` | the surface in §3, and nothing else |
| **sovereign (svrn)** | local AI on a member's computer | its OpenAI-compatible endpoint on loopback |
| **commonwealth-ai** | the mesh for one owner's machines, and the ring code svrngs forked | nothing at runtime; `scripts/ports.py` pairs each forked file with its original |
| **Corrosion** (superfly/corrosion) | Fly's CRDT SQLite, which an app's database learns from | nothing at runtime; each function forked carries `ported from superfly/corrosion <path>@<commit>`, which `scripts/ports.py` pairs with its original beside commonwealth-ai's |

**The fork.** svrngs owns the group's code, forked from commonwealth-ai's
ring slice at `e1a43bcd2`: the record (`commonwealth-rail-core`), the
journal (`commonwealth-rail` and `oplog`), ring sync and its route
(`commonwealth/crates/commonwealth-rails/src/ring_sync`, `ring_routes.rs`),
the sync bodies (`sovereign/crates/sovereign-peer-wire`), the dial-by-key
tunnel and the accept loop
(`commonwealth/crates/commonwealth-transport/src/iroh.rs`,
`mesh-reach/src/guest.rs`), and the rail routes an app writes through
(`rail.rs`). What each upstream piece became — forked, replaced, or left
behind — is each unit's inventory, PLAN §4. How a piece comes over:

- **Behaviour kept first, then changed.** A piece lands with only the edits
  it needs to build here — paths rewritten, a small dependency inlined, a
  test re-asserted without a crate we do not carry — each named in its
  commit and in `docs/ARCHITECTURE.md`. Its edition, rustfmt policy and clippy
  allowances stay upstream's, and every source file carries `ported from
  commonwealth-ai <path>@<commit>`. Behaviour changes only in later commits
  (ARCH 2), so a diff against upstream shows what svrngs changed. Where
  upstream code is tied to something we do not fork — the mesh — the tie is
  cut in the commit that replaces it, which says which lines changed
  meaning.
- **A fix shows its twin.** commonwealth-ai keeps `rail-core` for its work
  plane and the door for its mesh. The two systems share no wire, so the
  copies are a fork and may diverge; `scripts/ports.py` lists each pair and
  whether the original changed since — "unchanged" means upstream has not
  moved, not that the fork still matches it — so a signing fix on one side
  is seen on the other.
- **The arrow points one way.** svrngs links no commonwealth-ai or sovereign
  crate (`scripts/lean_check.py` refuses them from `Cargo.lock`).
  commonwealth-ai's ring-facing code — `ring_cmd`, ring-doc, ring-runtime,
  `ring_shim.js`, the phone's ring shell — retires as svrngs replaces each
  piece (its `docs/RING_SPEC.md`, retirement list).

## 5. Code

| Crate | What it is | State |
|---|---|---|
| `svrngs-core` | the record: acts, admission into one order, membership, the sync digest; and everything a browser's page must spell as the command and the node do — a link's token, the ask and the redemption, the protocols' names, a relay's URL, a lend's label, the pass, and a sign-in token's claims and signing input. `no_std`, so the compiler refuses filesystem, clock, network and threads; time and keys are arguments | none |
| `svrngs-runtime` | the only owner of each group's journal on disk, its projections and its writes: the journal and its write index, the open-journal map, the register's standing | the journals |
| `svrngs-node` | the adapters: sync and its route over iroh; redemption; the loopback record API and its live lane; the member door, its limit and shares, its sign-in with svrngs and each person's choices; the list of what members lend; each lend's origin on this computer; where this computer is, and on which network, by its router's hardware address; the room, each lend on it served on the network it was turned on at; the home page; the lender's sign-in key and its JWKS | each lend's declaration and secret, and each person's choices for it; who is using each lend now; each lender's sign-in key; the lends on for the room, and the network each was turned on at |
| `svrngs-web` | the page's dial, wasm only, in `web/` with its static shell, drawn as the home page is ("The pages draw one way", below), and a workspace of its own: a browser's endpoint dialling a group's computer by key over a relay, HTTP over the dial, joining, and the worker that serves each lend at its own origin with a pass | none: the page's store holds the key, sealed; a lend's origin's store holds its pass and its cookies |
| `svrngs-kx` | the page's key exchange: ring's rustls provider with the hybrid group X25519MLKEM768 offered first, in Rust alone, so it builds for a browser; a crate of the workspace, which `web/` takes by path as it takes `svrngs-core`, so its tests meet a computer's group natively | none |
| `svrngs-contract` | the app contract's names, made from `contract/svrngs.yaml`, its one home: the headers, routes, refusal words with their statuses, rule a lend's answer at a page is rebuilt by, and a struct for each answer's fields, which the node re-exports and the pages read as `contract.js` | serde |
| `svrngs` | the command and the process: `new`, `join`, `link`, `share`, `unshare`, `room`, `remove`, `handover`, `leave` and `relay`; the bare command runs the node for every group this computer holds and prints where the home page opens | a device's keys; each group's seed |

Every dial the transport makes to a member's computer, and a phone's page's
to a lender, is given up when not answered within 4 s, the slowest working
dial measured times three (`dial.rs`, which the page compiles too), so a
person is told an asleep computer did not answer then, not after iroh's 30 s.
The group's page, its read answered by no computer, says so, keeps the tab's
hold on the group and reads again 5 s on until one answers (`enter.js`
`failing`), so a computer that wakes, or is slow under load, is reached
without a reload; a refusal is said once and not asked again. A joiner's dial to the computer its link names waits as iroh does. A phone's
dial is held only while the computer sends something within that time, a
keep-alive each second, and a request on a dial that falls silent is not
dialled again. A dial a request or a socket failed on is let go, so the
next one dials the computer afresh once it answers again (V1.1.3,
svrn-docs `rings/demo/runs/doc/2026-10-20/found/`). Every request to a member's computer is a stream of the one
connection kept to it, read whole within 10 s, and no port on this
computer's loopback reaches another computer's door. A round counts each
member apart by how its exchange stopped: reached, refused, asleep (its
dial not answered within the cap), late (its answer not whole within the
10 s), unreached otherwise, or stopped here by this computer's own
journal, which is never a member asleep.

Every connection between two devices is iroh's QUIC, and each end proves its
Ed25519 key in the handshake. The key they then share comes from a hybrid key
exchange, X25519MLKEM768, when both ends offer it, and from X25519 when one
does not, so a device not yet upgraded still connects. A computer offers the
hybrid first from rustls's aws-lc provider (`guest.rs` `crypto_provider`); a
phone's page offers it first from `svrngs-kx`, on both of its endpoints
(`web/src/lib.rs` `bind`, `direct_start`). The group a handshake settled on
is read in one place (`dial.rs` `kx_group`, which the page compiles too) and
traced at debug: by the dialing and the answering computer (`kx=`), and by
the page for its dial through a relay and each dial of its direct path
(`LAYER tls/kx`). svrngs's HTTP client and `svrngs relay`'s certificate stay
on ring (`http.rs`, `crates/svrngs/src/relay.rs`), as does the sign-in key,
and ring is what a dependency gets when it asks the process for a provider
(`cli.rs` `answer`).

Held to `docs/principles/RUST_ARCH.md`: types encode the domain, ownership
encodes the architecture, I/O lives at the edge. Parse, don't validate;
closed sets are enums; one writer per journal, and no shared mutable state;
a trait only at a real boundary; `thiserror` in the crates, `anyhow` only in
the command and the app. Every decision branch traces at debug. New code is
held to these from its first line; forked code is held to them as it becomes
ours. Upstream's shape stays until a change replaces it: the node's map of
open journals sits behind a `Mutex`, which an actor per journal replaces.
No `unsafe` but one function's: every product crate root, Keeper's
included, denies `unsafe_code`, so the compiler refuses any other, and the
one function allowed it asks a Mac's libproc whose sockets this account's
processes hold, and Windows's IP Helper, process and token calls and
Toolhelp the same (`svrngs-node` `uid.rs`, `sys::kernel`), each condition of
each call said beside it; `lean_check` refuses an exemption anywhere else. This
holds svrngs's own code, not its dependencies.

| Invariant | Held by | State |
|---|---|---|
| Same acts, same state: a group's state is a pure function of its set of acts, and of its seed, which its namespace hashes (`Seed::id`) | svrngs-core is `no_std`, and `lean_check` keeps it so; an adapter reads a group only through the runtime's queries (`admission`, `standing`, `invite_for`), since the journal is crate-private to svrngs-runtime; and it reads an admission only as a fold made in svrngs-core (`Admission::membership`, `Admission::invites`) or as `wire()`, the admitted acts in their order, which an app reads serialized and the door's group read borrows as `Wire`'s slice; `Admission` is their one trusted origin, since a `Wire` anyone builds around a slice proves nothing | holds for every adapter; `wire()`'s JSON can be parsed back into acts, and no gate refuses that; inside the core, the projection of the interpreter's facts still sorts the counted acts by time, for visits and relays |
| No act, no effect: nothing that cannot be undone to a group happens but from an act in its record. What is one computer's own — its keys, its lends and their secrets, a person's yes and stop to them, its folders' kept state, an app's blob and its lifetime — is kept in that computer's files (the State column above) and never in the record; a lent service's own state is its own, and the member door only carries a request to it | a store appends only `Authored` lines, which only `commit` makes after a `Command` decided under the write lock; a peer's lines enter by `ingest_all` unjudged, and every fold judges them; nothing deletes a line, and a `Seal` an older build wrote is held as an act that does nothing; what follows an act is written after it and driven by its writer: a cut told to the computers it cut, a leave told by the leaver's round until each computer answers | every act this computer signs goes through `commit`, a peer's through `ingest_all`; the journal's `append` is a test fixture |
| Both | the core never depends on the node; the clock, randomness and locks live only where an adapter holds one (`clippy.toml` bans them; each site carries `#[expect(…, reason)]`, which fails once the site is gone) | holds |

One property test stands behind every fold: permuting or duplicating
`admit`'s input changes nothing. A decider's contract is given / when / then
rows.

**A journal change tells its consumers once.** Node startup installs
`RingRail::on_write` before startup writes, telling both the group's folder
application and the sync round. A non-empty commit or fresh peer ingestion
tells it; a refusal, successful no-op or duplicate ingestion does not.
Handlers never need a second call to announce their writes. Explicit
connection checks and a door's ask for a round still wake it without a write.

**Two gates keep the apps out of the infra.** Every app lists its own nouns
in `apps/<app>/nouns.txt`, and `scripts/vocab_check.py` refuses any of them
in infra code — comments and tests apart, where an example is fine. So the
infra never learns what a film, an expense or a crush is. And the canaries
run against the infra in `scripts/check.sh`: a change that serves Jellyfin
and breaks one fails the build.

**The canaries**, each a small app in `apps/` using only §3, and one
number:
- *Money* (`apps/expenses/canary.mjs`, run by
  `crates/svrngs-node/tests/canaries.rs`): no server, all state in the
  record. One computer per person, each writing as its own, a correction
  voids, and every copy folds to the same balances.
- *Events* (`apps/events/canary.mjs`, the same harness): an event posted to
  two groups, another's correction counting for nothing; every copy folds
  to the same event, and the second group's record holds none of the
  first's answers.
- *Conformance* (`apps/web-conformance/`, run by
  `crates/svrngs-node/tests/conformance.rs`): the web carried whole. One
  route per thing a self-hosted app leans on — a page asking for
  `/`-absolute paths, a WebSocket echo, a 64 MiB file read by Range and
  uploaded streaming, its own service worker in a realm of its own, which
  answers none of its pages, frames or workers, svrngs's worker refusing
  `eval`, `SharedArrayBuffer` under
  COOP/COEP, a Host check with an absolute redirect, a cookie sign-in, local
  storage, a script policy by nonce, a post it takes only from its own
  address, a film sought twenty times — lent by two computers at once and
  opened from a computer and a phone, in Chromium and in WebKit as an iPhone.
  Neither lend's cookie reaches the other's requests, no byte holds either
  secret, and a lent page finds no key it could unseal.
- *The ceiling*, a Rust test (`an_idle_round_is_under_the_ceiling`): at 25
  members and 10,000 acts an idle round's digest, its signatures and the
  register are each folded from the journal's tail, never rebuilt from the
  whole journal on each exchange, no digest is encoded, every member's ask
  answered "same", and the round's account of its folds and digests,
  which no load moves, holds that exactly. Its processor time is a reading
  against 0.1 s, never a verdict: the median and the cheapest after the
  first are printed, a warning when over the line
  (`crates/svrngs-node/tests/scale.rs` is the instrument).

WebKit's seeks back to back through a lend are a rate, printed beside the
same seeks straight at the canary, not a gate. Chromium's are a gate on
what happened: the last seek playing again within the hang guard. How long
it took is a reading against 5 s, never a verdict. Tap, a third canary once
named, is not built, and nothing runs it.

**The pages draw one way.** The group's page and the home page each have
one edge it starts from (`web/app.js`, `crates/svrngs-node/src/home/home.js`),
its flows beside it in `page/`, and the parts both draw with in
`crates/svrngs-node/src/home/ui/`: Preact 11.1.1 and htm 3.1.1, vendored in
`web/vendor/` with no build step, and one hand-written machine a page
(`ui/machine.js`; svrn-docs `rings/current/PAGE_STATE.md` §3). The phone's
build copies them beside the page (`scripts/build-web.sh`), and the node
serves the home page's from one table (`home.rs` `served`). The bytes in the
repository are the bytes the browser runs: types live in JSDoc comments,
and `tsc`, oxlint and oxfmt run only in `scripts/check.sh` and by hand,
never in a build. The rules, each with what holds it:
- One store a page owns its state. Views read it and send; they never write
  state, nor the DOM but through Preact. A field, region or message two
  flows claim is refused as the page is composed
  (`web/tests/pages/frame.test.mjs`).
- `step(state, message)` is pure and synchronous: it reads no clock, DOM or
  storage, and answers the next state and its effects as data. Every
  machine's laws run its steps with no DOM (`web/tests/**/*.test.mjs`).
- A machine is a module of its own: its states and messages as
  discriminated-union `@typedef`s, `step` a `switch (message.type)` that
  ends in `assertNever` (`ui/machine.js`), and its effects as data
  (`check.sh`'s `types`, `tsc --checkJs --strict`, and `typed lint`'s
  `switch-exhaustiveness-check`).
- An effect runs at the edge and answers one message, done or failed, with
  why: a rejection, a throw, no io or no answer is the failed message, never
  a quiet idle (`web/tests/machine.test.mjs`). The edge is a page's `io`
  tables and the modules they call (`web/page/dial.js`,
  `home/page/routes.js`), never a view or a step.
- Each region is a closed set of named states, and a message a state does not
  take is refused with why, traced to `window.__lines` (`ui/trace.js`;
  `machine.test.mjs`).
- Each read is counted (`ask`), and an older answer is refused by name
  (`late`; `machine.test.mjs`).
- A page reads again after its own write, when it comes back on screen:
  `visibilitychange`, or on a computer its window focused again
  (`ui/view.js` `onBack`), and on an interval while visible (`whileShown`);
  nothing reloads to draw again
  (`crates/svrngs/tests/pages/`, in `check.sh`'s step `pages`).
- A view is a named component, one a file, named for what it draws, with
  its props a `@typedef`; never a template packed into an object literal.
  A template is broken by hand, one element or hole a line, each condition
  named before the `return`: htm drops whitespace that holds a newline, so
  this draws what one line drew. A component a machine runs is the module
  that names its place (`view = { <place>: Component }`, read by the root's
  `FILES` or the phone's `compose`), so the machine's module never imports
  it back (`import/no-cycle`).
- A name a law imports stays where the law imports it from, so no move
  changes a test (each `web/tests/**/*.test.mjs`'s imports).
- Layers: `page/` may import `ui/`, `ui/` never imports `page/`, only
  `ui/view.js` imports `vendor/`, and no file only re-exports
  (`.oxlintrc.json`'s `no-restricted-imports` and `oxc/no-barrel-file`).
  One URL a module, `?v=<version>` on each, so Preact loads once
  (`web/tests/specifiers.test.mjs`).
- Names a reader follows: `group`, `state`, `message`, never `g`, `s`, `m`
  (`id-length`; a loop's `i` and `_` apart). No comma sequence, nested
  ternary, branchy function or long parameter list (`no-sequences`,
  `no-nested-ternary`, `complexity`, `max-params`). No arrow called where
  it is written, and no local written as a parameter's default: no check
  reads these yet.
- The formatter decides how a line looks (`check.sh`'s `format`, oxfmt at
  width 100, the templates' text left as written), and no formatter-ignore
  comment packs a line. A budget is met by cutting code, never by joining
  lines.
- A comment says why, in a way someone can check: what a person sees, or
  the test that reads it, by its path. A row's letter or a `file@commit`
  alone is not a why.
- Words, ids, classes and element kinds are the ones the browser tests find
  by. The parts are held byte for byte to what the pages drew before them,
  at `19b63b2b` (`web/tests/parts.test.mjs`, `web/tests/pages/before.mjs`).
- The key never enters state: the edge's io holds it (`web/page/enter.js`,
  `acts.js`). No check reads this yet.

**Lean, and kept lean.** `svrngs-core`, the repository and its Swift stay
under the caps in `scripts/lean_check.py`'s `BUDGET`, their one home. Swift
is first-party code kept whole, on a rung of its own between the core's and
the repository's, never counted in either; its comment says
each move, and PLAN §4 the moves before it. A raise is the operator's, and
is asked only after an economizing pass: its commit gives the reason, names
what the pass cut, and says why the rest could not be found in the code
there is. The pass's cuts lower the cap to where they land, so room freed is
never spent but by the operator's choice. The budget counts the source we
maintain that ships, or that builds and releases what ships, wherever it
lives and whatever it is written in: each package the release builds and the
path dependencies it is built with (Keeper and Give among them, though they
sit in `apps/`), each file a binary bundles (as the compiler records what
it read to build them, never as their source is read), the page, the
installers, the packages' files, and the scripts that make the release.
A record missing or older than what it names counts nothing: the check
says it could not judge. `apps/`'s example
apps never ship, and the community may take them on: they are not counted,
nor the check's tooling in `scripts/` or tests. The line is
held where it could slip: no product code names `scripts/`, a release script
finds others only from the root, and `scripts/release.sh build` takes every
file of `scripts/` and `apps/` that neither ships nor makes the release out
of the tree it builds, so a build that reaches one fails. Recorded runs
are not in this repository: each lives in svrn-docs `rings/demo/runs/`,
its driver kept byte for byte so its data reads against it. What a check
or a test runs lives here, beside what runs it: the scenes' people in
`crates/svrngs/tests/scenes/drivers/`, the xenia worlds beside their tests,
the Windows probes in `.github/probes/`.
`docs/ARCHITECTURE.md` maps what exists and changes in the commit that changes
it.

**Words.** The *record* is a group's signed acts; its *journal* is the file
that holds them on one computer; the *register* is the part of the record
that says who is in the group — its `Admit` and `Remove` acts and their
fold. Forked code keeps upstream's words until a change renames them: *ring*
and *namespace* for a group, *roster* for a seed list of members, and names
such as `commonwealth-rail` and `MeshStore` in its comments. Upstream
comments cite ARCH principles by old section number (ARCH §18.1); the table
at the end of `docs/principles/ARCH_PRINCIPLES.md` maps them.

## 6. The record

Signed acts admitted into one total order by `(ts_unix, actor, seq, id)`:
`Record`, `Correct`, `Admit`, `Remove`, `HandOn`, `Accept`, `Authority`
(a recovery's acts), `Invite`, `Relay`, `Synced` (a folder's changes),
`Runs`, `Visit` and `Meets`, where the group meets (`RailAct`,
`crates/svrngs-core/src/lib.rs`). `Correct` voids without erasing. A
per-actor digest lets sync send only what is missing. Each post of an
exchange that would give nothing first asks the member, at `/internal/ring/same`, whether it holds
the same verified lines: a 32-byte hash of the digest and of every verified
line the digest does not cover, a line above a hole or of a key with no
first act (`DigestFold::same`). Only its parsed yes ends the exchange;
any other answer, an older build's 404 or a refusal's 403, runs the digest
exchange, so a cut computer is still told its cut. So copies that agree
send no digest, and a line that verifies is one differing round, as any
write is. Copies whose verified lines agree no longer pass each other a
line that does not verify, as the digest's own shortcut never did; such a
line moves no fold. An offer fills its budget by turns across writers,
each in seq order, so one writer's backlog never keeps another's lines
out; a writer whose next line does not fit sends no more that offer, and
its share goes to the rest (`ops_missing_from_within`). A receiver takes
what it is offered (`ingest_all`): the round's lines in both directions
and `/carry`'s, each judged by the fold, none held back by a rate. An
honest build paces itself at commit (`Paced`, above); a misbehaving build
is not bounded at other computers, and a member who runs one is the
keeper's to cut. Upstream's `Seal`
retired everything its signer wrote before it, on every copy it reached;
here it does nothing. The variant stays so an older journal still parses,
no command writes one, and an app's is refused (`NotAnAppAct`); so do
`Signers` and `Holders`, an older svrngs's cutovers, which nothing writes
now and which move nothing. Forgetting
from the journal waits in PLAN §2.

- **The group decides who is in it.** Who may connect and who is synced come
  only from the group's register — the key that seeds it, and its acts as
  Eudoxia's interpreter resolves them (`admit`) — never a mesh or a list a
  door keeps. The seed is the founder's key alone, bound to the founder's
  name; a group's id is the hash of its seed, so a seed the issuer answers
  for a link proves the id (`Seed::id`). The round, the acceptor, the sync
  route and the door all ask the one standing, so there is one answer to who
  is in a group (ARCH 8).
- **A grow-only set, linked like git.** Each act names its author's previous
  act, inside its id and its signature (`SignedOp::prev`), and one whose
  previous act is not its author's at seq − 1 is a `WrongPrevious` gap; a
  copy holds an
  act only with its parent, so copies converge by union. Two acts on one
  parent are a fork, and forks void nothing: both branches are held and each
  act weighed as itself, and the fork is named, a `SequenceFork` beside a
  complete answer (`crates/svrngs-core/src/admit.rs`). Only a line whose
  signature verifies moves a member's next seq, and the seq audit counts
  every act of a bound signer, so a member cannot leave another copy
  reading as incomplete.
- **Ids cover everything signed.** The id is the whole hash of the
  namespace, actor, seq, previous act, timestamp and body, and the
  signature is over the id (`act_id`, `crates/svrngs-core/src/sig.rs`).
  Every comparison of acts as identity uses the id the content derives
  (`derive_id`), never the `id` a line carries. A line's `v` is outside
  the id too: a line that parses is the act it signs, whatever `v` it
  states, and every copy writes and sends it at the version its act
  derives (`Op`, `crates/svrngs-core/src/op.rs`), so a build that reads
  `v` reads it as its author's did. A computer signs at the
  later of now and one second past the newest act its journal holds
  (`crates/svrngs-core/src/command.rs`), so a member's first act sorts after
  the `Admit` it has seen; writes faster than one a second run the stamps
  ahead of the clock. A computer writes at most `DATA_AN_HOUR` (600) data
  lines an hour in a group, the inert kinds (`Record`, `Seal`, `Relay`,
  `Synced`, `Runs`; `RailAct::inert`, the one match the kept fold reads
  too): a commit of a data act
  past it writes nothing and is refused `Paced` with the seconds until it
  may, counted from the stamps of its own lines of the last hour, which the
  journal keeps (`crates/svrngs-core/src/pace.rs`). Authority acts are never
  paced. Every data line in one command has to fit at once. The wait is
  measured until that many fit. An answer larger than the entire allowance
  has to be split. A line is at most `LINE_MOST` (4 MiB,
  `crates/svrngs-core/src/command.rs`), one exchange's budget, half the
  8 MiB body every build takes, so every line reaches every build: a commit
  that would write a longer one writes nothing (`Refused::TooLarge`). A
  line an older build wrote longer still reaches this build, which reads a
  sync body or an answer up to `READ_MOST` (64 MiB, `peer_wire.rs`).
  That number and a folder
  path's window are each computer's own, in its `bounds.json` (`node.rs`
  `BOUNDS_FILE`), the design's when absent; a field that does not read, or
  names no lines an hour, is said at start at warn with the file, the field
  and the value used instead (`Bounds::read`): flow control, so computers
  that differ change no verdict.
- **The kept fold.** A new line that moves no earlier verdict extends the
  fold kept of the lines before it, equal to the fold of all of them
  (`Admission::extended`, `crates/svrngs-core/src/extend.rs`; Eudoxia's
  `Facts::extend`). It is a `Record`, `Seal`, `Relay`, `Synced` or `Runs`
  of a bound key under no pass, naming no other person, its actor's next
  seq after its one newest line, which no held line names, and the
  interpreter counts it. A folder change outside `apps/` extends wherever
  it sorts: the folder's fold keeps each path's heads by entry, so its
  place moves nothing (`Written`, `synced.rs`). A relay, a yes, or a change
  under `apps/` extends only sorting after every act held, as the last
  of each decides. Anything else, and any line of an older group, folds
  the whole set again; so a batch extends only whole. A journal keeps one
  fold and extends it by each line it takes, so a commit decides over it
  and extends it by its own lines, and every reader shares it, never a
  copy (`journal.rs`, `Derived::kept`). The digest extends an actor's
  view by its next line, and folds the actor's lines again only past a
  hole or a fork (`DigestFold::add`, `sync.rs`).
- **A holder writes only what its pass grants.** A line may carry, inside
  its id, the pass that lets its signer, a holder, act as the person who
  signed the pass: a phone's act in an app it opened. It counts as that
  person's, under their standing, only appending its app's own `<kind>/`
  part, the kind the pass's label names (`Label::carried`), and never
  deciding: a holder's `Runs`, or any act of the register, counts nowhere.
  Anything else is `RailGap::Ungranted`, a contradiction, or an absence
  while what it corrects is not held. What a pass lets its holder do,
  reach, write, or have an entry approved, is decided by rules in
  Eudoxia's community profile (`eudoxia-community` `pass.rs`); svrngs
  reads each pass and line for it, signatures verified once per pass, and
  labels each kind's part (`crates/svrngs-core/src/authority.rs`, judged in
  `admit`). A cut covers its key's holders as it covers the key, and
  its `through` names their newest acts.

  A holder's timestamp can't show when it wrote: the app's own code holds
  the holder, so it can stamp any time. So an app's entry counts only once
  its open's approver approves its exact content (svrn-docs
  rings/current/HOLDER_APPROVAL.md, option D; wire version 4, a flag day: the
  group's keeper upgrades first). The group's page mints the
  approver for each open and names its key in both passes it signs
  (`Pass.approver`, in the person's signature). It hands the key only to
  the group's signer, `web/sign.html` at the page's origin, which an app's
  page frames and which runs no app code. Before the worker signs an entry,
  the signer approves it by its own clock while the pass is live
  (`authority::approve_in_open`, `approve_line`): the entry's grant must be one its
  open issued, its time within five minutes of the signer's, its app's own
  part. Approval names the entry's id without its grant (`grant::bare_id`,
  `Pass.op`) and is the approver's signature over the pass and that id
  (`Pass.approval`); `Pass::signed` checks both signatures, each in one
  spelling. So a later delivery keeps its meaning, an entry stamped after
  the pass lapses gets none, and an approval is never a reach pass. A
  leaked approver can still approve, and backdate, within its own pass's
  scope (one person, one holder, one app); the signer refuses once the
  pass lapses. The signer keeps repeat approvals of one entry stable for
  the five minutes, so a newer open can't give one entry two ids.

  New holder entries ship at line version 13. Every group starts cut over:
  admission drops a holder's entry no approver approved before corrections
  can void anything, and a computer refuses one by `/carry`
  (`not_approved`). The keeper upgrades first: the
  protocol is version 5, and a computer answering below it is older
  (`version.rs`). 5 is lending to chosen groups: a list of lends is
  asked with `x-svrngs-version: 5`, and a computer refuses one asked
  without it or below it (403), since an older one would read a scoped
  list as everything lent; `current_version()` (web/src/lib.rs) is the
  value a page sends.
  It is compatibility, never permission.
- **An entry's author is its signer.** A line counts as its signer's
  person, or a holder's as the person its pass names. A line naming
  another person, as an older svrngs wrote a phone's act (`on_behalf_of`),
  counts as nobody's: the interpreter reads no line said for another. A
  yes, a `Runs`,
  counts only from its person's own device and only naming bytes a folder
  act placed at those paths (`synced.rs`, `written`), whenever it was
  written, so a phone person's yes that went through another computer
  falls back to their last own yes, else the app as brought, and their page
  asks once (§3, "What runs as you"). A yes is kept by the person's first
  key (`Membership::person_of`), so one person's yes never runs as another
  of the same name; names are for display, and two of one name are told
  apart by when each joined, "ada (joined 24 Oct)" (`question.js`,
  `called`). Signed before and after: svrn-docs `rings/demo/runs/authorship/2026-10-24/`,
  its design and what a fold costs.
- **Removal has one decider.** Anyone may ask to remove anyone; the group's
  keeper — one person's key, handed on by an act — sequences each request.
  A removed key cannot remove. Every group's history is read by one
  interpreter, Eudoxia's (`eudoxia-community` `history.rs`, through
  `crates/svrngs-core/src/authority/evidence.rs`), from what its lines
  carry, never their times (`admit`). The office passes only when its
  recipient signs an `Accept` of the hand-on on their own computer
  (`svrngs accept`, or Accept it on the home page); until then nobody keeps
  it, and the giver may take it back with a hand-on to its own key. The
  keeper's `Remove` of a standing key not its own is the cut, naming the
  key's newest acts by hash (`Remove{key, through}`), and a person's own is
  their leave (below); anyone else's is an ask, cutting nobody. An act of a
  cut key it does not cover counts nowhere (`RailGap::Removed`); a cut
  naming an act a copy lacks is `UnheldCut`, an absence. A keeper's fork
  freezes the office rather than pick a branch; a keeper's own leave always
  counts and leaves it vacant; a frozen, vacant or unaccepted office is
  recovered by everyone else's yes. A `Correct` voids nothing that moves
  membership. The write side asks the same interpreter whether each line it
  would write counts (`Refused::Uncounted`).
- **A group an older svrngs made changes nothing.** Its seed names no policy
  (`Roster::older`, the one home of that answer). It stays on disk and
  readable, and nobody stands in it (`Standing::Older`; admission names
  `RailGap::Older` and counts no act), so nothing is synced or written for
  it (`Refused::Older`). Its home page entry, the command where it names a
  group, and a joiner opening one of its links each say the same: "Pier was
  made by an older svrngs, so nothing in it changes now. To carry on, make
  it again and invite people by link." (`made_older`). Each computer says
  so at warn once per such group as it starts, and at debug on every other
  read.

  A person removes someone, or asks it, in the command: `svrngs remove
  <name> --group <group>` and `svrngs handover <name> --group <group>` ask
  the node running here (`crates/svrngs-node/src/removal.rs`), which commits
  svrngs-core's `Removal`, a `Remove` of each key standing as that person,
  or `HandOnTo`: removal and hand-on take the one person a name names. From
  anyone but the keeper it is an ask, and the words name who decides. A
  `Removal` the fold would read as the signer's own leave is refused
  (`Own`). The cut is
  told at once to the removed person's computers with what it covers, and
  each removal or hand-on wakes the round, so every other computer holds it
  at once. A cut is told with one selection, wherever it is told
  (`ring_routes.rs` `told_with`): of what the computer lacks, the signer's
  acts through its highest `Remove`, and every `HandOn`, how the fold reads
  a keeper the seed did not name. So no copy holds a cut ahead of an act it
  covers, and copies that hold the same cut agree (#211). From then on each computer answers a removed key only with
  `removed`, "You are no longer in this group", and refuses a pass it
  signed the same; their pages say they are no longer in the group, and a
  synced folder serves them nothing new. **What they already hold stays
  theirs**: removal deletes nothing on their disk and sends nothing back. A
  removed computer that was off as the cut landed is told by the first
  computer it asks to sync, by that selection, and nothing else.
  Everyone in the group sees every removal and every ask to remove — who of
  whom, and when — on both pages, read from the register and written nowhere
  new (`Register::removals`).
- **Leaving a group is a person's own act, and needs nobody's yes.** A
  `Remove` signed by a key standing as the person it removes is the cut, by
  them alone: no new kind of act, one more line of the fold. svrngs-core's
  `Leave` writes a `Remove` of every key standing as the person, the
  signer's own last. A keeper who leaves without handing on leaves the
  office vacant, and the home page says so before Leave; the others
  recover it together. The last person in a group leaves freely, and every
  copy stays with whoever held it. `svrngs leave <group>`, or the
  home page, commits the leave and tells it at once to the leaver's other
  computers; every other computer standing in the group is told it by the
  leaver's round, each round until it answers. A leave goes with the
  leaver's own acts before it that the computer lacks, and nobody else's
  (the operator, 2026-10-21): each computer is asked its digest, the acts
  its answer carries never taken, then sent what it lacks, one budget at a
  time, until its digest covers the leave; one whose digest stops moving is
  asked again next round, never sent the leave alone.
  From then on, on the leaver's computer, nobody stands in the group
  (`Standing::Left`, for any group whose register cut this computer's own
  key, left or removed): no round, sync or lend reaches it, and the record
  API still reads it. An address there of someone's lend says "You left Trip on
  16 Oct", never "nothing is lent here". Nothing on the leaver's disk is
  deleted. Everyone in the group sees "Ana left on <date>" where removals
  show; whether a cut was a leave is decided once, by the fold (`Cut::left`,
  said as `RemovalSaid::Left` or `Removed`).

  Leaving is final from that computer for now: a computer signs every group
  with one key, and a cut key never stands again. So the issuer refuses to
  redeem a link for a key cut in its group (`RedeemRefusal::Cut`, answered
  410), and a computer that left is told, before anything is redeemed, that
  it cannot join again from there yet (`NotJoined::Left`). A phone, with a
  key per group (`web/store.js`), can rejoin. A key per group on a computer
  waits in PLAN §2.
- **Leaving is cheap.** A group's whole state is a directory every member's
  computer holds. A group that goes wrong refounds from any copy, within
  hours, without whoever it leaves out.
- **A link admits each person once.** A link carries a secret, and the key
  derived from it is the key its issuer's `Invite{key, until}` names, with
  the time it lapses, a day on. Redeeming it writes one `Admit` for one new
  key, signed by the issuer and co-signed by the new key (`Redemption`,
  `crates/svrngs-core/src/lib.rs`). A link admits everyone who opens it,
  each once, until it lapses or its issuer closes it.
  - *Only the issuer redeems*, so one computer decides every use, and a link
    works while its issuer's computer is reachable. The interpreter counts a
    redeeming `Admit` only under an `Invite` its signer signed and holds,
    the issuer's open link at the `Admit`'s place on the issuer's chain, the
    `Admit` timed before `until`, and the joiner's consent covering its
    device (`source_redemption_message`); otherwise it counts nowhere, the
    interpreter's reason kept (`Membership::uncounted`). No `Admit` naming no
    `Invite` counts.
  - *A new link closes the old one.* An issuer has one open link per group;
    minting another closes the last from its place in the order, and
    everyone the old link admitted keeps standing. A leaked link is closed
    by sending a new one, with no verb of its own.
  - *The redemption* (`crates/svrngs-node/src/redeem.rs`), on a protocol of
    its own: the joiner, holding only the link, first asks, proving the
    link's key, and the issuer answers the group's id, its seed and the
    `Invite`'s id, the seed believed only when it hashes to the id; a seed
    an older svrngs made is refused there, in `made_older`'s words. The
    joiner then presents a person's name, its new key — the key it dials
    with — that key's consent, and whether a computer or a browser holds
    it, all signed by the link's key; a browser's `Admit` ships at line
    version 4, a computer's keeps version 3's bytes, and one naming neither
    is a computer's. The issuer writes the `Admit` under
    the write lock only when the key does not stand already and no standing
    person goes by the name, so the fold stays the one decider of a lapsed or
    closed link. Every refusal is one sentence naming no group, but a name
    that does not parse, said with why, and a name someone goes by, answered
    `409` with theirs; a key that already stands is answered success and
    nothing is written.
- **A person's name is parsed once, in the core.** Trimmed, 1 to 64 bytes,
  no control characters (`Name::parse`). A `Person` is made only from a
  `Name`, so an `Admit` naming an empty person, 10 KB or a terminal's escape
  codes is a malformed line on any copy, and its key gains no standing. The
  redeem route parses the name before any group is looked at, and the
  command's group and person names are the core's `Name` too.
- **A key per device per group, bound to the person.** Each device keeps its
  own key, since a key shared by a person's devices would fork their chain,
  so a cut in one group touches no other. A person is their first key in the
  group — a seed row's first, or the key a link's redemption binds — so two
  people of one name are two people, never merged. A device link, an
  `Invite` naming the person, counts only from a key standing as them, and a
  key it admits is theirs, asked no name (`Membership::person_of`). Of two
  people of one name, svrngs never guesses which is meant: the refusal says
  when each joined (`Membership::joined`, to the second with its offset),
  `--joined` names one, and the home page lists each with when they joined.
  A computer's one key for every group it holds
  (`crates/svrngs/src/identity.rs`) still departs from "per group".
- **Each computer's relay is in the record.** A `Relay{url}` act, signed by
  the key it speaks for, so nobody says where another is reached. Its newest
  counting one wins, one naming no relay withdraws it, and a `Correct` voids
  none (line version 9). The fold keeps each standing key's relay
  (`Membership::relay`), read by the one parse of a relay a link, the record,
  a person or a peer names (`relay::parse`), without the trailing dot iroh
  writes and WebKit refuses. A computer says its home relay at each round's
  start and once a join brings its admission; with relays and none reached yet
  it says nothing, so starting never withdraws it, and a joiner waits for its
  home relay before that exchange (`ONLINE_WAIT`). Every dial of a member
  carries the relay its group names for it beside every relay its group
  meets at (`Host::contact`); a key held in several groups is dialled by
  the first group naming a relay for it (`node::relay_of`). A key with none named is traced, and with no address
  lookup the transport refuses it before iroh is asked, never dialling it
  blind.
- **Where the group meets is the keeper's, in the record, and a phone reads
  it from the group.** `/people/lends` answers `meets`, the keeper's relays of
  the asker's groups (`null` when a record cannot be read, absent from an older
  computer). The page keeps at most `MEETS_KEPT`, 8, each this page's policy
  takes (web/page/enter.js `meeting`), on its `Group`; a later list replaces
  it, so a relay the keeper took away goes, and no list, or none taken,
  leaves what is kept, since no command leaves a group with no relay.
  Every dial and pass adds them to the link's own relays, which stay the way
  in (web/src/lib.rs `ways_in`), and a lender's dial tries them beside the one
  relay its row names, which may be old; the page's endpoint binds again when
  the list changes. A member's computer that lies can add at most eight
  relays that carry nothing it can read, and none is a way into the group. A
  `Meets{relays}` act names the relays the group meets at beside the
  build's, which no record names; it counts only as the keeper's, as a cut
  does, its newest winning, and a `Correct` voids none (line version 14,
  which a build before it reads as a newer line, meeting its group where it
  did). The fold keeps it (`Membership::meets_at`); `MeetsAt` writes it only
  when the record says otherwise and refuses anyone but the keeper. `new
  --relay` writes it at a group's start, and `svrngs link <group> --relay`
  replaces it later; a keeper's computer names an old group's from the relay
  its file keeps, once (`Host::cut_over`), and until then that file is read
  in its place (group.rs `meeting`). Asking what a link is for dials its
  relays for that ask alone and holds none (join.rs `asked`); a relay `new
  --relay` or a join by a link asked for is forgotten as its group is
  kept, so the record alone decides from then on and a relay the keeper
  took away is not gone back to; while no
  other relay answers iroh keeps the home it has (iroh-1.0.2 socket.rs:1967),
  so the move off it waits for one. No command names an empty set yet.
- **A visit takes one of its host computer's slots** (svrn-docs
  `GUESTS.md` §3, §5). A `Visit{guest, key, opens, until}`, signed by the
  host's computer, names the guest, a key fresh for the visit and the lends
  it opens, by each lender's key (line version 11): only its host computer's own lends lent to the visit's group, as
  the door would open them (`Lend::guests_own`, `reaches`; `redeem.rs` `serve_visit`), since the visit stays in that
  group's record and a lend lent elsewhere is named to its own groups alone (LENDING_SCOPE). Eudoxia's interpreter
  judges it along the host computer's own chain (`eudoxia-community`
  `guest.rs`): it is a visit when the guest's key consented to this host,
  the host is a standing computer, its key was never a member's nor named
  by an earlier visit on that chain or by another computer's consented
  one, `until` is within 48 hours of its own time
  (`VISIT_LONGEST`), and one of the host's slots is free behind it: a
  visit earlier on the chain ended at or before its time, or its Stop
  stands before it on the chain. A hole in the chain makes it missing, and
  a fork of the chain freezes the visits on its branches. There is no cap
  on a group's guests: each computer has its own slots. How many is the
  keeper's: a `GuestSlots{per_computer}`, an office act counted only as the
  keeper's (`SlotsAt`; the home page's One fewer and One more, home.rs
  `POST /slots`), at most `GUESTS_MOST` (8), two while none is said
  (`GUESTS_DEFAULT`; line version 16). A visit names the setting its host's
  computer held when it wrote it (`Visit::under`) and is judged under that
  one, so a lower number refuses new visits and ends none. The commit
  writes no visit the interpreter would not count, so a guest past a
  computer's slots is refused before anything is written (`redeem.rs`,
  `recorded`). The
  consent is the guest's page's: the visit's fresh key signs
  `visit_consent_message`, the host's key and its own (`sig.rs`; the page's
  `consent`, `web/src/join.rs`), and the `Visit` carries it. svrngs checks
  it against the computer that signed the line, so another member's copy of
  a guest's key is refused and takes nothing from the host the guest chose;
  a visit without one counts nowhere. The page cannot know the group or the
  visit's end before the host writes them, so the consent names neither. A
  visit binds nothing, so a guest's key never stands. It ends at its
  `until`, at the host's `Correct` of it,
  their Stop, which another's `Correct` is not, or when the host's key is
  cut; the act stays counted, seen (Eudoxia's `lend::live`). The lender's
  door, on the pass holders' protocol, lets in a pass a visit's key signed
  as the guest, only while the fold says the visit is live and it names
  this lend, which is the host's own, this computer's and never a carried
  app (`door.rs`, `guest_of`; `RingRail::visit_anywhere`). It counts the
  guest as one person against the lend's limit. Each refusal says which of
  those refused it: `ended`, with the end, its time, the host's Stop or the
  host no longer a member; else `closed`. A visit is made by a link in any
  chat: the host's home page asks how long, 48 hours chosen to start and
  nothing longer offered, and makes `<page>#visit=<token>`, a join link's
  token with its secret in the fragment. It is in no `Invite`, since
  redeeming one writes an `Admit`: the host's computer keeps it a day
  (`invite.rs`, `VISIT_LINKS`), and `/visit` on the redeem protocol claims
  it once, judged as an ask is, and writes the `Visit` for the name the
  guest gave and the key their page made, `until` the length from then.
  The guest's page keeps the visit apart from every group (`web/store.js`,
  `keepVisit`), so the link opened again shows it again or says it has
  ended. Every member's home page, and the phone's page through whichever
  computer it reaches (`/people/lends`), lists who is visiting now, by
  host, with until when, from the fold alone (`rail.rs`, `visiting`). The
  host's home page lists their own first, each with Stop, which writes the
  `Correct` as an app's is (`home.rs`, `POST /visits`), only of a visit
  this computer hosts, and draws the page again at the act's own time; the
  phone's page says a guest's Stop is there.
- **What an app places by hash is not kept.** Its bytes are in no act and no
  folder; which hashes a computer carries for which group, and until when,
  is in its running process alone, each kept past its lapse so a get says
  `lapsed`, not `never_held`. A computer stopped before a lapse keeps the
  bytes on disk until it starts again, and its first sweep drops them, since
  a restart carries nothing over: it then says `never_held` of what it
  carried. What lapses is the bytes; a fetched hash's tree of hashes can stay
  on disk, named by the hash (PLAN §2).

## 7. Packaging and reach

Computers first, running the client; phones through the browser for a group
that names a page origin: no install, no store, the same token. Computers
run the node — the `svrngs` process on macOS and Linux — and an always-on
one is the group's meeting point, its port mapped by iroh; relays carry what
cannot go direct. A TV is reached through a member's computer on its network,
never by a page (§3, "The room"). Windows preview and release scope are in PLAN §2, where
the way Keeper would keep a program there is written. A svrn daemon on the same computer is an optional neighbour for
local AI; it holds no group state.

**A phone's apps open apart from its page.** The page a group's link opens
holds each person's key, so no lent app's page runs at its origin. On a
phone each app opens at an address of its own, `https://<label>.<page
host>/`, so the page's host must serve the page at every name under it.
`svrngs new --origin <page>` and `svrngs link --origin <page>` check that by
asking a name nobody made, over https, for the page at its root, then print
where the apps open (`crates/svrngs/src/cli.rs`, `checked_page`). A page at
an address no name falls under, an IP address, or on a host that fails is
refused, the reason saying what such a host must do; a page
address that does not give the page is not judged (exit 3). group.svrnme.sh
does (`scripts/release.sh`), so a group that names ours types nothing
more. The cost: the page's host and the phone's name lookups see which app
is opened, since its label names its lender's key and the app. The host
sends `frame-ancestors 'none'` on every answer but `sign.html`
(`web/vercel.json`), since a lent app is a name under its host and could
frame the page where a person says yes; a host a group names in its place
must send the same. The signer is the one page an app may frame, at
`https:`, the most a static host's header can say for every host: it
answers only a parent whose origin, as the browser sets it, is a lend's
label directly under its own host. The worker adds the signer, at the
address it derives from its own host, to a lent page's frames only where
the app's policy restricts them, and never narrows that policy
(`authority.js` `framing`). An app that restricts frames only in a
`<meta>` policy is a known gap: the worker can't add to it, the signer
can't load, and each save waits for the signer and answers "This app's
page (<path>) may keep out your group's signer, so this wasn't saved." Not
fixed: no app in apps/ does it.

Before an app's origin keeps an open, the signer says whether this
browser's group page issued it. The page seals the approver's seed under a
fresh key W, bound to the open's routing and authority
(`authority.js` `openMessage`), puts the seal in the app's address as the
open's `proof`, and leaves W in a cookie of its own origin,
`__Host-svrngs-<label>`, which the app can't read or plant. On its first
ask, the signer takes the label from its parent's origin, reads that
cookie, opens the seal, keeps the approver in its own store by the label
with the open's digest, and only then deletes the cookie (`sign.js`
`approver`). Later asks need the open to match what it kept, so a newer
open of the app replaces the older one, whose pages are refused. A missing
cookie or record, another app's open, or an older one, each ends in "Open
this app again from your group's page". This needs the page over TLS on a
real name: the browser tests reach `https://group.svrnme.example.com`
through a proxy (`web/tests/page.mjs`), since WebKit gives a frame under a
`<label>.localhost` page no cookie, and Linux's WebKit lets a frame under
`<label>.group.svrnme.test` write none, so the signer's deletion never
took. `web/tests/dev.mjs` serves it the same way for a person working on
the page, in Chrome alone.

**The phone's app adds what the page can't; the page stays the way in.**
Designed, not built: it waits in PLAN §2 until it is resourced, not
before 2027 (the operator, 2026-10-30). The chat link
opens the page in the browser and the person is in, so the app is never
the first ask and never required. It earns its place by four things a page
can't do (svrn-docs `rings/current/ROAD_TO_IOS_GA.md` §2.1):
- it opens a lend in the phone's own app, Jellyfin in Jellyfin, at an
  address a page can't give another app;
- it remembers the person: its key is in the Keychain, where Safari may
  clear the page's (§8, risk 4);
- it goes direct over cellular, where the page is relay-only;
- it keeps a lend playing with the phone locked, where the page's stops at
  the lock (svrn-docs `rings/demo/runs/ios/2026-10-30-observe/README.md` §3).

The app's network extension, an iOS packet tunnel, holds an iroh endpoint
with the person's own key. That key stands as a browser's (`Device::Browser`,
§3 "Joining", call 2): it dials and is never dialled. So the app is no new
kind of device and adds no line to svrngs-core. A tunnel's key admitted as
a computer made its person "did not answer" on the page, since the list of
what members lend dialled it (the same README, "Found on the way").

Each lend the group's people lend is at `127.0.0.1:<port>` on the phone, a
port of its own each, kept so an address saved in another app survives. A
port another app holds is said in the app's words, never moved in silence.
The tunnel stays up by iOS's on-demand rule, so there is nothing to turn on.
The endpoint starts at the first connection to a lend and stops when idle.
Starting it took under 1 s of the 10 s from the switch to a film's first
frame (that README §1), so it is not kept warm. When the phone's link
changes, the door reopens at once, before its silence limit runs out: a
walk off WiFi lost 5.6 s, 4 of them `dial::held()`'s limit (that README §2).

The app's build alone patches iroh and netwatch. It takes the exact crates
from the registry by their checksums and applies the patches at build, so
no vendored iroh is in the tree, and the computers' build stays stock. The
patches:
- netwatch ignores AirDrop's interfaces;
- iroh takes no net report on a link change that keeps the route and
  public address, and reports on the ladder's periodic step, which
  refreshes a direct path every 300 s
  (svrn-docs `rings/demo/runs/phone-replica/2026-10-27/`, its patches and ladder).

The app lives in `phone/`, its own Cargo workspace as `web/` is, since it
holds libc at 0.2.189 for iOS; the Xcode project is under `phone/ios/`.

Its words follow §1's rules: never VPN, tunnel, key, relay or node,
iOS's own prompt the one place "VPN" appears. It has two screens and a
sheet in iOS's own controls (ROAD_TO_IOS_GA §2.3):
- **House**, the lends;
- **This phone**, what can act for you, with the page's words and Stop;
- **the sheet** before iOS's prompt, the first time a lend is opened or
  copied.

It asks a name and iOS's prompt, nothing else: no account, notifications,
location or contacts. No lend opens inside it (App Review guideline 4.7).
An asleep lender, a lend that asks a yes, a refused link and a taken port
are each said in its words and traced. The house gets it by TestFlight's
internal testers or an ad hoc build, since a VPN app on the store needs an
organization's account (guideline 5.4); the store waits in PLAN §2.

**On a computer** each app opens at `http://<label>.localhost:<port>/` on its
own loopback (`crates/svrngs-node/src/origin.rs`). Its port is the record
API's, its person's choice kept in the data dir (`<data dir>/port`,
`svrngs_node::api::chosen`): 7876 on a fresh install, so a lend has one
address on every teammate's computer and an app's sign-in callback is the
same for each; where it last listened on one from before choices; another
by `svrngs port <port>`, which refuses a lend's port, a Connect port and
one another program holds, by name. A bookmark and a program's address
survive a restart. Where another program holds the choice as svrngs
starts, svrngs listens at a free port that run and says so on the home
page and at the command line, naming the holder (`api::bind_or_free`,
home.rs `elsewhere`); it never writes that port to the choice, so the
next start returns by itself. Where it listens this run is `<data dir>/api`
(`api::kept_address`), which every program reading svrngs's address
reads. It listens on
127.0.0.1 and on ::1 at that one port (`svrngs_node::api::bind`), since a
Mac and Linux (systemd's `myhostname`) name `<label>.localhost` ::1 first,
then 127.0.0.1, to a program's lookup, in Python and in Node, and a
program that asks the first address alone reaches nothing else; another program
holding either moves svrngs to a free port that run, as above. ::1 at that port is svrngs's while it
runs, so no other account answers a `<label>.localhost` there: Linux binds
it even while ::1 is off (`IPV6_FREEBIND`), so it is svrngs's as it comes
on; svrngs starts without it only on a computer with no IPv6 at all, on
127.0.0.1 alone, said at warn; any other refusal of ::1 stops it starting
(`api.rs` `listening`, `alone`). On Windows it sets no `SO_REUSEADDR`, which there
lets another account bind the same address (svrn-docs `rings/demo/runs/connect-ports-spike/`). The command,
`install.sh` and the home page say the page's address in one sentence
(`svrngs_node::home::address`). The home page, at
`http://svrngs.localhost:<port>/`, answers only itself — reads from its own
origin, a typed address or a navigation, save what a link is for, which
dials the link's issuer and so answers its own origin alone (home.rs
`asked`), and writes only with its own exact `Origin` — so a lent page, same-site but never same-origin, can neither read
it nor say a yes; it sends `frame-ancestors 'none'`, and
`Cross-Origin-Opener-Policy: same-origin`, so no app that opens it, or that
it opens, holds a handle on it or, in WebKit, shares its process. A lend's
address in a browser that holds no session there, a bookmark of a lend it
never opened, sends the whole tab, a `GET` navigation of a document and
nothing else, to the home page's `/to`, which opens the lend as its own
links do, by a code
for that origin alone, only with the home page's session, and back at the
path (`origin.rs`, `homeward`). Every open comes back once to
`/svrngs-open?kept=<path>` to see the browser kept its session before going
on, so a browser keeping no cookies for `*.localhost` is told so in the home
page's words, never sent round to its redirect limit (`session.rs`,
`redeem`). It is the navigation any page could already make to `/to`, so it
grants nothing new; a frame, a fetch or a form there
is refused as before, and a browser svrngs never opened is refused by the
home page in the same words.

**A computer gets svrngs from the group's link.** On a computer the group's
page gives one line to paste in a terminal, `curl -fsSL https://group.svrnme.sh/install.sh |
sh -s -- '<link>'`, composed in the page from the link's `#` part, so the
token reaches no server. The named invite page is used for joining and
links. The publisher's HTTPS bootstrap verifies the release key's signature
on a manifest that binds the installer and the tarballs it gives it. The
group's page can mirror those signed releases under `get/` for updates. A
release has a tarball of `svrngs` and its sibling
`svrngs-keeper` for each platform
built — macOS on Apple silicon and on Intel, Linux on x86_64 and aarch64 as
static-pie musl binaries with full RELRO
(svrn-docs `rings/demo/runs/hardening/2026-11-18/`), cross-built by zig (cargo-zigbuild)
on mimalloc, since the malloc of zig's musl kept what svrngs freed
(svrn-docs `rings/demo/runs/leak/2026-10-17/`) — beside one `SHA256SUMS`. `install.sh`, POSIX `sh`:
- names the platform and refuses any other;
- verifies the publisher's manifest by a tool the system ships, so a
  newcomer installs nothing first: `ssh-keygen` where the system has one that says it
  verifies (OpenSSH 8.1 or later; a Mac ships no `gpg`), against the release key as the line pinned in the
  script and the release's `SHA256SUMS.sshsig`; else `gpg`, against
  `svrngs-release-key.asc` and `SHA256SUMS.sig`; with neither it refuses,
  saying what to install. It then fetches matching bytes
  from the project's GitHub releases; or, given `--archive <file>` before the link or after
  it (and `--give-archive <file>` with `--give`), installs that file as
  given and asks the page for no sums for it. Whoever already checked a
  release, from its signature, installs exactly that; the page then only
  joins and is kept for links, and cannot choose the program. The release
  kept for `svrngs update` is that file's sum. A file it cannot read or
  that lacks a required program is refused, and nothing is installed;
- installs into `~/.local/bin`, never with `sudo`, and puts it on the PATH
  of the person's login shell when that is zsh or bash, once, in the
  profile a new terminal window reads, and says so;
- joins the link as `svrngs join` does, and keeps the page it came from in
  `<data dir>/origin`, so a group made on the home page gets https links;
- opens the home page with `svrngs open`. svrngs, installed by the line,
  then keeps itself running at login as the person (a LaunchAgent on
  macOS, a `systemd --user` unit on Linux) and puts its opener in place,
  the same code a package's svrngs runs (`login.rs`).

Run again, it updates in place and joins nothing twice. With `--uninstall`
where the link goes, it stops and takes away what was kept at login, the
programs, the opener and the record of what it installed, and keeps the
rest of the data dir and the profile's PATH line, saying each and how to
remove it. Before removing svrngs it points to
**Stop** on the home page, which shows jobs created by Run even without
a group; afterward, it points to reinstalling. Stop leaves the app's
setup and files in place. Uninstall leaves those jobs and their data:
native jobs run their programs directly, while Linux container jobs
need the keeper at their next start or stop (`apps/svrngs-keeper/src/unit.rs`).
The person is named
as their computer shows them: the full name of the account `$USER` names,
else `$USER`. *A founder's line* has the page's address where the link goes:
it does all of the above but join, and the home page it opens is where they
make their group. With `--relay <name> [--open]` after it, it keeps `svrngs
relay` running instead: a LaunchAgent of its own on macOS; on Linux, where
only the system gives ports 80 and 443, it prints a system unit for whoever
runs the server to install as root, and installs none.

**Windows x64 setup.** Every release carries Windows: the release build
pulls the successful Windows build of that exact commit, starting it on
GitHub when none ran, and stops rather than release without it. The
release page offers a PowerShell command only from that build. The preview uses the project's signed release manifest.
The command checks the executable against the release page's SHA-256
before running it. Windows may still refuse it because the executable
has no Authenticode signature. Download location and checksum come from
the release, not the invitation. The command keeps the executable
in `%LOCALAPPDATA%\svrngs`; its `setup` verb holds the setup lock, keeps
the current user's sign-in task and Start shortcut, and uses the existing
join route. The task starts now and at sign-in under `conhost --headless`,
with an empty input pipe so bare `svrngs` runs the node.
Opening svrngs waits for its local API to answer after Task Scheduler
accepts a start, even before the process has its data lock. The task starts
the new executable after a successful update; Stop still ends the task.
The welcome destination is the ID of the group that answered
the join. `home::opened` hands the welcome address and shared folders to
the Windows shell. The update tarball holds the same executable as the
direct download; the release key signs both.

**A computer updates only from a signed release.** `svrngs update`, and the
home page's offer, which makes the same check (`crates/svrngs-node/src/update.rs`
`latest`), replace svrngs only with a tarball whose sha256 is listed in a
`SHA256SUMS` signed by a key built into svrngs, the signature made no earlier
than the svrngs it runs. The page serves the signature beside the sums,
`get/SHA256SUMS.sig`, and it is read before a line of them. The key is the
release key, whose one home is `svrngs-release-key.asc`, or the one a build
pins as hex in `SVRNGS_RELEASE_KEY`, so a fork that runs its own page updates
from its own signatures (`update/signed.rs` `RELEASE_KEYS`). The check is pure
and reads exactly one OpenPGP signature packet of the release key's shape:
version 4 over a file, EdDSA on Ed25519, SHA-512 or SHA-256, a hashed creation
time, and no critical subpacket it does not read. Anything else is refused,
never skipped. The floor is the later of two times, with one decider
(`update.rs` `installed`): when the running svrngs's own commit was made,
which its build compiles in (`BUILT`, the later of `SOURCE_DATE_EPOCH` and
git's time for HEAD; a build that knows neither stops and says so). A
release says its commit's time as `SOURCE_DATE_EPOCH`
(`scripts/build-release.sh`), the one thing that makes the build read it
again, so a commit alone rebuilds nothing; a dev build keeps the time its
build last read, at or below its commit. The other time is the
creation time of the signature its last update was accepted under, which
`release` in the data dir keeps on a second line beside the hash. A release
is signed after its commit, so its own signature passes, and a computer whose
`release` is the hash alone, as `install.sh` leaves it, still takes nothing
signed before the svrngs it runs. A missing, foreign or older signature is
never offered: the home page says, where the offer would be, what stopped,
why and the fix, and `svrngs update` says the same and exits 1. Pacman
checks the release key itself (`packaging/arch`). A release holds svrngs,
which keeps programs running itself, and beside it, under Keeper's name, a
file that does nothing (`packaging/svrngs-keeper`): svrngs 1.14.0 to 1.18.0
put Keeper beside svrngs, and their updater refuses a release without both,
so a computer still on one of them reaches this release by its own Update.
svrngs removes what is beside it under that name each time it starts
(`update.rs` `complete`); what Keeper kept is the controller's by then
(`keep/adopt.rs`), and a lend approved to a program of images Keeper ran
(granted Keeper's unit, or following the program it is named for) is
granted the job svrngs runs it as, once it runs, from svrngs's own
record of the move (`carried`), so it opens with nothing asked. The home
page's Update stops the svrngs running so what keeps it at login starts
the new one. A svrngs that `svrngs restart`
or `open` started by hand, which nothing else starts again, becomes the
new one itself (`update.rs` `replaced`, `cli.rs` `again`): on a Mac and
Linux by exec, the same process and log, its lock and sockets, all
close-on-exec, let go with the old image and taken again; on Windows,
which has no exec, started apart as `restart` starts it. One launchd,
systemd or Windows's sign-in task runs is left to it.
`crates/svrngs/tests/upgrade` holds this: the last release's own test
binary, updated by its own updater from a page signed by a test key both
builds pin, must end with svrngs alone working after one start.

*A computer that keeps apps* needs nothing more from the line: svrngs
keeps a group's apps itself once its person switches on **Lend from this
computer** on their home page. Give's page tells a computer that cannot
keep yet so, with a link to the one other install it needs, Podman
(`apps/give/page/index.js`). `--give`, on the line older Give pages gave,
installs svrngs as the line without it does and says where lending is
switched on. A computer that ran Give's own program (`give keep`, 1.18.0
and before) keeps its apps through the update with nothing asked
(`custody/adopt.rs`): before custody does anything for a group, svrngs
stops that program as its person's stop does, so it copies each app it
keeps, waits for it, and takes it off what runs at login, its unit,
Arch's link or its agent; while it can't,
custody keeps nothing, since a start with no keeping of its own would
remove the volumes that program runs the app from. Then what it kept in
`~/.give` moves into custody's own files, any pod its stop left goes and
its volumes, named as custody names them, stay, and lending is switched
on where it was kept at login, so each app starts again from its own
state and a stop it wrote down is said as custody's. Files alone, left by
a Give no longer kept, are taken up with lending left off. Its person's
yes carries to the card of the keeping that program held
(`custody/yes/<app>` names its act), so the app starts with nothing
asked, and a keeping started since, of a newer version, asks again. A
group's shelf from then names each card by its version alone, its text
kept on each computer that ran it; custody reads such an entry by a text
it holds whose hash is that version, Give's own cards as this build ships
them or the card in any copy of the app in the group's folder, so no card
has to be put on the shelf again (`cards::card`'s `known`). On a Mac custody makes and starts Podman's machine for an app
it starts or keeps that waits on it, as that program did
(svrngs-keeper `machine::ensure`).

A release begins as a commit: its RELEASES.md section and Cargo.toml's
version, and the app contract frozen as its number where it changed
(`python3 scripts/contract.py --freeze`; docs/CHECKS.md, "The app
contract's releases"), pushed. The whole `scripts/check.sh` then runs on that commit on a
Mac and in Linux's gate image (`scripts/gate/README.md`), and each notes
its verdict on it: a whole run, on a tree with no tracked file changed,
appends a line to the commit's note under `refs/notes/checks`, with the
system, the host, the run's start, its exit, each step it did not pass
and each test that flaked (`scripts/verdicts.py`). The gate image's note reaches the Mac by `git fetch
<its clone> refs/notes/checks:refs/notes/checks-<name>`.

Publishing the binaries with the page is the operator's, in two commands
typed as they are, so the page carries its release's signature
(`scripts/release.sh`):
1. `scripts/release.sh build` builds the commit that set Cargo.toml's
   version, though main has moved on (`build <commit>` names another), by
   that commit's own build scripts under the gate lock, in one worktree kept
   from release to release, `../svrngs-release`. Its commit's notes (every
   `refs/notes/checks*`) must hold a whole check from macOS and one from
   Linux that exited 0, with no step that neither system could judge. They
   must also hold a passed `fresh jump walk` canonical group gate from each
   system. A missing verdict names the command that makes it. It refuses a
   commit whose app contract is not frozen as its number, a tree with
   changes of its own, deploys nothing, and saves the tag, commit and
   site publish reads. Windows comes from GitHub's `windows-release` run of the
   commit, which build starts when none passed or is running, and waits
   for; a failed run stops the release (RELEASES.md, "Signing Windows");
2. `scripts/release.sh publish`, the operator's, does every step after,
   each skipped when it is done already, so a publish that stopped is run
   again as it is. It refuses a commit not on `origin/main`, signs into the
   site's `get/` and signs the tag, a version once: a tag that exists stands
   only for this build's commit with its sums signed. Signed means
   `get/SHA256SUMS.sig` checks against the commit's
   `svrngs-release-key.asc` in a keyring of its own; a site signed by any
   other key is refused before its tag. It then pushes the tag, makes the
   GitHub release, and puts that release on svrngs's relay
   (`scripts/deploy-relay.sh --tag`, skipped when `--check` finds the relay
   running it and answering), so no computer the page updates meets an
   older relay. Then it publishes the page, leaving none of the Vercel CLI's
   files in the site, and reads it back: the page's sums, their signature
   and `install.sh` must be what was signed. Then come pacman's packages,
   below, whose script reads the GitHub release back, and last canon's
   areas whose work has ended are closed. The GitHub release,
   once published, starts `release-issues.yml`: each issue closed as done
   by a pull request or commit the tag holds, and the tag before does not,
   goes in the closed milestone named as the release ("V1.22.0"), its
   label `merged to main` swapped for `released`, and is told once where
   to get it (`scripts/release_issues.py`). GitHub closes an issue as its
   fix merges, so the same workflow labels it `merged to main` then, until
   a release ships it: only a fix main holds counts, never one merged to
   another branch. Reopened, it loses the label. An issue closed by hand
   names nothing that closed it, so the run lists it for the operator to
   place, never guessing its release.

Between build and publish, each release records svrngs-db's tests on each of
the four targets it ships, since the gate runs on one computer and the
database runs on all four. They are recorded under svrn-docs `rings/demo/runs/<version>/targets/`,
each with its command and its verdict: passed, failed, could-not-judge or
never-ran.
- macOS on Apple silicon, natively: `cargo test -p svrngs-db`.
- macOS on Intel, under Rosetta: its test binaries, built for
  `x86_64-apple-darwin`. A Rosetta that hangs makes this could-not-judge.
- Linux x86_64 and aarch64: the test binaries `cargo zigbuild -p svrngs-db
  --tests --target <triple>-unknown-linux-musl` builds. They run on a Linux
  x86_64 computer, and in an aarch64 kernel such as a podman machine's.
- Each with the open-files limit raised as `scripts/check.sh` raises it,
  since W1's seeds open more than a login's 1,024 at once.

The mixed scenes run in every whole check, in its `mixed releases` step,
so the commit a release builds carries their verdict in its note. Each is
one group where computers run an earlier release beside this build:
`mixed.rs`, v1.13.3, the last release with no app databases, until it
upgrades to this build; `mixed_record.rs`, v1.17.1, which reads a line's
version. The step first runs `sh crates/svrngs/tests/scenes/last-release.sh
<tag>` for each, which makes the tag's binary in `target/last-release/`,
built once a computer: it is kept by the tag's commit and the tests' key
under the user's cache (`XDG_CACHE_HOME`, else `~/.cache`), which a fresh
`target/` or another worktree copies. Then `cargo test -p svrngs --test
scenes -- --ignored --exact mixed::mixed::chromium
mixed_record::mixed_record::chromium`. A scene without its binary is
never-ran, says which command makes it, and fails the check; so does a
run in which the two scenes did not both run.

publish reads the commit's `cli::SHIPPED` (§3, "Where a computer meets
its groups"): a build at n0's relays they go on with and say so; a build at
svrngs's they refuse while the relay `DEFAULT_RELAY` names does not answer
(`scripts/relay-answers.sh`); a switch they cannot read they refuse. Either
way the relay is given each release: `deploy-relay.sh` installs the tag's
GitHub release, its sums checked against the release key the tag holds, and
builds nothing, so the relay runs the bytes its clients run.

The release's own last step is pacman's package. `scripts/arch-package.py
<version>` reads the GitHub release back, checking it against the release
key and nothing else, and writes `packaging/arch/PKGBUILD`'s version and
sums from it. It then checks the result with `makepkg --verifysource` in an
Arch container, after that check has refused a copy with one sum changed.
publish runs it in the release worktree at `origin/main` and pushes the
PKGBUILD to main in a commit whose message keeps its verdict. Then
svrngs-omarchy, the checkout beside this one, takes its copy by its own
`packaging/arch/bump`, committed and pushed; publish leaves it alone, and
says so, while it holds work its origin does not have.

After them, publish closes canon's areas whose work has ended
(`scripts/canon_close.py --commit`, in the release worktree at
`origin/main`, the commit of `.canon/acts.jsonl` alone pushed to main). A
ruling that lasts for one piece of work lives in an area of its own,
`work.<branch>` or `release.<tag>`; standing rules stay in `repo.rulings`.
A branch's area closes once GitHub has a pull request from it and every one
is merged or closed; a branch with none stays open, since a fresh branch at
main's tip is an ancestor of main too. A release's area closes once its tag
is on origin. Each area is one `canon close` act, and a rerun closes
nothing new. An area gh or git could not judge stops the step, the release
out already, naming the command to run again.

## 8. Risks

1. **The always-on computer is the group's availability.** When it sleeps
   and no other member is online, the group is unreachable.
2. **The keeper is trusted to sequence removals** and can delay or refuse
   one; the exit is refounding.
3. **A media flagship pulls the infra toward media.** The nouns gate and the
   canaries are the guard. Members lend their own servers to their own group;
   svrngs hosts nothing, and its relays carry only ciphertext.
4. **Phone browsers forget, and seek their own way.** Safari may clear a
   site's storage, and the person's key with it, since its sealed bytes and
   the key that seals them are both in IndexedDB; a web app added to the Home
   Screen keeps its own, apart from Safari's, so the person joins inside it
   (§3, "Joining"), and a lost key means joining again by link. The page
   asks the browser to keep its storage (§3, "Joining"); whether storage
   kept so is never cleared is not observed yet. Whether a
   lend opened from a Home Screen web app stays in it, or opens in Safari
   with Safari's storage, is not observed yet. A lend's
   answer is never less than was asked, left for its asker to ask again:
   whatever the file and whoever asks, a range runs to the end its asker
   named, and an answer with no range comes whole, a piece at a time as
   its service sends it. Only the worker shapes a range (`web/lend.js`,
   `bounded`, `following`); the door, and a computer's own address for a
   lend, pass one as it was asked. Chromium asks a film's bytes as an open range,
   `bytes=N-`, and so does WebKit on Linux, which takes the end of an
   answer as the end of the film; so an open range's answer runs to the
   file's end, the door asked for it in parts of at most 2 MiB (`PART`),
   the first 256 KiB and each next only once the browser has read the
   last through: a seek let go of costs the lender's link its first part.
   The one answer shorter than its ask is to WebKit on a phone or a Mac,
   every iOS browser's engine, which asks a film as a closed range to its
   end and asks on from wherever an answer stops: its answer is one part,
   since answered to its end, by a stream that sends nothing ahead of its
   reading, it still read 15-67 MB of it through and the lender sent half
   as much again (svrn-docs rings/demo/runs/closed-range/2026-11-29/). A seek waits for what the lender has sent
   ahead of the page's reading, which over a relay queues below QUIC where
   no abort reaches it: the page's dials let a lender queue 256 KiB on each
   answer (`dial.rs` `QUEUED`), about 2 s at the share for each answer read
   on. Never in all: an answer its reader stops reading, a `<video>` whose
   buffer is full, would hold every other answer on the dial. Through a lend, WebKit still reads each short part in serial 64 KiB
   reads, a round trip each, so its seeks back to back on a phone's link can
   miss 5 s where Chromium's do not.
5. **Most groups meet at svrngs's relay.** A computer meets a group that
   keeps no relay at `relay.svrnme.sh` and asks no address lookup, since
   each computer's relay is in its group's record; a phone's page asks
   none either. Every byte a phone moves crosses a relay unless it is on a
   WiFi its lender turned direct connections on for (§3), so svrngs's is
   the one most groups share — the same centre n0's was, ours now — with
   `svrngs relay` and `svrngs new --relay` the way out anyone can take.
   n0's public relays stay in every build as the emergency behind ours: a
   computer meets at n0's only while neither svrngs's relay nor its
   groups' own answers (§3), so an outage of ours is not an outage of the
   groups. A group's own relay carries a phone's lends too, a guest's
   among them: it admits the key a lend's worker dials from, by the pass
   its person signed and the link its holder signed naming that key, and
   then the person's standing or visit, as the door does (§3, "A relay
   anyone runs"; self-host). And whoever
   serves a group's page serves the code that holds the person's key, its
   bytes unsealed while the page runs, so a group that does not trust
   svrnme.sh serves the page from its own origin. Likewise a lend's own
   pages can read the pass its page was handed and the pass's key, good as
   the person toward that lend and the ones it reads until the pass
   lapses: a lend is trusted as its pinned code (§3, "Lent apps", call 6).
6. **Two copies of the record's code.** A signing or canonical-form bug fixed
   on one side can be missed on the other. `scripts/ports.py` is the guard,
   and it is a listing, not a gate.

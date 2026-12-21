# svrngs releases

## Signed releases

Each release on GitHub is signed by the svrngs release key, whose
fingerprint is `46B4D67C5E6621093BB1AB2B057BF9082AA03CFB`. The release
carries the key itself, `svrngs-release-key.asc` (also in this
repository), a `<file>.sig` beside each file, and the installer,
`install.sh`, with its signature. The release's tag is signed too, and
`SHA256SUMS` also carries an SSH signature, `SHA256SUMS.sshsig`.

The installer checks the release with a tool your system already has:
`ssh-keygen` on a Mac and most Linux computers, otherwise `gpg`. Nothing
has to be installed first.

To check a release yourself: compare the key's fingerprint with the one
above, import the key, verify `SHA256SUMS.sig` and `install.sh.sig`
against it, and verify the archive against the signed sums. Then run the
installer on exactly the file you checked; the link only joins:
`sh install.sh --archive svrngs-<os>-<arch>.tar.gz '<your link>'`.

A package checks its download against the key the same way; a PKGBUILD
names the fingerprint in `validpgpkeys`, as svrngs's own does
([`packaging/arch`](packaging/arch/README.md)). The key signs only when the
person releasing svrngs types its passphrase (`scripts/release.sh publish`).
Signatures began with V1.11.1, the signed installer with V1.11.2,
installing a checked archive with V1.12.0, and the SSH signature with
V1.15.0.

### Signing Windows

For the early Windows preview, the usual release key signs the download
and update archive. The executable itself has no Authenticode signature,
so Windows may warn about it or block it.

Every release carries it, with no step of its own. `scripts/release.sh
build` takes the `windows-release` run on `main` that built the release
commit and passed, or one still running; with neither, it starts one,
which builds the tip of `main`, so then the release commit must be there.
The run builds while the Mac and Linux downloads do, and the build waits
for it, showing its progress. A failed run stops the release and names the
run's page; build again to start another.
`SVRNGS_WINDOWS_RUN=<id> scripts/release.sh build` names a run instead. The
build gives the page the versioned download and its SHA-256 checksum, and
packs the same executable in `svrngs-windows-x86_64.tar.gz` for
self-update. `scripts/release.sh publish` signs the executable and archive
before they go to GitHub, and the `deploy` workflow publishes setup on the
page only once they are there. A page built without a Windows run, as a development build is,
offers browser joining on Windows; the unsigned `windows-probe` builds are
for testers.

Before publishing the setup page, try the staged command on desktop
Windows 11 x64 as a standard user, with Windows protections unchanged.
Note Smart App Control's mode and whether Windows allowed, warned about,
or blocked the executable. If it ran, join a Linux or Mac computer's group
from a chat link and from a short address, open a shared file, rerun
without duplicating membership, sign out and in, and open svrngs from
Start. Check that a tampered download and an expired invitation are
refused. Record the run under svrn-docs `rings/demo/runs/`.

## V1.23.0, 21 December 2026

V1.23.0 lets you give each friend an amount of what you lend and an end
to it, in gigabytes or in a model's own tokens, lends a gadget you built,
lets a group agree to the commands a shared machine takes, and opens and
shares from the group's own page. A film your friends watch together now
costs your connection about one copy.

**Give each friend an amount, and an end.** Sam lends his film server to
House. Before his first press, his home page asks how many at a time, how
much per person and until when, the end starting a week from now. He types
10 GB, and the review reads it back in one sentence: "House can use it
while it’s running. Any number at a time, 10 GB each, until Sun 27 Dec at
12:47 PM. You can change any of this, or stop, whenever you like." His yes
holds exactly what it read. Sam's computer counts what each person is
sent, Kim's desktop and her laptop drawing on one amount, and stops when
it's used; the film server needs no change. Sam's page for the lend says
who has used how much: "Kim 10 of 10 GB · Bo 10 of 10 GB." On Bo's page
the line says "You’ve used the 10 GB Sam gives each person.", with **Copy
a message to Sam** for House's chat; svrngs sends nothing itself. Sam
presses **Start everyone again**, and after the next film Bo's line says
"You have 6.2 of 10 GB left." **Set what each may use** changes the amount
and keeps what each has used. A week on, the lend ends: nobody can open
it, and **Lend again, and start everyone again** lends it once more. What
you lent before this release has no amount and no end, and says "Lent
until you stop it." with **Add an end**. At a terminal it's `svrngs share
8096 --group House --each 10GB --for 7d`, read back in the same sentence.
A friend on an older svrngs sees no balance; your computer still holds the
amount. See [Give each person an amount, and an
end](docs/guide/lend.md#give-each-person-an-amount-and-an-end).

![Sam's home page lending film to House, GB per person set to 10. The review under Yes, lend it: House can use it while it’s running. Any number at a time, 10 GB each, until Sun 27 Dec. Sam's page for film: Kim and Bo have used all 10 GB, with Set what each may use, Start everyone again and Remove limit. Bo's House page: You’ve used the 10 GB Sam gives each person, and Copy a message to Sam. Sam presses Start everyone again, and Bo's page says You have 6.2 of 10 GB left.](docs/pictures/lend/amount.gif)

**Give an amount in a model's own units.** Sam also lends House the model
that runs on his computer. Its service says what it counts and what it
reads, so his home page asks in those words: tokens per person, how long
the model has sat idle, how much memory is free. He gives 100,000 tokens
each, only once the model has been idle for 15 minutes and while more than
8 GB is free, so his own work comes first. The review reads the amount
back in tokens, and Bo's page says "100,000 tokens each." Kim's two
computers spend one amount, and nothing goes past it. At a terminal it's
`--each 100000tokens --at-least model.idle_seconds=15 --more-than
memory.available_bytes=8`, each number in the unit the page shows. Spot,
an example in svrngs's source, does the same for a model you pay a
provider for: you lend it for the night without giving anyone your key,
and see who used how many tokens, never what they wrote. Any service of
yours gets this by saying what it counts and takes. See
[Spot](apps/spot/README.md) and [Say what it counts and
takes](docs/guide/build.md#say-what-it-counts-and-takes).

![Sam's home page lending model to House: tokens per person, and under it Start each person’s request only while the model has sat idle 15 minutes and more than 8 GB is free. The review reading back 100000 tokens each, until a week from now. Bo's House page: Sam’s model, 100,000 tokens each, lent until Sun, Dec 27.](docs/pictures/lend/units.gif)

**Lend a gadget you built.** Sam built a lamp on a Raspberry Pi that runs
iroh, the networking library svrngs itself uses. When it starts it prints
its ticket and a private line to copy,
`share: svrngs share endpoint… --alpn demo/lamp/0 --pair 45biytkvzb…`.
On House's page Sam presses **Share from this computer** and pastes the
line. The page reads back the device and its protocol, "demo/lamp/0 ·
Pairs to this computer. Stopping sharing keeps it paired.", with House
ticked, and he presses **Pair & share**. The lamp takes its one-time code
and from then on lets in Sam's computer alone, which stays on as its
doorman: "Paired. The device accepted this computer. A second key was
refused." Bo opens it from House's page like anything else lent there and
presses **Turn it on**, and the lamp's own page says "The lamp is on." and
"Asked by: Bo". At a terminal Sam pastes the same `svrngs share` line and
adds `--program lamp --group House`. Nobody sets up a port, a VPN or a
cloud account. Starters for a Raspberry Pi and an ESP32 board are in
svrngs's source. See [Devices](docs/guide/build.md#devices).

![A lamp's terminal printing its ticket and a share line: svrngs share endpoint…, --alpn demo/lamp/0, --pair and a code. Sam's Share with House page with the line pasted; then Device and its id, demo/lamp/0 · Pairs to this computer. Stopping sharing keeps it paired, House ticked, and Pair & share. Shared with House. Paired. The device accepted this computer. A second key was refused. Bo's House page listing Sam’s device under Shared apps. The lamp's own page: The lamp is on. Asked by: Bo, with Turn it off. The lamp's terminal since: paired, a second key refused, The lamp is on.](docs/pictures/lend/gadget.gif)

**Commands a group must also agree to.** Sam lends his 3D printer to his
friends, and wants the makerspace to agree before anyone sets its
temperature. In the review, under **More settings**, he says Makerspace
must also agree to its commands. When Kim asks, Sam copies a request from
the lend's page into Makerspace's House rules, where it reads "Sam asks
that Kim (…5f97f7) may set temperature (0 to 260 celsius) on Sam's
printer". Makerspace decides it the way it decides everything, and the
lend's page then says "Makerspace agreed: Kim may set temperature". Until
it does, Sam's computer sends the printer none of Kim's commands. A house
counts such a yes only when every entry in its rules is tied to one
person's key. Where one isn't, it approves no commands, and its page and
the lend's say which entry and why, for example "Makerspace can’t approve
commands right now: two of its people are both called sam, and it counts
by name."

![Sam's home page lending printer to House, and under More settings: Before anyone can use its commands (set temperature, list files), these groups must also agree. Makerspace's House rules with Sam's request pasted in: Who, Kim; May, set temperature 0 to 260 celsius; and Propose this to your house. Makerspace's rules reading Approved: Sam asks that Kim may set temperature. Sam's page for printer saying Makerspace agreed: Kim may set temperature.](docs/pictures/lend/commands.gif)

**Open and share from your group's page.** Kim opens House's page to share
the recipes app she's building. Beside **Shared apps** she presses **Share
from this computer** and pastes `http://localhost:5173`. The page finds
her app there, with House ticked. **Review** reads back who can use it,
how many at a time and until when, and she presses **Yes, lend it**.
**Name it or manage access** opens the app's own page, where under **Name
and icon** she types Recipes, picks ♥ and presses **Save name**. On Bo's
House page it's "♥ Recipes", with who lends it and its first name beneath,
"Kim’s node-5173 (node)"; its link and who can open it stay as they were.
With nine or more apps on the page, **Find an app or lender** searches
them, and **Browse by lender** sorts them by who lends them. See [Bring
an app to your group](docs/guide/apps.md#bring-an-app-to-your-group).

![House's page as Kim sees it, with Share from this computer beside Shared apps. She pastes http://localhost:5173 and the page finds node, at localhost:5173, House ticked, and Review → House. The review, above Yes, lend it: House can use it while it’s running. Any number at a time, with no limit on how much, until Sun 27 Dec. Lent to House, with Name it or manage access. The app's own page, Name and icon open: Display name for everyone holding ♥ Recipes, a row of symbols, and Save name. Bo's House page: ♥ Recipes, Kim’s node-5173 (node). A House page of nine apps with Find an app or lender, and Browse by lender open: Group apps (5), Kim (1), Bo (3).](docs/pictures/home/group-share.gif)

Also in this release:

- When several friends play the same film you lend, their computers pass
  its parts to each other, so yours sends about one copy however many
  watch: 1.1 copies of a 150 MB file to ten computers, in a test on
  connections shaped like home ones. svrngs sends only as fast as your
  upload can take without making your own calls wait. A part goes only to
  a computer in a group you lent it to, only over a direct connection and
  never through a relay, and the passing stops within about a minute of
  your stopping the lend or removing someone. There is nothing to turn
  on, and a large file in a shared folder reaches your group the same way.
- Money splits a bill by exact amounts, such as Ana 20 and Bo 25, each
  part counting once its person says yes; you can change or delete what
  you added, and each expense says its date. Events has a real start and
  end, details, **Add to calendar** and a map link, and whoever posted an
  event can edit or cancel it and keep everyone's answers. A group that
  already has either keeps the copy it has. See
  [Money](docs/guide/apps.md#money-split-a-bill) and
  [Events](docs/guide/apps.md#events-plan-a-night).
- Money, Events, Movie Night and Magnets now come to **Add an app** from
  svrngs's signed release, not from inside the program: your computer
  checks the release's signature and each file before anything reaches
  your group. svrngs reads the list each time it starts, so the first time
  needs a connection; until it has it, **Add an app** says what stopped.
  Apps your groups already have stay as they are, on the version they have.
- A game or sync program pointed at a friend's lend is told at once when
  you're no longer in a group together, "Closed: you and its lender are in
  no group together now.", where it used to hang. The port stays yours.
- A file copied or downloaded into a shared folder reaches the others
  about a second after its last write, whole, never half-written. A
  change of many thousands of files at once reaches the others, where it
  could get stuck, and a directory reached through a link is never read.
- A sensor or logger can't flood a group. A file that changes every second
  goes out once a minute, and when a computer writes more than 600 changes
  in an hour its shared folders and apps wait, with the home page saying
  until when. A group with a long history stays as quick as a new one.
- When two people edit the same file at the same moment, both versions
  always reach both computers, one as a conflict copy.
- An app your group shares opens while its folder is still syncing, where
  the page could wait forever at "Reading your house’s rules…".
- `svrngs share` says when a restart is carried: "If the same program
  starts again, the share follows it." A share made from a script follows
  its program too.
- An entry you signed in a group's app while your pass refreshed is kept,
  and an app is told a write is saved only once the computer it went to
  counted it.
- If you build apps: one document, `contract/svrngs.yaml`, says everything
  an app can rely on, every answer says which version of it answered
  (`x-svrngs-contract: 1.3`, and `GET /v1/contract`), every refusal has
  one shape, and a route on its way out says so, with **Going** on your
  home page listing which app still uses it. `svrngs.mjs` and
  `standin.mjs` can be copied into a program under MIT or Apache-2.0. See
  [The reference](docs/guide/build.md#the-reference).

Update as you always do, with **Update and restart** on your home page or
`svrngs update`; a package manager updates the package. Your phone's page
updates itself. Everything you lend keeps working as it did, with no
amount and no end until you add one.

## V1.22.0, 10 December 2026

V1.22.0 lends a game's ports as one and keeps a lend working through
restarts and reboots, lets your group agree on what stays closed of a
program, lets you stop sharing a folder and settle a conflict from your
home page, and gives each engineer on a team the same kind of address for
a dev server.

**Lend a game with all its ports.** Sam runs a Valheim server, which takes
two UDP ports, 2456 and 2457. He lends the first, then the second with it:

```
svrngs share 2456 --udp --program valheim --name valheim --group House
svrngs share 2457 --udp --with valheim
```

On Ana's home page that's one row, *Sam’s valheim*, with one **Connect**.
It says "Connect to 127.0.0.1:2456." and, smaller, "Also open: 2457 (UDP).":
both ports open, one apart as on Sam's computer, so the game finds its
second port where it looks. One **Stop** closes both. When `share` sees
the game listening on a port next to the one Sam lent, it says the line to
type. On the home page, **Lend apps** now lists UDP ports, and a lend's
**More settings** has **Goes with**; **Stand alone** takes it out again.
A friend on an older svrngs sees two rows and connects each. See [Lend a
game with more than one
port](docs/guide/games.md#lend-a-game-with-more-than-one-port).

![Sam's two share commands in a terminal, then Ana's home page: one row, Sam’s valheim, with one Connect; after it, Connect to 127.0.0.1 and a port, Also open and the next port (UDP); then one Stop closing both.](docs/pictures/lend/game-ports.gif)

**A lend comes back after a restart or a reboot.** Overnight Sam's
computer restarts for an update, and in the morning Valheim starts after
svrngs does. Ana's next game reaches both ports, with nothing for Sam to
approve: a UDP game follows its program through a restart now, as a TCP
one already did. A program svrngs keeps running for you stays lent after
its restart too, where before your group could find it closed. If
another program has taken the port, the lend stays closed and Ana is told
why. On **This computer**, **Lend** on the line of a program svrngs keeps
but doesn't lend opens the lend for that program, named and ready, where
it used to list everything running.

![Sam's This computer: valheim lent to House, Ana playing; after his computer restarts, before the game starts, Ana's row saying Sam's computer last said nothing answers on its port; once the game starts again, Sam's line lent to House and in use, with nothing pressed.](docs/pictures/lend/comes-back.gif)

**Keep part of a program back for your whole group.** Sam lends Ollama to
House. svrngs ships no terms for Ollama, so `share` asks him: "Friends can
reach every part of ollama. Keep any paths back? e.g. /api/delete". He
types the paths for deleting, downloading and making models, and saves
them as House's terms, `programs/ollama.txt` in House's folder, one line
reading `- ollama keeps: /api/delete /api/pull /api/create`. When Bo lends
Ollama to House next week, the same question starts from Sam's list, and
`share` says in one line what friends can't open. The home page asks the
same in its lend flow, with **Save these as your group’s terms**. Bo can
chat with Sam's model; when he asks to delete one, Sam's computer refuses
before Ollama sees it. See [Share what you keep back with your
group](docs/guide/lend.md#share-what-you-keep-back-with-your-group).

![Sam's home page lending ollama to House: Friends can reach every part of ollama. Keep any paths back?, with /api/delete /api/pull /api/create typed and Save these as your group’s terms ticked; then Lent to House; programs/ollama.txt holding - ollama keeps: /api/delete /api/pull /api/create; and Bo's lend of ollama starting from that list.](docs/pictures/keep/keep-back.gif)

**Stop sharing a folder, and settle a conflict.** Lin shares her notes
between her two Macs. She copied the folder across by hand first, and
sharing it on both sends nothing twice: a file that's already the same
stays as it is. One evening she edits the same note on each before they
catch up. Her home page lists it under the folder, "changed on two
computers", with **Keep this one** beside each version and **Keep both**.
Later she takes the laptop out with **Stop sharing**, or `svrngs share
--folder ~/Notes --stop`; nothing is deleted anywhere, and the other Mac
keeps syncing. A folder on a disk that's unplugged deletes nothing for the
group either, and syncing carries on when the disk is back. An app's
plugin code never syncs, such as Obsidian's plugins, themes and snippets,
so no one in the group can put code in your vault that runs on your
computer. See [Stop sharing a
folder](docs/guide/folders.md#stop-sharing-a-folder).

![Lin's House page listing notes.md changed on two computers, Keep this one beside each version and Keep both; the folder then holding both versions as files of their own; and Stop sharing opened, with Stop sharing on this computer.](docs/pictures/folders/conflict.gif)

**One address for your team's dev servers.** Mai, Jo and Ravi build a web
app that signs people in through Auth0. Each runs the app on port 3000
and lends it to their team: `svrngs share 3000 --program web --name web
--tells-origin --group team`. Every svrngs now keeps its home page at port 7876, so each
lend opens at `http://<label>.localhost:7876/`, and with `--tells-origin`
the app knows the address it was opened at and sends each person back
there after they sign in. Mai adds one callback per engineer in Auth0,
`http://<label>.localhost:7876/callback`, since Auth0 takes no wildcard
for `localhost`. Ravi's computer ran svrngs before, at port 63742, so
he runs `svrngs port 7876` once; svrngs restarts there and prints his
new home page and, for a lend that signs people in with svrngs, its new
issuer. One morning a forgotten test server holds 7876
as Jo's svrngs starts. svrngs starts anyway, at a free port, and his home page names
the program, says his callbacks won't match for now, and offers `svrngs
restart` for once it lets go. The next start goes back to 7876 on its
own.

![Mai's svrngs share with --tells-origin in a terminal; Jo opening it, the app saying Auth0 sends him back to his own label.localhost address; Jo's home page saying the port where he keeps svrngs is held by another program, with svrngs restart; and the app now sending him back to the new port.](docs/pictures/lend/dev-servers.gif)

Also in this release:

- When one of your group's meeting points stops, your computer keeps
  reaching your friends through the others, where it could go quiet to
  everyone for a while.
- Joining from a link waits until your computer is online, and if it
  isn't, says "This computer isn’t online yet" and to check your
  connection, rather than blaming the computer that sent the link.
- A mistyped command says what stopped and "Type `svrngs help` to see
  every command.", rather than printing the whole help.
- `svrngs share` with a container's name or another computer's address
  says which it is and what to do: give the container a port on this
  computer, or install svrngs on the other one and lend from there.
- New guides: [svrngs next to Tailscale](docs/guide/tailscale.md), and
  [Build a tool on your group](docs/guide/build-a-tool.md), for a small
  tool backed by your group rather than Supabase or Firebase.

Update as you always do, with **Update and restart** on your home page or
`svrngs update`; a package manager updates the package. Your phone's page
updates itself. A lend that a restart closed before this release stays
closed until you press **Share this program instead** on its line once.

## V1.21.1, 9 December 2026

**Start a group from a Windows PC.** Ana opens group.svrnme.sh on her
Windows PC to start a group. The page says **Start a group**, where it
used to tell her to open it from a group's link. Under it: open PowerShell
from Start, paste and press Enter, with the setup command on one line and
**Copy Windows setup command** beside it. On a Mac or Linux computer the
page says **Start a group** above the line to paste into Terminal.

![group.svrnme.sh on a Windows PC: the heading Start a group, then Open PowerShell from Start, paste and press Enter, the setup command on one line, and the Copy Windows setup command button.](docs/pictures/windows/start.png)

Update as you always do, with **Update and restart** on your home page or
`svrngs update`. Your phone's page updates itself.

## V1.21.0, 9 December 2026

V1.21.0 lets your group search together on one friend's search account,
read the code of what a friend lends, point any program on your computer
at a friend's model, and open from a phone what a library lends your
group.

**Search together with Scout.** Lin has a Tavily search key and a model
running on her computer, so she starts Scout, an example in svrngs's
source: `node apps/scout/server.mjs`. Its page, at
`http://localhost:8091/` on her computer, says what's missing and opens
**Settings**: she pastes her key and the model's address, and says how
many searches one question, one person and everyone may spend in a day.
Settings shows only there, never to anyone she lends Scout to. She lends
it to House. Bo types a question. The model on Lin's computer picks a few
searches, spends them from the day's count, and comes back with the
results worth opening and a short answer that cites them, with a weather,
price or currency card when he asks for one. Bo presses **Keep for the
group** on a result, and the next person who asks the same question sees
it: "Nothing was spent to show it." When Scout has no key, or its model
isn't answering, its page says why, and its line on House's page says
"Wasn’t ready when opened at 9:00 PM: open it to see why." Lin's own line
says **Not ready**. Any program you lend gets the same line when its page
answers 503 Service Unavailable. See [Scout](apps/scout/README.md).

![Lin's Scout, at its own address on her computer, with Settings open: a search key, the model's address, and how many searches a question, a person and everyone may spend. Then Bo, in Lin's Scout: he types a question, and the page shows the searches it ran, the results worth opening and a short answer citing them. He presses Keep for the group. Last, a second Scout, lent as scout-2, with no key: on Bo's House page its line says Wasn’t ready when opened, open it to see why, and on Lin's home page its line says Not ready.](docs/pictures/scout/search.gif)

**Read the code of what a friend lends.** Lin lends menu, a small program
she wrote. On menu's own page, a new part, **Its code**, suggests the
folder menu runs from. **See what would be shown** lists every file House
would read, and what's held back: what git ignores, history, what a
package manager installed, files named like secrets such as `.env`, data
such as databases and logs, pictures, and files over 1 MB. She presses
**Show this code to House**, and menu's line ends "· code shown". On Bo's
home page, **Code** beside Lin's menu opens its files in a table, the
README first, each file as text; his programs and agents can read it
too, to learn how to use menu. Nothing is copied: Bo's computer asks
Lin's for a file each time, while hers is on. A file she adds later, or a
group she lends menu to later, waits until she shows it too, and **Stop
showing the code** ends it. `svrngs share` asks the same at a terminal,
where Enter alone keeps your code to yourself. When an agent shares a
program for you, nothing is shown: the line ends "· code suggested"
until you answer it on the lend's page. `svrngs check <port>` says
whether a service of yours tells programs how to use it, by its code or
a linked description. See [Or show its
code](docs/guide/build.md#or-show-its-code).

![Lin's home page, menu's own page: under Its code, the folder menu runs from, and See what would be shown. The list that follows: What they can read, its files with their sizes, and What’s held back, with .env and menu.db. She presses Show this code to House, and the part says House can read menu’s code from that folder, and that nothing is copied to them. Then Bo's home page: Code beside Lin's menu, and Code of Lin’s menu, its files in a table with README.md open as text.](docs/pictures/code/its-code.gif)

**Point any program at a friend's model.** Sam lends a model to House, and
Bo wants a Python script on his computer to use it. On his home page, Bo
presses **Connect** beside Sam's model; the button that read **Play**
reads **Connect** now, for a game too. The line says "Connect to
http://127.0.0.1:…/." and copies that address, which Bo gives his script
as its OpenAI base URL, with `v1` on the end. A program in any language
reaches it, with nothing to look up and no line to add to `/etc/hosts`.
The address stays the same across restarts. While Connect is on, the
port stays held for Sam's model even when Sam's computer is off, so no
other program takes it in the meantime. Only Bo's own programs get in,
never a web page, and **Stop** closes it. An address Connect gave before
still works where it did. See [Use a friend's model from a
program](docs/guide/models.md#use-a-friends-model-from-a-program).

![Bo's home page: under House, Sam's model, with Connect beside it. Bo presses Connect, and the line says Connect to http://127.0.0.1: and its port, with the address to copy. Then a terminal on Bo's computer: a short Python script, shown, given that address asks the model a question, and the answer prints below it.](docs/pictures/connect/connect.gif)

**Open a library's lend on a phone.** Elm Street Library lends its model
to Film Club and sends the club a link. Mei, in Film Club, has only her
phone with her. On Film Club's page she opens **Bring more to Film
Club**, pastes the link into **A link a library sent your group:** and
presses **Add**. Under **Lent to your group** the page says "model, lent
to “Film Club” by “Elm Street Library”.", and **Open model** opens it on
her phone. The link stays on that phone until she presses **Remove** or
the library sends a new one, and the library isn't told her name. When
the library presses **Stop lending** or **New link**, what her phone has
open ends, as it does on a computer. See [Borrow from a
library](docs/guide/borrow.md#borrow-each-member-of-the-group).

![Mei's phone, Film Club's page. She opens Bring more to Film Club, pastes Elm Street Library's link into A link a library sent your group, and presses Add. Under Lent to your group, the page says model, lent to Film Club by Elm Street Library, with Open model and Remove. She presses Open model, and the library's model page opens on her phone.](docs/pictures/borrow/phone.gif)

**Your group's apps say when svrngs isn't answering.** Ana has House
rules open while svrngs restarts after an update. The page no longer
shows rules from before as if they were current. It says "Your house’s
rules can’t be read just now: svrngs on this computer isn’t answering.
This page will try again by itself.", and it does, coming back once
svrngs answers. Money and Events do the same now, as Give already did. A
press that reaches nothing says "That isn’t saved: svrngs on this
computer isn’t answering, so nothing reached your group. Press again in
a moment.", and what you typed stays in the form. House rules also reads
again every 5 seconds while it's in view, so a rule someone else adds
shows without reloading, and a save says "Saving…", then "Saved.". If you
make an app of your own, copy `kit.js` beside it for the same behavior;
[apps/README.md](apps/README.md) says how.

![Ana's House rules, open in a tab. svrngs stops on her computer, and the page says Your house’s rules can’t be read just now: svrngs on this computer isn’t answering. This page will try again by itself. Then Money, in another window: she presses Add it, paid by you, and the line under the form says That isn’t saved, nothing reached your group, press again in a moment, her payment still typed in. svrngs starts again, both pages come back by themselves, and her second press says Saved.](docs/pictures/apps/not-answering.gif)

Also in this release:

- When relay.svrnme.sh doesn't answer and your group has no meeting
  point of its own, your computers move to n0's and now reach each other
  there.
- A home page or group page left open checks again every 10 seconds while
  you're looking at it, so someone whose computer went to sleep stops
  showing as on, with no reload. A tab you aren't looking at asks
  nothing.
- Someone removed from a group stops getting its apps' updates within a
  second, even with an app left open, rather than when someone next
  changes something.
- A computer that wakes from sleep catches up with its groups at once,
  rather than up to a minute later, so someone removed while it slept is
  shut out as it wakes.
- In Firefox, a lent page whose answer takes longer than 30 seconds, as a
  model's can, gets the whole answer, where it ended with "Error in input
  stream".
- The Doc example opens a document of 20,000 typed words or more, where
  it stopped before it could open.
- On Windows, another account on the same computer can't take svrngs's
  port, or the ports Connect holds.
- The pantry lists a tool server that speaks only MCP's newest version,
  2026-07-28, as a tool.

Update as you always do, with **Update and restart** on your home page or
`svrngs update`; a package manager updates the package. Your phone's page
updates itself. Your groups, lends and kept apps carry on as they were,
and no code is shown until you say yes. For a phone to open what a
library lends, the library updates too and makes its link again: on the
lend's page, **New link**, then send it. A link made before still opens
on a computer.

## V1.20.0, 7 December 2026

V1.20.0 lets someone join by an invitation that has ended, once its sender
lets them in, and makes What you lend on This computer plainer.

**Join by an invitation that ended.** Lin invited Sam to House, then made
another invitation, which ended the first. Sam opens the first a few days
late. Sam's page says the invitation ended and shows a code to send Lin,
then waits. On Lin's home page, House says “Sam” asks to join, with the
same code. The codes match, so Lin presses **Let Sam in**, and Sam's page
joins by itself, with nothing more to do. `svrngs join` and a phone wait
the same way. An invitation takes asks for 7 days after it ends, up to 5
at once; under **Invite people** you choose how many days and how many,
and 0 days turns asking off. Someone already in the group who opens an
old invitation is told so, with the group to open. An invitation for your
phone or another computer, or one you closed, takes no asks.

![Sam, in no group yet, pastes Lin's invitation into the home page and presses Join House as Sam. The invitation ended, so the page shows a code to send Lin and waits. On Lin's home page, House says “Sam” asks to join, with the same code, and Lin presses Let Sam in. Sam's page joins by itself: Sam is in House.](docs/pictures/join/ask-to-join.gif)

**What you lend reads more plainly.** Under **What you lend** on This
computer, the button is **Lend apps**, with a link under it that does the
same: “Click here to search your machine for apps you can share”. Each
lend's link to its page reads
**Configure**, or **Needs you** where the lend waits on you. Where svrngs
runs a lend's program and it has stopped, **Start** is on its line. **I'm
using it** is greyed out on a lend that is Closed or Not running, since
nobody can use it then. The box that lets your groups keep apps on your
computer sits under your lends and reads **Allow your groups to run apps
on this computer**, with "Each app asks you before it starts." under it.

![Lin's home page, This computer. What you lend, with Lend apps beside the heading and under it a link, Click here to search your machine for apps you can share. Then her lends: menu, lent to House and Trip, with Configure and I'm using it; notes, Not running, with Configure and I'm using it greyed out. Under them, the box Allow your groups to run apps on this computer, and Each app asks you before it starts. Then menu's own page.](docs/pictures/home/what-you-lend.gif)

Update as you always do, with **Update and restart** on your home page or
`svrngs update`; a package manager updates the package. Your phone's page
updates itself. Your groups, lends and kept apps carry on as they were.

## V1.19.0, 6 December 2026

V1.19.0 lets you keep an app for your group from your home page with
nothing else to install, puts what you lend first on This computer, and
keeps a lend open when its program starts again.

**This computer starts with what you lend.** Lin opens **This computer**
on her home page. First comes **What you lend**, with **Lend an app**
beside the heading: it finds what's running on her computer, and she
lends one by ticking House and pressing **Lend it to House**, then **Yes,
lend it**. Each lend is one line: menu, a **Group** badge for
House and one for Trip, and how many use it now. A lend her friends can't
open says **Closed** or **Not running**, and one that waits on her says
**Needs you**. **Change** opens the lend's own page, with "This computer"
and its name across the top: who can open it, lending it by a link, its
settings, and **Stop lending**. Below her lends are **What you can use**,
each of her groups and how many apps it has; **On your network**, what
she has opened to her WiFi or on this computer, each with its address and
**Stop**, then direct connections for phones and **Check the connection**;
and **Security**, folded, with the apps that use her access, her devices
and new versions to review. The form for making a group says "Group name
(can’t be changed later)". With no group yet, **All your groups** starts
with joining from a link. Thanks to tkreek, whose report shaped this page.

![Lin's home page, This computer: What you lend, with Lend an app beside the heading and one line for each lend: menu, with a Group badge for House and one for Trip and how many use it, and notes, marked Not running, each with Change. Beside it, What you can use lists House and Trip, then On your network, and Security, folded. Then menu's own page, with This computer and menu across the top: who can open it, Lend by link, More settings and Stop lending.](docs/pictures/home/this-computer.gif)

**Keep an app for the group with nothing else to install.** Give is part
of svrngs now. Cy wants an app on Elm's Give shelf, such as Minecraft, to
run on her computer. Under **What you lend** she ticks **Lend from this
computer**: "Your groups can keep their apps running on this computer.
Each app asks you before it starts." When someone in Elm puts an app on
Give's shelf, **New versions to review**, under **Security**, lists Give,
and she presses **Open the new version** to say yes to the apps on its
shelf. A new app, or a new version of one,
asks again. On Give's page she presses **Start it for the group** on the
app's row, which then says "kept by your computer"; on Bo's computer it
says "kept by Cy’s computer". svrngs keeps the app in rootless Podman, on
Linux and on a Mac. **Move it to…** stops the app before it copies it, so
the copy holds its last save. After a restart or a power cut, the app
comes back on the same port, so the group's lend of it still opens. If
Podman runs as root, svrngs keeps nothing and says how to run Podman as
you. To put your own app on Give's shelf, run `svrngs card <folder>
--group <group>`. See [Keep a game for the group, with
Give](docs/guide/games.md#keep-a-game-for-the-group-with-give).

![Cy's home page: under What you lend she ticks Lend from this computer, and the line under it says each app asks her before it starts. Bo has put an app on Give's shelf in Elm, so under Security, New versions to review lists Give, with Open the new version. On Give's page Cy presses Start it for the group on the row of Start log, a small app that keeps a line for each time it starts, and the row says kept by your computer. Then Bo's Give page in Elm, the same row saying kept by Cy’s computer, and Bo opening the app's page through his own svrngs.](docs/pictures/give/lend-from-here.gif)

**A lend stays open when its program starts again.** Lin lends the house
menu, a small program she runs from a terminal. When it starts again,
after an update or after her computer restarts, svrngs sees the same
program: the same file, under the same account, with the same command
line. The lend stays open with nothing for her to press. If another
program takes the port, even another script on the same runtime, svrngs
closes the lend, and its line says **Closed**. Its page says "A program
you haven’t chosen took its port, so svrngs closed it." and what answers
now, with one button, **Share this program instead**. Bo, opening it
meanwhile, reads "Lin’s menu is closed for now: a program Lin didn’t
choose was on its port on Lin’s computer. Try again once Lin chooses what
it shares." A UDP lend still closes when its program starts again, until
you approve it. `--ask-after-restart` is gone from `svrngs share` and
`svrngs approve`, since every lend follows its program.

![Lin's home page, This computer: the menu's line, lent to House, once Bo has opened it. She starts the menu again, and the line stays open, with nothing to press. Then another script takes the menu's port: the line says Closed and Needs you, and the menu's page says "A program you haven’t chosen took its port, so svrngs closed it.", what answers now, and the button Share this program instead. Bo, opening the menu meanwhile, reads that it is closed for now, because a program Lin didn’t choose was on its port. Last, Lin presses Share this program instead, and Bo's same link opens what she shares now.](docs/pictures/lend/follows.gif)

Update as you always do, with **Update and restart** on your home page or
`svrngs update`; a package manager updates the package. Your phone's page
updates itself. What you kept running with Keep it running is taken over
where it runs, and the separate Keeper program is removed. A program that
was running keeps running, though one from an image, or one kept since
before V1.18.0, is started once as it moves over. One you stopped stays
stopped, on a Mac too; one that had failed stays stopped until you start
it; and one set to start only when you start it stays that way. A lend of
a program from an image keeps its approval. If your computer kept
apps with Give's own program, the update stops that program and takes
over its apps, with their data and your yes to them; where Give's program
started at login, Lend from this computer is switched on for you. Apps
already on a group's Give shelf keep their place and your yes. Each lend
you approved before follows its program from the moment svrngs starts
after the update. A lend made before V1.13.1 that you never chose a
program for opens again by itself: svrngs approves the program answering
on its port. If a script of yours passes `--ask-after-restart` to `svrngs
share` or `svrngs approve`, take it out. On Arch, the update turns
`svrngs-give-bin` into an empty package with no question, which takes
Give's program and service away; you can remove it after with `sudo pacman
-R svrngs-give-bin`.

If you started svrngs yourself rather than at login, update with `svrngs
update` in a terminal. **Update and restart** on V1.18.0's home page stops
such a svrngs without starting the new one; run `svrngs open` to bring it
back. From this release on, **Update and restart** starts the new svrngs
in its place.

Also in this release:

- A phone opening a lent app is no longer left on "Opening…": its page
  finds its way to the app, or says "This could not be opened. Open it
  again from your group's page."
- If your home page's files fail to load, as Safari can when it stops
  the page's worker, the page loads again once by itself, instead of
  staying on "Reading your groups…".
- A phone's group page keeps what it needs to open from its first load,
  so it still opens when the group's site can't be reached.
- On a Mac, approving a lend or carrying a connection to it no longer
  fails with "this account's programs can't be read" while a program
  such as `sudo`, `top` or `ps` runs. A lend whose program hands each
  connection to a process it starts, as a forking server does, opens too.
- A lend you open to your WiFi answers only at the address its line
  shows, and tells anyone who typed another name for it what to type.
- Pasting an invitation into your home page to see what it's for no
  longer changes which relays your computer uses. Only joining does. Your
  home page looks an invitation up only for its own join box.
- **Stop lending** on a lend's page takes you back to This computer,
  which says "You stopped lending menu." once.
- A group an older svrngs made says so on its card in **All your
  groups**: "… was made by an older svrngs, so nothing in it changes now.
  To carry on, make it again and invite people by link."
- `svrngs open` no longer waits forever on a login entry whose program is
  gone: it writes the entry again and says so. Every wait on launchd or
  systemd says what it waits for every 5 seconds, and stops with how to
  see why.
- Each computer keeps a short history of its lends in `events.jsonl`, in
  svrngs's folder (`~/.svrngs` by default): each start of svrngs and its
  release, each change to a lend and what made it, and each time a lend
  opened or closed. svrngs's first line names its release: "Running svrngs
  1.19.0 (…) for House." A friend's list of lends says why a closed one is
  closed, and which release their svrngs runs.
- A UDP lend with nothing on its port is listed as not running.
- When a computer takes an app over or has it moved to it, it starts the
  app from a copy it checked itself, held apart from the group's shared
  folder. Stopping an app on a Mac removes its container from Podman's
  machine.
- A first pull request from outside asks its author to sign the
  contributor agreement once, by replying with a sentence. See
  [Licensing](CONTRIBUTING.md#licensing).
- Each release is built only from a commit whose whole check passed on a
  Mac and on Linux.

## V1.18.0, 4 December 2026

V1.18.0 lets you set how much of your computer a program you keep for the
group may take, and protects each connection with a post-quantum key
exchange.

**Set how much of your computer a kept program may take.** Lin keeps her
model running for the house. On her home page, under **Already running
here**, she opens **Rules for model**, types 4 in **Most cores** and 12g in
**Most memory**, and presses **Save rules**. The model's row now says "At
most 4 cores. At most 12g of memory." **Your own work comes first** is on
unless you turn it off: what you keep for others steps back while you use
the computer, and it is the first to stop if memory runs short. A program
stopped for memory says so on its row. From a terminal: `svrngs rules
model --cores 4 --memory 12g`. On Linux you can set all three rules. On a
Mac, a program in Podman's machine takes cores and memory, and a program
run directly takes none. Programs you already keep move under the rules
when you update, and lends you approved stay approved, with nothing for you
to do.

![A terminal where Lin sets rules for the model she keeps for the house: svrngs rules model --cores 4 --memory 12g. svrngs answers with each rule. Her own work comes first, so the model steps back while she uses the computer and is the first to stop if memory runs short. It may use 4 cores at most, and it is stopped if it takes more than 12g of memory, with no swap. The model was not restarted: it took the rules as it runs.](docs/pictures/keep/rules.png)

**Connections use a post-quantum key exchange.** When two computers
running V1.18.0 connect, or a phone's group page connects to one, they set
up the connection's key with X25519MLKEM768. It pairs X25519 with ML-KEM,
which is designed so that a future quantum computer can't recover the key
from recorded traffic. Computers still prove who they are with the keys
they already have, so nothing about your groups changes. A computer or
page that hasn't updated yet still connects, on X25519.

![The traces of two computers on V1.18.0 connecting, as a terminal shows them. The computer that answers says its handshake settled on X25519MLKEM768, and the computer that dialled says the same.](docs/pictures/connect/hybrid.png)

Also in this release:

- When a computer that keeps an app for your group comes back on, Give
  waits until it has heard from the group before starting anything, so it
  never starts an app another computer took over while it was away. Give
  says, for example, "Waiting to hear from the group before starting
  Jellyfin." A computer alone in its groups, or one that reaches nobody,
  starts what it keeps as before.
- If svrngs can't read your computer's clock, signing in to an app with
  svrngs stops and says svrngs is at fault, until it can read the clock
  again.
- A limit on how many people use a lend at once never turns away its
  lender. You are counted like anyone else, and the others share what is
  left.
- On a phone, going back from an app to the group's page shows its list at
  once, under "Reaching" and the group's name, until a computer answers.
- With many groups, your home page asks each computer once for what all of
  them lend, and coming back to the window starts no second read while
  one is still out.
- The short-address service keeps each invitation sealed under a secret
  only its hosting holds. If you host your own from `resolver/`, set
  `SVRNGS_RESOLVER_PEPPER` before you deploy; see [The
  pepper](resolver/README.md#the-pepper).
- The Pantry stops asking a lend when its caller leaves, and passes on an
  event stream as it comes.
- [Activity](apps/activity/README.md), an example to run from a checkout,
  shows what your computer's door does as it happens: who asked what you
  lend, what you asked of others, and how each ask ended, never what was
  asked. svrngs now tells it each ask as it begins and ends. If svrngs
  doesn't answer what a group or lend is called within 15 seconds,
  Activity says so and asks again later. Its page opens only from the
  address it prints, and what it records is readable only by you.

## V1.17.1, 3 December 2026

**See how much your friends use what you lend.** Under **What you lend**
on your home page, each lend you open at an address now shows how many
requests your friends have made to it, how many failed or got no answer,
and how many MB went each way. A model, Jellyfin and anything else at an
address are counted the same way. The count stays on your computer and
survives a restart. It counts only your friends' use, not your own, and
it does not count lends on a raw port.

![Eli, in Waller Block, opens a page the library's model doesn't have, and the model answers that there is none. Then, on Lin's home page under What you lend, the model's line says how many requests the clubs made, how many failed or got no answer, and how many MB went each way.](docs/pictures/borrow/usage.gif)

## V1.17.0, 2 December 2026

**Play on the port your program expects.** For a TCP or UDP lend, fill in
**Local port (optional)** before pressing **Play**. svrngs remembers that
port when it starts again, and says if another program holds it. Leave
the field blank for the usual address. On a Steam Deck, this lets
Chiaki-ng use the three ports it expects without running a separate
adapter on the Deck.

![Bo's game expects a certain port, so on his home page he types it in Local port before pressing Play on Ana's game, and the line says to connect there. He tries a port another program on his computer already holds, and the line says so and what to do. Once that program quits, Play opens on that port.](docs/pictures/newcomer/port.gif)

**Paste the invitation you received.** The native home page accepts a
short invitation address or a browser invitation as well as a `svrngs://`
link. It shows the invitation before you join.

![Bo, in no group yet, pastes the short address Ana sent him into his home page. Before he joins, the page shows what it invites him to, Join House, and he types his name. He presses Join House as Bo, and he is in.](docs/pictures/newcomer/invitation.gif)

**Updates repair old login entries.** If a login entry still points to a
build you removed, the installer puts the new executable in its place in
the login entry before opening svrngs.

![A terminal where Sam runs the install line again to update svrngs, while the entry that starts svrngs at login still names a build that is gone. The line checks the download, stops svrngs, updates it, and says svrngs runs now and whenever Sam logs in, from that same login entry.](docs/pictures/install/again.png)

Native Windows x64 is available separately as a preview. The regular
group page still offers browser joining on Windows.

## V1.16.0, 1 December 2026

V1.16.0 lets you take back something you lend for a while without changing
who it is lent to, lets a club on a link use what it borrows as your group
does, and keeps svrngs running at login when a package installed it.

**Your things are yours first.** Lin lends her language model to the house.
Tonight she wants the whole GPU for herself. On her home page, on the
model's line, she presses **I'm using it**; it tells her sharing will pause,
and she picks **Until 9:00 PM**. Sam, halfway through a long answer, gets
thirty seconds for it to finish; past them he is told Lin is using it.
Bo, opening it a minute later, is told Lin is using it and about how long
until it is back. Ana's club, on a borrow link, is told Lin is using the model, about how
long until it is back, and that its link still works. At nine it is shared again, with nothing for
anyone to do, and nothing Lin chose about who can use it changed. From a
terminal: `svrngs mine model --for 1h`, and `--done`.

![Lin's home page: on the model's line, I'm using it says sharing will pause before she picks anything; she picks For an hour and the line says sharing is paused, and until when; her own page of the model answers her meanwhile; she changes the end time; when her time is up the line is as it was; with a limit of 2 the same button says she keeps one place and the house can still use it, and letting everyone in asks first; on film night she takes her Jellyfin until she's done.](docs/pictures/hold/lender.gif)

![Mei, in Film Club on a borrow link, watching a long answer stream; Ana, opening the same kind of link while Lin is using it, reading that Lin is using it, when it's back, and that her link still works; Mei's answer stopping after its thirty seconds; then, once Lin's time is up, both their links answering again with nothing pasted again.](docs/pictures/hold/borrower.gif)

**A club on a link uses all of it.** Ana's film club borrows Sam's
Jellyfin by a link. Sam makes each of them an account in it, and they sign
in as themselves and use it as the house does, all but what Sam keeps back.
The links Sam already sent work as they are.

**Installed by a package, svrngs keeps itself running.** Install it with
Homebrew, `brew install alexsbryan/svrngs/svrngs`, and run `svrngs` once.
It adds itself to what starts when you log in, and your home page opens.
When the package upgrades svrngs, the one that is running stops and the new
one starts in its place. While svrngs starts, the terminal says that it is
starting and for how long, with the last line of its log; if it stopped
instead, you get the reason at once. Remove the package on a Mac and nothing
is left running: opening svrngs then says it is not on this Mac any more
and offers to remove what is left.

**The home page keeps up without a reload.** If it can't check for updates,
it says so, with **Try again**. After an update it comes back by itself
under the new svrngs. A page that was still loading when svrngs restarted
comes back by itself too. While a computer in your group has not heard of
yours yet, the page reads what the group lends again until it has. A home
page left open behind another window is read again when you return to it.
On the group's page, a screen reader now reads out why a link or a name was
refused.

**Three examples to change.** [Drop](apps/drop/README.md) is new: one
computer keeps a board where the group leaves short notes and files, and
phones post to it from the group's page. In
[Events](apps/events/README.md) you can send a link to one event, bring a
guest, and change the time or place after people have answered. In
[Money](apps/expenses/README.md) only shares someone has confirmed count
in the balance, and a payment can be undone by the person who recorded it.

## V1.15.0, 29 November 2026

V1.15.0 lets you lend something to a group you are not in, by a link each
of its members pastes once, and installs with nothing to install first.

**A library lends its model to clubs it is not in.** Lin runs Elm Street
Library's language model on the library's computer. Film Club and Waller
Block, two groups the library is not part of, want to use it. On the home
page, under **What you lend**, Lin makes each club a link of its own and
sends it in the club's chat. Before anything is lent, the page says what a
club can and cannot do. Lin sees each club using it, and from how many
computers, never who. When Lin stops lending to Film Club, Film Club's
answer ends within a second, and Waller Block's goes on.

![Lin's home page: the model under What you lend, a link for Film Club and one for Waller Block, both clubs using it, then Stop lending to Film Club, and the page saying Film Club can no longer use the model and Waller Block is unaffected.](docs/pictures/borrow/librarian.gif)

**Each member pastes the link once.** Mei, in Film Club, pastes the
club's link into the box on the home page that already takes links.
Nothing is asked. The model is then listed under **Lent to your group**,
and **Open model** opens it, from the library's computer, with no other
computer of the club's needing to be on. When the library stops lending,
Mei's page says so, and what to do: ask for a new link. A link the library
never made gets nothing.

![Mei's home page keeping Film Club's link, Mei and Eli each typing to the model, Mei's answer ending when the library stops lending while Eli's goes on, a made-up link refused, and Mei's page saying the library stopped the link.](docs/pictures/borrow/members.gif)

**Moving from 1.14.0:** update as you always do, with **Update and
restart** on your home page or `svrngs update`. What you lend, your groups
and their apps come through as they were, and the rest of these notes is
what you'll notice.

**A model you already lend, lent on to a club.** Sam has lent a
llama-server model to the house since an earlier release. The house uses
it as before. When Sam also lends it to a club by a link, the club's row
says the club can open it but can't send to it yet, so its chat won't
answer them, and one button, **Let them send**, allows it. svrngs asks
because the same yes lets apps Sam's friends open send to the model too,
each only after the friend who opened it says yes. The links Sam already
sent stay the same. From a terminal, `svrngs trust` says it before it
prints the link, with the line to type. A club member who asks first is
told what stopped and what to do: *"model can only be read here so far, so
it can’t answer you yet. Ask whoever lent it to allow sending to it; your
link stays the same."* See [Lend to a group you're not
in](docs/guide/borrow.md).

**A link is for a group you're not in.** The new block on each thing you
lend says so. Type the name of a group you're already in on this computer
and the page makes no link: it points you to that group's box under **Who
can open it**, just above.

**`svrngs share <port>` with no `--group`.** Run it again on something you
already lend, to check on it or change it, and it stays lent to the groups
it has. On something new it lends to no one yet and says how to open it to
a group.

**For programs.** Each thing you lend from a port has a new box: "For
programs, such as a chat app: your friends see its address first." Tick it
for a model, or anything else friends point a program at. On their group's
page it then leads with **Play** and the address to copy, in place of a
page to open.

**Who brought an app.** Each of a group's own apps now says who brought it
and when, such as "Brought by Ana on 3 Oct.", and describes itself in its
own line, the one its page declares as any web page does. Apps your groups
already carry keep a line with no step from anyone: Money says
"Who owes whom in your group, and for what." Something lent from this
release on says when it was first lent, under **Address**.

**Installing needs nothing first.** The line you paste to install svrngs
checks the release with a tool your computer already has: `ssh-keygen` on
a Mac and on most Linux computers, else `gpg`. A Mac ships no `gpg`, so
before this the line stopped there and asked for it. See [Signed
releases](#signed-releases).

**The Pantry, for a program you write.** Two more things answer on the
Pantry's address, behind the same key. `GET /pantry/lends` gives what
`list` prints, as JSON. And a request that names no model goes by its
path, `/<person>/<lend>/<path>`, to that person's lend as it is. A path
the Pantry can't follow is refused with what to ask instead, and nothing
is sent anywhere. See [the Pantry's
README](apps/pantry/README.md#for-a-program-you-write).

## V1.14.0, 27 November 2026

V1.14.0 keeps what you lend running after a restart, makes the `svrngs`
command start and update svrngs in one step, and makes a group's page
quicker to read.

**Moving from 1.13.3:** update as you always do, with **Update and
restart** on your home page or `svrngs update`. The first time V1.14.0
starts, it adds the new Keeper program beside `svrngs` by itself, from
the same signed release, with no second restart and nothing for you to
do. If your computer is offline then, svrngs tries again the next time it
starts, or when you press **Update and restart** again. If a package
manager installed svrngs, update the package instead.

**Keep it running.** A program you lend is shared only while it runs. Its
row under **What you lend** now offers to keep it running, even after the
computer restarts. You give svrngs the command yourself: in the terminal
where you started it, paste the line the page shows, such as `svrngs keep
8102 -- `, before your command, and press Enter. Or press **Keep it
running** and type the command and its folder. svrngs shows exactly what
it will run before it keeps anything, keeps it only if it answers on its
port within 30 seconds, and refuses a command or folder that someone else
could change, saying how to fix it. It never reads how a program was
started. On Linux it asks whether to start the program even before you
log in; without a yes, it comes back when you log in. See [Keep it
running](docs/guide/lend.md#keep-it-running).

**One command to open svrngs.** `svrngs` and `svrngs open` start svrngs
if it isn't running, apart from the terminal, and open your home page:
"Your home page is open in your browser." You no longer need to leave a
terminal open or press Ctrl-C afterwards. `svrngs restart` and `svrngs
update` end by saying which version is running. If an older svrngs is
still running after an update, the command restarts it onto the new one.
svrngs stops only itself, by asking its own address, so nothing else on
your computer is touched. A token svrngs can't read is said with the step
that makes a new one.

**A group's page reads at a glance.** A group's apps come first, then
**People**: each person in the group, lit yellow while their computer is
on, like a building's doorbell. On your own pages you're "you", and what
you lend reads as "your …". Two people with one name are "Ana (1st)" and
"Ana (2nd)", by who joined first. Each app or lent thing opens from its
name, and **Address** says the other ways to use it by where you are: in
this browser, from a program on this computer (**Play**), or on a TV or
phone on your WiFi. The words above each list are a line each, and still
say that an app opens as you in that group. The guest limit now says
"Guest limit: 2 at a time on each computer in the group."

## V1.13.3, 21 November 2026

V1.13.3 lets your own apps use what a friend lends at an address, with no
key, never sends svrngs's token anywhere, and only ever updates svrngs
forward.

**Use a friend's model from your apps.** When a friend lends a model, or
anything else you open at an address, press **Play** on it on your home
page. Any program running as you on this computer, such as opencode or an
OpenAI library, can then use its address, `http://<name>.localhost:<port>/`,
with no key, including apps in containers or sandboxes that can't read your
files.
If a program asks for one, type any text, never a real key: svrngs removes
the `Authorization`, `X-Api-Key`, `Api-Key` and `X-Goog-Api-Key` headers,
where programs send a key, before your friend's computer sees a request.
Play reaches only what your friend lent, never svrngs's own addresses
there. Web pages in your browser and other accounts on this computer still
can't use it, and your friend's rules for what they lent still apply. **Stop** closes
it, and **What acts as you** lists it while it's on. svrngs now answers on
`::1` as well as `127.0.0.1`, since some programs look up a `.localhost`
name there first. No other account can take `::1` there while svrngs runs:
on Linux svrngs holds it even while IPv6 is turned off, and a computer with
no IPv6 at all runs svrngs on `127.0.0.1` alone. Nothing svrngs shows asks you to give an app svrngs's own
token any more.

**svrngs never sends your token.** svrngs's token, in `~/.svrngs/token`,
acts as you in every group, so it no longer goes over any connection. The
`svrngs` command, the svrngs entry in your applications menu, Give and the
Omarchy plugin check first, on each connection, that what answers is your
svrngs, then ask with a code that works on that one connection only. A
program holding svrngs's address while svrngs is down gets none of your
token, whatever account it runs as and wherever it runs, and they say how
to start svrngs again. If svrngs hasn't restarted since you updated it,
the `svrngs` command and the menu entry restart it, and Give says to run
`svrngs restart`.

**Your own programs ask with `svrngs ask`.** svrngs now refuses a program
that sends its token as a key, in any of the headers above and however
it writes it, and says what to do instead. From a script in any
language, run `svrngs ask /v1/groups` to read svrngs, or `svrngs ask
<route> '<json>'` to post to it: it prints svrngs's answer, and exits 1,
saying why, when svrngs refuses. A JavaScript program can copy
`apps/client/svrngs.mjs` beside its code instead. To use a friend's model
from a program such as an OpenAI library, press **Play**, as above.

**Updates only go forward.** svrngs installs only a release signed after
its own, whatever page it updates from, so no page can move a computer to an
older svrngs. A computer installed from a link is held to this too.

**The Omarchy bar plugin.** svrngs-fam 0.5.1 needs V1.13.3:
- It updates svrngs from svrngs's own page, and uses the invite only to join.
- It talks only to svrngs running as you.
- **Keep sharing it** keeps a share only to a program of yours.
- **Copy address** on a model turns on Play and copies the address, with no
  key.

Groups and the record work as in V1.13.2. Press **Update and restart** on
your home page, or run `svrngs update` and then `svrngs restart`. Your
phone's page updates itself.

V1.13.3 is the build at `group.svrnme.sh`, from the commit tagged
`v1.13.3`. Its publication and readback are recorded in
svrn-docs `rings/demo/runs/v1.13.3/2026-11-21/README.md`.

## V1.13.2, 20 November 2026

V1.13.2 keeps a game in a container open when friends join it at once.

**Friends can join together.** When you lend a game that runs in a
rootless Podman container, two or three friends joining at the same moment
no longer close its lend. Each of them gets in, and you don't have to
choose what runs on its port again.

Groups and the record work as in V1.13.1. Press **Update and restart** on
your home page, or run `svrngs update` and then `svrngs restart`. Your
phone's page updates itself.

V1.13.2 is the build at `group.svrnme.sh`, from the commit tagged
`v1.13.2`. Its publication and readback are recorded in
svrn-docs `rings/demo/runs/v1.13.2/2026-11-20/README.md`.

## V1.13.1, 20 November 2026

V1.13.1 keeps each lend to exactly what you chose on its port, moves your
computers to svrngs's own relay, and lets a phone at home skip it.

**A lend reaches only what you chose.** A lend is kept to what answered
on its port when you chose it: the sockets that program listens on, or,
for UDP on a Mac, the program itself. Your home page shows you what
answers before you lend it, and `svrngs share` says what it lent, as in
*"Lent garden: python3 in ~/dev/garden."* On a Mac, svrngs doesn't lend a
UDP program that, when you lend it, listens on every address and lets other
programs listen on its port too: it says to have it listen on 127.0.0.1 for
svrngs. svrngs checks the port before each connection it carries, and
before and after each batch of datagrams it sends, and holds the lend
closed when something you didn't choose is there. On Linux, a socket made
under your account in the program's own cgroup to answer one of your
friends, as rootless Podman makes one for each flow to a container's UDP
port, is carried as the program's. A cgroup holds what systemd started
together: a service, or an app and everything started from its window, as
a terminal and the programs run in it. When the program listens anew, after it starts again, or
something else listens on the port, the lend closes, and its line on your
home page says what answers there now.
**Keep sharing it** keeps the same link for the same groups, kept to
exactly what that line showed. Where svrngs can't read the program there,
the line says so instead, *"svrngs couldn’t read what answers on its
port."*, and offers no **Keep sharing it**. In a terminal,
`svrngs approve <name>` says what answers now and asks you first: type `y`
to keep sharing it with that. The Omarchy bar plugin from svrngs-fam 0.5.0
keeps sharing by what svrngs read for it, so a change since is refused.

**After you update, choose what each lend shares.** A lend made before
V1.13.1 is closed until you do. Its line on your home page says: *"shelf
is closed until you choose what it shares. svrngs checks what answers on
its port before each connection, and before and after each batch of
datagrams, and closes it when something you didn’t choose is there."*, then
what answers now. Press **Keep sharing it**, or run `svrngs approve shelf`.
Your friends' links stay the same.

**Your groups meet at svrngs's relay.** When two computers can't reach
each other directly, or a phone opens something you lend, the bytes now
pass through `relay.svrnme.sh`, which svrngs runs, rather than n0's public
relays. They're encrypted end to end, as before. Your computers no longer
ask n0's address lookup where anyone is: your group's record says where
each computer is reached. If our relay doesn't answer, your computers move
to n0's relays, and come back by themselves once it does. While they're
there, the group's **Connection details** on your home page say: *"This
computer can’t reach the public way or anywhere else house usually meets,
so it’s reachable through its backup for now. There’s nothing to do: it
switches back by itself once one of them answers."*

**A group's own relay comes first.** A group made with
`svrngs new --relay <name>` meets at its own relay while it answers, and
at svrngs's only when it doesn't. A relay you run for your group without
`--open` now lets a phone open the group's lends too.
[`docs/guide/relays.md`](docs/guide/relays.md) says how to run one.

**At home, a phone goes direct.** On your home page, **Turn direct
connections on** lets a phone on the same WiFi as this computer get what
you lend straight from it, faster, with no relay between. It's for that
WiFi alone: svrngs knows it by its router, so another network that hands
out the same addresses isn't it. If the phone loses the WiFi mid-film, the
film carries on through the relay, and goes straight to your computer again
once the phone is back on that WiFi. Direct connections stay off until you
turn them on.

**Each computer has its share of the relay.** svrngs's relay is for
connecting, not for carrying films: it passes each computer about
1 Mbit/s, after a burst of 8 MiB. That's plenty for apps, pages and
messages. A phone seeking far into a film through the relay waits only a
few seconds. When a lender's share is used up, a phone asking for something
large of theirs, like a film, gets *"Sam’s computer has used its share of
the public way for now. Play it at full speed on the same Wi-Fi as Sam’s
computer, or in the svrngs app, soon."* Small things still pass. The
lender's home page says *"This computer's share of the public way was used
up on <day>; large things you lend wait until it connects afresh."*
Nothing over a direct connection or a group's own relay is held back.
`svrngs relay --open` holds each computer to the same share.

**A shared folder at rest stays at rest.** A folder you share kept
svrngs busy checking it even when nothing in it changed. Now svrngs
looks again only when something in it changes.

**`svrngs link --origin` works while svrngs runs.** Before, it refused,
saying svrngs was already running. And `svrngs link` now says so when this
computer hasn't reached the server your groups find it through, as
`svrngs new` does.

Groups and the record work as in V1.12.2. Press **Update and restart** on
your home page, or run `svrngs update` and then `svrngs restart`. Your
phone's page updates itself.

V1.13.1 is the build at `group.svrnme.sh`, from the commit tagged
`v1.13.1`. Its publication and readback are recorded in
svrn-docs `rings/demo/runs/v1.13.1/2026-11-20/README.md`.

## V1.12.2, 19 November 2026

V1.12.2 keeps each lend to the program you lent.

**A lend stays with its program.** When you lend something, svrngs now
also notes the program answering on its port: what it runs and how it was
started. Your friends reach only that program. Start it again the same
way and it keeps its lend. If another program answers there, or the same
one started differently, your friends get a closed lend, and its line on
your home page says: *"Another program is answering on shelf's port, so
nobody can open shelf. Start shelf again as you started it, or lend it
again to keep it to what runs there now."* Each lend's line also says
which program it's kept to. A lend you made before V1.12.2 is kept to the
program that first answers it after you update.

A Podman container's lend closes when the container restarts. Lend it
again to keep it to the container that runs now.

**Lend the process you chose.** `svrngs share <port> --pid <id>` lends the
port only if that process is the one answering there. Tools that show you
a process before you lend it, like the Omarchy bar plugin, use it.

Groups and the record work as in V1.12.1. Press **Update and restart** on
your home page, or run `svrngs update` and then `svrngs restart`. Your
phone's page updates itself.

V1.12.2 is the build at `group.svrnme.sh`, from the commit tagged
`v1.12.2`. Its publication and readback are recorded in
svrn-docs `rings/demo/runs/v1.12.2/2026-11-19/README.md`.

## V1.12.1, 19 November 2026

V1.12.1 keeps each lend to the app you lent, not only to your account.

**A lend stays with the app you lent.** When you lend a program, svrngs
now also notes the app sandbox it runs in, if any. On Linux that's a
Flatpak. On a Mac it's Apple's App Sandbox, which every App Store app runs
in. svrngs passes your friends only to a program in that same sandbox, or
in none. If another app answers in its place, your friends get a closed
lend, and its line on your home page says: *"Another program is answering
on shelf's port, so nobody can open shelf. Start shelf again, or stop
lending it and lend what runs there now."* A Flatpak or App Sandbox app
you lend keeps its lend when it restarts.

Groups and the record work as in V1.12.0. Press **Update and restart** on
your home page, or run `svrngs update` and then `svrngs restart`. Your
phone's page updates itself.

V1.12.1 is the build at `group.svrnme.sh`, from the commit tagged
`v1.12.1`. Its publication and readback are recorded in
svrn-docs `rings/demo/runs/v1.12.1/2026-11-19/README.md`.

## V1.12.0, 18 November 2026

V1.12.0 installs an update only when it is signed, and keeps each lend to
the program you lent.

**Updates only from a signed release.** Before, svrngs checked an update
against the checksums on the page it was installed from, so whoever ran
that page chose what your computer installed. Now `svrngs update`, and
**Update and restart** on your home page, install a new svrngs only when
the svrngs release key signed its checksums and the download matches
them. An update without that signature, one changed after it was signed,
or one older than the last svrngs this computer installed is refused.
`svrngs update` says why, and so does your home page, where the offer
would be, with nothing to press. The trade: if you run your group's page
yourself, it must serve each release's `get/SHA256SUMS.sig` beside its
`SHA256SUMS`, or the computers installed from it don't update.

**Install exactly the release you checked.** If you checked a download
against the release key yourself, as *Signed releases* above shows, give
the installer that file:
`sh install.sh --archive svrngs-<os>-<arch>.tar.gz '<your link>'`. It
installs that file and downloads no svrngs from the page, which it uses
only to join your group. With `--give`, `--give-archive` does the same
for Give's file.

**Uninstall, keeping your data.**
`curl -fsSL https://group.svrnme.sh/install.sh | sh -s -- --uninstall`
stops svrngs and Give, and removes them, the svrngs opener, and what
starts them when you log in. It keeps `~/.svrngs`, your key and your
groups' copies, and says how to delete it. It doesn't leave your groups:
run `svrngs leave <group>` first for any you mean to leave.

**Your sign-in link works only for you.** `svrngs open` opens your home
page signed in, by a link that works once. Before, another account on the
same computer could read that link as your browser opened it, and use it
first. Now only a browser that runs as you on this computer can use it.
Another account's program gets *"This open can be used only by a browser
you run on this computer."*, and your browser still gets in.

**A lend stays with the program you lent.** When you lend a program,
svrngs now notes which account runs it. If another account's program
starts answering on that port, say after yours stops, your friends get a
closed lend: *"ada's shelf is closed for now: another program is
answering in its place on ada's computer. Try again once ada starts shelf
again."* Its line on your home page says why and what to do. Before,
svrngs passed your friends to whatever answered there.

**On a Mac, svrngs lends only programs that run as you,** since there it
can see only your own account's programs. Lending one that runs as another
account is refused with how to fix it: *"svrngs can't lend port 8096: the
program there doesn't run as you, and on a Mac svrngs can keep a lend
only to programs that run as you. Run it as you, then lend it again."* A
lend of such a program from before this release closes, and its line on
your home page says so. On Linux, svrngs still lends a program that runs
as another account, such as a system service, and keeps the lend to that
account.

**`svrngs new` works while svrngs runs.** Before, on a computer where
svrngs starts when you log in, `svrngs new` refused, saying svrngs was
already running. Now the svrngs running there makes the group, and the
command prints its link and folder. If this computer hasn't yet reached
the server your groups find it through, it says so.

**A plainer question about apps.** When you lend a program that apps
could send to, svrngs asks whether apps your friends open may send to it.
The question now says first that people in your group can use all of it
that isn't kept back, and that without your yes, those apps only read it.

Groups and the record work as in V1.11.2. Press **Update and restart** on
your home page, or run `svrngs update` and then `svrngs restart`. Your
phone's page updates itself.

V1.12.0 is the build at `group.svrnme.sh`, from the commit tagged
`v1.12.0`. Its publication and readback are recorded in
svrn-docs `rings/demo/runs/v1.12.0/2026-11-18/README.md`.

## V1.11.2, 18 November 2026

V1.11.2 lets you install svrngs with pacman, and makes its Linux programs
harder to attack.

**Install with pacman.** On Arch Linux,
[`packaging/arch`](packaging/arch/README.md) builds svrngs, and Give if
you want it, from the signed release. makepkg checks every download
against the svrngs release key before it installs anything. svrngs then
runs as your user's service, shows in your app menu with its icon, and
`svrngs update` leaves updating to pacman.

**The installer is signed too.** Each release on GitHub now carries
`install.sh` with its signature, so whatever installs svrngs for you can
check the installer before it runs it.

**Harder to attack on Linux.** svrngs and Give for Linux now load at a
different address each time they start, and make what they load
read-only before they run, as most Linux programs do.

Groups, lends and the record work as in V1.11.1. Press **Update and
restart** on your home page, or run `svrngs update` and then
`svrngs restart`. Your phone's page updates itself.

V1.11.2 is the build at `group.svrnme.sh`, from the commit tagged
`v1.11.2`. Its publication and readback are recorded in
svrn-docs `rings/demo/runs/v1.11.2/2026-11-18/README.md`.

## V1.11.1, 18 November 2026

V1.11.1 is a security release: update now.

**A device you remove stays removed.** Before, a computer or phone that
another of your devices removed could come back. It signed a removal of the
device that removed it, as if it had never seen its own, and both stood
again. Pressing **Leave** on two of your computers at once cancelled out
the same way, and you stayed in the group. Now your removals of your own
devices never cancel each other. A device you remove stays out, and if two
of your devices remove each other, both are out. The trade: a stolen phone
can remove your other computers too, and then your group's keeper invites
you again. A removal by your group's keeper holds as before.

**A lend whose program isn't running says so.** Before, a friend's lend
whose program had stopped looked like any other, and opening it was the
first anyone heard. Now its line says *"Not running now."* on your home
page, your phone and your friends' pages.

**Examples, a ladder.** [`docs/guide/examples.md`](docs/guide/examples.md)
shows how each example is made: use one, open one up, run one, then make
your own.

Groups, lends and the record otherwise work as in V1.11. Press **Update
and restart** on your home page, or run `svrngs update` and then
`svrngs restart`. Your phone's page updates itself.

V1.11.1 is the build at `group.svrnme.sh`, from the commit tagged
`v1.11.1`. Its publication and readback are recorded in
svrn-docs `rings/demo/runs/v1.11.1/2026-11-18/README.md`.

## V1.11, 18 November 2026

V1.11 lets you lend a program that wants a key on each request from your
home page, and tells you which svrngs you run.

**Lend a program that wants a key.** Some programs want a header on every
request, such as llama-server started with `--api-key`. Before, you could
lend one only from a terminal. Now open its line under **What you lend**.
It says *"If coder wants a header on each request, add it here: for
llama-server started with --api-key abc123, Authorization with Bearer
abc123."* **Header:** already says `Authorization`. Type `Bearer` and your
key in **What it says:**, then press **Add this header**. Your friends'
next request carries it, with nothing restarted. A program that wants
another header, such as `X-API-Key`, gets it the same way, and **Stop
adding** takes one off.

**Your key stays on your computer.** The line names the header, never what
it says, and your friends never receive it. svrngs puts its own in place of
any header of that name a friend sends, and drops it from any answer that
repeats it. The trade: the program sees all your friends arrive with the
one key, so it can't tell them apart. A program that signs each person in
itself, such as Jellyfin or Immich, takes no header, since one for everyone
would make them all one person to it.
[`docs/guide/lend.md`](docs/guide/lend.md) has the rest.

**`svrngs version` says which svrngs you run**: its release and the commit
it was built from. Each release now has one number, so V1.11 is
*svrngs 1.11.0*.

**A package updates the svrngs it installed.** A package can put one line
beside svrngs saying how it's updated: for svrngs in `/usr/bin`, in
`/usr/lib/svrngs/updated-by`. svrngs then never replaces itself.
`svrngs update` says that line and changes nothing, and your home page
offers no update. Installed with the line from your group's page, svrngs
updates itself as before. Either way, svrngs no longer tries to replace a
copy it can't write over: before downloading anything, it says that
whoever installed it there updates it.

**Spot, an example to run.** In a checkout of svrngs, `apps/spot` lends your
group a model you pay a provider for, for a night, without giving anyone
your key: svrngs adds it to each request as a header. Your friends chat
with it from a phone. You see who used how many tokens, never what they
wrote, and it stops answering at the time or token count you set.
[`apps/spot/README.md`](apps/spot/README.md) says how.

Groups, lends and the record otherwise work as in V1.10.1. Press **Update
and restart** on your home page, or run `svrngs update` and then
`svrngs restart`. Your phone's page updates itself.

V1.11 is the build at `group.svrnme.sh`, from the commit tagged `v1.11`.
Its publication and readback are recorded in
svrn-docs `rings/demo/runs/v1.11/2026-11-18/README.md`.

## V1.10.1, 17 November 2026

V1.10.1 is a security release: update now.

**An app's own service worker runs apart from svrngs's.** Before, svrngs
ran an app's service worker inside its own worker, with no rules on what
its code could do. There it could use what svrngs holds for that app's
address, and load and run code from anywhere. Phones ran an app's worker
that way from V1, and computers from V1.4. Now the app's worker runs in a
worker of its own, which its page starts, under the same rules as the
app's pages. It answers only what that page loads: its scripts, styles,
images, media and data. Every page, frame and worker the app opens comes
from the computer that lends it, as svrngs serves it, never from the app's
worker. svrngs's own worker runs only svrngs's code, under rules of its
own.

**What an app sees.** `register` works, and the app's worker runs while
its page is open. Opening any of the app's pages is answered by the
computer that lends it, never by its worker, so an app can't open offline
from its own worker. In its worker, `clients` and `skipWaiting` do
nothing.

**One redirect is now refused.** On a computer, when a lent service
answers a page's request for data with a redirect to another address, the
request fails, because following it could send svrngs's proof for that app
on to that address. A page that redirects still opens.

**Your home page keeps apart from your apps.** An app that your home page
opens, or that opens it, gets no handle on it, and in Safari's engine
doesn't share its process.

Groups, lends and the record work as in V1.10. Press **Update and
restart** on your home page, or run `svrngs update` and then
`svrngs restart`. Your phone's page updates itself.

V1.10.1 is the build at `group.svrnme.sh`, from the commit tagged
`v1.10.1`. Its publication and readback are recorded in
svrn-docs `rings/demo/runs/v1.10.1/2026-11-17/README.md`.

## V1.10, 16 November 2026

V1.10 makes inviting people one press, and its short address easier to
read aloud.

**One press invites people.** On a group's page, **Invite people** shows
your invitation three ways: a link to paste in a chat, a short address to
read aloud, and a QR code for a phone's camera. Each has its own Copy, and
the focus moves to **Copy the link** once the invitation is made.
**Close joining** ends all three at once. **Invite someone to** your group
is gone, since it made a second invitation that ended the first;
`svrngs link` still makes a link.

**It works on every computer.** Before, the short address worked only on a
computer set up for it by hand, and everywhere else **Invite people here**
said joining was unavailable. Now a computer uses svrngs's own address
service, `join.svrnme.sh`, unless its data folder names another in a
`join-resolver` file. If that service doesn't answer, the link and the QR
code still work, and the page says to retry the short address in a minute.

**A short address is three words and a number**, such as
`cedar-otter-robin-4821`, instead of five words. No two of its words are a
letter apart, so a word with one letter wrong, missing or added still
finds the invitation. Capitals, and spaces or dots between the parts, are
fine too. An address that can't be read says which word it couldn't
read, and to check it with whoever gave it to you. Five-word addresses
given out before keep working until they end.

**Guessing an address is held back.** An address that matches no
invitation counts against the network it came from: after 30 in an hour,
or 100 in a day, that network is told to try again later. Finding a real
invitation counts for nothing.

**Adding your phone asks first.** While an invitation is letting people
in, **Add your phone or another computer** says that its link would end
that invitation, and makes the link only when you press it again.

**A phone at a short address joins in its browser.** Before, it was shown
the line that installs svrngs, which a phone can't run.

**Windows is told what to do.** svrngs runs on Mac and Linux for now. A
Windows computer is no longer shown a Terminal line that can't run there:
*"svrngs runs on Mac and Linux for now, not on Windows. To join from your
phone, open this same link or address on it."*

**Plainer words.** The line to install says *"Paste this line into
Terminal and press Return,"* and that in about a minute a page opens with
the group's shared folder. The welcome suggests saying hello by dragging a
photo, or any file, into the folder.

Groups, lends and the record work as in V1.9. **Update** on your home
page, or `svrngs update`, then restart svrngs, before you invite anyone: a
V1.9 computer can't read the new short addresses. Your phone's page
updates itself.

V1.10 is the build at `group.svrnme.sh`, from the commit tagged `v1.10`.
Its publication and readback are recorded in
svrn-docs `rings/demo/runs/v1.10/2026-11-16/README.md`.

## V1.9, 16 November 2026

V1.9 lays out your home page so a large group fits on it, and you can now
remove someone from a group there, with no terminal.

**A group's page opens on its people.** **People** is open at the top, one
line a person, so 28 people take four rows of a wide window. Under it come
**Shared apps** and **Shared files**, then who you have over. The
invitation buttons, which were under **Manage this group**, come after
those. On the overview, each group's card says who is on and what is
shared: *"On now: 6 of 8. Shared apps: 8. New versions to review: 1."*

**Press a person for what they share.** Pressing someone under **People**
shows how they stand and when they joined, *"Sam, on now, joined 31
Oct."*, and each thing they share in the group, as a link to where it
opens on the page. If you decide who is removed from the group, the same
box holds **Remove Sam from House**, which says what that does, then
**Remove Sam**: two presses, since the page can't undo it. Anyone else gets
**Ask to remove Sam**, which asks whoever decides. The **Done in a
terminal** section is gone, and `svrngs remove` still works.

**Shared apps are grids of small cells.** A cell is the thing's name, and
the name is its link. The sentence saying what opening a thing lets it do
is said once, above the cells it is true of, and it starts with where they
run: *"What is here runs on the computer of whoever lends it, and opens
only while that computer is on."* An app in the group's folder says it
opens while any computer in the group is on. An app that also opens your
friends' things still asks with a button, **Open** and its name.

**Address.** A thing that opens in a tab has an **Address** button in its
cell. It shows the thing's address, **Copy its address for a program** and
**Open it to this WiFi**, which were under **Manage this group**.

**What you lend is a line a lend.** Under **What you lend**, press a lend's
line to open its settings. A lend that waits on you for an account or a
key is open already.

**Add an app says what an app is.** *"An app here is a folder in this
group’s shared files, under apps: a page, index.html, and whatever it
needs."* The apps that come with svrngs are listed as examples, *"to use
or to change"*, on your phone's page too. A program already running on
your computer is lent from **This computer** instead, and the fold says
so.

**Screen readers and keyboards.** Each button is named with what it acts
on, as *"Address of Kim’s navidrome"*, each way to open a thing is tied to
the sentence saying what opening it allows, a group's page and **This
computer** each have a first heading, and the page's text follows the size
you set in your browser. We checked this in Chromium. We haven't run
VoiceOver in Safari, or Firefox.

Groups, lends and invitations work as in V1.8.2. **Update** on your home
page, or `svrngs update`, then restart svrngs. Your phone's page updates
itself.

V1.9 is the build at `group.svrnme.sh`, from the commit tagged `v1.9`.
Its publication and readback are recorded in
svrn-docs `rings/demo/runs/v1.9/2026-11-16/README.md`.

## V1.8.2, 15 November 2026

V1.8.2 fixes three things you could run into after updating to V1.8.

**"What you lend" shows again.** On a computer that still had groups made
before V1.8, the home page's **What you lend** section never appeared, and
**What acts as you** with it: the page kept waiting on the older groups,
which say only that they were made by an older svrngs. Now it leaves them
out, and both sections show on **This computer**.

**Opening a lend on your WiFi works with a VPN on.** With a VPN that carries
all your traffic, such as Mullvad, WireGuard, OpenVPN or a Tailscale exit
node, opening a lend to this computer's WiFi said *"this computer cannot
tell which WiFi it is on"* and opened nothing. svrngs now reads the WiFi or
cable your devices are on, whatever the VPN does with your traffic, so a
café's WiFi still reads as the café's and your lends stay closed there.

**Your VPN may still keep your TV out.** Many VPNs refuse the devices on
your own WiFi until you let them in (Mullvad's *Local network sharing* is
off at first). When a VPN is on, the lend's line now says so: *"This
computer's traffic goes through a VPN, which may keep devices on this WiFi
from reaching it: if one cannot open it, allow local network sharing (LAN
access) in your VPN's settings."* svrngs never changes your VPN's settings.

**Opening an app works every time in Linux's WebKit browsers.** In a
browser built on WebKit on Linux, such as GNOME Web, about one opening of
an app in a few hundred said *"This could not be opened. Open it again
from your group's page."* Opening it again worked. Now every opening
works.

Everything else works as in V1.8.1. **Update** on your home page, or
`svrngs update`, then restart svrngs.

V1.8.2 is the build at `group.svrnme.sh`, from the commit tagged `v1.8.2`.
Its publication and readback are recorded in
svrn-docs `rings/demo/runs/v1.8.2/2026-11-15/README.md`.

## V1.8.1, 14 November 2026

V1.8.1 opens the newest page every time, invitations included, with no
reload by hand. Until now, an invitation opened in a browser that had been
to `group.svrnme.sh` before could say *"This browser could not open the
page."* until a hard reload. The browser was showing the copy of the page
it kept from an earlier visit, which couldn't read a newer invitation. Now
a browser fetches the page each time it opens it, and uses its kept copy
only when there's no connection, so a phone offline still opens its group.
A page left open loads again by itself when a new version arrives.

**Reload once if the old page shows.** A browser that kept V1.8's page may
show it one more time, the first time it opens after V1.8.1. Reload and the
new page opens; from then on it won't happen again.

svrngs on your computers works as in V1.8. If your home page offers
**Update**, taking it changes nothing else.

V1.8.1 is the build at `group.svrnme.sh`, from the commit tagged `v1.8.1`.
Its publication and readback are recorded in
svrn-docs `rings/demo/runs/v1.8.1/2026-11-14/README.md`.

## V1.8, 13 November 2026

V1.8 brings every group under one set of rules: who is in it, who keeps it,
removals, leaving, handing on, recovery, lending and guests. **Groups made
before V1.8 can't be changed after updating.** Each one stays on your
computer and you can still read it, and its page says to make it again.
Update every computer in the group, then one of you makes the group again
and invites everyone back.

**Make your group again.** After you update, an older group's section on
your home page says *"Pier was made by an older svrngs, so nothing in it
changes now. To carry on, make it again and invite people by link."* The
terminal says the same, and so does one of its old invitations. Nothing new
reaches that group and nobody joins it, but its folder stays where it was.
To carry on together, make a new group on your home page and send everyone
its link. Copy what you want to keep from the old folder into the new one,
and tick the new group under **Who can open it?** for each thing you lend.

**Update before you join the new group.** A computer still on V1.7 can't
join a group made on V1.8. Whoever makes the group again updates first, and
so does everyone they invite: **Update** on the home page, or `svrngs
update`. Someone installing svrngs for the first time from the link gets
V1.8.

**Handing on the group waits for a yes.** When the person who keeps the
order of removals hands it on, it passes once the other person accepts it,
with **Accept it** on their home page or `svrngs accept <group>`. Until
then nobody decides who is removed, and the one who handed it on can **Take
it back**. You can now leave a group you keep without handing it on first;
svrngs says before you go that nobody keeps the order of removals until the
others agree on who does.

**Choose how many guests each computer can have.** Each computer can have
two guests at once. The group's keeper changes that for the whole group with
**One fewer** or **One more** beside the group's visits on the home page, up
to 8. Lowering it ends no visit already going. A guest's link opened while
a computer has as many as it can lets nobody in: stop a visit, then send a
new link. A guest's own page now confirms which computer is hosting them,
so nobody else in the group can take over or cancel someone's guest.

**Apps can read what your friends lend.** Movie Night joins Money, Events
and House rules: it shows the films your friends lend through Jellyfin, and
who has each, and writes nothing. An app reads a friend's lend only after
you open it from your home page, where its line says whose lends it reads,
each with a box you can untick. To let apps read something you lend, make
one account in it for your group and save it with **Save the account**
under **What you lend**, or `svrngs share --readers`. svrngs keeps what the
program gives it, not the password, and apps can only look.

**Lending.** `svrngs share --program` is the new name for `--kind`, and the
old spelling still works. svrngs knows Immich (2283) and Audiobookshelf
(13378) by their ports, and a slip such as `Jellyfin` gets *"Did you mean
jellyfin?"*

**For people who build apps.**
- `svrngs --help` opens with how to build an app in your group's folder,
  and `svrngs guide` prints the guide.
- `svrngs check ~/svrngs/<group>/apps/<name>` says what the browser will
  refuse, by file and line, and the app's line on the home page says the
  same.
- A change you make to an app runs for you at once. Everyone else still
  chooses **Open the new version**.
- An app writes up to 200 entries as one person at once, then one every 18
  seconds. It reads a lend up to 600 times at once, then 10 a second.
- `reads.txt` beside `index.html` names the programs an app reads, and
  `sends.txt` those it may send to, where the lender's terms allow it.
  [`docs/guide/build.md`](docs/guide/build.md) has the whole of it.

**Smaller changes.**
- A computer no longer writes to the group's record each time it hops to
  another meeting point and back for a minute. Those lines were most of
  what a busy group's record held. Reading the record after a change takes
  about half as long as before.
- Your home page says which files are still only on a computer that's off:
  "3 files are still only on Ana's computer. They'll arrive when it's back
  on."
- A computer sending large files to several others sends them in turns, so
  its internet connection stays usable meanwhile.
- Each lend's line on your home page starts with **Open** and its name.
  **Shared apps** and **Shared files** are apart, with **Open shared files
  in Finder** and **Folder location**.
- In Give, the person whose computer keeps an app can **Stop running and
  keep a copy**, and start it again from that copy.

V1.8 is the build at `group.svrnme.sh`, from the commit tagged `v1.8`. Its
publication and readback are recorded in
svrn-docs `rings/demo/runs/v1.8/2026-11-13/README.md`.

## V1.7, 7 November 2026

V1.7 lets you choose which of your groups can open what you lend, welcomes
new people into a group through a short address, gives the home page one
page per group, and keeps a phone's group working through a lost
connection. Update the computer that keeps your group first, then
everyone else's.

**Update your group's keeper first.** Computers on V1.6 and V1.7 don't
list each other's lends, so until a computer is updated, what it lends
isn't shown to the others, and it doesn't see theirs.

**Choose who can open what you lend.** Each lend on your home page asks
"Who can open it?", with one box for each of your groups. From a terminal,
`svrngs share <port> --group <group>` says which groups can open it; say
`--group` again for more. `svrngs unshare <name> --group <group>` takes
one group off and keeps the rest. When you update, each lend you already
have stays open to the groups this computer is in at that moment. A group
you join later doesn't get it unless you choose. Taking a group off a lend
cuts what its people already have open within two seconds, and an app's
sign-in and its saved entries follow the same choice.

**Welcome people with a short address.** **Invite people here** on a
group's page makes a temporary address that's easy to type, such as
`join.svrnme.sh/cedar-otter-moon`, which you can close at any time. Each
person who opens it gives their name once and installs svrngs. They then
arrive at a welcome to that group and its shared folder, with a way back to
all their groups. If the address service can't answer, the page says that
joining is temporarily unavailable; it never says the invitation has
ended, and people already in the group keep working.

**One page for each group.** The home page now shows your groups first.
Each group has its own page, and **This computer** holds the connection and
the address that opens svrngs again. The old long page stays at `/?ui=a`
for about two weeks.

**A phone keeps going.** A phone on the group's page joins through the
public meeting point when the group's own one can't be reached from it. It
learns the group's meeting points from the group's computers, with no new
invitation. When no computer answers, it says "This page keeps asking."
and tries again by itself until one does, so at home with the internet out
the same group keeps working, with nobody joining again.

**An app carried by several computers is one app.** Its copies on the
group's computers share one address in the group, and whichever computer
carries it serves it. A computer still on V1.6 lists its copy at its own
address, as before.

**Smaller fixes.**
- `svrngs restart` stops svrngs and starts it again, so you can use a new
  one after `svrngs update`.
- `svrngs open --print` shows an address you can open in another browser
  within a minute.
- The install line stops an svrngs that was started by hand, so a join
  after it isn't refused as already running.
- When an app's answer is lost after you send something, the page says to
  check whether it arrived before you send it again.

V1.7 is the build at `group.svrnme.sh`, from the commit tagged `v1.7`. Its
publication and readback are recorded in
svrn-docs `rings/demo/runs/v1.7/2026-11-07/README.md`.

## V1.6, 3 November 2026

V1.6 lets a computer join another group while svrngs is running, and lets
svrngs update itself from the page it came from.

**Join another group without stopping svrngs.** On a computer where svrngs
runs from login, as `install.sh` keeps it, `svrngs join` used to refuse:
"svrngs is already running on this computer; stop it, then run this again."
Now `svrngs join <link>` asks the svrngs already running to join — the same
computer joins the second group, places its folder at `~/svrngs/<group>`,
and the running svrngs keeps running, for both groups. Your home page draws
every group you are in as its own section, and a group joined from a
terminal appears there the next time you come back to the page, with no
reload. A computer whose svrngs is from before this release still says to
stop it first.

**svrngs updates itself from its page.** The home page says when a new
svrngs is ready, with one Update button; `svrngs update` does the same from
a terminal. The new program comes from the page this computer was installed
from, is checked against that page's `SHA256SUMS` before it replaces the
running one, and svrngs restarts into it (launchd on macOS, systemd on
Linux). `install.sh` keeps the checksum it already checks; Give still
follows the install line.

**A stale page worker never answers a newer build**, and the page reloads
itself after an update.

V1.6 is the build at `group.svrnme.sh`, from commit `SOURCE`, tagged
`v1.6`. Its publication and readback are recorded in
svrn-docs `rings/demo/runs/v1.6/2026-11-03/README.md`.

## V1.5, 3 November 2026

V1.5 adds more than one way for computers to reach their group, fixes a
few things the pages did not say or carry correctly, and makes the pages'
JavaScript code easier to read and extend.

**More than one meeting point.** A group can name several of its own
meeting points with `svrngs new --relay <name> --relay <another>`. Computers
try the group's own first, fall back to the built-in ones while none
answers, and return when one answers again. A computer joining starts with
the meeting points in its invitation rather than waiting on an unrelated
internet service first. A local-network-only run joined, shared files and
opened lends with the internet unavailable. Recovery can still take time;
the recorded one-host fallback run took 22–78 seconds to reopen a lend.

**Update computers before using the new invitations.** Invitations carrying
two meeting points need V1.5. Older computers keep using the group's
previously saved meeting point; they do not gain the new fallback behavior.
If updating from V1.3.1 or earlier, follow V1.4's keeper-first and browser
opening instructions below too.

**Loading stays visible.** After making or joining a group, your home page
says it is reading that group until its people are loaded. A group already
on the page keeps its section while that happens.

**A refused Stop says why.** If Stop under **What apps use** cannot be
completed, its reason appears beside that Stop.

**Binary messages travel correctly.** The browser's connection to a lent
app now handles split WebSocket headers, the two-byte length form, and
DataView payloads correctly.

**For developers.** The pages' JavaScript is formatted, checked through
JSDoc types and structural lint, and split into named views, pure machines
and I/O edges. The code in the repository is still the code that runs:
there is no JavaScript build transform. The focused closing review and
verification are recorded in svrn-docs `rings/demo/runs/economize/2026-11-03-js-read/CLOSE.md`
and svrn-docs `rings/ralph/REVIEW_FINDINGS.md`.

V1.5 is the build at `group.svrnme.sh`, from commit `5a4cb567`, tagged
`v1.5`. Its publication and readback are recorded in
svrn-docs `rings/demo/runs/v1.5/2026-11-03/README.md`.

## V1.4, 2 November 2026

V1.4 rebuilds both pages, your computer's and your group's, and closes the
ways another program or app could act as you. Update the computer that
keeps your group first, then everyone else's.

**Update your group's keeper first.** An app you open from your group's
page now saves an entry only once your group's page approves it, while the
app is open to you, so an app can't save as you after its time runs out.
Until the computer that keeps your group runs this svrngs, saving in an app
says "The group's keeper needs to open the new svrngs before apps can save
entries." A computer still on V1.3.1 shows on the group's page as running
an older svrngs, and what it lends isn't listed there until it's updated.

**Open svrngs from your computer once.** Your browser now proves each
request to svrngs with a key of its own, never a cookie, so another
program on your computer can't use your browser's place. The first time
after you update, a page says "Open svrngs from your computer". Do that,
and every app opens as before.

**Apps write only when you ask.** An app on your computer saves an entry
as you only for a request your browser made in that app. A program sends
`x-svrngs-append` with the kind its lend declares. Saying you're coming
through the room's door on the local network isn't saved any more,
because that door can't tell who you are. Open the event from your group's
page instead.

**Safer on your computer.** svrngs's own folder and secret files are
private to you from the moment they're made. A synced folder can't be led
outside itself by a link. A Give card can't reach into your computer's
files. Pantry's token goes only to Pantry.

**The same pages, rebuilt.** Both pages draw what they did, and update in
place when something changes, with no reload.

## V1.3.1, 31 October 2026

V1.3.1 makes everything your group lends something you can bookmark, on a
phone and on a computer, and opens lends in Safari on an iPhone again. The
group's page has the phone half already. Update your computers for the
rest; a computer still on V1.3 works with everyone as before.

**Bookmark what your group lends.** Every lend has an address that doesn't
change. Open it any time in a browser that has joined, and it opens, even
after the browser has stopped it or its pass has run out: svrngs takes you
through your group's page and back to the same place. On a computer, each
lend's row has a link to keep, with **Bookmark this**, and a lend's address
on your own computer, `http://<label>.localhost:<port>/`, now opens there
too, through your home page. A browser that hasn't joined says so, in
place of a page that doesn't exist.

**Open a lend by its name.** `films@Sam` opens Sam's films: add
`#open=films@Sam` to your group's page, or `&open=films@Sam` to the end of
your group's link. Two people with one name are told apart by when each
joined, `films@Sam (joined 24 Oct)`, so a name never opens the wrong thing,
and a name that matches nothing says so. The day someone joined is now
counted in UTC on every page, so a name works the same in every time zone.

**On an iPhone, keep your group on the Home Screen.** Safari can forget a
site, and you with it. A page on the Home Screen keeps its own, but it
doesn't share Safari's, so add your group's page to the Home Screen first
and join from there. The page says so before it asks your name, and the
Home Screen shows svrngs's mark.

**Lends open in Safari on an iPhone again.** Since V1.2, Safari on an
iPhone said "This could not be opened" for every lend, while other phone
browsers opened them.

**In two groups?** A lend's address opens in the group that lends it. If
both lend it, the page asks which.

**Smaller things.** Every page shows svrngs's mark in its tab. On a
computer, the group's page says how a lend reaches you, under **How this
reaches you**. An address the page can't read says why. A browser that
keeps no cookies for sites on localhost is told so, in place of going round
and round.

V1.3.1 is the build at `group.svrnme.sh`, from commit `086e216b`, tagged
`v1.3.1`.

## V1.3, 27 October 2026

V1.3 lends anything on a port, a game included, and Give keeps one for
your group on whichever of your computers is on. svrngs now opens only
from your own computer, and a program shows its token. Update every
computer in your group: a computer still on V1.2 shows a port a friend
lends as an app it can't open, and has no Play.

**Lend a game, or anything on a port.** svrngs carried only pages before.
Now a program that speaks UDP or TCP, such as a Factorio or Minecraft
server, is lent with `svrngs share <port> --udp --kind <name>`, or
`--tcp`. On each friend's home page its row has **Play**. Pressing it
opens the game on their own computer and copies the address to paste into
the game: "Connect to 127.0.0.1:41821." The address is the same each
time, so the game's list of servers keeps working. While Play is on, any
program on that computer can reach the game as that person, so it is
listed under "What acts as you" with its Stop, and nothing listens once
it's off. Someone removed from the group is cut off within seconds,
whatever their own computer does. Not yet played between two homes: one
rehearsal ran 9 minutes of Factorio with both computers on one desk, with
no desync and no drop. How a game plays through a relay is still to be
seen.

**Keep a game for the group.** [Give](apps/give/README.md) keeps an app
such as a Minecraft or Factorio server on one of your computers at a time,
in Podman, and copies its world to everyone every five minutes and
whenever it stops. Someone brings Give to the group once, with `give page
<group>`, and then everyone has its page. **Start it for the group** asks
only what the game's makers ask of whoever runs it, such as Minecraft's
terms. Moving out? **Move it to…** another computer: its person says yes,
and it starts there from the last copy, so nothing is lost. If the
computer keeping it goes quiet for fifteen minutes, anyone whose computer
can keep it is asked **Keep it here?**, with the newest copy. When the old
computer comes back, what it had since is kept as a copy anyone can
**Start instead**. Nothing is merged and nothing is thrown away. A
computer that keeps needs Podman and Give's program, and Give's page gives
the line for the program: svrngs's own line with `--give` at the end, from
your group's page. Computers without them still play and still hold the
copies. That's the trade: a game kept by whichever of you is on, a few
minutes of play at risk when its computer dies, for a server nobody rents.

**Open svrngs from your computer.** Your home page, and each app your
computer opens, now open only from svrngs on this computer. svrngs puts an
opener in your Applications, or on Linux in your applications menu: open
it, and your home page opens. After that your bookmarks keep working,
across restarts. Reached any other way, the page says "Open svrngs from
your computer". Before, a program in a container on a Mac could reach your
home page and act as you. Now it is refused.

**For developers.** A program on this computer that uses the record API
shows the token in svrngs's data folder, `Authorization: Bearer <the
token file>`; without it every route answers 401 `no_token`, naming the
file. svrngs's command and its own apps already do. `svrngs open` opens
the home page from a terminal. A carried app's `svrngs/acts` says the page
its group's links are on, as `page`. Give links no part of svrngs: it
uses the record API, `svrngs share`, the group's folder and its own page,
and an app joins its shelf as one `compose.yaml` with five lines of
`x-svrngs` (`apps/give/README.md`).

**A friend's computer that restarts is found again in seconds.** Before,
when a friend's computer restarted, yours could go on trying the way it
had reached the old one, and what you wrote waited a minute or more to
reach them. Now yours lets that go and finds them again, in about 4
seconds (svrn-docs `rings/demo/runs/redial/2026-10-27/`).

**In Money, the payer names who was in on it.** Money's form asks "Who
was in on it?", with each other person by name. Each one named sees
"Kim says you were in on Friday’s pizza: $18.00." on their own Money
page, with "Yes, I was in on pizza" and "Not me". The payer names, but
never signs for anyone: a share is yours only once you say so. Money's
page shows it as soon as you're named, with no reload.

**Your home page leads with what's in your group.** Each app is a link
of its name, such as **Money**, with what it does as you beside it: "It
reads and writes who paid for what, and who owes whom." Pressing it is
still your yes, and nothing else is asked; the phone's group page says it
the same way. Opening an app to this WiFi has moved below your group's
list. The buttons say **Invite someone to House** and **Add your phone or
another computer**, and how to open the page again is at its foot. In
no group yet, it shows only how to join a group from a link, or make
one. After you join, the group's page says "You’re in House, as Ana",
and each app says what it's for before what opening it lets it do.

**Two people with one name stay two in Money and Events too.** Money keeps
a balance for each person, and Events lists each person who's coming, even
when two of them share a name. The pages tell them apart by when they
joined: "sam (joined 3 Oct)". So do the lists of who's visiting, who was
removed, and whose computer didn't answer. An entry a computer wrote for
someone before V1.2 still counts as theirs. If an older Money said someone
paid sam back while two people are called sam, Money says it can't tell
which sam, and the payer can say it again.

V1.3 is the build at `group.svrnme.sh`, from commit `d21578a6`, tagged
`v1.3`.

## V1.2, 25 October 2026

V1.2 brings House rules, where your house writes down what it
agrees and how it agrees it, and it makes plain what can act as you: an app
says what it does as you when you open it, and only your own phone or
computer writes as you. Update every computer in your group: until all of
them are on it, an older one leaves out what your phone writes in an app.

**Opening an app is your yes.** The button that opens an app says what it
does as you: "Open Money. It reads and writes who paid for what, and who
owes whom.", or "Open Sam’s notes. It writes what you say there into
House’s record, as you. It also opens your friends’ films as you."
Pressing it is the yes, and nothing else is asked. An app gets a question
only when it reaches for something you didn't open it for, such as a page
you opened from a bookmark trying to open a friend's films as you. It is
told "Say yes on your home page", and the question waits there, one tap.

**What acts as you, in one place.** Your home page, and the group's page
on your phone, list everything that can act as you, by what it can do:
what reads and writes for you, what opens your friends' things as you,
what knows your name, what is open to this WiFi, and what can decide for
you, which is only your own computer and your own phone. Each line says
since when, and has its Stop. A Stop holds from the app's next request on
a computer, and within 12 hours on a phone. When an app's files change,
one line says "1 app changed. See what’s new", and the version you have
keeps running until you press **Open the new version**.

**Only your own phone or computer writes as you.** Before, what you did on
your phone was written by whichever computer your phone reached, and a
member's computer could write in someone else's name or choose which
version of an app ran for them; the page could only say "bo, through cy’s
computer". Now your phone signs what you do on it, your computer signs
what you do on it, and every other computer only carries it. Nobody
else's computer can choose what runs as you. An entry an older svrngs
wrote that way still shows as "bo, through cy’s computer", and still
counts.

**Your phone may ask you once.** After the update, your phone's group page
may show "1 app changed. See what’s new" for an app you had already said
yes to. That yes went through a computer, and now only your phone's own
counts. Until you press **Open the new version**, the version you last
said yes to on your phone, or the app as your group brought it, runs for
you. Nobody on a computer is asked.

**Two people with one name stay two.** Their yeses, their versions and
what they wrote are their own, and the pages tell them apart by when they
joined: "Ana (joined 3 Oct)". Not yet everywhere: Money's balances and
Events' list of who's coming still count two people of one name as one.
That's next.

**In Money, only you change your entry.** If kim tries to change your £40
dinner, it stays counted as you wrote it, and Money says why kim's change
isn't: "kim tried to change alex’s entry, which only alex can change".
Events already worked this way.

**What you won't notice.** The key your phone opens an app with stays where
the app's own pages can't copy it. A frame or a form a page sends into a
friend's app is held to the same rule as the page's own requests to it.

**What an app you open can do.** An app can't load code from anywhere
but its own files, or send what it reads to a CDN or a tracker by
accident. It can still share what it reads, if its code does. What
protects you is that your group chose it: its files are pinned, each new
version runs as you only after your yes, and the record says who brought
or changed it. That's the trade: apps from people you know, trusted as
you trust the programs on your computer, rather than a sandbox. Bring
what you trust.

**When a friend's computer runs an older svrngs,** what you write from your
phone in an app they lend waits, and the page says "Sam’s computer runs an
older svrngs: what you write here reaches your group when a computer on
the new svrngs is on."

**House rules.** On your home page, under **Bring things to the table**,
tick House rules and press **Bring the ticked ones to** your group. The
first person to open it answers one question, "How does your house decide
its rules?", with one of three answers: anyone proposes a rule and it holds
after two days unless someone objects; most of you agree; or everyone
agrees. Then anyone writes a rule and presses **Propose this rule to
everyone in your house**. The rest of you press **Agree**, or **Object** and
say why, and the page says when it has become your house's rule. You change
how your house decides the same way you agree to anything else.
- Everyone in the group has a say, from the day they joined until the day
  they left. "Most" and "everyone" count the people in your house when the
  rule was proposed, so a rule agreed last month stays agreed when someone
  joins or leaves today.
- When people leave, the rest of you still decide, including how you
  decide.
- An agreement made from a phone is signed on that phone, so it reads as
  that person's alone: "Agreed: Dee."
- It runs on every computer and phone in your group. Nobody keeps a server
  on, and nobody keeps the book.

svrn-docs `rings/demo/house-rules.md` (svrn-docs `rings/demo/house-rules.md`) walks through it on one
computer, with three people each on a computer of their own.

**canon decides, svrngs shows.** House rules is built on
[canon](https://github.com/alexsbryan/canon), a library for a group's
rules, at its release 0.5.0. canon decides every answer the page gives:
what is a rule, what is still waiting, who has a say. svrngs carries what
each of you wrote and vouches for who wrote it. It never reads a rule and
never enforces one. If your house agrees on quiet hours from 10pm, nothing
in svrngs stops a party at 11; you do.

**Its files run as you only after your yes.** House rules is on the table
like Money and Events, so V1.1's rule holds for it too. If someone in the
group changes its files, your page says "1 app changed. See what’s new",
and the version you have keeps working until you press **Open the new
version**.

**In the run.** A house of four, three on computers and one on a phone,
chose "most of you agree" and agreed on quiet hours over one objection.
Then one person left, and the house changed to "everyone agrees". Another
left, and the two still there changed it back. Each person was a program, and everything ran on one
computer. The scene took 91.2 s. House rules' 5.7 MB reached the other
two computers within 1.2 s of being brought, in each of three takes. Once
the third person agreed, every computer and the phone listed the rule
within 6.1 s. The phone took 4.5 to 4.8 s to open House rules, through
n0's relays. Nobody has used House rules in a real house yet
(svrn-docs `rings/demo/runs/canon/2026-10-17-house/README.md`).

**What House rules doesn't do yet.**
- canon can also draw people by lot, take turns with a shared thing, and
  let a smaller group decide its own corner. The page offers none of these
  yet. In canon 0.5.0 they would count the house itself among its people,
  so they wait for a canon that counts only people.
- Right after the agreement that changes how your house decides, your page
  can show the old way, with nothing proposed, for about a second. Open it
  again and it shows the new one (#206).
- After someone leaves, a phone can reach that person's computer first and
  say "This browser could not open the page.", while other computers in the
  group are on. Open the page again (#205).

**If you build apps.** A carried app's `svrngs/acts` now says each person's
time in the group, `spans`, those who left included, so an app can count a
past entry with whoever was in the group when it was written. Each act
carries `person_key`, the same from each of a person's devices: key on it,
and show the name. Your computer's record API writes only as you. A lent
app that writes for whoever opens it names the act in its answer's
`x-svrngs-append` header, and the asker's own computer or phone signs it,
within the kind its lender lent it as. [`docs/DESIGN.md`](docs/DESIGN.md)
§3 has each.

**In the runs.** Every demo scene plays on each check of this release, each
person a program on one computer, in Chromium and WebKit: Money, Events,
House rules, the grapevine, the doc, the group's life and the pantry, and
films and movie night where Jellyfin is installed. The last full check
passed in 801 s. Checking who signed each entry costs a group's 2,000
entries about 4 ms more when phones wrote them, on 72 ms
(svrn-docs `rings/demo/runs/authorship/2026-10-24/COST.md`). Nobody has used this release
in a real group yet.

V1.2 is the build at `group.svrnme.sh`, from commit `0c9dc094`, tagged
`v1.2`.

## V1.1.3, 20 October 2026

V1.1.3 says goodnight. When the computer lending something doesn't answer,
as when its lid is closed, opening what it lends shows that person's
window, dark:

> ☾ Alex’s window is dark
>
> Alex’s computer didn’t answer, so Alex’s doc can’t open right now. It
> opens again once that computer answers.
>
> Try again
>
> Goodnight from Alex.

It's the same on a computer and on a phone, where the page names what
you opened. It never says the computer is asleep, or since when. A
program that asks still gets svrngs's JSON, `away`.

On a phone:
- **llama-server's chat page opens.** The phone's page asks for gzip and
  unpacks it, where llama-server answered 415 before.
- **A live app comes back after the lid opens.** Once the lender's
  computer answers again, the sockets the phone's page opens to it open
  again, without opening the page again.
- **If the first computer to answer then fails,** the phone's page asks
  the next one instead of stopping (#205).

That's the trade: a phone fetches the goodnight page from
`group.svrnme.sh` when it needs it, and without it says the plain words.
In a run on one Linux machine, with a phone in each engine on the Mac, the
goodnight showed 4.0 seconds after the phone asked. A socket opened on the
first try once the computer was back, and the chat page opened in under
3.3 seconds (svrn-docs `rings/demo/runs/v1.1.3/2026-10-20/`).

Everything else is V1.1.2's. House rules is still for the next release.

V1.1.3 is the build at `group.svrnme.sh`, from commit `d1b4309e`, tagged
`v1.1.3`.

## V1.1.2, 18 October 2026

V1.1.2 puts your group on a screen. On your home page, each group has
**Show** your group **on a screen**. It opens a page for a TV, a spare
laptop or a projector:
- everyone in the group, lit while their computer answers;
- what each person lends, inside their window, each opening in a tab as you;
- who joined and what they lent since the screen opened, newest first, the
  newest marked.

The page reads your group again once a second. The list lives on that
screen only, and starts over when you open the screen again. It never
says when someone went off: their window just stops being lit.

Your home page now lists people in the order they joined, whoever started
the group first, and so does the group's page on a phone. Before, the
order came from their keys.

That's the trade: a screen left open asks every computer in your group
what it lends, once a second. With 25 computers on one machine, the one
showing the screen spent at most a tenth of a core on it, and each
person's window lit about 4 seconds after they began to join, most of it
their wait for n0's relay. When the computer that started the group
stopped answering, another person's screen drew it "did not answer" 3.5
seconds later, and everything else still opened
(svrn-docs `rings/demo/runs/screen/2026-10-18/`, svrn-docs `rings/demo/runs/v1.1.2/2026-10-18/`).

Everything else is V1.1.1's. House rules is still for the next release.

V1.1.2 is the build at `group.svrnme.sh`, from commit `aacb3fe5`, tagged
`v1.1.2`.

## V1.1.1, 18 October 2026

V1.1.1 stops a Linux computer from holding on to memory. Each time a page
asked it what everyone in your group lends, it kept the memory that answer
used and never gave it back: about 20 KiB each time in a group of 25. A
home page left open, which asks once a second, grew by about 300 MB an
hour. If you run svrngs on Linux, run the install line again; it updates
in place. On a Mac nothing changes, since macOS gives the memory back.

The Linux build now uses mimalloc to hand out memory, in place of the one
that came with the toolchain that builds it. With 25 computers on one
Linux machine, a computer asked back to back kept 0.43 KiB each time
instead of 21, and asked once a second for half an hour it stayed flat.

That's the trade: a Linux computer starts out using about 15 to 35 MB
more memory, and the first time it asks everyone in a group of 25 at
once, it spends about half a second more CPU doing it. After that, asking
costs it no more than before. Those numbers are from one 32-core machine,
and nobody has measured a laptop yet (svrn-docs `rings/demo/runs/v1.1.1/2026-10-18/`).

Everything else is V1.1's. House rules is still for the next release.

V1.1.1 was built from commit `6db0cccf`, tagged `v1.1.1`.

## V1.1, 17 October 2026

V1.1 closes a way for one person in a group to act as everyone else, and
fixes what an audit of V1 found. If you installed svrngs before 17
October, run the install line again; it updates in place.

**An app runs as your group brought it.** Before, anyone in a group could
change the files of an app the group had brought, such as Money or Events,
and everyone else's browser ran the change as them, writing in their name.
Now each computer serves an app as it was brought. When someone changes
it, your home page says who and asks, "Open the new version?" The new
version runs for you only after you press **Yes, use the new version**. The
old one keeps working until then.

**The group's page can't reach programs on your computer.** The published
page allowed connections to your own computer, left over from testing. It
never needed them, and now it can't make them.

**What the audit fixed:**
- A link pasted on your home page, or an app's request to send you
  somewhere, stays inside the app it came from. A crafted link could open
  another website.
- A member can't make every computer in the group use gigabytes of
  memory, or hang, with one entry numbered far ahead of their last.
- A forged copy of an entry that arrives first can't hide the real one.
- If your computer loses power while it writes, the next entry it writes is
  no longer lost.
- When you leave a group, your computer keeps telling the others until
  each one answers, so a computer that was off at the time hears it once
  it's back.
- A computer whose clock runs fast can't make every invite link look
  expired.
- A computer whose clock reads before 1970 doesn't let anyone into a lent
  app after their access has run out.

Everything under "What V1 doesn't do yet" still holds.

V1.1 was built from commit `a555a225`.

## V1, 16 October 2026

svrngs keeps what your group shares on your own computers: the money you
split, the nights you plan, the films and music you own, a friend's model.
Everyone in the group opens it from a link in the chat you already use.
Nobody makes an account, and nothing asks for a password.

A group is the people you already talk to: a house, a team, the friends you
plan with, about twenty-five people. svrngs runs on each person's computer
and connects them directly. Your phone joins through the computers of the
people in your group.

V1 is early. Every scene below was run end to end on one computer, with a
program playing each person. Nobody has used it with real people yet.

### Start a group

One person makes the group. On a Mac or a Linux computer, open Terminal,
paste this line and press Enter:

```
curl -fsSL https://group.svrnme.sh/install.sh | sh -s -- 'https://group.svrnme.sh/'
```

It installs svrngs in your own folder and checks the download against the
release's list. It starts svrngs now and whenever you log in, then opens your
home page in the browser. It needs no password and changes none of your
computer's settings. On the home page:

1. Type a name for the group and your own name.
2. Press **Make a group**, then **Make a link**.
3. Send the link to your chat.

Someone who opens that link on a computer sees the same one line, with
your group already in it. On a phone, they type their name and press
**Join**. Either way, they're in within seconds, as themselves.

svrn-docs `rings/demo/start.md` (svrn-docs `rings/demo/start.md`) walks through it, with every line and
button and what each one says.

### What you can do

**See who's around, and what's in the group.**
- Your home page shows each group's people by name, lit while their
  computer is on.
- Below them is one table of everything the group has: what it is, whose it
  is, and how it opens.
- A computer that doesn't answer is named as not answering. It is never
  shown as on, and never left out.

**Lend what's already running, from the page.**
- Whatever runs on your computer can be lent to your group: Jellyfin or
  Navidrome for the library, Immich for photos, Actual for money,
  llama-server for a model.
- Your home page lists what's running here. One press lends it, and
  everyone in the group can open it.
- For Jellyfin, if its sign-in helper runs beside it, everyone gets in as
  themselves with no account to make.

**Split a bill, plan a night.**
- Money and Events come with svrngs. Tick them on your home page to bring
  them to a group.
- They live in the group's folder on every computer that holds it, so they
  keep working when the computer that brought them is off.
- In the recorded run, five newcomers each settled a gas bill and played a
  film within 37 seconds of opening the link.

**Your phone reaches whoever's awake.**
- A phone dials the computer that sent its link and every other lender at
  once. It goes through the first that answers and tells you whose: "through
  Cy's computer".
- When the link's computer was asleep, the phone opened Money in under 4
  seconds. It used to wait 14.
- Open the group in a second tab and it says the group is open in another
  tab, with **Open it here**.

**Join another group, or leave one.**
- To join a second group, paste its link on your home page. You don't need
  a terminal.
- **Leave this group** leaves it. Your other computers find out, and the
  others see "Ana left on 16 Oct".
- If you keep the order of removals in a group, the page asks you to hand
  that on first.

**Ask across groups, through people you both know.** The grapevine is a
reference app for developers. Here is how a tile saw finds its way from one
group to another:
1. Sam asks for a tile saw in the building's group.
2. Jo is in that group and in the block's group too, and carries the ask
   there with one tap.
3. Kim offers a saw, and Sam says yes. Only then do the two see each other's
   names.

The replies are sealed: Jo's computer passes them on and can't read them.
The scene runs end to end in 20 seconds, with three computers run on one
machine. It's in [`apps/grapevine/`](apps/grapevine/), and
svrn-docs `rings/demo/grapevine.md` (svrn-docs `rings/demo/grapevine.md`) walks through it.

### If you build apps

Anything you can run on localhost, you can share with your group. Your app
gets three things and needs nothing else:
- the person asking, verified, in request headers;
- a record the whole group keeps, which outlives the computer your app runs
  on;
- reach to every member's computer.

There's no login, no SDK and no bundle to make. [`docs/DESIGN.md`](docs/DESIGN.md)
§3 is the whole surface.

The record keeps which computer wrote each entry beside the person it
speaks for, so your app can show "Bo, through Cy's computer" wherever it
shows who did what. Money, Events and the grapevine already do.

A grapevine kind is one file and one line. The third kind, rooms, is 24
lines. A kind's file imports nothing, so it can't touch routing, sealing or
who carried what. [`apps/grapevine/kinds/README.md`](apps/grapevine/kinds/README.md)
shows how.

### Where your things go

Your group's money, plans, files and messages stay on the computers of the
people in the group. Nobody else holds a copy, and that includes us. We
host the page a link opens and the downloads the install line fetches.
Both are static files, and none of your group's things pass through them.

Computers reach each other directly when they can. When they can't, the
traffic goes through n0's public relays, encrypted end to end. Traffic from
a phone's browser always goes through a relay. A relay sees that two
computers are talking and how much, but never what they say.

Inside the group, people see what's lent to them and what the group's apps
show. On the grapevine, everyone in a group that a sealed reply crosses can
see that a reply passed, with its size and its time. They can't see its
words. The grapevine's page says so on every thread.

If you installed svrngs before 16 October, run the install line again; it
updates in place. Earlier builds let any program on your computer reach
your friends' lent apps as you. This release closes that.

### What V1 doesn't do yet

**Leaving is final from that computer.** You can't rejoin a group you left
from the same computer. You can rejoin from your phone, which keeps a key
for each group.

**An app can't prove who wrote an entry.** A program on a member's computer
can write in another member's name. V1 shows which computer wrote the entry
rather than refusing it. The fix after V1 is for a phone to sign its own
writes.

**It runs on n0's relays.** svrngs has a relay of its own, which anyone can
run. It's built, and switched off until it's hosted for production.

**Computers: Mac and Linux.** The install line has builds for macOS and
Linux, on Intel and on ARM. Phones join from the browser. There's no
Windows build.

### What changed underneath

An architectural audit this week found code kept for history and two paths
doing one job. Cutting them closed a security hole along the way, the one
the install note above describes. V1 is smaller than the code before the
audit, even with leaving and the grapevine added:

| | Before the audit | V1 |
|---|---:|---:|
| Lines of code in svrngs | 16,963 | 16,350 |
| Lines in its core | 3,149 | 2,992 |
| Writing an entry in a group of 25 holding 10,000 | 0.79 s | 0.064 s |

- **The record.** It no longer signs a digest of everything held into every
  entry. In a group of 25, that digest was 88% of each line.
- **Apps.** They can no longer erase their own earlier entries on every copy.
- **Connections.** A computer reaches another directly over its encrypted
  connection, with no local port in between.

V1 was built from commit `de8923f7`. svrngs is open software under the AGPL,
version 3 or later.

# The svrngs model

svrngs is five nouns, two kinds of thing and three rules. This page states
them, says which layer every feature lands on, and lists each place today's
product departs from them. Read it before you add a feature, and to
predict what one does before you try it.

It is a statement of what is and where we are heading. The rules we build
by are [`DESIGN.md`](DESIGN.md); how to use svrngs is [the guide](guide/README.md).

## Part 1: The model

![A group called House holds three computers and a phone. Money is kept by the group: a copy on every computer. Jellyfin is lent by Ana: it lives on her computer. A table sets the two kinds of thing side by side. A link crosses the group's edge.](diagrams/model-nouns.svg)

### Five nouns

**You.** A name a group knows, on your devices. There is no account.

**A group.** People who let each other in, and their computers. One person
decides who is removed: whoever made the group, until they hand that on.

**A computer.** It runs svrngs, keeps the group's things and can lend. A
phone is a lesser computer: it opens things through a computer in the
group, and it doesn't lend or keep.

**A thing.** Whatever someone in a group can open: an app, a film library,
a model, a game, a folder.

**A link.** A string you send in a chat. It is how anything crosses an edge.

This page says *thing*. The product's own words for it vary today: the home
page says *Shared apps* and *Shared files*, the guide says *a lend*, and
the command says `share`.

### Two kinds of thing

| | Kept by the group | Lent by someone |
|---|---|---|
| Where it is | on every computer in the group | on the lender's computer |
| When it opens | while any of them is on | while that one is on and its program runs |
| Who can open it | that group, and nobody else | whoever the lender chose |
| On what terms | the same for everyone in the group | the lender's: how many at once, what is held back, and the way in (a page, or an address for a program) |
| Who sees what you put in | everyone in the group | the lender |

Money is kept: Ana writes down a pizza from her phone, Sam's laptop dies
that night, and the pizza is still there. Sam's Jellyfin is lent: it opens
while Sam's computer is on, to the groups Sam ticked, and Sam can see what
you watch.

The kind decides everything in the table at once. You choose who can open a
lent thing; a kept thing's group is its own and is never chosen. In the code
the two are one type, and a kept app is a thing every computer in the group
lends to that group alone.

### Three rules

**1. A computer answers only while it is on.** What a computer lends is
asked of it each time and remembered nowhere else. So a sleeping computer's
things are absent, never stale, and a kept thing needs only one computer in
the group awake.

**2. Every request carries a key that someone vouched for.** Usually the
key is a device of a person the group knows, and the thing opens *as you*:
it is told your name, an id that is the same from every device of yours,
and an account name no two people share. A guest's key is vouched for by
their host, and the thing is told so: *Dee (Cy's guest)*. A library's link
is the other case. The lender vouched for the link's own key, and the thing
is told that key and nobody's name. No request reaches a thing without one
of these. What the thing then does with your name is its own business:
Navidrome lets you straight in, and Jellyfin asks you to sign in once.

**3. A link is how anything crosses an edge.** Into a group, onto a device,
for a guest, to another group, or as a plain address. Each kind says who it
lets in, for how long, and how many.

![Six kinds of link, each crossing one edge: an invitation into a group, a link for your own device, a guest's link, a library's link to another group, an address of one thing, and an open into your own browser.](diagrams/model-links.svg)

| Link | Crosses | Lets in as | How long, how many |
|---|---|---|---|
| An invitation (a link, a short address to read aloud, or a QR code) | into a group | a new person, under the name they give | a day, while the computer that made it is on; everyone who opens it, until it is closed |
| A link for your own device | onto a device | you | a day; send it to nobody else |
| A guest's link | for a guest | one person's guest, to what that person lends and never to a kept thing | one guest, once, within a day; the visit lasts 6, 24 or 48 hours |
| A library's link | to another group | nobody by name, to one lent thing | until its lender stops it; any computer that keeps it, up to the lender's limit |
| An address | to one thing | nobody new: it opens for whoever is already let in | it doesn't end, and lets nobody in by itself |
| An open | into your own browser | you, on this computer | a minute, once |

### What acts as you

Four things can open something in your name, and they belong to you, not
to each thing:

- **your devices**: each computer and phone you joined with;
- **programs on this computer**: one that connects while Play is on, or one
  of yours that asks svrngs (`svrngs ask`);
- **this WiFi**: a TV or phone on it, once you open a thing to the WiFi;
- **code a thing runs**: a kept app that opens friends' lent things as you,
  after your yes.

The home page lists them in one place, **What acts as you**, each with its
Stop where there is one to press. None of them is a property of the thing
you opened.

## Part 2: The layers

![Three layers, top to bottom: what is built on the model, the model, and what the model stands on. Each layer uses only what is under it.](diagrams/model-layers.svg)

Dependencies point one way: what is built on the model uses the model, and
the model uses what it stands on. Every feature lands on one layer.

**Built on the model.** It uses what any app gets and nothing private: the
headers a lent program is sent, the group's record and database at a kept
app's own address, friends' lent things on your yes, and what svrngs
answers a program of yours. Take the folder away and svrngs is the same
program. Pantry, the model kit, Grapevine and every example app are here.
Two checks hold it: svrngs's code may not use any app's own words
(`scripts/vocab_check.py`), and Give and the Keeper each link no svrngs
crate (`tests/surface.rs` in each).

**The model.** The five nouns, the two kinds and the three rules above.

**What the model stands on.** The model's sentences are true without naming
any of it, and each piece could be swapped for another: relays, the page a
link opens, running programs (`keep`, `run`, **Keep it running**, the
Keeper), and approving what answers on a port. svrngs uses them, never the
other way.

**A composition** is made from the model's own parts and adds no noun.
**Give** is one: a lent thing, copies of its state kept by the group, and a
handover that one person agrees to. Movie Night is another: a kept page
that opens friends' lent Jellyfins as you.

### Where each feature lands

| Lands on | Features |
|---|---|
| A group | make one, join, remove someone or ask to, hand on who decides, accept, leave, the guest limit, show the group on a screen |
| Kept by the group | an app in the group's folder (brought from svrngs's examples, or put there); a new version, opened on your yes; the record (`svrngs/acts`); the database (`svrngs/sql`); the group's folder |
| Lent by someone | a page on a port; a TCP or UDP port; a model or a tool; **Look for programs running on this computer**; who can open it; the terms (how many at once, paths held back, a password svrngs adds, each person's share of the upload, sign-in with svrngs, an account for apps that read it, an ask before an app uses it, *for programs*); the `X-Svrngs-*` headers; **Stop lending** |
| A link | the six kinds above |
| You | your name in each group; your devices; Play; **Open it to this WiFi** (`svrngs room`); apps that open friends' things as you; `svrngs ask`; **What acts as you** |
| Built on the model | Money, Events, House rules, Movie Night and Magnets; Taste, Spot, Doc and Club; Pantry, the model kit and Grapevine; the notes for Jellyfin and HolyArrs |
| A composition | Give; Movie Night and Taste; Events, which is kept and can be lent too |
| What the model stands on | relays (`svrngs relay`, `--relay`, the connection lines, **Check the connection now**, direct connections on your WiFi); the page a link opens (`--origin`) and the download; install, update and restart; running programs (`svrngs keep`, `svrngs run`, **Keep it running**, Start and Stop, the Keeper); approving what answers on a port (`svrngs approve`, **Keep sharing it**) |

## Part 3: The edges

Each row is a place where today's product departs from the model: the
relation it should have, the test for it, what fails the test today, and
what would retire the row. A row leaves this table in the commit that
retires it.

| Edge | It should be | The test | Today | Retired when |
|---|---|---|---|---|
| Give in the installer | built on: a composition | take `apps/give` away, and svrngs installs, releases and packages the same | svrngs's install line takes `--give`; its release script builds Give's download; its uninstall and its Arch package name Give. Give links no svrngs crate, and the pages and `svrngs help` never name it | Give installs by a line of its own |
| A kept game after it moves | one thing, said as its parts | its row and its address stay the same whoever runs it | it is listed as lent by whoever runs it now; after a move, friends press Play on a new row and paste a new address | the game keeps one row and one address across a move |
| The shelf | built on | take an example's folder away, and svrngs builds the same | svrngs's build reads the five shelf examples out of `apps/` into the program, as data; its code names none of them | the shelf's examples arrive as a folder, as any app does |
| The Keeper's folder | what the model stands on | what is under `apps/` is built on the model | `apps/svrngs-keeper` sits beside the examples, yet every install has it, svrngs puts it back at start if it is missing, and `apps/README.md` leaves it out | it moves out of `apps/`, or that page says what it is |
| `svrngs help` | the model first; building an app is built on it | its first screen uses only the five nouns | it opens on a folder, `index.html`, `svrngs/acts` and `schema.sql` | that paragraph moves under `svrngs guide` |
| Lending across groups | a lent thing, open to one more group, by a link | no new noun; it is listed where every other thing is | it brings *library*, *pass* and *key*, and the commands `trust`, `borrow` and `unshare --key`; what you borrow is listed under its own heading on the Join screen, once per computer, not with any group's things; and it is lent to read and to send to, nothing else | the lender's row says *open to Film Club, by a link*, and the borrower finds it among their group's things |
| A phone can't borrow | a phone opens whatever opens as a page | every page a computer opens, a phone opens | a library's link is kept only on a computer | a phone keeps a library's link |
| Relay place-names | what the model stands on, unnamed | the home page reads the same with another relay under it | the home page says *the public way*, *where your group usually meets* and *its backup*, and that this computer's share of the public way is used up | one line says whether this computer can be reached, with the rest folded away |
| Approving what answers | what the model stands on | "it opens while that computer is on and its program runs" is the whole of rule 1 for a lent thing | a lent thing can also be *Closed* until its lender approves what answers on its port now, shown on the thing's own row | the row says one thing, *not open now*, with its reason and its one button |
| Lend, share, trust | one verb for one act | the page, the command and the guide use the same word | the page says **Lend** and **Stop lending**; the command says `share`, `unshare` and `trust`; the headings say **Shared apps**; approving says **Keep sharing it**; `share --folder` is another act | the command takes the page's words, and the old ones keep working |
| Keep, keeper | one word for one thing | each *keep* names one act | `svrngs keep` runs a program; the Keeper is that program's runner; the group's keeper decides who is removed; Give keeps a game; **Keep sharing it** approves a port | the person who decides who is removed is called that, and nothing else is a keeper |
| The kinds of link | a link says what it lets in before you use it | one box takes any link, and says what it is for | an invitation, a device link and a library's link are pasted under **Join a group from a link**, though a library's link joins nothing; making a device link ends the open invitation | each kind is named where it is made and where it is pasted, and making one ends no other |
| Stop | every Stop names what it stops | a Stop's own words say what ends | nine acts share the one word: an app's reads, its use of a lent thing, Play, lending, a library's link, a visit, a header, a kept program, a running row | each button's words carry its object, as some of their accessible names already do |
| Shared folders by name | kept by the group | every computer in the group has it, and it can be taken back | `svrngs share --folder` reaches only the computers whose person ran it on a folder of the same name; it has no control on a page; and there is no way to stop | a folder is added and taken back from the group's page, for every computer in it |
| The database's copies | kept by the group | it opens while any computer in the group is on | a copy is on each computer whose person said yes to the app, not on every computer; the app's files are on every one | the model's sentence says so, or every computer keeps a copy |
| Bytes an app places for a while | kept by the group | on every computer in the group | `/v1/blob` holds them, for a set time, only on the computers that asked for them, and not past a restart | it is offered to apps with those words, or kept as the folder is |

### The rule for new work

A new feature is a new value of something the model already has (another
thing of one of the two kinds, another term a lender sets, another kind of
link, another thing that acts as you), or it lands on a layer: built on the
model, or under it. If it needs a new noun or a new rule, that is a design
conversation before any code, and this page changes in the commit that
lands it.

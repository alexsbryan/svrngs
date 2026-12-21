# House rules

Your house writes down what it agrees, and how it agrees it. Someone
proposes a rule, the rest of you agree or object with a reason, and the page
says when it has become your house's rule. It runs on every computer and
phone in your group, so nobody keeps a server on and nobody keeps the book.

- **Shape:** carried. A page in each person's browser; its entries are the
  group's.
- **Run it:** bring it from your home page (**Add an app**, House rules).
- **How it's made:** [The files](#the-files). canon decides; `house.js` only
  translates.
- **Change it:** in a group of your own, edit `apps/House-rules/index.js`
  ([open one up](../../docs/guide/examples.md#2-open-one-up)).

Underneath it is [canon](https://github.com/alexsbryan/canon), a library for
a group's rules, at its release 0.8.0 and on, the commit the door reads a
house's approvals with. canon decides every answer the page
gives: what is a rule, what is still waiting, who has a say. The page only
says those answers in plain words. svrngs carries the entries in your
group's record and vouches for who wrote each one. It reads no rule and
enforces none (svrn-docs `rings/current/CANON_IN_SVRNGS.md`), with one
exception: a lend whose lender asked for a house's agreement reads that
house's approvals of its exact commands, and its door lets a command through
only while one stands ([Commands on shared things](#commands-on-shared-things)).

## How it works

The first person to open it answers one question: how does your house
decide its rules? Anyone proposes and it holds after two days unless someone
objects; most of you agree; or everyone agrees. That answer is your house's
first rule, and your house changes it the way it decides anything else.
"Most" and "everyone" count the people in your house when a rule is
proposed: someone who joins later never moves the count, and when someone
leaves, the rest of you still decide, how you decide included.

Everyone in your group has a say, from the day they joined until the day they
left. svrngs says who that is and when (`spans`, DESIGN §3), and every
computer turns it into canon's own grants of a say, made by the house and
kept in memory, never written down. So a rule agreed last month stays agreed
when someone joins today, and the house itself never has a say.

Each entry is the person svrngs says wrote it. An entry written through
someone else's computer says so: "bo, through dee's computer".

## Commands on shared things

A shared printer or model can ask that a house agree to each exact command
as well as its lender (a governed lend's `requires`). The page's section
"What your house lets people do with shared things" asks once how your house
approves those, and that choice is adopted as any change is. Each approval
then waits in "What's proposed", with Agree and Object, until the way your
house chose says it holds; then it is listed with "Propose withdrawing it". The ask starts on the lend's own page,
which gives its lender a request to paste here. The page shows it in words,
refuses one for another house or from anyone but its lender, and writes
nothing until its lender presses Propose, then Put it before your house.
What the page says of each is the door's own reading (`reader/`, built into
`vendor/` with canon), never canon's fold, so the page cannot show an
approval the door would not keep.

An approval counts only as its lender's own: put forward under the lender's
key, never by anyone else or on the lender's behalf. The page names someone in
your house as your group's record does. Anyone else it names as their lender
did, beside the end of their ID, with each ID whole under "Full IDs": that
name is the lender's word, and nothing checks it.

An entry the reader can't read means nothing is approved, on the page as at
the door. So does one it can't tie to a single person's key: written on
someone else's computer, or under a name two people in your house share.
The page says which, in the reader's own words ("Your house can't approve
commands right now: two of its people are both called sam, and it counts by
name"), and so does the page of a lend that asked for your house's agreement,
which then offers no request to copy, since asking again would change
nothing. A borrower refused at the door is told the same.

This is a known limit, and a blunt one: any such entry among your house's
rules, even about something else, leaves its commands unapproved, and the
page has no way yet to set that entry aside; two people sharing a name stay
that way. Ordinary rules are not held to it: they still count each person by
name.

## What waits

canon can also draw people by lot, rotate a shared thing, and let a smaller
group decide its own corner. The page offers none of these yet. In canon
0.5.0 the house, which gives everyone their say, would be counted among the
people in those draws and rotations (canon `draw.rs:179-183`,
`allot.rs:200-205`, `policy.rs:537-552`); whether 0.8.0 still does is not
yet checked. They wait for a canon that counts only people there.

## The files

- `index.html`, `index.js`: the page, brought to a group from the shelf as
  `House-rules` (`crates/svrngs-node/src/shelf.txt`), reading and writing at
  its own origin, `svrngs/acts`.
- `house.js`: what the record holds, handed to canon as canon's own entries,
  and canon's answers handed back. It decides nothing.
- `vendor/`: canon-core built to plain JavaScript, pinned by sha256
  (`vendor/README.md`), with canon's licence, the GNU AGPL 3.0.
- `build.sh`, `build/`: how `vendor/` is built and proven against canon's
  own command line.
- `reader/`: the door's reader of the commands room, and `reader/cases.json`,
  answered alike by it and by `vendor/` (`room.test.mjs`).
- `laws.test.mjs`, `page.test.mjs`, `canon.test.mjs`: the laws house.js
  keeps, the page in Chromium and in WebKit as an iPhone, and the vendored
  build checked byte for byte. `scripts/check.sh` runs them.
- `nouns.txt`: canon's words, which svrngs's own code never uses
  (`scripts/vocab_check.py`).

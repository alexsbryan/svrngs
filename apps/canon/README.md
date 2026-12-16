# Group rules

Your group writes down what it agrees, and how it agrees it. Someone
proposes a rule, the rest of you agree or object with a reason, and the page
says when it has become your group's rule. It runs on every computer and
phone in your group, so nobody keeps a server on and nobody keeps the book.

- **Shape:** carried. A page in each person's browser; its entries are the
  group's.
- **Run it:** bring it from your home page (**Add an app**, House rules).
- **How it's made:** [The files](#the-files). eudoxia's engine and canon
  decide; `house.js` only translates.
- **Change it:** in a group of your own, edit `apps/House-rules/index.js`
  ([open one up](../../docs/guide/examples.md#2-open-one-up)).

Underneath it is eudoxia's group engine, the one the door of every computer
sharing something runs, and [canon](https://github.com/alexsbryan/canon), a
library for a group's rules, in one build (`vendor/decide/README.md` names its
commit). They decide every answer the page gives: what is a rule, what is
still waiting and on whom, what applies to a shared thing. The page only
says those answers in plain words. svrngs carries the entries in your
group's record and vouches for who wrote each one; it never reads a rule or
enforces one (svrn-docs `rings/current/CANON_IN_SVRNGS.md`).

## How it works

The first person to open it answers one question: how does your group
decide its rules? Anyone proposes and it holds after two days unless someone
objects; most of you agree; or everyone agrees. That answer is your group's
first rule, and your group changes it the way it decides anything else.
"Most" and "everyone" count the people in your group when a rule is
proposed: someone who joins later never moves the count, and when someone
leaves, the rest of you still decide, how you decide included.

Everyone in your group has a say, from the day they joined until the day they
left. svrngs says who that is and when (`spans`, DESIGN §3), and every
computer turns it into canon's own grants of a say, made by the group and
kept in memory, never written down. So a rule agreed last month stays agreed
when someone joins today, and the group itself never has a say.

Each entry is the person svrngs says wrote it, by their first key, never
their name: someone who takes a leaver's name never answers in their place.
svrngs never hands on an entry one person's computer signed for another: it
counts as nobody's. What a page before keys wrote still names what it named,
when only one thing here could be what it meant; an answer that could mean
either of two is judged under both: where they agree it is answered, and
where they don't, only what they decide differently is shown as unknown, and
only the shared things they decide differently stay shut until it is settled.


## Settings on what's shared

Each thing shared with your group has its page: what applies, in one line,
and why, layer by layer: what its owner allows, then what your group agreed
(how many of your group at once, no guests, who may use it, the most anyone
may ask of each change its app declares), then its jobs and who holds them.
A group can only narrow what its owner offers.

Each setting is one proposal, made from pickers, never typed, and agreed the
way your group agrees anything; a change replaces the settings it names and
counts only once agreed. With no way of deciding chosen yet, the only thing
offered is choosing one: something proposed before then never counts. What a
person reads of a proposal is made from its exact terms, never from words
written with it, and no two different proposals read alike. The page writes
one entry per intention and reads the record before writing: a press whose
answer was lost is never written twice, and if it were, the engine counts
one submission once. Reading the page writes nothing, and nothing is written
after agreement: once the last yes is recorded, the door follows from the
record and the time alone, every browser closed.

A job (curator, say) keeps changes an app lets people make for whoever holds
it. Someone is chosen for exactly one version of a job; if the group asked
for it, they accept that exact choice; taking someone off is a proposal like
any other. **How your group works**, closed, holds the choices that add
care: a way of deciding shared things of their own, whether someone chosen
starts once the group agrees or once they accept, whether holding a job is
enough or each change names it, and jobs that act only together. Each has a
light default, and a group opts in and back out by proposing it.

## What waits

canon can also draw people by lot, rotate a shared thing, and let a smaller
group decide its own corner. The page offers none of these yet. In canon
0.5.0 the group, which gives everyone their say, was counted among the people
in those draws and rotations (canon 1b178c6 `draw.rs:179-183`,
`allot.rs:200-205`, `policy.rs:537-552`). They wait until the canon the page
runs now is shown to count only people there.

## The files

- `index.html`, `index.js`: the page, brought to a group from the shelf as
  `House-rules` (`crates/svrngs-node/src/shelf.txt`), reading and writing at
  its own origin, `svrngs/acts`.
- `house.js`: the record handed to eudoxia's engine once (`fold`), each shared
  thing's `layers` and `check`, and their answers said in your group's words.
  It decides nothing.
- `vendor/decide/`: one plain JavaScript module, eudoxia's lean engine and
  canon's own calls on the same canon, with eudoxia's vectors, pinned by
  sha256 (`vendor/decide/README.md`); built and proven in eudoxia
  (`community/wasm/build.sh`).
- `laws.test.mjs`, `lends.test.mjs`, `roles.test.mjs`, `page.test.mjs`, `canon.test.mjs`,
  `house-page.test.mjs`: the laws house.js keeps, its limits and its roles against
  vectors from eudoxia's Rust, the Library story and the curator run as each person reads them,
  the page in Chromium and in WebKit as an iPhone, and the vendored build
  checked byte for byte. `scripts/check.sh` runs them.
- `nouns.txt`: canon's words, which svrngs's own code never uses
  (`scripts/vocab_check.py`).

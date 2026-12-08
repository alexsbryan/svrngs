# Scout

A search page for your group, on one friend's search account and model.
Type a question; a model on the lender's computer decides what to search,
spends a few searches from the day's budget, and comes back with the
results worth opening, a short answer that cites them, and a weather, price
or currency card when the question asks for one. Anything worth keeping,
you keep for the group.

- **Shape:** lent. A program on your computer, holding the budget and
  your search key, set up on its own page.
- **Run it:** [below](#run-it), from svrngs's source
  ([run one](../../docs/guide/examples.md#3-run-one)).
- **How it's made:** [How it works](#how-it-works).
- **Change it:** `agent.mjs` is what it does with a question, `widgets.mjs`
  the cards, `page.js` the page. Restart it after a change.

## Run it

You need a [Tavily](https://tavily.com) key (its free plan is 1,000
searches a month) and a model that speaks OpenAI's API on your computer,
such as llama-server.

1. In a terminal, from svrngs's source. Leave it open:
   ```
   node apps/scout/server.mjs
   ```
2. Open `http://localhost:8091/` on that computer. The page says what is
   missing and opens **Settings**: paste your search key, give the
   model's address (ending where `/chat/completions` goes on), press
   **Save**. **Test the model** asks it for one small answer and says
   how long it took. Then search: at that address you are its lender,
   with nothing in between.
3. Lend it from your home page: on **This computer**, press **Lend apps**,
   open the line at `localhost:8091`, fill in **Its name:** `scout` and
   **Which program:** `scout`, tick the group, press **Lend it**, then
   **Yes, lend it**. Or `svrngs share 8091 --name scout --program scout
   --group <group>`.

**Settings** is yours alone. It shows only at Scout's own address on the
computer running it, to a request nothing carried there: never to anyone
you lend it to, whose requests svrngs carries and names. What you save is
used at once, with no restart, and kept in
`~/.config/scout/settings.json`, readable by your account only. The key
is never sent back to a page.

| Setting | What it is | Starts at |
| --- | --- | --- |
| Search key | your Tavily key | none |
| Model address, name | where the model answers; the name when it serves several | none; the first it serves |
| Seconds the model has | for each of its two answers, before Scout goes on without it | 120 |
| Searches one question may spend | one search is one Tavily credit | 3 |
| Searches a person, everyone, may spend in a day | empty for no limit | 20, 200 |

**When it isn't working**, its page says why, to everyone: no search
key, or a model that isn't answering. Friends are told to tell you; you
are told to open `http://localhost:8091/`. That page is answered `503
Service Unavailable`, which is all Scout does about it: svrngs reads that
from what any lent program answers the people who open it, and says
"Wasn’t ready when opened at 9:00 PM: open it to see why" beside it on
your group's page. A model too slow for its seconds leaves the
results unchosen and says so; at its own address the page then points
you to Settings.

Flags say where a setting starts, and a saved one wins: `--model`,
`--model-name`, `--wait`, `--most`, `--each`, `--budget` (`none` for no
limit), and `TAVILY_API_KEY` and `SCOUT_MODEL_KEY` in the environment.
`--port` is its port (8091), `--settings <file>` where settings are
kept, `--keep <file>` where what the group kept is written (without it,
that lasts until Scout stops). You can also give the search key to
svrngs in place of Scout: on the lend's line under **What you lend**,
**More settings**, the header `Authorization`, `Bearer <your key>`; it is
then the one used.

Everyone in the group then finds "scout" among what you lend. Each
question prints a line here: who, and how many searches, never what they
asked. `svrngs unshare scout` stops lending it.

## How it works

- `agent.mjs`: one question. The model plans up to `--most` searches and at
  most one card; the searches run while there is budget; the model then
  reads the results and names the ones worth opening, with a few words on
  each, and a short answer citing them by number. If it asks for one more
  search, it gets one. Each branch is a step the page shows. A model that
  plans nothing has your words searched as they are; one that chooses
  nothing leaves the search's own order; a search that fails costs nothing.
  Each is said on the page, never filled in.
- `widgets.mjs`: the cards. Weather is Open-Meteo's, prices Yahoo
  Finance's, currencies Frankfurter's: none takes a key. A card's numbers
  come from that service, never from the model. Adding one is an entry
  there, a line in `agent.mjs`'s `WIDGETS` and a drawing in `page.js`.
- `server.mjs`: the page, the count, the settings and what was kept. A search goes to
  Tavily with the `authorization` svrngs's door added and the query alone:
  no `x-svrngs-*`, no cookie, nobody's name. Searches are counted per
  person by `x-svrngs-key`, the door's key for them, so two friends of one
  name are two. It binds loopback alone; svrngs carries everyone else.
- **Keep for the group** puts a result on the page's shelf, under your
  name. The same question, asked by anyone, is then answered from the
  shelf with nothing spent, and says who kept it and when; **Search it
  again** spends. Only what Scout itself found can be kept, and only by
  whoever asked; they alone take it back.
- `page.html`, `page.js`: the page, for a phone first. It asks only its own
  origin. Everything a search or a model wrote is drawn as text; a link
  goes only to an `http` or `https` address.

## What it does not do

- **It hides nothing from its lender's computer, the model or the
  search.** The lender's computer reads each question, as does whatever
  serves `--model`; Tavily gets the queries under the lender's account;
  the card services get a city, a ticker or two currencies. None is told
  who asked. Scout keeps no log of questions, but nothing stops its lender
  from adding one.
- **Nothing you search is shown to the group** unless you keep it.
- **The answer is a model's reading of a few snippets.** It is told to use
  only the results and each claim links to one, but nothing checks it
  against them. For that, ask a research service: corpus-engine-core's
  `dr` judges each claim against its source.
- **No flight card.** Nothing that keeps a flight's status answers
  without a key of its own; a search for the flight still finds pages
  that do.
- **Prices are Yahoo Finance's unofficial address**, which may change or
  refuse; the card then says it has nothing to show.
- **A budget is a day's count on this computer's clock**, held in memory:
  restarting Scout starts the day's count again. Tavily's own limit still
  holds.
- **What is kept stays on its lender's computer**, in `--keep`: it is not
  in the group's record and goes when the lend does.
- **How many at once is svrngs's**: `svrngs share ... --limit 3`. One
  model answers one question at a time, so a busy one is slow for all.

## Tests

`server.test.mjs` runs the server against a stand-in model, search and
card services, in `scripts/check.sh`'s "app laws". That svrngs's door adds
the key in place of a friend's and never lets it back is svrngs's own
test, `a_header_the_door_adds_is_given_on_the_home_page`
(`crates/svrngs-node/tests/home.rs`).

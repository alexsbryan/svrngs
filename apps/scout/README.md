# Scout

A search page for your group, on one friend's search account and model.
Type a question; a model on the lender's computer decides what to search,
spends a few searches from the day's budget, and comes back with the
results worth opening, a short answer that cites them, and a weather, price
or currency card when the question asks for one. Anything worth keeping,
you keep for the group.

- **Shape:** lent. A program on your computer, holding the budget; svrngs
  holds your search key.
- **Run it:** [below](#run-it), from svrngs's source
  ([run one](../../docs/guide/examples.md#3-run-one)).
- **How it's made:** [How it works](#how-it-works).
- **Change it:** `agent.mjs` is what it does with a question, `widgets.mjs`
  the cards, `page.js` the page. Restart it after a change.

## Run it

You need a [Tavily](https://tavily.com) key (its free plan is 1,000
searches a month) and a model that speaks OpenAI's API on your computer,
such as llama-server.

1. In a terminal, from svrngs's source, with svrngs running. Leave it open:
   ```
   TAVILY_API_KEY=tvly-... node apps/scout/server.mjs --port 8091 --model http://127.0.0.1:8080/v1 --each 20 --budget 200 --keep ~/scout-kept.json
   ```
2. Lend it from your home page: on **This computer**, press **Lend apps**,
   open the line at `localhost:8091`, fill in **Its name:** `scout` and
   **Which program:** `scout`, tick the group, press **Lend it**, then
   **Yes, lend it**. Or `svrngs share 8091 --name scout --program scout
   --group <group>`.

Your key stays on your computer and nobody you lend to receives it.

**To keep the key out of your shell**, start Scout without
`TAVILY_API_KEY` and give it to svrngs instead: on the lend's line under
**What you lend**, **More settings**, add the header `Authorization`,
`Bearer <your Tavily key>` (or paste that where `svrngs share` asks for a
password). svrngs keeps it with the lend and adds it to each request on
its way in, and Scout never has it. A key given this way is the one used
when both are.

**With no key either way**, Scout says so when it starts, and its page
says "Not set up yet" with these steps in place of a search box. That
page is answered `503 Service Unavailable`, which is all Scout does about
it: svrngs reads that from any lent program and says "Not ready yet: open
it to see why" beside it on your group's page.

**With no model answering** at `--model`, the same: the page says "Not
ready" and what to start, answered 503, and no search is spent. Scout
asks the address at most every ten seconds, so starting the model again
is enough.

- `--model` is the model's address, ending where `/chat/completions` goes
  on. `--model-name` picks one when it serves several; a key for it, if it
  wants one, is `SCOUT_MODEL_KEY` in the environment.
- `--each` is the searches one person may spend in a day (20), `--budget`
  everyone's together (200); `none` for no limit. One search is one Tavily
  credit.
- `--most` is the searches one question may spend (3). `--wait` is the
  seconds the model has for each of its two answers (60).
- `--keep <file>` is where what the group kept is written. Without it,
  that lasts until Scout stops.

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
- `server.mjs`: the page, the count, and what was kept. A search goes to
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

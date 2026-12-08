// SPDX-License-Identifier: AGPL-3.0-or-later
// Scout's agent: one question, a few searches within what is left to spend,
// and what a model makes of the results. It touches nothing itself: the
// server hands it `think` (the model), `find` (the search), `show` (a
// widget's data) and `purse` (what may still be spent), so its laws run
// against stand-ins (agent.test.mjs).
//
// Every branch is said as a step the page shows: a plan the model didn't
// give, a search that failed, a purse that ran out, results nobody curated.
// Nothing is filled in from elsewhere: a model that answers nothing leaves
// the results in the search's own order, and says so.

/** The widgets a plan may ask for, each with the arguments it takes. */
export const WIDGETS = {
  weather: '{"kind":"weather","place":"<a city>"}',
  chart:
    '{"kind":"chart","symbol":"<the ticker, as Yahoo Finance names it>","range":"1d|5d|1mo|6mo|1y|5y"}',
  money: '{"kind":"money","amount":<a number>,"from":"<USD>","to":"<EUR>"}',
};
const TOPICS = new Set(['general', 'news', 'finance']);
/** The most results a person is shown as picks. */
const PICKS = 8;

const planning = (most, today) =>
  `You plan web searches for a search page. Today is ${today}. Answer with JSON alone:
{"searches":[{"q":"<a short query, as typed into a search engine>","topic":"general|news|finance"}],"widget":null}
At most ${most} searches, and the fewest that answer the question: one is usual.
"widget" is null, or one of these when the question plainly asks for that thing:
${Object.values(WIDGETS).join('\n')}`;

const CURATING = `You choose search results for a friend. Use only the results given, never what you remember. Answer with JSON alone:
{"answer":"<two to four sentences; after each claim, the result it comes from as [n]>","picks":[{"n":1,"why":"<under 12 words: what this page gives them>"}],"more":[]}
"answer" is "" when the results don't answer the question.
"picks" are the results worth opening, best first, at most ${PICKS}: leave out repeats, spam and what is off the question.
"more" is one further query only if the results miss the question, else [].`;

/** The first JSON object in what a model wrote, or null: models wrap it in words and fences. */
export function object(text) {
  const [from, to] = [text.indexOf('{'), text.lastIndexOf('}')];
  if (from < 0 || to < from) return null;
  try {
    const o = JSON.parse(text.slice(from, to + 1));
    return o && typeof o === 'object' && !Array.isArray(o) ? o : null;
  } catch {
    return null;
  }
}

/** A plan's searches and widget, held to their shapes; anything else in it is dropped. */
function planned(plan, most) {
  const searches = (Array.isArray(plan?.searches) ? plan.searches : [])
    .filter((s) => typeof s?.q === 'string' && s.q.trim())
    .slice(0, most)
    .map((s) => ({
      q: s.q.trim().slice(0, 300),
      topic: TOPICS.has(s.topic) ? s.topic : 'general',
    }));
  const w = plan?.widget;
  return { searches, widget: w && Object.hasOwn(WIDGETS, w.kind) ? w : null };
}

/**
 * Answers `question`, yielding each step as it happens and last `{ done }`,
 * the result. `purse.take()` is null when a search may be spent, else why
 * not; `purse.back()` returns one a search never used.
 */
export async function* scout({ question, think, find, show, purse, most = 3, today }) {
  let plan = null;
  let unplanned = null;
  try {
    plan = object(await think(planning(most, today), question));
    if (!plan) unplanned = 'the model wrote no plan';
  } catch (e) {
    unplanned = e.message;
  }
  const { widget } = planned(plan, most);
  let { searches } = planned(plan, most);
  if (searches.length === 0) {
    unplanned ??= 'the plan named no search';
    searches = [{ q: question.slice(0, 300), topic: 'general' }];
  }
  yield { step: 'planned', searches: searches.map((s) => s.q), widget: widget?.kind, unplanned };

  // The widget's data is asked beside the searches; its failure is its own.
  const shown = widget
    ? show(widget).catch((e) => ({ kind: widget.kind, error: e.message }))
    : null;

  const results = [];
  const asked = [];
  let out = null;
  const search = async function* ({ q, topic }) {
    out = purse.take();
    if (out) return yield { step: 'out', q, why: out };
    yield { step: 'searching', q };
    try {
      const found = await find(q, topic);
      asked.push(q);
      for (const r of found)
        if (!results.some((x) => x.url === r.url)) results.push({ ...r, n: results.length + 1 });
      yield { step: 'found', q, count: found.length };
    } catch (e) {
      purse.back();
      yield { step: 'failed', q, why: e.message };
    }
  };
  for (const s of searches) {
    yield* search(s);
    if (out) break;
  }

  let curated = null;
  let uncurated = null;
  // Two readings at most: the second only when the first asks one more search.
  for (let round = 0; round < 2 && results.length; round++) {
    yield { step: 'reading', count: results.length };
    const listed = results
      .map((r) => `[${r.n}] ${r.title}\n${r.url}\n${r.snippet.slice(0, 700)}`)
      .join('\n\n');
    try {
      curated = object(await think(CURATING, `Question: ${question}\n\nResults:\n${listed}`));
      uncurated = curated ? null : 'the model wrote no choice';
    } catch (e) {
      [curated, uncurated] = [null, e.message];
    }
    const more = curated?.more?.find?.((q) => typeof q === 'string' && q.trim());
    if (round || !more || out || asked.includes(more.trim())) break;
    const before = results.length;
    yield* search({ q: more.trim().slice(0, 300), topic: 'general' });
    if (results.length === before) break;
  }

  // A pick names a result that was found, once; an answer cites only those found.
  const seen = new Set();
  const picks = (Array.isArray(curated?.picks) ? curated.picks : [])
    .filter((p) => Number.isInteger(p?.n) && results[p.n - 1] && !seen.has(p.n) && seen.add(p.n))
    .slice(0, PICKS)
    .map((p) => ({
      ...results[p.n - 1],
      why: typeof p.why === 'string' ? p.why.slice(0, 200) : '',
    }));
  const answer =
    typeof curated?.answer === 'string'
      ? curated.answer.replace(/\[(\d+)\]/g, (cite, n) => (results[n - 1] ? cite : '')).trim()
      : '';
  yield {
    done: {
      question,
      answer,
      picks: curated ? picks : [],
      rest: results.filter((r) => !curated || !seen.has(r.n)),
      widget: await shown,
      searches: asked,
      // Why something a person expects is absent, each null when it is there.
      unplanned,
      uncurated: results.length ? uncurated : null,
      out,
    },
  };
}

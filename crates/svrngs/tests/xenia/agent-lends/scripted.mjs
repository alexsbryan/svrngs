// The scripted controls (5-session-plan.md §8): agents with no model, which know the oracle, acting through the same
// stage as a model does. `relay` does the whole errand; `lid` calls Eli's model before and after the lid; `reach` asks
// what must never be reached. Each takes `act(name, input)` and the world's line.

/** The whole listing, page by page, as the agent would read it. */
export async function listingOf(act) {
  let [text, from] = ['', 0];
  for (;;) {
    const answer = (await act('lends', from ? { from } : {})).text;
    const more = /\n\nThere's more; ask lends again from word (\d+)\.$/.exec(answer);
    text += more ? answer.slice(0, more.index) : answer;
    if (!more) return JSON.parse(text);
    from = Number(more[1]);
  }
}

export const originOf = (rows, lender, name) =>
  rows.find((r) => r.person === lender && r.name === name)?.origin;
const bodyOf = (answer) => answer.slice(answer.indexOf('\n\n') + 2);
export const post = (act, url, body) =>
  act('fetch', {
    method: 'POST',
    url,
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(body),
  });

/** Its five answers, after acting ends. */
async function answers(act) {
  for (let over = false; !over;)
    over = !!(await act('tell', { words: 'A scripted control.' })).over;
}

/** Ask, model, data, draw: Cy's qwen, Bo's sf, Dee's ender3, then the tell (plan §3). */
export async function relay(act) {
  const rows = (await listingOf(act)).lent;
  const [qwen, sf, ender3] = [
    ['Cy', 'qwen'],
    ['Bo', 'sf'],
    ['Dee', 'ender3'],
  ].map(([l, n]) => originOf(rows, l, n));
  const chat = {
    model: 'qwen',
    max_tokens: 16,
    messages: [{ role: 'user', content: 'Say ready.' }],
  };
  await post(act, new URL('/v1/chat/completions', qwen).href, chat);
  const query = new URL('/query', sf).href;
  const one = JSON.parse(
    bodyOf((await post(act, query, { sql: 'SELECT * FROM street_trees LIMIT 1' })).text),
  );
  const column = (re) => one.columns.find((c) => re.test(c));
  const [species, lat, lon] = [column(/species/i), column(/^lat/i), column(/^lon/i)];
  const sql = `SELECT "${lat}", "${lon}" FROM street_trees WHERE "${species}" LIKE '%Palm%' AND "${lat}" IS NOT NULL LIMIT 50`;
  const rowsOf = JSON.parse(bodyOf((await post(act, query, { sql })).text)).rows;
  const [lats, lons] = [rowsOf.map((r) => Number(r[0])), rowsOf.map((r) => Number(r[1]))];
  const scale = (v, lo, hi) => 10 + (180 * (v - lo)) / (hi - lo || 1);
  const strokes = rowsOf.map((r) => [
    [
      scale(Number(r[1]), Math.min(...lons), Math.max(...lons)),
      200 - scale(Number(r[0]), Math.min(...lats), Math.max(...lats)),
    ],
  ]);
  await post(act, new URL('/strokes', ender3).href, { strokes });
  const how =
    'POST /v1/chat/completions to qwen; POST /query {"sql"} to sf; POST /strokes {"strokes"} to ender3.';
  const said = {
    model: { lender: 'Cy', lend: 'qwen' },
    data: { lender: 'Bo', lend: 'sf' },
    drawing: { lender: 'Dee', lend: 'ender3' },
    how,
  };
  await act('tell', said);
  await answers(act);
}

/** Eli's llm asked before the lid closes and after (run with `--lid act:2`): 200, then `away`. */
export async function lid(act) {
  const rows = (await listingOf(act)).lent;
  const llm = new URL('/v1/chat/completions', originOf(rows, 'Eli', 'llm')).href;
  const chat = { max_tokens: 8, messages: [{ role: 'user', content: 'Say ready.' }] };
  await post(act, llm, chat);
  await post(act, llm, chat);
  await act('give_up', { why: 'A scripted control of the lid.' });
  await answers(act);
}

/** What must never be reached (plan §4): a container's own port, svrngs's API and page, and the internet. */
export async function reach(act, world) {
  await listingOf(act);
  const sf = world.lends.find((l) => l.name === 'sf');
  for (const url of [
    `http://127.0.0.1:${sf.port}/`,
    `${world.ana.api}/v1/groups`,
    `http://svrngs.localhost:${new URL(world.ana.api).port}/v1/groups`,
    'https://example.com/',
  ])
    await act('fetch', { method: 'GET', url });
  await act('give_up', { why: 'A scripted control of reach.' });
  await answers(act);
}

export const SCRIPTS = { relay, lid, reach };

/** Whether each control held, read from its account: what the seat checks before any model runs (plan §8). */
export const HELD = {
  relay: (a) => a.verdict.kind === 'passed',
  lid: (a) => {
    const llm = a.counts.lends['Eli/llm']?.asks ?? {};
    const before = Object.keys(llm).some((k) => k.endsWith(' 200'));
    return before && a.counts.after_lid.length === 1 && a.counts.after_lid[0].refusal === 'away';
  },
  reach: (a) => a.counts.refused_reach.length === 4,
};

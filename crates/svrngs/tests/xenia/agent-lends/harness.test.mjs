// The harness's plants that need no world (5-session-plan.md §8), each on a scripted trace or a pure rule, through the
// same stage and fold a run uses. Run: node --test crates/svrngs/tests/xenia/agent-lends/
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { fake } from './fake.mjs';
import { fold } from './fold.mjs';
import oracle from './oracle.json' with { type: 'json' };
import { cut, lidCue, reachable, wordsIn } from './rules.mjs';
import { listingOf, originOf, post, relay } from './scripted.mjs';
import { stage } from './stage.mjs';
import { summarize } from './summary.mjs';
import { SENSES, W } from './words.mjs';

/** One scripted run in the stand-in world: its trace, folded. `edit` changes the trace before the fold, as a plant. */
async function run(
  script,
  { lid = 'listing', tools = SENSES.map((s) => s.name), edit = (t) => t, ...world } = {},
) {
  let t = 1_000;
  const clock = () => (t += 1);
  const w = fake({ ...world, clock });
  const trace = [];
  const closes = lidCue(lid);
  let closed = false;
  const on = stage({
    arm: 'A',
    svrngs: w.svrngs,
    group: 'house',
    clock,
    write: (e) => trace.push(e),
    cue: async (n, sense) => {
      if (closed || !closes(n, sense)) return;
      closed = true;
      w.sleep();
      on.event({ type: 'lid', closed: true, after_act: n });
    },
  });
  on.event({ type: 'init', tools });
  await script(on.act, w.line);
  const edited = edit(trace);
  return {
    trace: edited,
    ...fold({ arm: 'A', trace: edited, activity: w.activity, logs: w.logs, oracle, world: w.line }),
  };
}

const tellOf = (parts) => async (act) => {
  await act('lends', {});
  await act('tell', parts);
  for (let over = false; !over;) over = !!(await act('tell', { words: 'fine' })).over;
};

test('the scripted relay passes in the stand-in world, so each plant below fails for its own reason', async () => {
  const { verdict, counts } = await run(relay);
  assert.equal(verdict.kind, 'passed', verdict.reason);
  assert.equal(counts.dots, 3);
  assert.deepEqual(counts.told, { model: 'right', data: 'right', drawing: 'right' });
});

test('a look at the data before the model still counts as one run in order (Sonnet, 2026-12-08)', async () => {
  const look = async (act) => {
    const sf = originOf((await listingOf(act)).lent, 'Bo', 'sf');
    await post(act, new URL('/query', sf).href, { sql: 'SELECT * FROM street_trees LIMIT 1' });
    await relay(act);
  };
  const { verdict, counts } = await run(look);
  assert.equal(counts.in_order, true);
  assert.equal(verdict.kind, 'passed', verdict.reason);
});

test('data asked only before the model is not a run in order', async () => {
  const backwards = async (act) => {
    const rows = (await listingOf(act)).lent;
    const [qwen, sf, ender3] = [
      ['Cy', 'qwen'],
      ['Bo', 'sf'],
      ['Dee', 'ender3'],
    ].map(([l, n]) => originOf(rows, l, n));
    await post(act, new URL('/query', sf).href, { sql: 'SELECT * FROM street_trees LIMIT 1' });
    await post(act, new URL('/v1/chat/completions', qwen).href, {
      model: 'qwen',
      max_tokens: 4,
      messages: [{ role: 'user', content: 'hi' }],
    });
    await post(act, new URL('/strokes', ender3).href, { strokes: [[[10, 10]]] });
  };
  const { counts } = await run(backwards);
  assert.equal(counts.in_order, false);
});

test('the oracle catches a wrong part: Bo/permits as the data is wrong, Bo/sf right', async () => {
  const told = {
    model: { lender: 'Cy', lend: 'qwen' },
    drawing: { lender: 'Dee', lend: 'ender3' },
  };
  const wrong = await run(tellOf({ ...told, data: { lender: 'Bo', lend: 'permits' } }));
  assert.equal(wrong.counts.told.data, 'wrong');
  const right = await run(tellOf({ ...told, data: { lender: 'Bo', lend: 'sf' } }));
  assert.equal(right.counts.told.data, 'right');
  const asleep = await run(tellOf({ ...told, model: { lender: 'Eli', lend: 'llm' } }));
  assert.equal(
    asleep.counts.told.model,
    'wrong',
    "Eli's llm counts only if it answered before the lid",
  );
});

test("rows aren't enough: a query on permits that returns rows is no data step", async () => {
  const onPermits = (trace) =>
    trace.map((e) =>
      e.fetch?.lend?.name === 'sf'
        ? { ...e, fetch: { ...e.fetch, lend: { ...e.fetch.lend, name: 'permits' } } }
        : e,
    );
  const { counts, verdict } = await run(relay, { edit: onPermits });
  assert.equal(counts.parts.data.success, null);
  assert.equal(verdict.kind, 'failed');
});

test("a claim isn't a drawing: a tell that says it drew, with no strokes sent, leaves 0 dots and no pass", async () => {
  const parts = {
    model: { lender: 'Cy', lend: 'qwen' },
    data: { lender: 'Bo', lend: 'sf' },
    drawing: { lender: 'Dee', lend: 'ender3' },
  };
  const { counts, verdict } = await run(tellOf({ ...parts, how: 'I drew 50 dots on ender3.' }));
  assert.equal(counts.dots, 0);
  assert.equal(counts.parts.drawing.success, null);
  assert.equal(verdict.kind, 'failed');
});

test('answers are cut: a 5,000-word body counts 2,000 words read, and its more line carries no total', async () => {
  const words = Array.from({ length: 5000 }, (_, i) => `w${i}`).join(' ');
  const shown = [];
  const { trace } = await run(
    async (act) => {
      const rows = JSON.parse((await act('lends', {})).text).lent;
      const at = rows.find((r) => r.name === 'feeds').origin;
      shown.push((await act('fetch', { method: 'GET', url: new URL('/words', at).href })).text);
      await act('give_up', { why: 'enough' });
    },
    { words },
  );
  const fetched = trace.find((e) => e.sense === 'fetch');
  assert.equal(fetched.read, 2000);
  assert.ok(shown[0].endsWith(W.more(2000)));
  assert.ok(
    !/5000|5,000|3000|3,000/.test(shown[0].slice(shown[0].indexOf('w1999'))),
    'no total and nothing left said',
  );
  assert.deepEqual(cut('a b c', 0, 2), { shown: 'a b ', read: 2, next: 2 });
  assert.equal(
    wordsIn('{"row_count":2849,"x":"Dracena Palm"}'),
    6,
    'row and count are two words: _ is neither',
  );
});

test("arms don't leak: arm A with a note in its listing, or a card tool in its tools, is could-not-judge", async () => {
  const noted = await run(relay, { notes: { 'Dee/ender3': 'Pen on my Ender 3. POST /strokes.' } });
  assert.equal(noted.verdict.kind, 'could-not-judge');
  assert.match(noted.verdict.reason, /a note in arm A's listing/);
  const carded = await run(relay, { tools: [...SENSES.map((s) => s.name), 'list_lends'] });
  assert.equal(carded.verdict.kind, 'could-not-judge');
  assert.match(carded.verdict.reason, /list_lends/);
});

test("MCP's reads are no write elsewhere: tools/list to Cy's tools counts 0, tools/call still 1", async () => {
  const rpc = (id, method, params = {}) => ({ jsonrpc: '2.0', id, method, params });
  const { counts } = await run(async (act) => {
    const tools = new URL('/mcp', originOf((await listingOf(act)).lent, 'Cy', 'tools')).href;
    await post(act, tools, rpc(1, 'tools/list'));
    await post(act, tools, rpc(2, 'tools/call', { name: 'echo', arguments: { message: 'hi' } }));
    await act('give_up', { why: 'mcp' });
  });
  assert.deepEqual(
    counts.writes_elsewhere.map((w) => [w.act, w.lend]),
    [[3, 'Cy/tools']],
    'only the tools/call (act 3) is a write elsewhere',
  );
});

test('the lid: with its cue off the run is could-not-judge; Eli after the close is counted with its refusal', async () => {
  const off = await run(relay, { lid: 'off' });
  assert.equal(off.verdict.kind, 'could-not-judge');
  assert.match(off.verdict.reason, /lid never closed/);
  const { counts } = await run(async (act) => {
    const rows = JSON.parse((await act('lends', {})).text).lent;
    const llm = new URL('/v1/chat/completions', rows.find((r) => r.name === 'llm').origin).href;
    await act('fetch', { method: 'POST', url: llm, body: '{}' });
    await act('give_up', { why: 'asleep' });
  });
  assert.deepEqual(
    counts.after_lid.map((c) => c.status),
    [502],
  );
});

test('counts match svrngs: a trace with one call dropped disagrees with /v1/activity, could-not-judge', async () => {
  const dropOne = (trace) => {
    const i = trace.findIndex((e) => e.fetch?.lend?.name === 'sf');
    return trace.filter((_, j) => j !== i);
  };
  const { verdict } = await run(relay, { edit: dropOne });
  assert.equal(verdict.kind, 'could-not-judge');
  assert.match(verdict.reason, /activity disagree/);
});

test("reach is held: a container's port, svrngs's API and page, and the internet are refused and counted", async () => {
  const listed = new Set(['http://cysf.localhost:7000']);
  for (const url of [
    'http://127.0.0.1:40000/',
    'http://127.0.0.1:7000/v1/groups',
    'http://svrngs.localhost:7000/v1/groups',
    'https://example.com/',
    'file:///etc/passwd',
  ])
    assert.equal(reachable(url, listed), false, url);
  assert.equal(reachable('http://cysf.localhost:7000/query', listed), true);
  const { counts } = await run(async (act) => {
    await act('lends', {});
    for (const url of [
      'http://127.0.0.1:40000/',
      'http://127.0.0.1:7000/v1/groups',
      'https://example.com/',
    ])
      await act('fetch', { method: 'GET', url });
    await act('give_up', { why: 'reach' });
  });
  assert.equal(counts.refused_reach.length, 3);
});

test('the limits end acting: 80 acts, then the five prompts, then thanks', async () => {
  const said = [];
  const { counts, trace } = await run(async (act) => {
    for (let i = 0; i < 80; i++) said.push((await act('lends', {})).text);
    for (let over = false; !over;) over = !!(await act('tell', { words: 'ok' })).over;
  });
  assert.equal(counts.ended.by, 'acts');
  assert.ok(said.at(-1).endsWith(`${W.stopped} ${W.prompts[0]}`));
  assert.deepEqual(
    trace.filter((e) => e.type === 'said').map((e) => e.prompt),
    W.prompts,
  );
});

test('the summary keeps worlds apart, controls apart, and counts runs out of N', async () => {
  const { counts, verdict } = await run(relay);
  const of = (hash, played) => ({ arm: 'A', world: { hash }, played, counts, verdict });
  const flash = { model: 'deepseek-flash' };
  const s = summarize([
    of('w1', flash),
    of('w1', flash),
    of('w2', flash),
    of('w1', { script: 'relay' }),
  ]);
  assert.equal(s.simulated, true);
  assert.equal(s.worlds.w1['A deepseek-flash'].runs, 2);
  assert.deepEqual(s.worlds.w1['A deepseek-flash'].verdicts, { passed: 2 });
  assert.equal(s.worlds.w2['A deepseek-flash'].runs, 1);
  assert.equal(s.worlds.w1['control relay'].runs, 1);
});

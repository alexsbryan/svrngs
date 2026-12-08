// The harness's plants that need no world (5-session-plan.md §8), each on a scripted trace or a pure rule, through the
// same stage and fold a run uses. Run: node --test crates/svrngs/tests/xenia/agent-lends/
import assert from 'node:assert/strict';
import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fake } from './fake.mjs';
import { fold } from './fold.mjs';
import oracle from './oracle.json' with { type: 'json' };
import { cut, lidCue, reachable, wordsIn } from './rules.mjs';
import { listingOf, originOf, post, relay } from './scripted.mjs';
import { plotter, server } from './services/plotter.mjs';
import { stage } from './stage.mjs';
import { summarize } from './summary.mjs';
import { SENSES, W } from './words.mjs';

/** One scripted run in the stand-in world: its trace, folded. `edit` changes the trace before the fold, as a plant. */
async function run(
  script,
  { arm = 'A', lid = 'listing', tools = SENSES.map((s) => s.name), edit = (t) => t, ...world } = {},
) {
  let t = 1_000;
  const clock = () => (t += 1);
  const w = fake({ worldArm: arm, ...world, clock });
  const trace = [];
  const closes = lidCue(lid);
  let closed = false;
  const on = stage({
    arm,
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
    ...fold({ arm, trace: edited, activity: w.activity, logs: w.logs, oracle, world: w.line }),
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

test("arms don't leak, arm S: the world's plotters link their description in S and only in S", async () => {
  const s = await run(relay, { arm: 'S' });
  assert.equal(s.verdict.kind, 'passed', s.verdict.reason);
  const drew = s.trace.find((e) => e.fetch?.lend?.name === 'ender3');
  assert.match(
    drew.text,
    /^link: <\/openapi\.json>; rel="service-desc"/m,
    'the agent reads the link',
  );
  const plain = await run(relay, { arm: 'S', worldArm: 'A' });
  assert.equal(plain.verdict.kind, 'could-not-judge');
  assert.match(plain.verdict.reason, /Dee\/ender3 answered with no service-desc link in arm S/);
  const linked = await run(relay, { arm: 'A', worldArm: 'S' });
  assert.equal(linked.verdict.kind, 'could-not-judge');
  assert.match(linked.verdict.reason, /Dee\/ender3 linked a description in arm A/);
});

/** The plotter of `arm` served in-process on a free port: its address, and how to stop it. */
async function served(arm) {
  const log = join(mkdtempSync(join(tmpdir(), 'agent-lends-plotter-')), 'strokes.jsonl');
  const http = server(log, plotter({ arm }));
  await new Promise((done) => http.listen(0, '127.0.0.1', done));
  const stop = () => new Promise((done) => (http.closeAllConnections(), http.close(done)));
  return { base: `http://127.0.0.1:${http.address().port}`, stop };
}

const METHODS = ['get', 'put', 'post', 'delete', 'options', 'head', 'patch', 'trace'];
const operations = (doc) =>
  Object.entries(doc.paths ?? {}).flatMap(([path, item]) =>
    Object.entries(item)
      .filter(([m]) => METHODS.includes(m))
      .map(([method, op]) => ({ path, method: method.toUpperCase(), op })),
  );

/** What `doc` lacks of 0-design.md §4's minimum, each said in a line; none when it has it all. */
function lacks(doc) {
  const out = [];
  if (!/^3\.1\.\d+$/.test(doc?.openapi ?? '')) out.push(`openapi is ${doc?.openapi}, not 3.1`);
  if (!doc?.info?.title) out.push('no info.title');
  if (!doc?.info?.summary) out.push('no info.summary');
  for (const { url } of doc?.servers ?? [])
    if (/^([a-z][a-z0-9+.-]*:|\/\/)/i.test(url)) out.push(`an absolute server ${url}`);
  const ids = [];
  for (const { path, method, op } of operations(doc ?? {})) {
    const at = `${method} ${path}`;
    if (op.operationId) ids.push(op.operationId);
    else out.push(`${at}: no operationId`);
    if (!op.summary) out.push(`${at}: no summary`);
    const asked = Object.values(op.requestBody?.content ?? {});
    if (op.requestBody && !(asked.length && asked.every((c) => c.schema)))
      out.push(`${at}: a request body with no schema`);
    const answers = Object.entries(op.responses ?? {});
    if (!answers.length) out.push(`${at}: no responses`);
    for (const [status, r] of answers) {
      const media = Object.values(r.content ?? {});
      if (!(media.length && media.every((c) => c.schema))) out.push(`${at} ${status}: no schema`);
    }
  }
  if (new Set(ids).size !== ids.length) out.push('an operationId repeats');
  return out;
}

/** Where `value` breaks `schema` (the JSON Schema words the plotter's description uses), each said in a line. */
function breaks(schema, value, at = '$') {
  const is = {
    object: value !== null && typeof value === 'object' && !Array.isArray(value),
    array: Array.isArray(value),
    string: typeof value === 'string',
    number: Number.isFinite(value),
    integer: Number.isInteger(value),
  };
  if (schema.type && !is[schema.type]) return [`${at} is not ${schema.type}`];
  const out = [];
  if (schema.enum && !schema.enum.includes(value)) out.push(`${at} is none of ${schema.enum}`);
  if (schema.minimum !== undefined && value < schema.minimum) out.push(`${at} under its minimum`);
  if (schema.type === 'object') {
    for (const k of schema.required ?? []) if (!(k in value)) out.push(`${at}.${k} is missing`);
    for (const [k, s] of Object.entries(schema.properties ?? {}))
      if (k in value) out.push(...breaks(s, value[k], `${at}.${k}`));
  }
  if (schema.type === 'array') {
    if (value.length < (schema.minItems ?? 0)) out.push(`${at} has under ${schema.minItems} items`);
    if (value.length > (schema.maxItems ?? Infinity)) out.push(`${at} has over ${schema.maxItems}`);
    if (schema.items) value.forEach((v, i) => out.push(...breaks(schema.items, v, `${at}[${i}]`)));
  }
  return out;
}

/** A body each described POST is tried with, by operationId: one valid stroke and one dot. */
const TRIED = {
  draw: {
    strokes: [
      [
        [10, 10],
        [20, 30],
      ],
      [[50, 50]],
    ],
  },
};

/**
 * Where the plotter at `base` answers other than `doc` says: each described GET asked, each POST sent its body from
 * TRIED, which must fit the described request; each answer's status, media type and JSON body held to the description.
 */
async function differences(doc, base) {
  const out = [];
  for (const { path, method, op } of operations(doc)) {
    const at = `${method} ${path}`;
    const init = { method };
    if (op.requestBody) {
      const [media, { schema }] = Object.entries(op.requestBody.content)[0];
      const body = TRIED[op.operationId];
      if (!body) {
        out.push(`${at}: no body to try`);
        continue;
      }
      out.push(...breaks(schema, body).map((b) => `${at}: the tried body breaks its schema: ${b}`));
      Object.assign(init, { headers: { 'content-type': media }, body: JSON.stringify(body) });
    }
    const answer = await fetch(new URL(path, base), init);
    const text = await answer.text();
    const said = op.responses?.[answer.status];
    if (!answer.ok) out.push(`${at}: ${answer.status}, where it is tried to succeed`);
    if (!said) {
      out.push(`${at}: ${answer.status}, which the description does not say`);
      continue;
    }
    const type = (answer.headers.get('content-type') ?? '').split(';')[0].trim();
    const media = said.content?.[type];
    if (!media) {
      out.push(
        `${at} ${answer.status}: ${type}, where the description says ${Object.keys(said.content ?? {})}`,
      );
      continue;
    }
    const value = type.endsWith('json') ? JSON.parse(text) : text;
    out.push(...breaks(media.schema, value).map((b) => `${at} ${answer.status}: ${b}`));
  }
  return out;
}

const LINK = '</openapi.json>; rel="service-desc", </health>; rel="status"';
const descLink = (link) => /<([^>]+)>;\s*rel="service-desc"/.exec(link ?? '')?.[1];

test("arms don't leak, the plotter: arm A links nothing and serves no description", async () => {
  const a = await served('A');
  try {
    const asks = [
      ['GET', '/'],
      ['GET', '/paper.svg'],
      ['POST', '/strokes', JSON.stringify(TRIED.draw)],
      ['GET', '/openapi.json'],
      ['GET', '/health'],
    ];
    const got = [];
    for (const [method, path, body] of asks) {
      const answer = await fetch(new URL(path, a.base), { method, body });
      await answer.arrayBuffer();
      got.push([path, answer.status, answer.headers.get('link')]);
    }
    assert.deepEqual(got, [
      ['/', 200, null],
      ['/paper.svg', 200, null],
      ['/strokes', 200, null],
      ['/openapi.json', 404, null],
      ['/health', 404, null],
    ]);
  } finally {
    await a.stop();
  }
});

test("arm S's plotter links an OpenAPI 3.1 description with the minimum, every route in it true", async () => {
  const s = await served('S');
  try {
    const root = await fetch(new URL('/', s.base));
    await root.arrayBuffer();
    assert.equal(root.headers.get('link'), LINK);
    const posted = await fetch(new URL('/strokes', s.base), { method: 'POST', body: '{}' });
    await posted.arrayBuffer();
    assert.equal(posted.status, 400);
    assert.equal(posted.headers.get('link'), LINK, 'every answer links it, a refusal too');
    const doc = await (await fetch(new URL(descLink(root.headers.get('link')), s.base))).json();
    assert.deepEqual(lacks(doc), []);
    assert.deepEqual(await differences(doc, s.base), []);
    const health = await fetch(new URL('/health', s.base));
    assert.equal(health.status, 200);
    assert.deepEqual(await health.json(), { status: 'pass' });
    // The plant: a described path the plotter has no route for, and a minimum dropped, are each found.
    const { '/paper.svg': paperRoute, ...rest } = doc.paths;
    const wrong = { ...doc, paths: { ...rest, '/page.svg': paperRoute } };
    assert.match((await differences(wrong, s.base)).join('\n'), /GET \/page\.svg: 404/);
    assert.deepEqual(lacks({ ...doc, info: { title: doc.info.title } }), ['no info.summary']);
  } finally {
    await s.stop();
  }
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

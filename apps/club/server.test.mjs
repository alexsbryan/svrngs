// What the club's allocator does with a ring's chats, in front of the
// fixture backend (backend.mjs), each request sent as svrngs's door carries
// one a key let in: `x-svrngs-vouched` naming the key, and no person.
//
// The values here are this test's fixture, not the club's: 100 units a
// window and two slots (the proof's), and a window of an hour.
//
// Plant, watched failing in server.mjs, then put back: named in the commit
// that brought these laws.

import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import http from 'node:http';
import { once } from 'node:events';
import { fileURLToPath } from 'node:url';
import { test } from 'node:test';
import { start as model } from './backend.mjs';
import { start as listen } from './server.mjs';

const FIXTURE = { slots: 2, allowance: 100, window: 3600 };
const FILM_CLUB = 'f11c1ab0'.repeat(8);
const WALLER_BLOCK = 'aa11e2b1'.repeat(8);

async function backend(t) {
  const m = await model({ port: 0, slots: FIXTURE.slots, usage: 0 });
  t.after(() => m.server.close() && m.server.closeAllConnections());
  return m;
}

/** The allocator on a free port, before `m`, on a clock the test moves. */
async function start(t, m, options = {}) {
  const clock = { at: Date.parse('2026-11-28T10:00:00Z') };
  const lines = [];
  const club = await listen({
    port: 0,
    backend: `http://127.0.0.1:${m.port}`,
    now: () => clock.at,
    log: (line) => lines.push(line),
    ...FIXTURE,
    ...options,
  });
  t.after(() => club.server.close() && club.server.closeAllConnections());
  return { ...club, clock, lines };
}

const fixture = async (m, path, body) =>
  (
    await fetch(`http://127.0.0.1:${m.port}${path}`, {
      method: body ? 'POST' : 'GET',
      body: body && JSON.stringify(body),
    })
  ).json();

/** A chat as the door carries one `key` let in: its status, and its job's id if it started. */
async function chat(port, key, body = { max_tokens: 60 }, headers = {}) {
  const r = await fetch(`http://127.0.0.1:${port}/v1/chat/completions`, {
    method: 'POST',
    headers: {
      'content-type': 'application/json',
      ...(key && { 'x-svrngs-vouched': key }),
      'x-svrngs-label': 'model',
      ...headers,
    },
    body: JSON.stringify({ messages: [], stream: true, ...body }),
  });
  if (r.status !== 200)
    return { status: r.status, body: await r.json(), retryAfter: r.headers.get('retry-after') };
  const text = r.text();
  text.catch(() => {}); // a job still held when its test ends is cut by the close
  return { status: 200, text };
}

/** The fixture's one running job, ended at `usage`, and its answer read to the end. */
async function end(m, started, usage) {
  const { jobs } = await fixture(m, '/fixture');
  const running = jobs.filter((j) => j.state === 'running');
  assert.equal(running.length, 1, 'one job runs');
  await fixture(m, `/fixture/jobs/${running[0].id}/end`, { usage });
  return started.text;
}

test('C2: an allowance is a cap, reserved and taken in one step with the slot', async (t) => {
  const m = await backend(t);
  const club = await start(t, m);

  // Both slots free, two 60s against 100 at once: one starts, held open.
  const [a, b] = await Promise.all([chat(club.port, FILM_CLUB), chat(club.port, FILM_CLUB)]);
  const [started, refused] = a.status === 200 ? [a, b] : [b, a];
  assert.equal(started.status, 200);
  assert.equal(refused.status, 429, JSON.stringify(refused.body));
  assert.equal((await fixture(m, '/fixture')).starts, 1, 'only one can start before it settles');
  assert.equal(refused.body.error.resets, '2026-11-28T11:00:00.000Z');
  assert.equal(refused.retryAfter, '3600');
  assert.deepEqual(club.accountOf(FILM_CLUB), {
    spent: 0,
    reserved: 60,
    allowance: 100,
    resets: new Date('2026-11-28T11:00:00Z'),
  });

  // Settled at 40, another 60 starts; settled at 60, 100 is spent.
  assert.match(await end(m, started, 40), /"completion_tokens":40/);
  assert.equal(club.accountOf(FILM_CLUB).spent, 40);
  const second = await chat(club.port, FILM_CLUB);
  assert.equal(second.status, 200);
  await end(m, second, 60);
  assert.deepEqual(
    { ...club.accountOf(FILM_CLUB), resets: undefined },
    { spent: 100, reserved: 0, allowance: 100, resets: undefined },
  );

  // Spent: refused with the reset time, and nothing starts.
  club.clock.at += 1000;
  const third = await chat(club.port, FILM_CLUB, { max_tokens: 1 });
  assert.equal(third.status, 429);
  assert.match(third.body.error.message, /used up until 2026-11-28T11:00:00\.000Z/);
  assert.equal(third.retryAfter, '3599');
  assert.equal((await fixture(m, '/fixture')).starts, 2);

  // Waller Block keeps its own whole allowance.
  const waller = await chat(club.port, WALLER_BLOCK, { max_tokens: 100 });
  assert.equal(waller.status, 200);
  await end(m, waller, 100);
  assert.equal(club.accountOf(WALLER_BLOCK).spent, 100);
  assert.equal(club.accountOf(FILM_CLUB).spent, 100);

  // At the window's end Film Club's spending starts again.
  club.clock.at = Date.parse('2026-11-28T11:00:00Z');
  const fresh = await chat(club.port, FILM_CLUB);
  assert.equal(fresh.status, 200);
  assert.equal(club.accountOf(FILM_CLUB).spent, 0);
  await end(m, fresh, 10);
  assert.equal((await fixture(m, '/fixture')).starts, 4);
  assert.deepEqual(
    (await fixture(m, '/fixture')).jobs.map((j) => j.max_tokens),
    [60, 60, 100, 60],
    'each job is bounded by what it reserved',
  );
});

test('a slot is taken with the charge, and a third job waits for neither slot', async (t) => {
  const m = await backend(t);
  const club = await start(t, m);
  const one = await chat(club.port, FILM_CLUB, { max_tokens: 10 });
  const two = await chat(club.port, WALLER_BLOCK, { max_tokens: 10 });
  assert.deepEqual([one.status, two.status], [200, 200]);
  assert.deepEqual(
    (await fixture(m, '/fixture')).jobs.map((j) => j.slot),
    [0, 1],
  );
  assert.deepEqual(club.slots(), [FILM_CLUB, WALLER_BLOCK]);
  const three = await chat(club.port, FILM_CLUB, { max_tokens: 10 });
  assert.equal(three.status, 503);
  assert.equal(club.accountOf(FILM_CLUB).reserved, 10, 'a job refused reserves nothing');
  assert.equal(
    (await fixture(m, '/fixture')).refused,
    0,
    'the model is never asked past its slots',
  );
});

test('an answer that ends with no usage is charged all it reserved', async (t) => {
  const server = http.createServer(async (req, res) => {
    req.resume();
    await once(req, 'end');
    res.writeHead(200, { 'content-type': 'text/event-stream' });
    res.end('data: {"choices":[{"delta":{"content":"hi"}}]}\n\ndata: [DONE]\n\n');
  });
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  t.after(() => server.close());
  const club = await start(t, { port: server.address().port });
  const r = await chat(club.port, FILM_CLUB, { max_tokens: 30 });
  await r.text;
  assert.equal(club.accountOf(FILM_CLUB).spent, 30);
  assert.ok(
    club.lines.some((l) => l.includes('no usage said, charged all 30')),
    club.lines,
  );
});

test('the model gets the body, content-type and accept, and nothing of svrngs', async (t) => {
  const seen = [];
  const server = http.createServer(async (req, res) => {
    let body = '';
    for await (const c of req) body += c;
    seen.push({ headers: req.headers, body: JSON.parse(body) });
    res.writeHead(200, { 'content-type': 'application/json' });
    res.end('{"choices":[],"usage":{"completion_tokens":3,"total_tokens":9}}');
  });
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  t.after(() => server.close());
  const club = await start(t, { port: server.address().port });
  const r = await chat(
    club.port,
    FILM_CLUB,
    { max_tokens: 5, stream: false },
    { 'x-svrngs-ask': 'mark', accept: 'application/json', cookie: 'a=1' },
  );
  await r.text;
  const [{ headers, body }] = seen;
  const leaked = Object.keys(headers).filter(
    (h) => h.startsWith('x-svrngs-') || ['cookie', 'authorization'].includes(h),
  );
  assert.deepEqual(leaked, []);
  assert.equal(headers.accept, 'application/json');
  assert.equal(body.id_slot, 0);
  assert.equal(club.accountOf(FILM_CLUB).spent, 3, 'completion tokens, what max_tokens bounds');
});

test('refusals: no vouching key, no bound, a bound past the allowance, another route', async (t) => {
  const m = await backend(t);
  const club = await start(t, m);
  const nobody = await chat(club.port, null);
  assert.equal(nobody.status, 401);
  assert.match(nobody.body.error.message, /a ring the library trusts/);
  const person = await chat(club.port, null, undefined, { 'x-svrngs-key': 'ab'.repeat(32) });
  assert.equal(person.status, 401, 'a person, let in by a group, is not a ring');
  const unbounded = await chat(club.port, FILM_CLUB, {});
  assert.equal(unbounded.status, 400);
  assert.match(unbounded.body.error.message, /say max_tokens/);
  const past = await chat(club.port, FILM_CLUB, { max_tokens: 101 });
  assert.equal(past.status, 400);
  assert.match(past.body.error.message, /101 is more than a window's 100 units/);
  const other = await fetch(`http://127.0.0.1:${club.port}/fixture`, {
    headers: { 'x-svrngs-vouched': FILM_CLUB },
  });
  assert.equal(other.status, 404, 'the fixture is never forwarded to');
  assert.equal((await fixture(m, '/fixture')).starts, 0);
  assert.deepEqual(club.accountOf(FILM_CLUB).reserved, 0);
  assert.ok(
    club.lines.every((l) => l.startsWith('club: ')),
    'every refusal is said',
  );
  assert.equal(club.lines.length, 5);
});

test('its terms are said, never assumed', async () => {
  const backend = 'http://127.0.0.1:1';
  await assert.rejects(listen({ port: 0, ...FIXTURE }), /--backend/);
  await assert.rejects(listen({ port: 0, backend, ...FIXTURE, slots: undefined }), /--slots/);
  await assert.rejects(
    listen({ port: 0, backend, ...FIXTURE, allowance: undefined }),
    /--allowance/,
  );
  await assert.rejects(listen({ port: 0, backend, ...FIXTURE, window: 0 }), /--window/);
});

// The command, as the scene runs it: spent, then a step on standard input.
async function command(t, m, flags) {
  const server = fileURLToPath(new URL('./server.mjs', import.meta.url));
  const backend = `http://127.0.0.1:${m.port}`;
  const terms = ['--slots', '2', '--allowance', '60', '--window', '3600'];
  const child = spawn(process.execPath, [
    server,
    '--port',
    '0',
    '--backend',
    backend,
    ...terms,
    ...flags,
  ]);
  t.after(() => child.kill());
  let out = '';
  child.stdout.on('data', (c) => (out += c));
  const said = async (pattern) => {
    while (!pattern.test(out)) await once(child.stdout, 'data');
    return out.match(pattern);
  };
  const port = Number((await said(/127\.0\.0\.1:(\d+)\//))[1]);
  return { port, said, out: () => out, step: (s) => child.stdin.write(`step ${s}\n`) };
}

for (const on of [false, true])
  test(`the test clock is ${on ? 'on when asked for at start' : 'off unless asked for'}`, async (t) => {
    const m = await backend(t);
    const club = await command(t, m, on ? ['--test-clock'] : []);
    const first = await chat(club.port, FILM_CLUB);
    await end(m, first, 60);
    await club.said(/settled at 60/);
    club.step(3600);
    if (on) await club.said(/stepped 3600 s/);
    else await new Promise((done) => setTimeout(done, 200));
    const after = await chat(club.port, FILM_CLUB);
    assert.equal(after.status, on ? 200 : 429, club.out());
    assert.equal(/test clock/.test(club.out()), on);
  });

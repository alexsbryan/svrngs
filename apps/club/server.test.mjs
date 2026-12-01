// What the club's allocator does with a ring's chats, in front of the
// fixture backend (backend.mjs), each request sent as svrngs's door carries
// one a key let in: `x-svrngs-vouched` naming the key, and no person.
//
// The values here are this test's fixture, not the club's: 100 units a
// window, two slots and one live job a ring (the proof's), two in line, and
// a window of an hour. C2 alone lets a ring use both slots, as the proof
// does, to judge the allowance apart from the limit a ring.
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
import { HANG_GUARD_MS } from '../../web/tests/timing.mjs';

const FIXTURE = { slots: 2, perKey: 1, queue: 2, allowance: 100, window: 3600, quiet: 60 };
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

/**
 * A streamed chat the test holds open: its status, the head's arrival
 * bounded by a hang guard (web/tests/timing.mjs) so a head held back fails
 * here rather than hangs, its events as they come, and its close, as the
 * door's cut closes it. The order is the claim, not the time: a queued
 * chat's job starts only once the test ends the one before, after this
 * returns, so a head held for its job never comes; load only makes a head
 * later.
 */
async function held(port, key, body = { max_tokens: 60 }, headers = {}) {
  const stop = new AbortController();
  const asked = fetch(`http://127.0.0.1:${port}/v1/chat/completions`, {
    method: 'POST',
    headers: { 'content-type': 'application/json', 'x-svrngs-vouched': key, ...headers },
    body: JSON.stringify({ messages: [], stream: true, ...body }),
    signal: stop.signal,
  });
  let timer;
  const late = new Promise((done) => (timer = setTimeout(done, HANG_GUARD_MS, 'held')));
  const r = await Promise.race([asked, late]);
  clearTimeout(timer);
  assert.notEqual(r, 'held', 'the head is answered at once, before the job starts');
  if (r.status !== 200) return { status: r.status, body: await r.json() };
  const reader = r.body.getReader();
  let text = '';
  const said = async (pattern) => {
    while (!pattern.test(text)) {
      const { value, done } = await reader.read();
      if (done) return assert.match(text, pattern);
      text += Buffer.from(value).toString();
    }
  };
  return { status: 200, said, text: () => text, close: () => stop.abort() };
}

/** Waits for something the allocator or the backend does asynchronously. */
async function until(seen) {
  while (!(await seen())) await new Promise((done) => setTimeout(done, 5));
}

const said = (club, pattern) => until(() => club.lines.some((l) => pattern.test(l)));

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
  const club = await start(t, m, { perKey: 2 });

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

test('a slot is taken with the charge, and a third job takes neither slot', async (t) => {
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
  const three = await held(club.port, FILM_CLUB, { max_tokens: 10 });
  assert.equal(three.status, 200);
  assert.equal(club.waiting(), 1);
  assert.equal(club.accountOf(FILM_CLUB).reserved, 10, 'a job in line reserves nothing');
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

test("an answer is charged llama-server's own count, its usage holding objects", async (t) => {
  // The last event llama-server 10180 streams with include_usage, as it
  // wrote it (club::model's run), the timings cut short.
  const last =
    '{"choices":[],"object":"chat.completion.chunk","usage":{"completion_tokens":10,' +
    '"prompt_tokens":31,"total_tokens":41,"prompt_tokens_details":{"cached_tokens":0}},' +
    '"timings":{"cache_n":0,"prompt_n":31,"predicted_n":10}}';
  const server = http.createServer(async (req, res) => {
    req.resume();
    await once(req, 'end');
    res.writeHead(200, { 'content-type': 'text/event-stream' });
    res.end(`data: {"choices":[{"delta":{"content":"hi"}}]}\n\ndata: ${last}\n\ndata: [DONE]\n\n`);
  });
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  t.after(() => server.close());
  const club = await start(t, { port: server.address().port });
  const r = await chat(club.port, FILM_CLUB, { max_tokens: 30 });
  await r.text;
  assert.equal(club.accountOf(FILM_CLUB).spent, 10, club.lines);
  assert.ok(
    club.lines.some((l) => l.includes('settled at 10')),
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
    club.lines.every((l) => / club: /.test(l)),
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
  await assert.rejects(listen({ port: 0, backend, ...FIXTURE, perKey: 0 }), /--per-key/);
  await assert.rejects(listen({ port: 0, backend, ...FIXTURE, queue: undefined }), /--queue/);
  await assert.rejects(listen({ port: 0, backend, ...FIXTURE, quiet: undefined }), /--quiet/);
});

// The command, as the scene runs it: spent, then a step on standard input.
async function command(t, m, flags) {
  const server = fileURLToPath(new URL('./server.mjs', import.meta.url));
  const backend = `http://127.0.0.1:${m.port}`;
  const terms = ['--slots', '2', '--per-key', '1', '--queue', '2'];
  terms.push('--allowance', '60', '--window', '3600', '--quiet', '60');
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
  child.stderr.on('data', (c) => (out += c));
  // A process that ends fails what waits on it, rather than hanging it.
  const ended = once(child, 'exit').then(([code]) => {
    throw new Error(`the allocator exited ${code}:\n${out}`);
  });
  ended.catch(() => {});
  const said = async (pattern) => {
    while (!pattern.test(out)) await Promise.race([once(child.stdout, 'data'), ended]);
    return out.match(pattern);
  };
  const port = Number((await said(/127\.0\.0\.1:(\d+)\//))[1]);
  return {
    port,
    said,
    out: () => out,
    exited: () => child.exitCode,
    step: (s) => child.stdin.write(`step ${s}\n`),
  };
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

test('I9: a chat with no slot it may take waits, its head answered at once', async (t) => {
  const m = await backend(t);
  const club = await start(t, m);
  const a = await held(club.port, FILM_CLUB, { max_tokens: 10 });

  // One live job a ring: Film Club's second waits though a slot is free.
  const queued = await held(club.port, FILM_CLUB, { max_tokens: 10 });
  assert.equal(queued.status, 200);
  await queued.said(/^: waits in line, 0 ahead: this ring already runs 1 of its 1 at once\n\n/);
  assert.equal(club.waiting(), 1);
  assert.equal((await fixture(m, '/fixture')).starts, 1);
  const waller = await held(club.port, WALLER_BLOCK, { max_tokens: 10 });
  assert.equal((await fixture(m, '/fixture')).starts, 2, "another ring's job starts");

  // The door cuts the waiting chat: it leaves the line, and when a slot
  // opens nothing starts.
  queued.close();
  await said(club, /left the line before it started/);
  assert.equal(club.waiting(), 0);
  const [first] = (await fixture(m, '/fixture')).jobs;
  await fixture(m, `/fixture/jobs/${first.id}/end`, { usage: 5 });
  await a.said(/\[DONE\]/);
  await said(club, /slot 0 free, the answer ended/);
  assert.equal((await fixture(m, '/fixture')).starts, 2, 'the backend never starts it');

  // One that stays starts when its ring's job ends, in the slot it frees.
  const b = await held(club.port, FILM_CLUB, { max_tokens: 10 });
  const next = await held(club.port, FILM_CLUB, { max_tokens: 10 });
  await next.said(/waits in line/);
  const running = (await fixture(m, '/fixture')).jobs.filter((j) => j.state === 'running');
  await fixture(m, `/fixture/jobs/${running.find((j) => j.slot === 0).id}/end`, { usage: 5 });
  await b.said(/\[DONE\]/);
  await until(async () => (await fixture(m, '/fixture')).starts === 4);
  const started = (await fixture(m, '/fixture')).jobs.at(-1);
  assert.equal(started.slot, 0);
  await fixture(m, `/fixture/jobs/${started.id}/write`, { text: 'hello' });
  await next.said(/"content":"hello"/);
  waller.close();
});

test('the line is bounded, streams alone wait, and a turn that no longer fits is refused', async (t) => {
  const m = await backend(t);
  const club = await start(t, m);
  const a = await held(club.port, FILM_CLUB, { max_tokens: 60 });
  await held(club.port, WALLER_BLOCK, { max_tokens: 10 });
  const b = await held(club.port, FILM_CLUB, { max_tokens: 30 });
  const c = await held(club.port, FILM_CLUB, { max_tokens: 30 });
  assert.deepEqual([b.status, c.status, club.waiting()], [200, 200, 2]);
  const full = await chat(club.port, WALLER_BLOCK, { max_tokens: 10 });
  assert.equal(full.status, 503);
  assert.match(
    full.body.error.message,
    /this ring already runs 1 of its 1 at once, and 2 already wait/,
  );
  const whole = await chat(club.port, WALLER_BLOCK, { max_tokens: 10, stream: false });
  assert.equal(whole.status, 503);
  assert.match(whole.body.error.message, /ask with stream: true to wait/);

  // A settles at 60, so B starts; B settles at 30, and C's 30 no longer fits.
  const job = async (slot) =>
    (await fixture(m, '/fixture')).jobs.find((j) => j.state === 'running' && j.slot === slot);
  await fixture(m, `/fixture/jobs/${(await job(0)).id}/end`, { usage: 60 });
  await a.said(/\[DONE\]/);
  await until(async () => (await fixture(m, '/fixture')).starts === 3);
  await fixture(m, `/fixture/jobs/${(await job(0)).id}/end`, { usage: 30 });
  await b.said(/\[DONE\]/);
  await c.said(/"status":429/);
  assert.match(c.text(), /used up until 2026-11-28T11:00:00\.000Z: 90 spent and 0 reserved/);
  assert.equal(club.waiting(), 0);
  assert.equal((await fixture(m, '/fixture')).starts, 3);
  assert.equal(club.accountOf(FILM_CLUB).spent, 90);
});

test('I12: a closed chat stops its job, and its slot frees only when the model says so', async (t) => {
  const m = await backend(t);
  let asked = 0;
  m.server.on('request', (req) => (asked += req.url === '/slots' ? 1 : 0));
  await fixture(m, '/fixture/hold-stops', { hold: true });
  const club = await start(t, m);
  const a = await held(club.port, FILM_CLUB, { max_tokens: 10 });
  await held(club.port, WALLER_BLOCK, { max_tokens: 10 });
  const queued = await held(club.port, FILM_CLUB, { max_tokens: 10 });
  await queued.said(/waits in line/);

  a.close();
  await said(club, /slot 0 stopping, held until the model says it stopped/);
  assert.equal(club.waiting(), 1, 'the closed job still holds its slot');
  const seen = asked;
  await until(() => asked >= seen + 2);
  const view = await fixture(m, '/fixture');
  assert.equal(view.jobs[0].state, 'stopping', 'the close is its stop');
  assert.deepEqual([view.stops, view.starts, view.refused], [1, 2, 0]);
  assert.equal(club.waiting(), 1, 'the next job waits while the model still runs the stop');
  assert.deepEqual(club.slots(), [FILM_CLUB, WALLER_BLOCK]);
  assert.equal(club.accountOf(FILM_CLUB).spent, 10, 'a cut with no usage is charged all');

  await fixture(m, `/fixture/jobs/${view.jobs[0].id}/confirm`, {});
  await said(club, /slot 0 free, the model says it stopped/);
  await until(async () => (await fixture(m, '/fixture')).starts === 3);
  const after = await fixture(m, '/fixture');
  assert.equal(after.jobs.at(-1).slot, 0);
  assert.equal(after.refused, 0);
  assert.equal(club.waiting(), 0);
});

test('I11: one ask is one job and one charge, whichever ring a retry comes under', async (t) => {
  const m = await backend(t);
  const club = await start(t, m);
  const ask = (mark) => ({ 'x-svrngs-ask': mark });
  // Marks as svrngs tells them: one for each ask, named for its holder.
  const NORA = 'a5c'.repeat(21) + 'a';
  const MEI = 'e1'.repeat(32);

  // Nora asks under Film Club's pass, and the job runs.
  const first = await chat(club.port, FILM_CLUB, { max_tokens: 60 }, ask(NORA));
  assert.equal(first.status, 200);
  assert.equal(club.accountOf(FILM_CLUB).reserved, 60);

  // The same retry under the same ring, and under Waller Block's pass: no
  // start, Film Club's charge unmoved, nothing charged to Waller Block.
  for (const ring of [FILM_CLUB, WALLER_BLOCK]) {
    const again = await chat(club.port, ring, { max_tokens: 60 }, ask(NORA));
    assert.equal(again.status, 409, JSON.stringify(again.body));
    assert.match(again.body.error.message, /this ask is already running.*new Idempotency-Key/);
  }
  assert.equal((await fixture(m, '/fixture')).starts, 1, 'a retry starts no second job');
  assert.deepEqual(
    [club.accountOf(FILM_CLUB).reserved, club.accountOf(WALLER_BLOCK).reserved],
    [60, 0],
  );

  // Answered at 40, a retry under either ring is still the same ask.
  await end(m, first, 40);
  for (const ring of [FILM_CLUB, WALLER_BLOCK]) {
    const again = await chat(club.port, ring, { max_tokens: 60 }, ask(NORA));
    assert.equal(again.status, 409);
    assert.match(again.body.error.message, /already answered/);
  }
  assert.equal((await fixture(m, '/fixture')).starts, 1);
  assert.deepEqual([club.accountOf(FILM_CLUB).spent, club.accountOf(WALLER_BLOCK).spent], [40, 0]);

  // Another ask is another job; one with no mark is always new.
  const mei = await chat(club.port, FILM_CLUB, { max_tokens: 10 }, ask(MEI));
  assert.equal(mei.status, 200);
  await end(m, mei, 10);
  const unmarked = await chat(club.port, FILM_CLUB, { max_tokens: 10 });
  assert.equal(unmarked.status, 200);
  await end(m, unmarked, 10);
  assert.equal((await fixture(m, '/fixture')).starts, 3);

  // An ask that left the line never ran, so it may be asked again.
  const LEFT = 'c3'.repeat(32);
  const running = await held(club.port, FILM_CLUB, { max_tokens: 10 });
  const queued = await held(club.port, FILM_CLUB, { max_tokens: 10 }, ask(LEFT));
  await queued.said(/waits in line/);
  const busy = await chat(club.port, WALLER_BLOCK, { max_tokens: 10 }, ask(LEFT));
  assert.equal(busy.status, 409, 'it waits in line, so its retry is refused');
  assert.match(busy.body.error.message, /already waits in line/);
  queued.close();
  await said(club, /left the line before it started/);
  const retry = await chat(club.port, WALLER_BLOCK, { max_tokens: 10 }, ask(LEFT));
  assert.equal(retry.status, 200, 'it never ran, so it is a new ask');
  assert.equal(club.accountOf(WALLER_BLOCK).reserved, 10);
  running.close();

  // At its window's end an answered ask is forgotten.
  club.clock.at = Date.parse('2026-11-28T11:00:00Z');
  const fresh = await chat(club.port, FILM_CLUB, { max_tokens: 10 }, ask(NORA));
  assert.equal(fresh.status, 200);
});

// What reaches the allocator ends that request alone: a client, a model or
// a fault in a handler never ends the process, where every key's account
// and every ask's mark are kept.

/** A model the test writes: `answer(req, res)` for a chat, and a /slots saying every slot idle. */
async function upstream(
  t,
  answer,
  slots = (req, res) => res.end('[{"id":0,"is_processing":false},{"id":1,"is_processing":false}]'),
) {
  const server = http.createServer(async (req, res) => {
    if (req.url === '/slots') return slots(req, res);
    req.resume();
    await once(req, 'end');
    answer(req, res);
  });
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  t.after(() => server.close() && server.closeAllConnections());
  return { port: server.address().port };
}

/** `head` and then `bytes` sent raw to `port`, and what came back before the socket closed. */
async function raw(port, head, bytes = '', { drop = false } = {}) {
  const { connect } = await import('node:net');
  const socket = connect(port, '127.0.0.1');
  await once(socket, 'connect');
  socket.write(head + bytes);
  if (drop) {
    await new Promise((done) => setTimeout(done, 50));
    socket.destroy();
    return '';
  }
  let got = '';
  socket.on('data', (c) => (got += c));
  await once(socket, 'close');
  return got;
}

const POST = (length) =>
  'POST /v1/chat/completions HTTP/1.1\r\nhost: club\r\nconnection: close\r\n' +
  `x-svrngs-vouched: ${FILM_CLUB}\r\ncontent-type: application/json\r\ncontent-length: ${length}\r\n\r\n`;

test('a client that closes mid-body ends its own request, never the allocator', async (t) => {
  const m = await backend(t);
  const club = await command(t, m, []);
  await raw(club.port, POST(500), '{"max_tok', { drop: true });
  await club.said(/closed before its body arrived/);
  const after = await chat(club.port, FILM_CLUB, { max_tokens: 10 });
  assert.equal(after.status, 200, club.out());
  assert.equal(club.exited(), null);
});

test('a target that is not a path is refused, and the allocator goes on', async (t) => {
  const m = await backend(t);
  const club = await command(t, m, []);
  const got = await raw(club.port, 'GET // HTTP/1.1\r\nhost: club\r\nconnection: close\r\n\r\n');
  assert.match(got, /^HTTP\/1\.1 400/, got);
  assert.match(got, /not a path/);
  assert.equal((await chat(club.port, FILM_CLUB, { max_tokens: 10 })).status, 200, club.out());
});

test('a model that refuses the connection: 502, and the slot and charge come back', async (t) => {
  const closed = await upstream(t, () => {});
  const club = await start(t, { port: 1 });
  const r = await chat(club.port, FILM_CLUB, { max_tokens: 10 });
  assert.equal(r.status, 502);
  assert.match(r.body.error.message, /the model did not answer/);
  assert.deepEqual(club.slots(), [null, null]);
  assert.deepEqual([club.accountOf(FILM_CLUB).spent, club.accountOf(FILM_CLUB).reserved], [0, 0]);
  assert.ok(closed.port, 'a listening model is beside the point here');
});

test("a model's 5xx is passed on as 502, its slot and charge returned", async (t) => {
  const m = await upstream(t, (req, res) => {
    res.writeHead(500, { 'content-type': 'application/json' });
    res.end('{"error":"out of memory"}');
  });
  const club = await start(t, m);
  const r = await chat(club.port, FILM_CLUB, { max_tokens: 10 });
  assert.equal(r.status, 502);
  assert.deepEqual(r.body, { error: 'out of memory' });
  assert.deepEqual(club.slots(), [null, null]);
  assert.deepEqual([club.accountOf(FILM_CLUB).spent, club.accountOf(FILM_CLUB).reserved], [0, 0]);
});

test("a client that leaves during a model's 5xx ends that answer alone", async (t) => {
  const m = await upstream(t, (req, res) => {
    res.writeHead(500, { 'content-type': 'application/json' });
    res.write('{"error":');
  });
  const club = await command(t, m, []);
  const stop = new AbortController();
  const r = await fetch(`http://127.0.0.1:${club.port}/v1/chat/completions`, {
    method: 'POST',
    headers: { 'x-svrngs-vouched': FILM_CLUB },
    body: '{"max_tokens":10}',
    signal: stop.signal,
  });
  assert.equal(r.status, 502);
  stop.abort();
  await club.said(/answered 500/);
  await new Promise((done) => setTimeout(done, 100));
  const after = await fetch(`http://127.0.0.1:${club.port}/`);
  assert.equal(after.status, 404, club.out());
});

test('a model that answers with no body: 502, the slot freed, the allocator going on', async (t) => {
  const m = await upstream(t, (req, res) => {
    res.writeHead(204);
    res.end();
  });
  const club = await command(t, m, []);
  const r = await chat(club.port, FILM_CLUB, { max_tokens: 10, stream: false });
  assert.equal(r.status, 502, club.out());
  assert.match(r.body.error.message, /the model answered nothing/);
  await club.said(/slot 0 free/);
  assert.equal((await chat(club.port, FILM_CLUB, { max_tokens: 10, stream: false })).status, 502);
});

test('a model that dies mid-stream: the answer ends, charged all it reserved, the slot freed', async (t) => {
  const m = await upstream(t, (req, res) => {
    res.writeHead(200, { 'content-type': 'text/event-stream' });
    res.write('data: {"choices":[{"delta":{"content":"hi"}}]}\n\n');
    setTimeout(() => res.socket.destroy(), 20);
  });
  const club = await start(t, m);
  const r = await held(club.port, FILM_CLUB, { max_tokens: 30 });
  await r.said(/"content":"hi"/);
  await said(club, /cut, charged all 30/);
  await said(club, /slot 0 free, the model says it stopped/);
  assert.equal(club.accountOf(FILM_CLUB).spent, 30);
  assert.deepEqual(club.slots(), [null, null]);
});

test('a body that is not JSON is refused 400, and one over 16 MiB 413', async (t) => {
  const m = await backend(t);
  const club = await start(t, m);
  const ask = (body) =>
    fetch(`http://127.0.0.1:${club.port}/v1/chat/completions`, {
      method: 'POST',
      headers: { 'x-svrngs-vouched': FILM_CLUB },
      body,
    });
  const bad = await ask('{"max_tokens":');
  assert.equal(bad.status, 400);
  assert.match((await bad.json()).error.message, /not JSON/);
  const over = await ask(Buffer.alloc((16 << 20) + 1, 0x20));
  assert.equal(over.status, 413);
  assert.equal((await fixture(m, '/fixture')).starts, 0);
});

test('a model that sends nothing for --quiet is stopped, its slot held until it says so', async (t) => {
  let asked = 0;
  const m = await upstream(
    t,
    () => {}, // takes the chat, and never answers its head
    (req, res) => {
      // The first read of /slots hangs too; the next says the slot is idle.
      if ((asked += 1) > 1)
        res.end('[{"id":0,"is_processing":false},{"id":1,"is_processing":false}]');
    },
  );
  const club = await start(t, m, { quiet: 1 });
  const r = await chat(club.port, FILM_CLUB, { max_tokens: 10, stream: false });
  assert.equal(r.status, 504, JSON.stringify(r.body));
  assert.match(r.body.error.message, /the model sent nothing for 1 s/);
  assert.deepEqual(club.slots(), [FILM_CLUB, null], 'held until the model says it stopped');
  await said(club, /slot 0 free, the model says it stopped/);
  assert.ok(asked >= 2, 'a /slots read that hangs is asked again');
  assert.ok(
    club.lines.some((l) => /\/slots did not answer within 1 s/.test(l)),
    club.lines,
  );
});

test("a charge and a queue decision can be rebuilt from the allocator's lines", async (t) => {
  const m = await backend(t);
  const club = await start(t, m);
  const MARK = 'd0'.repeat(32);
  const first = await chat(club.port, FILM_CLUB, { max_tokens: 60 }, { 'x-svrngs-ask': MARK });
  const queued = await held(club.port, FILM_CLUB, { max_tokens: 30 });
  await queued.said(/waits in line/);
  await end(m, first, 40);
  await until(async () => (await fixture(m, '/fixture')).starts === 2);
  const again = await chat(club.port, WALLER_BLOCK, { max_tokens: 10 }, { 'x-svrngs-ask': MARK });
  assert.equal(again.status, 409);

  const stamped = /^2026-11-28T10:00:00\.000Z club: /;
  assert.ok(
    club.lines.every((l) => stamped.test(l)),
    club.lines.join('\n'),
  );
  const marked = club.lines.filter((l) => l.includes(`ask ${MARK.slice(0, 8)}`));
  assert.ok(
    marked.some((l) => l.includes(`club: ${FILM_CLUB}, ask d0d0d0d0, slot 0, reserved 60`)),
    club.lines.join('\n'),
  );
  assert.ok(
    marked.some((l) => l.includes('settled at 40')),
    club.lines.join('\n'),
  );
  assert.ok(
    marked.some((l) =>
      l.includes(`club: ${WALLER_BLOCK}, ask d0d0d0d0, first sent by ${FILM_CLUB}, refused`),
    ),
    club.lines.join('\n'),
  );
  assert.ok(
    club.lines.some((l) => /, slot 0, reserved 30, from the line after \d+ s/.test(l)),
    club.lines.join('\n'),
  );

  // A window turns: the line says what was forgiven, before the next charge.
  const [, job] = (await fixture(m, '/fixture')).jobs;
  await fixture(m, `/fixture/jobs/${job.id}/end`, { usage: 30 });
  await queued.said(/\[DONE\]/);
  club.clock.at = Date.parse('2026-11-28T11:00:00Z');
  assert.equal((await chat(club.port, FILM_CLUB, { max_tokens: 10 })).status, 200);
  assert.ok(
    club.lines.some(
      (l) =>
        l ===
        `2026-11-28T11:00:00.000Z club: ${FILM_CLUB}, a new window from 2026-11-28T11:00:00.000Z: 70 spent in the last one`,
    ),
    club.lines.join('\n'),
  );
});

test('a fault in a handler answers 500, said, and the allocator goes on', async (t) => {
  const m = await backend(t);
  const lines = [];
  let faults = 1;
  // A log that throws once, as the job is reserved, stands for any fault
  // inside a handler.
  const log = (line) => {
    if (/reserved/.test(line) && faults-- > 0) throw new Error('planted');
    lines.push(line);
  };
  const club = await listen({ port: 0, backend: `http://127.0.0.1:${m.port}`, log, ...FIXTURE });
  t.after(() => club.server.close() && club.server.closeAllConnections());
  const r = await chat(club.port, FILM_CLUB, { max_tokens: 10 });
  assert.equal(r.status, 500);
  assert.match(r.body.error.message, /a fault in its allocator: ask again/);
  assert.ok(
    lines.some((l) => /a request failed in the allocator: Error: planted/.test(l)),
    lines,
  );
  assert.equal((await chat(club.port, WALLER_BLOCK, { max_tokens: 10 })).status, 200);
});

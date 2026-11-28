// What the club's fixture backend does, driven as the scene drives it: over
// HTTP, its jobs started by a chat, held and fed through /fixture, and
// stopped by closing the chat's connection.
//
// Plant, watched failing in backend.mjs, then put back: named in the commit
// that brought these laws.

import assert from 'node:assert/strict';
import { test } from 'node:test';
import { start as listen } from './backend.mjs';

async function start(t, options = {}) {
  const model = await listen({ port: 0, slots: 2, usage: 0, ...options });
  t.after(() => model.server.close() && model.server.closeAllConnections());
  return model;
}

const url = (model, path) => `http://127.0.0.1:${model.port}${path}`;
const get = async (model, path) => (await fetch(url(model, path))).json();
async function post(model, path, body = {}) {
  const r = await fetch(url(model, path), { method: 'POST', body: JSON.stringify(body) });
  return { status: r.status, body: await r.json() };
}

/** A chat in `slot`: its job's id, its event reader, and the way to close it. */
async function chat(model, slot, body = {}) {
  const stop = new AbortController();
  const r = await fetch(url(model, '/v1/chat/completions'), {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ messages: [], max_tokens: 60, stream: true, id_slot: slot, ...body }),
    signal: stop.signal,
  });
  if (r.status !== 200) return { status: r.status, body: await r.json() };
  const reader = r.body.getReader();
  let held = '';
  const next = async () => {
    while (!held.includes('\n\n')) {
      const { value, done } = await reader.read();
      if (done) return null;
      held += Buffer.from(value).toString();
    }
    const [one, ...rest] = held.split('\n\n');
    held = rest.join('\n\n');
    return one.slice('data: '.length);
  };
  return { status: 200, id: r.headers.get('x-fixture-job'), next, close: () => stop.abort() };
}

/** Waits for the backend to have seen something it learns of asynchronously. */
async function until(model, seen) {
  for (;;) {
    const view = await get(model, '/fixture');
    if (seen(view)) return view;
    await new Promise((done) => setTimeout(done, 5));
  }
}

const processing = async (model) => (await get(model, '/slots')).map((s) => s.is_processing);

test('it starts a job in each of its slots and refuses one past them, starting nothing', async (t) => {
  const model = await start(t);
  const a = await chat(model, 0);
  const b = await chat(model, 1);
  assert.deepEqual([a.id, b.id], ['job-1', 'job-2']);
  assert.deepEqual(await processing(model), [true, true]);
  const c = await chat(model, 0);
  assert.equal(c.status, 503);
  const view = await get(model, '/fixture');
  assert.equal(view.starts, 2);
  assert.equal(view.refused, 1);
  assert.equal((await chat(model, 2)).status, 503, 'a slot it does not have');
});

test('each job says the names of the headers it came with', async (t) => {
  const model = await start(t);
  await chat(model, 0);
  const [job] = (await get(model, '/fixture')).jobs;
  assert.ok(job.heads.includes('content-type'), job.heads.join(', '));
  assert.deepEqual(job.heads, [...job.heads].sort());
});

test('a held job gives what the test writes, then the usage it was set to, then frees its slot', async (t) => {
  const model = await start(t);
  assert.equal((await post(model, '/fixture/usage', { usage: 40 })).status, 200);
  const a = await chat(model, 1);
  assert.equal((await post(model, `/fixture/jobs/${a.id}/write`, { text: 'one' })).status, 200);
  assert.equal(JSON.parse(await a.next()).choices[0].delta.content, 'one');
  assert.deepEqual(await processing(model), [false, true]);
  assert.equal((await post(model, `/fixture/jobs/${a.id}/end`)).status, 200);
  assert.equal(JSON.parse(await a.next()).usage.total_tokens, 40);
  assert.equal(await a.next(), '[DONE]');
  assert.equal(await a.next(), null);
  assert.deepEqual(await processing(model), [false, false]);

  const b = await chat(model, 1);
  await post(model, `/fixture/jobs/${b.id}/end`, { usage: 7 });
  assert.equal(JSON.parse(await b.next()).usage.total_tokens, 7, 'a usage said at the end wins');
  assert.equal((await post(model, `/fixture/jobs/${b.id}/write`, { text: 'late' })).status, 409);
  assert.deepEqual(
    (await get(model, '/fixture')).jobs.map((j) => j.state),
    ['done', 'done'],
  );
});

test('a closed connection is its stop, and a held stop is confirmed only when the job stopped', async (t) => {
  const model = await start(t);
  await post(model, '/fixture/hold-stops', { hold: true });
  const a = await chat(model, 0);
  a.close();
  const stopping = await until(model, (v) => v.stops === 1);
  assert.equal(stopping.jobs[0].state, 'stopping');
  assert.deepEqual(await processing(model), [true, false], 'not yet confirmed: the job still runs');
  assert.equal((await chat(model, 0)).status, 503, 'its slot is not free until it stopped');
  assert.equal(
    (await post(model, `/fixture/jobs/${a.id}/write`, { text: 'more' })).status,
    409,
    'a job told to stop gives no more output',
  );

  assert.equal((await post(model, `/fixture/jobs/${a.id}/confirm`)).status, 200);
  assert.deepEqual(await processing(model), [false, false]);
  assert.equal((await get(model, '/fixture')).jobs[0].state, 'stopped');
  assert.equal((await chat(model, 0)).status, 200, 'the slot is free once it stopped');
  assert.equal((await get(model, '/fixture')).starts, 2);
});

test('a stop not held is confirmed at once; an ended job closed late is no stop', async (t) => {
  const model = await start(t);
  const a = await chat(model, 0);
  a.close();
  const view = await until(model, (v) => v.stops === 1);
  assert.equal(view.jobs[0].state, 'stopped');
  assert.deepEqual(await processing(model), [false, false]);

  const b = await chat(model, 1);
  await post(model, `/fixture/jobs/${b.id}/end`);
  b.close();
  assert.equal((await post(model, `/fixture/jobs/${b.id}/confirm`)).status, 409);
  assert.equal((await get(model, '/fixture')).stops, 1);
});

test('its fixture values are said, never assumed', async () => {
  await assert.rejects(listen({ port: 0, usage: 0 }), /--slots/);
  await assert.rejects(listen({ port: 0, slots: 2 }), /--usage/);
});

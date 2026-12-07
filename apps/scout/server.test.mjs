// What Scout's server does with a question, against a stand-in model, a
// stand-in search and stand-in widget services: the request each person's
// door would carry is sent as the door sends it (x-svrngs-key,
// x-svrngs-person, the lender's key as authorization). That the door adds
// the key in place of a friend's and never lets it back is svrngs's:
// crates/svrngs-node/tests/home.rs
// `a_header_the_door_adds_is_given_on_the_home_page`.
//
// Plants, each watched failing in server.mjs or agent.mjs, then put back:
// named in the commit that brought these laws.

import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, statSync } from 'node:fs';
import http from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { object } from './agent.mjs';
import { same, start as listen } from './server.mjs';

// A service on a free port answering `answer(req, body)` with JSON, closed with its test.
async function service(t, answer) {
  const seen = [];
  const server = http.createServer(async (req, res) => {
    let body = '';
    for await (const c of req) body += c;
    const asked = { url: req.url, headers: req.headers, body: body ? JSON.parse(body) : null };
    seen.push(asked);
    const [status, said] = await answer(asked);
    res.writeHead(status, { 'content-type': 'application/json' });
    res.end(JSON.stringify(said));
  });
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  t.after(() => server.close() && server.closeAllConnections());
  return { seen, url: `http://127.0.0.1:${server.address().port}` };
}

// A model that plans with `plan` and curates with `choice`: text, as a model writes it.
const model = (t, plan, choice) =>
  service(t, (asked) => {
    if (asked.url === '/v1/models') return [200, { data: [{ id: 'stand-in' }] }];
    const planning = asked.body.messages[0].content.startsWith('You plan');
    const content = planning ? plan : choice;
    return content === null ? [500, {}] : [200, { choices: [{ message: { content } }] }];
  });
// A search answering three results for any query, each naming its query.
const search = (t, status = 200) =>
  service(t, (asked) => [
    status,
    {
      results: [1, 2, 3].map((i) => ({
        title: `${asked.body.query} ${i}`,
        url: `https://example.org/${encodeURIComponent(asked.body.query)}/${i}`,
        content: `about ${asked.body.query}`,
      })),
    },
  ]);

const PLAN = JSON.stringify({ searches: [{ q: 'tallest bridge', topic: 'general' }] });
const CHOICE = JSON.stringify({
  answer: 'It is the first [1], not the ninth [9].',
  picks: [
    { n: 2, why: 'the record itself' },
    { n: 9, why: 'not a result' },
    { n: 2, why: 'twice' },
  ],
  more: [],
});

async function lend(t, { plan = PLAN, choice = CHOICE, status = 200, ...options } = {}) {
  const [m, s] = [await model(t, plan, choice), await search(t, status)];
  const l = await listen({
    port: 0,
    model: `${m.url}/v1`,
    search: s.url,
    searchKey: null,
    ...options,
  });
  t.after(() => l.server.close() && l.server.closeAllConnections());
  return { ...l, model: m, search: s };
}

// A request as svrngs's door carries it to the lend: as `who`, with the lender's key.
const as = (who) => ({
  'x-svrngs-key': `key-of-${who}`,
  'x-svrngs-person': who,
  authorization: 'Bearer lenders-key',
  cookie: 'a=1',
});
async function ask(l, method, path, headers = {}, body) {
  const r = await fetch(`http://127.0.0.1:${l.port}${path}`, {
    method,
    headers: { 'content-type': 'application/json', ...headers },
    body: body && JSON.stringify(body),
  });
  const text = await r.text();
  const lines = text
    .split('\n')
    .filter(Boolean)
    .map((line) => object(line));
  return { status: r.status, lines, done: lines.at(-1)?.done, error: lines.at(-1)?.error };
}
// A request with exactly these headers, the ones fetch won't send as given among them: its status.
const raw = (l, method, path, headers, body) =>
  new Promise((done, failed) => {
    const sent = http.request({ port: l.port, host: '127.0.0.1', method, path, headers }, (res) => {
      res.resume();
      done(res.statusCode);
    });
    sent.on('error', failed).end(body && JSON.stringify(body));
  });
const find = (l, who, q, more = {}) => ask(l, 'POST', '/search', as(who), { q, ...more });

test('a question is searched with the lender’s key and nothing of the person', async (t) => {
  const l = await lend(t);
  const { status, done } = await find(l, 'Bo', 'What is the tallest bridge?');
  assert.equal(status, 200);
  const [sent] = l.search.seen;
  assert.equal(sent.headers.authorization, 'Bearer lenders-key');
  assert.deepEqual(sent.body, {
    query: 'tallest bridge',
    topic: 'general',
    search_depth: 'basic',
    max_results: 8,
  });
  for (const h of ['x-svrngs-key', 'x-svrngs-person', 'cookie'])
    assert.equal(sent.headers[h], undefined, `${h} went to the search`);
  assert.doesNotMatch(JSON.stringify(l.model.seen), /key-of-Bo|lenders-key/);
  assert.deepEqual(done.searches, ['tallest bridge']);
});

test('a choice names only what was found, and an answer cites only that', async (t) => {
  const l = await lend(t);
  const { done } = await find(l, 'Bo', 'tallest bridge');
  assert.deepEqual(
    done.picks.map((p) => [p.n, p.why]),
    [[2, 'the record itself']],
  );
  assert.deepEqual(
    done.rest.map((r) => r.n),
    [1, 3],
  );
  assert.equal(done.answer, 'It is the first [1], not the ninth .');
  assert.equal(done.uncurated, null);
});

test('a model that plans nothing has the words searched as they are, said', async (t) => {
  const l = await lend(t, { plan: 'I cannot help with that.' });
  const { lines, done } = await find(l, 'Bo', 'tallest bridge');
  assert.equal(l.search.seen[0].body.query, 'tallest bridge');
  assert.equal(lines[0].unplanned, 'the model wrote no plan');
  assert.equal(done.unplanned, 'the model wrote no plan');
});

test('a model that chooses nothing leaves the search’s order, said', async (t) => {
  const l = await lend(t, { choice: null });
  const { done } = await find(l, 'Bo', 'tallest bridge');
  assert.equal(done.uncurated, 'the model answered 500');
  assert.deepEqual(done.picks, []);
  assert.equal(done.rest.length, 3);
  assert.equal(done.answer, '');
});

test('a model that isn’t answering is said before anyone asks, and nothing is spent', async (t) => {
  const gone = http.createServer().listen(0, '127.0.0.1');
  await new Promise((done) => gone.once('listening', done));
  const at = `http://127.0.0.1:${gone.address().port}/v1`;
  await new Promise((done) => gone.close(done));
  const s = await search(t);
  const l = await listen({ port: 0, model: at, search: s.url });
  t.after(() => l.server.close() && l.server.closeAllConnections());
  const here = `http://127.0.0.1:${l.port}`;
  const told = await (await fetch(`${here}/scout.json`, { headers: as('Bo') })).json();
  assert.deepEqual([told.keyed, told.model], [true, false]);
  const page = await fetch(`${here}/`, { headers: as('Bo') });
  assert.deepEqual([page.status, (await page.text()).includes('id="unready"')], [503, true]);
  assert.match((await find(l, 'Bo', 'tallest bridge')).error, /model isn’t answering/);
  assert.equal(s.seen.length, 0);
  // With one answering, the same reads as ready.
  const up = await lend(t);
  const ready = await fetch(`http://127.0.0.1:${up.port}/scout.json`, { headers: as('Bo') });
  assert.equal((await ready.json()).model, true);
});

test('a model slower than its wait leaves the search’s order, said', async (t) => {
  const slow = await service(t, async (asked) => {
    if (asked.url !== '/v1/models') await new Promise((done) => setTimeout(done, 400));
    return [200, { data: [{ id: 'slow' }], choices: [{ message: { content: CHOICE } }] }];
  });
  const s = await search(t);
  const l = await listen({ port: 0, model: `${slow.url}/v1`, search: s.url, wait: 100 });
  t.after(() => l.server.close() && l.server.closeAllConnections());
  const { done } = await find(l, 'Bo', 'tallest bridge');
  assert.deepEqual([done.unplanned, done.uncurated], Array(2).fill('the model took over 0 s'));
  assert.equal(done.rest.length, 3);
});

test('a person’s searches stop at theirs for the day, and a friend’s do not', async (t) => {
  const l = await lend(t, { each: 1, budget: 3 });
  assert.equal((await find(l, 'Bo', 'one')).done.searches.length, 1);
  assert.match((await find(l, 'Bo', 'two')).error, /your 1 searches for today/);
  assert.equal((await find(l, 'Ana', 'three')).done.searches.length, 1);
  const s = await (
    await fetch(`http://127.0.0.1:${l.port}/scout.json`, { headers: as('Bo') })
  ).json();
  assert.deepEqual([s.yours, s.spent, s.each, s.budget], [1, 2, 1, 3]);
  assert.equal(l.search.seen.length, 2);
});

test('a question may spend no more searches than are left', async (t) => {
  const plan = JSON.stringify({ searches: [{ q: 'a' }, { q: 'b' }, { q: 'c' }] });
  const l = await lend(t, { plan, each: 2 });
  const { lines, done } = await find(l, 'Bo', 'three things');
  assert.deepEqual(done.searches, ['a', 'b']);
  assert.match(done.out, /your 2 searches/);
  assert.ok(lines.some((s) => s.step === 'out' && s.q === 'c'));
  assert.equal(l.search.seen.length, 2);
});

test('a search that fails is said and costs nothing', async (t) => {
  const l = await lend(t, { status: 432 });
  const { lines, done } = await find(l, 'Bo', 'tallest bridge');
  assert.equal(lines.find((s) => s.step === 'failed').why, 'the search account is at its limit');
  assert.deepEqual([done.searches, done.rest, l.used.get('key-of-Bo').searches], [[], [], 0]);
});

test('without the door’s key or the lender’s, nothing is searched', async (t) => {
  const l = await lend(t);
  // Carried by something that names nobody, it is nobody's: refused.
  assert.equal(
    (await ask(l, 'POST', '/search', { 'x-svrngs-person': 'Bo' }, { q: 'x' })).status,
    401,
  );
  const { authorization: _, ...noKey } = as('Bo');
  assert.match((await ask(l, 'POST', '/search', noKey, { q: 'x' })).error, /no search key/);
  assert.equal(l.search.seen.length, 0);
  // The page is told before anyone asks: with the door's key yes, without it no.
  const told = async (headers) =>
    (await (await fetch(`http://127.0.0.1:${l.port}/scout.json`, { headers })).json()).keyed;
  assert.deepEqual([await told(as('Bo')), await told(noKey)], [true, false]);
  // And whatever asks its page reads the same in HTTP's own word, the page still drawn.
  const page = async (headers) => {
    const r = await fetch(`http://127.0.0.1:${l.port}/`, { headers });
    return [r.status, (await r.text()).includes('id="unready"')];
  };
  assert.deepEqual(
    [await page(as('Bo')), await page(noKey)],
    [
      [200, true],
      [503, true],
    ],
  );
});

test('started with a key, it searches with no key from the door, and the door’s wins', async (t) => {
  const l = await lend(t, { searchKey: 'tvly-started' });
  const { authorization: _, ...noKey } = as('Bo');
  const s = await (await fetch(`http://127.0.0.1:${l.port}/scout.json`, { headers: noKey })).json();
  assert.equal(s.keyed, true);
  assert.equal((await ask(l, 'POST', '/search', noKey, { q: 'x' })).done.searches.length, 1);
  await find(l, 'Bo', 'y');
  assert.deepEqual(
    l.search.seen.map((sent) => sent.headers.authorization),
    ['Bearer tvly-started', 'Bearer lenders-key'],
  );
});

test('what one keeps answers the group’s same question with nothing spent', async (t) => {
  const keep = join(mkdtempSync(join(tmpdir(), 'scout-')), 'kept.json');
  const l = await lend(t, { keep });
  const { done } = await find(l, 'Bo', 'Tallest bridge?');
  // Only its asker keeps it, and only what the server found.
  assert.equal((await ask(l, 'POST', '/keep', as('Ana'), { id: done.id })).status, 404);
  assert.equal((await ask(l, 'POST', '/keep', as('Bo'), { id: done.id })).status, 200);
  const again = await find(l, 'Ana', 'tallest   bridge');
  assert.deepEqual([again.done.id, again.done.by, again.done.yours], [done.id, 'Bo', false]);
  assert.equal(again.done.key, undefined);
  assert.equal(l.search.seen.length, 1);
  // Asked again on purpose, it is searched.
  await find(l, 'Ana', 'tallest bridge', { again: true });
  assert.equal(l.search.seen.length, 2);
  // It outlives the server, and only its keeper takes it back.
  const next = await lend(t, { keep });
  const list = await (await fetch(`http://127.0.0.1:${next.port}/kept`)).json();
  assert.deepEqual(
    list.map((k) => [k.question, k.by]),
    [['Tallest bridge?', 'Bo']],
  );
  assert.equal(list[0].key, undefined);
  assert.equal((await ask(next, 'POST', '/unkeep', as('Ana'), { id: done.id })).status, 404);
  assert.equal((await ask(next, 'POST', '/unkeep', as('Bo'), { id: done.id })).status, 200);
  assert.deepEqual(next.kept(), []);
});

test('a widget’s data comes from its service, and its failure is its own', async (t) => {
  const places = await service(t, () => [
    200,
    { results: [{ name: 'Lisbon', country: 'Portugal', latitude: 38.7, longitude: -9.1 }] },
  ]);
  const weather = await service(t, () => [
    200,
    {
      current: { temperature_2m: 14.5, weather_code: 0, wind_speed_10m: 10 },
      current_units: { temperature_2m: '°C', wind_speed_10m: 'km/h' },
      daily: {
        time: ['2026-12-07'],
        weather_code: [61],
        temperature_2m_max: [16],
        temperature_2m_min: [9],
      },
    },
  ]);
  const down = await service(t, () => [503, {}]);
  const at = { places: places.url, weather: weather.url, prices: down.url, rates: down.url };
  const plan = (widget) => JSON.stringify({ searches: [{ q: 'q' }], widget });
  const sunny = await lend(t, { at, plan: plan({ kind: 'weather', place: 'Lisbon' }) });
  const w = (await find(sunny, 'Bo', 'weather in Lisbon')).done.widget;
  assert.deepEqual(
    [w.kind, w.place, w.now.sky, w.days[0].sky, w.days[0].high],
    ['weather', 'Lisbon, Portugal', 'Clear', 'Rain', 16],
  );
  const dark = await lend(t, { at, plan: plan({ kind: 'chart', symbol: 'AAPL', range: '1mo' }) });
  const failed = (await find(dark, 'Bo', 'apple stock')).done;
  assert.deepEqual(failed.widget, { kind: 'chart', error: '127.0.0.1 answered 503' });
  assert.equal(failed.rest.length + failed.picks.length, 3);
  // A widget nobody wrote is no widget.
  const odd = await lend(t, { at, plan: plan({ kind: 'horoscope' }) });
  assert.equal((await find(odd, 'Bo', 'my stars')).done.widget, null);
});

test('one question is another whatever its case, spaces and last mark', () => {
  assert.equal(same('  Tallest   Bridge?? '), same('tallest bridge'));
  assert.notEqual(same('tallest bridge'), same('tallest bridges'));
});

test('its lender sets it up on its own page, at its own address, and nobody it is lent to can', async (t) => {
  const settings = join(mkdtempSync(join(tmpdir(), 'scout-')), 'deep', 'settings.json');
  const [m, s] = [await model(t, PLAN, CHOICE), await search(t)];
  // Started with nothing: no key, no model.
  const l = await listen({ port: 0, search: s.url, searchKey: null, settings });
  t.after(() => l.server.close() && l.server.closeAllConnections());
  const here = `http://127.0.0.1:${l.port}`;
  const told = async (headers = {}) =>
    await (await fetch(`${here}/scout.json`, { headers })).json();
  const first = await told();
  assert.deepEqual(
    [first.owner, first.keyed, first.model, first.home],
    [true, false, false, `http://localhost:${l.port}/`],
  );
  assert.equal((await told(as('Bo'))).owner, false);
  // What svrngs carries, a page of another origin, and another site's request are not its lender.
  const sent = {
    model: `${m.url}/v1/`,
    searchKey: ' tvly-mine ',
    wait: '7',
    each: '',
    budget: '5',
  };
  for (const headers of [
    as('Bo'),
    { origin: 'http://evil.example' },
    { 'sec-fetch-site': 'cross-site' },
    { host: 'scout.example' },
  ]) {
    assert.equal(await raw(l, 'POST', '/settings', headers, sent), 403);
    assert.equal(await raw(l, 'GET', '/settings', headers), 403);
    assert.equal(await raw(l, 'POST', '/settings/try', headers), 403);
  }
  assert.equal((await told()).keyed, false);
  // A setting that isn't one is said by name, and nothing of what came with it is taken.
  const bad = await ask(l, 'POST', '/settings', {}, { ...sent, most: '0' });
  assert.deepEqual(
    [bad.status, bad.lines[0].error.startsWith('Searches one question may spend: ')],
    [400, true],
  );
  assert.equal((await told()).keyed, false);
  // Its lender's are taken at once, saved for them alone, and the key never comes back.
  const saved = (await ask(l, 'POST', '/settings', {}, sent)).lines[0];
  assert.deepEqual(saved, {
    model: `${m.url}/v1`,
    modelName: null,
    searchKey: true,
    each: null,
    budget: 5,
    most: 3,
    wait: 7,
  });
  assert.equal(JSON.parse(readFileSync(settings, 'utf8')).searchKey, 'tvly-mine');
  assert.equal(statSync(settings).mode & 0o077, 0);
  const now = await told(as('Bo'));
  assert.deepEqual([now.keyed, now.model, now.each, now.budget], [true, true, null, 5]);
  // A key left empty stays.
  assert.equal((await ask(l, 'POST', '/settings', {}, { searchKey: '' })).lines[0].searchKey, true);
  // The model is tried from the page, timed; and its lender searches here with nothing in between.
  const tried = (await ask(l, 'POST', '/settings/try')).lines[0];
  assert.deepEqual([tried.ok, tried.name, typeof tried.seconds], [true, 'stand-in', 'number']);
  const { authorization: _, ...friend } = as('Bo');
  assert.equal((await ask(l, 'POST', '/search', friend, { q: 'x' })).done.searches.length, 1);
  assert.equal((await ask(l, 'POST', '/search', {}, { q: 'y' })).done.searches.length, 1);
  assert.equal(s.seen.at(-1).headers.authorization, 'Bearer tvly-mine');
  // Started again, it is as it was saved, whatever it is started with.
  const again = await listen({ port: 0, search: s.url, searchKey: null, wait: 99_000, settings });
  t.after(() => again.server.close() && again.server.closeAllConnections());
  assert.deepEqual(
    [again.conf.wait, again.conf.searchKey, again.conf.budget],
    [7000, 'tvly-mine', 5],
  );
});

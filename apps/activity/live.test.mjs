// SPDX-License-Identifier: AGPL-3.0-or-later
// svrngs's own feed, read as a program of this computer's reads svrngs:
// through svrngs.mjs, from a stand-in svrngs in this process
// (apps/client/standin.mjs), over connections in memory. The test writes the
// feed a line at a time and lets each wait before another try through by
// hand, so nothing here waits on a clock.
import assert from 'node:assert/strict';
import { copyFile, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import net from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { dataDir, standin } from '../client/standin.mjs';
import { activity, live } from './activity.mjs';
import { svrngs } from './svrngs.mjs';

const sam = { name: 'sam', key: 'k1sam' };

/** A line as svrngs's door writes it, its path last, with the fields a test names changed. */
function began(fields = {}) {
  const { path, ...facts } = {
    id: 0,
    at: '2026-12-03T19:04:05.123Z',
    direction: 'you-asked',
    person: sam,
    group: 'House',
    lend: 'telly-k7f3',
    state: 'began',
    path: 'unknown',
    ...fields,
  };
  return JSON.stringify({ ...facts, path });
}

function ended(fields = {}) {
  const answered = fields.outcome === undefined ? { outcome: 'answered', status: 200 } : {};
  return began({ state: 'ended', ...answered, in: 2, out: 0, ms: 31, ...fields });
}

/**
 * A stand-in svrngs with a feed the test writes. `feed()` is the answer to
 * the next ask for the feed, open to be written and ended; `answers(status)`
 * has svrngs answer that instead; `client(dir)` is svrngs.mjs for it.
 */
function door(t) {
  const asks = [];
  const waiting = [];
  let status = 200;
  const record = standin((req, res) => {
    if (status !== 200) return void res.writeHead(status).end('{"error":"not here"}');
    res.writeHead(200, { 'content-type': 'application/x-ndjson' });
    res.flushHeaders();
    if (waiting.length) waiting.shift()(res);
    else asks.push(res);
  });
  t.after(() => record.close());
  return {
    record,
    answers: (next) => (status = next),
    feed: () => (asks.length ? asks.shift() : new Promise((opened) => waiting.push(opened))),
    client: (dir = record.dir) => svrngs(dir, { connect: record.connect }),
  };
}

/**
 * The wait before each new try, let through by the test: `through()` lets
 * the source try once more, as soon as it is waiting to.
 */
function waits() {
  const held = [];
  let waited = () => {};
  return {
    again: () =>
      new Promise((through) => {
        held.push(through);
        waited();
      }),
    async through() {
      if (!held.length) await new Promise((told) => (waited = told));
      held.shift()();
    },
  };
}

/** The source read by hand: `next()` is its next item. */
function reading(t, client, again) {
  const stop = new AbortController();
  const source = live({ client, signal: stop.signal, again });
  t.after(() => stop.abort());
  return { stop, next: async () => (await source.next()).value, source };
}

const standings = (item) => [item.kind, item.standing];

test('each line comes as svrngs writes it, whole however it was cut on the way', async (t) => {
  const svrngs = door(t);
  const { next } = reading(t, svrngs.client(), () => assert.fail('it never waits here'));
  const first = next();
  const feed = await svrngs.feed();
  assert.deepEqual(await first, {
    kind: 'standing',
    standing: 'live',
    waiting: false,
    words:
      'Live from svrngs on this computer: each ask shows here as it happens. Asks from before this program was listening are not shown.',
  });
  // Asked as a program of this computer's asks svrngs, and asked once.
  assert.deepEqual(
    svrngs.record.seen.asked.map((asked) => [asked.method, asked.url]),
    [['GET', '/v1/activity']],
  );
  assert.deepEqual(svrngs.record.seen.refused, []);

  const [head, tail] = [began().slice(0, 40), began().slice(40)];
  feed.write(head);
  const one = next();
  feed.write(`${tail}\n`);
  assert.deepEqual(await one, { ...JSON.parse(began()), kind: 'ask', line: 1 });

  // Two lines in one piece, then a missed count, a blank line and a line that cannot be read.
  feed.write(`${ended()}\n${began({ id: 1 })}\n`);
  assert.deepEqual([(await next()).state, (await next()).id], ['ended', 1]);
  feed.write('{"missed":3}\n\n{"id":2,\n');
  assert.deepEqual(await next(), { kind: 'missed', count: 3, line: 4 });
  assert.deepEqual(await next(), { kind: 'unreadable', why: 'it is not JSON', line: 6 });
});

test('a svrngs with no feed is said, asked again after the wait, and read once it has one', async (t) => {
  const svrngs = door(t);
  const wait = waits();
  const { next } = reading(t, svrngs.client(), wait.again);
  svrngs.answers(404);
  const older = await next();
  assert.deepEqual(standings(older), ['standing', 'no-feed']);
  assert.equal(
    older.words,
    'The svrngs running on this computer is older than this page and has no feed for it to read. Update svrngs and restart it, and this page fills by itself. Trying again every 2 seconds.',
  );
  // It asks again only once the wait is over, and says the same while nothing changed.
  const again = next();
  assert.equal(svrngs.record.seen.asked.length, 1);
  await wait.through();
  assert.deepEqual(standings(await again), ['standing', 'no-feed']);
  assert.equal(svrngs.record.seen.asked.length, 2);

  // svrngs is updated: the first feed it gives follows no other, so no gap is said.
  svrngs.answers(200);
  const live = next();
  await wait.through();
  assert.deepEqual(standings(await live), ['standing', 'live']);
  const feed = await svrngs.feed();
  feed.write(`${began()}\n`);
  assert.equal((await next()).kind, 'ask');
});

test('svrngs not running is said, and its feed is read once it starts', async (t) => {
  const svrngs = door(t);
  const wait = waits();
  // A data dir svrngs has not written its address in yet.
  const dir = await mkdtemp(join(tmpdir(), 'activity-away-'));
  t.after(() => rm(dir, { recursive: true }));
  const { next } = reading(t, svrngs.client(dir), wait.again);
  const away = await next();
  assert.deepEqual(standings(away), ['standing', 'away']);
  assert.equal(
    away.words,
    'svrngs is not running on this computer. Start svrngs, and this page fills by itself. Trying again every 2 seconds.',
  );
  assert.equal(svrngs.record.seen.connections, 0);

  for (const file of ['api', 'token'])
    await copyFile(join(svrngs.record.dir, file), join(dir, file));
  const live = next();
  await wait.through();
  assert.deepEqual(standings(await live), ['standing', 'live']);
});

test('an address where nothing answers is svrngs not running too', async (t) => {
  const refusing = () => {
    const socket = new net.Socket();
    const refused = Object.assign(new Error('connect ECONNREFUSED'), { code: 'ECONNREFUSED' });
    process.nextTick(() => socket.destroy(refused));
    return socket;
  };
  const { next } = reading(t, svrngs(dataDir(), { connect: refusing }), waits().again);
  assert.deepEqual(standings(await next()), ['standing', 'away']);
});

test('what answers in svrngs’s place, or with another status, is said with what to do', async (t) => {
  const svrngs = door(t);
  const wait = waits();
  svrngs.answers(500);
  const refused = await reading(t, svrngs.client(), wait.again).next();
  assert.deepEqual(standings(refused), ['standing', 'refused']);
  assert.equal(
    refused.words,
    'svrngs answered 500 when asked for its feed, so there is nothing new to show. Run `svrngs restart`. If it answers the same, update svrngs. Trying again every 2 seconds.',
  );

  // What holds another token is not this person's svrngs: svrngs.mjs asks it nothing, and says why.
  const other = svrngs.client(dataDir(undefined, 'another-token'));
  const withheld = await reading(t, other, wait.again).next();
  assert.deepEqual(standings(withheld), ['standing', 'withheld']);
  assert.match(
    withheld.words,
    /^Something other than your svrngs answers at http:\/\/127\.0\.0\.1:4200, .* start svrngs again with `svrngs restart`\. Trying again every 2 seconds\.$/,
  );
  assert.deepEqual(
    svrngs.record.seen.asked.map((asked) => asked.url),
    ['/v1/activity'],
  );
});

test('a feed that stops is said, and the next one begins after a gap', async (t) => {
  for (const stop of ['svrngs ends its answer', 'svrngs is gone, its connections with it']) {
    const svrngs = door(t);
    const wait = waits();
    const { next } = reading(t, svrngs.client(), wait.again);
    const first = next();
    const feed = await svrngs.feed();
    feed.write(`${began()}\n`);
    assert.deepEqual([(await first).standing, (await next()).kind], ['live', 'ask']);

    const stopped = next();
    if (stop === 'svrngs ends its answer') feed.end();
    else svrngs.record.drop();
    assert.deepEqual(standings(await stopped), ['standing', 'stopped'], stop);
    assert.equal(
      (await stopped).words,
      "svrngs's feed stopped: svrngs stopped or is starting again. What is shown stays. If svrngs stays stopped, start it, and this page carries on by itself. Trying again every 2 seconds.",
    );

    const back = next();
    await wait.through();
    const again = await svrngs.feed();
    assert.deepEqual(standings(await back), ['standing', 'live'], stop);
    assert.deepEqual(await next(), { kind: 'gap' }, stop);
    again.write(`${ended({ id: 9 })}\n`);
    assert.equal((await next()).id, 9);
  }
});

test('told to stop, it reads no more and asks no more', async (t) => {
  const svrngs = door(t);
  const { next, stop, source } = reading(t, svrngs.client(), waits().again);
  const first = next();
  await svrngs.feed();
  assert.equal((await first).standing, 'live');
  const last = source.next();
  stop.abort();
  assert.deepEqual(await last, { value: undefined, done: true });
  assert.equal(svrngs.record.seen.asked.length, 1);
});

/** A page's stream, read message by message: `until(found)` is the first message `found` is true of. */
async function watching(t, url) {
  const stream = await fetch(new URL('events', url));
  const reader = stream.body.pipeThrough(new TextDecoderStream()).getReader();
  t.after(() => reader.cancel());
  let text = '';
  return async function until(found) {
    for (;;) {
      while (text.includes('\n\n')) {
        const [message] = text.split('\n\n', 1);
        text = text.slice(message.length + 2);
        const said = JSON.parse(message.split('\n')[1].slice('data: '.length));
        if (found(said)) return said;
      }
      text += (await reader.read()).value;
    }
  };
}

/** The whole page, as one that opens now is sent it. */
async function page(t, url) {
  return (await watching(t, url))(() => true);
}

/** The program on the stand-in's feed, its page's stream open, and what it printed. */
async function program(t, svrngs, { client = svrngs.client(), ...options } = {}) {
  const wait = waits();
  const stop = new AbortController();
  const printed = {
    out: t.mock.method(console, 'log', () => {}),
    err: t.mock.method(console, 'error', () => {}),
  };
  const running = await activity({
    source: live({ client, signal: stop.signal, again: wait.again }),
    said: { during: 'Asking.' },
    port: 0,
    ...options,
  });
  t.after(async () => {
    stop.abort();
    await running.close();
  });
  const words = (method) => method.mock.calls.map((call) => call.arguments[0]);
  return {
    ...running,
    wait,
    until: await watching(t, running.url),
    printed: () => ({ out: words(printed.out), err: words(printed.err) }),
  };
}

const row = (shown) => `${shown.lead} ${shown.end}`;

test('the page fills as svrngs says each ask, and says a missed count where it fell', async (t) => {
  const svrngs = door(t);
  const running = await program(t, svrngs);
  const feed = await svrngs.feed();
  assert.match(
    (await running.until((said) => said.about !== 'Asking.')).about,
    /^Live from svrngs/,
  );

  feed.write(`${began()}\n`);
  const begun = await running.until((said) => said.rows.length > 0);
  assert.deepEqual(begun.rows.map(row), [
    "You asked sam's telly-k7f3, lent to House. Running, path not known.",
  ]);
  assert.equal(begun.counts['you-asked'], '1 ask, 1 running.');

  feed.write(`${ended()}\n`);
  const done = await running.until((said) => said.rows.length > 0);
  assert.deepEqual(done.rows.map(row), [
    "You asked sam's telly-k7f3, lent to House. Answered: 2 bytes in, 31 ms, path not known.",
  ]);

  feed.write('{"missed":14}\n');
  const missed = await running.until((said) => said.rows.length > 0);
  assert.deepEqual(
    missed.rows.map((shown) => [shown.list, shown.stands]),
    [
      ['asked-of-you', 'missed'],
      ['you-asked', 'missed'],
    ],
  );
  assert.match(missed.rows[0].lead, /missed 14 updates from svrngs\.$/);

  // A refusal before the door carries an ask is one line, with no start and no person.
  const lone = { id: 5, direction: 'asked-of-you', person: null, group: undefined, lend: 'radio' };
  feed.write(`${ended({ ...lone, outcome: 'refused', refusal: 'closed', in: 0, ms: 0 })}\n`);
  const refused = await running.until((said) => said.rows.length > 0);
  assert.deepEqual(refused.rows.map(row), [
    'Someone this computer does not know asked your radio. Refused: it is not open to them.',
  ]);
});

test('each way of having no feed is said on the page and once in the terminal, never a blank page', async (t) => {
  const svrngs = door(t);
  const dir = await mkdtemp(join(tmpdir(), 'activity-away-'));
  t.after(() => rm(dir, { recursive: true }));
  const running = await program(t, svrngs, { client: svrngs.client(dir) });
  const away = await running.until((said) => said.about !== 'Asking.');
  assert.match(away.about, /^svrngs is not running on this computer\. Start svrngs, /);
  // Marked on the page as a line it is waiting on, which a feed being read is not.
  assert.equal(away.waiting, true);
  // Before any feed, each list still says that nothing has been asked.
  assert.equal(away.counts['you-asked'], 'This computer has asked no one yet.');

  // Tried again and still away: nothing is said again.
  await running.wait.through();
  svrngs.answers(404);
  for (const file of ['api', 'token'])
    await copyFile(join(svrngs.record.dir, file), join(dir, file));
  await running.wait.through();
  const older = await running.until((said) => said.about !== away.about);
  assert.match(older.about, /^The svrngs running on this computer is older than this page/);

  svrngs.answers(200);
  await running.wait.through();
  const live = await running.until((said) => said.about !== older.about);
  assert.match(live.about, /^Live from svrngs on this computer/);
  assert.deepEqual([older.waiting, live.waiting], [true, false]);
  assert.deepEqual(running.printed(), { out: [live.about], err: [away.about, older.about] });
  // A page that opens now is told how the feed stands too.
  assert.equal((await page(t, running.url)).about, live.about);
});

test('when the feed stops and comes back, what ran is said as not known how it ended', async (t) => {
  const svrngs = door(t);
  const running = await program(t, svrngs);
  const feed = await svrngs.feed();
  const mine = { id: 1, direction: 'asked-of-you', lend: 'telly', path: 'direct' };
  feed.write(`${began()}\n${began(mine)}\n${began({ id: 2 })}\n${ended({ id: 2 })}\n`);
  await running.until((said) => said.counts['you-asked'] === '2 asks, 1 running.');

  // svrngs stops: what is shown stays, and the page says what it is waiting on.
  svrngs.record.drop();
  const stopped = await running.until((said) => said.about.startsWith("svrngs's feed stopped"));
  assert.match(stopped.about, /What is shown stays\..* Trying again every 2 seconds\.$/);
  assert.deepEqual(stopped.rows, []);
  assert.deepEqual(stopped.gone, []);
  assert.equal(stopped.counts['you-asked'], '2 asks, 1 running.');

  // It comes back: the two asks that were running are lost, and each list says where the feed broke.
  await running.wait.through();
  const again = await svrngs.feed();
  const back = await running.until((said) => said.rows.length > 0);
  assert.match(back.about, /^Live from svrngs/);
  assert.deepEqual(
    back.rows.map((shown) => [shown.list, shown.stands, row(shown)]),
    [
      [
        'asked-of-you',
        'lost',
        'sam asked your telly, lent to House. Not known how it ended: the feed stopped while it was running.',
      ],
      [
        'asked-of-you',
        'gap',
        "svrngs's feed stopped here and came back. What its door did in between is not shown.",
      ],
      [
        'you-asked',
        'lost',
        "You asked sam's telly-k7f3, lent to House. Not known how it ended: the feed stopped while it was running.",
      ],
      [
        'you-asked',
        'gap',
        "svrngs's feed stopped here and came back. What its door did in between is not shown.",
      ],
    ],
  );
  assert.deepEqual(back.counts, {
    'asked-of-you': '1 ask, none running.',
    'you-asked': '2 asks, none running.',
  });
  assert.deepEqual(back.people, [{ name: 'sam', tally: '3 asks', running: false }]);

  // svrngs started again numbers its asks from the start: the same id is a new ask.
  again.write(`${began({ at: '2026-12-03T19:10:00.000Z' })}\n`);
  const fresh = await running.until((said) => said.rows.length > 0);
  assert.deepEqual(
    fresh.rows.map((shown) => shown.stands),
    ['running'],
  );
  assert.equal(fresh.counts['you-asked'], '3 asks, 1 running.');
  const whole = await page(t, running.url);
  assert.deepEqual(
    whole.rows.filter((shown) => shown.list === 'you-asked').map((shown) => shown.stands),
    ['lost', 'answered', 'gap', 'running'],
  );
});

test('the file named holds what svrngs said, and nothing this program made of it', async (t) => {
  const svrngs = door(t);
  const dir = await mkdtemp(join(tmpdir(), 'activity-write-'));
  t.after(() => rm(dir, { recursive: true }));
  const written = join(dir, 'events.jsonl');
  await writeFile(written, '');
  const running = await program(t, svrngs, { write: written });
  const feed = await svrngs.feed();
  feed.write(`${began()}\n{"missed":2}\n{"id":3,\n`);
  await running.until((said) => said.notes.length > 0);
  svrngs.record.drop();
  await running.until((said) => said.about.startsWith("svrngs's feed stopped"));
  await running.wait.through();
  const again = await svrngs.feed();
  again.write(`${ended({ id: 4 })}\n`);
  await running.until((said) => said.rows.some((shown) => shown.stands === 'answered'));
  // No line for the feed stopping, the gap, or the ask it lost: the feed has no such line.
  assert.equal(await readFile(written, 'utf8'), `${began()}\n{"missed":2}\n${ended({ id: 4 })}\n`);
  assert.deepEqual(running.printed().err.slice(0, 1), [
    'activity: line 3 could not be read: it is not JSON',
  ]);
});

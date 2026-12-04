// SPDX-License-Identifier: AGPL-3.0-or-later
// The program on a recorded feed: what its page is sent, what it writes, and
// whom it answers. Its own listener on 127.0.0.1, at a port the system picks;
// every replay here is instant, so nothing waits on a clock.
import assert from 'node:assert/strict';
import { execFile, spawn } from 'node:child_process';
import { chmod, mkdtemp, readdir, readFile, rm, stat, writeFile } from 'node:fs/promises';
import http from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';
import { activity, recorded } from './activity.mjs';
import { parse } from './feed.mjs';
import { beside, none, read, written } from './names.mjs';

const example = (name) => fileURLToPath(new URL(`examples/${name}`, import.meta.url));
const said = { waiting: 'Waiting.', during: 'Replaying.', after: 'Replayed.' };

/** The names kept beside a feed, as the program reads them: none where no file of them is. */
async function named(path) {
  const text = await readFile(beside(path), 'utf8').catch((error) => {
    if (error.code === 'ENOENT') return null;
    throw error;
  });
  return text === null ? none() : read(text);
}

async function replayed(t, path, options = {}) {
  const running = await activity({
    source: await recorded(path, { instant: true }),
    said,
    port: 0,
    names: await named(path),
    ...options,
  });
  t.after(running.close);
  return running;
}

/** One request with exactly these headers, as fetch would not send a Host of our choosing. */
function get(url, headers = {}, method = 'GET') {
  return new Promise((done, failed) => {
    const { hostname, port, pathname, search } = new URL(url);
    const path = pathname + search;
    const req = http.request({ hostname, port, path, method, headers }, (res) => {
      let body = '';
      res.setEncoding('utf8');
      res.on('data', (text) => (body += text));
      res.on('end', () => done({ status: res.statusCode, headers: res.headers, body }));
    });
    req.on('error', failed).end();
  });
}

/** A page's stream at `url`, asked as page.js asks it: with the key after the address's `#`. */
const events = (url) => new URL(`events?${new URL(url).hash.slice(1)}`, url);

/** The first thing a page's stream is sent: the whole page. */
async function first(url) {
  const stream = await fetch(events(url));
  assert.equal(stream.headers.get('content-type'), 'text/event-stream');
  const reader = stream.body.pipeThrough(new TextDecoderStream()).getReader();
  let text = '';
  while (!text.includes('\n\n')) text += (await reader.read()).value;
  await reader.cancel();
  const [event, data] = text.split('\n\n')[0].split('\n');
  assert.equal(event, 'event: all');
  return JSON.parse(data.slice('data: '.length));
}

async function folder(t) {
  const made = await mkdtemp(join(tmpdir(), 'activity-'));
  t.after(() => rm(made, { recursive: true }));
  return made;
}

test('the recorder’s feed: 75 asks of three computers, one refused, none left running', async (t) => {
  const running = await replayed(t, example('megatron-recorder.jsonl'));
  await running.done;
  const page = await first(running.url);
  assert.equal(page.about, 'Replayed.');
  assert.equal(page.counts['you-asked'], '75 asks, none running.');
  assert.equal(page.counts['asked-of-you'], 'No one has asked this computer yet.');
  assert.deepEqual(page.notes, []);
  assert.deepEqual(page.people, [
    { name: 'workshop-camera', tally: '68 asks', running: false },
    { name: 'render-west', tally: '2 asks', running: false },
    { name: 'render-east', tally: '5 asks', running: false },
  ]);
  const refused = page.rows.filter((row) => row.stands === 'refused');
  assert.deepEqual(
    refused.map((row) => `${row.lead} ${row.end}`),
    [
      "You asked render-west's render-west, lent to Workshop. Refused: render-west's computer, or the program it lends, did not answer.",
    ],
  );
  // The camera's 62 answers that a clip is not there yet fold into the runs they
  // came in: 75 asks are 18 rows, and each ask is still under its run.
  assert.equal(page.rows.length, 18);
  const polls = page.rows.filter((row) => row.end.startsWith('Answered with status 404'));
  assert.deepEqual(
    polls.map((row) => row.times),
    [26, 1, 7, 15, 7, 6],
  );
  assert.equal(
    `${polls[0].lead} ${polls[0].end}`,
    "You asked workshop-camera's workshop-camera, lent to Workshop, 26 times in 3.2 s. Answered with status 404 each time: a total of 364 bytes in, path not known.",
  );
  assert.equal(polls[0].asks.length, 26);
  assert.equal(
    `${polls[0].asks[0].lead} ${polls[0].asks[0].end}`,
    "You asked workshop-camera's workshop-camera, lent to Workshop. Answered with status 404: 14 bytes in, 13 ms, path not known.",
  );
  assert.equal(
    page.rows.reduce((asks, row) => asks + row.times, 0),
    75,
  );
  const last = page.rows.at(-1);
  assert.equal(
    `${last.lead} ${last.end}`,
    "You asked render-east's render-east, lent to Workshop. Answered: 39 KB in, 31 KB out, 123 ms, path not known.",
  );
});

test('the east worker’s feed: the recorder asked it five times, each answered', async (t) => {
  const running = await replayed(t, example('megatron-east.jsonl'));
  await running.done;
  const page = await first(running.url);
  assert.equal(page.counts['asked-of-you'], '5 asks, none running.');
  assert.deepEqual(page.people, [{ name: 'Recorder', tally: '5 asks', running: false }]);
  assert.deepEqual(
    page.rows.map((row) => `${row.lead} ${row.end}`),
    [
      'Recorder asked your render-east, lent to Workshop, 5 times in 6.2 s. Answered each time: a total of 153 KB in, 195 KB out, direct.',
    ],
  );
  assert.equal(
    `${page.rows[0].asks[0].lead} ${page.rows[0].asks[0].end}`,
    'Recorder asked your render-east, lent to Workshop. Answered: 30 KB in, 39 KB out, 99 ms, direct.',
  );
});

test('an example with no names known folds the same, and shows no id, label or key', async (t) => {
  const path = example('megatron-recorder.jsonl');
  const [bare, known] = [await replayed(t, path, { names: none() }), await replayed(t, path)];
  await Promise.all([bare.done, known.done]);
  const [page, same] = [await first(bare.url), await first(known.url)];
  // The rows fold by what the feed says, never by what the page calls it.
  assert.deepEqual(
    page.rows.map((row) => [row.n, row.times, row.stands]),
    same.rows.map((row) => [row.n, row.times, row.stands]),
  );
  assert.equal(
    `${page.rows[0].lead} ${page.rows[0].end}`,
    "You asked one of workshop-camera's lends 26 times in 3.2 s. Answered with status 404 each time: a total of 364 bytes in, path not known.",
  );
  // Nothing as long as an id, a label or a key is anywhere on either page.
  for (const sent of [page, same]) assert.doesNotMatch(JSON.stringify(sent), /[0-9a-z]{40}/);
});

test('each example’s names file is the names of every group and label in it, as this program writes them', async () => {
  for (const name of ['megatron-recorder.jsonl', 'megatron-east.jsonl']) {
    const text = await readFile(beside(example(name)), 'utf8');
    const names = read(text);
    assert.equal(written(names), text, name);
    const lines = (await readFile(example(name), 'utf8')).trimEnd().split('\n').map(parse);
    assert.deepEqual([...names.groups.keys()], [...new Set(lines.map((ask) => ask.group))], name);
    const asked = lines.filter((ask) => ask.direction === 'you-asked').map((ask) => ask.lend);
    assert.deepEqual([...names.lends.keys()], [...new Set(asked)], name);
  }
});

test('the examples hold no line this program cannot read', async () => {
  for (const name of ['megatron-recorder.jsonl', 'megatron-east.jsonl']) {
    const lines = (await readFile(example(name), 'utf8')).trimEnd().split('\n');
    for (const text of lines) assert.equal(parse(text).kind, 'ask', text);
  }
});

test('each ask and missed count is appended to the file named, and an unreadable line is not', async (t) => {
  const dir = await folder(t);
  const [feed, written] = [join(dir, 'feed.jsonl'), join(dir, 'written.jsonl')];
  const lines = (await readFile(example('megatron-east.jsonl'), 'utf8')).trimEnd().split('\n');
  await writeFile(feed, `${lines[0]}\n\n{"id":1,\n{"missed":3}\n${lines[1]}\n`);
  await writeFile(written, 'what was here before\n');
  const errors = t.mock.method(console, 'error', () => {});

  const running = await replayed(t, feed, { write: written });
  await running.done;
  assert.equal(
    await readFile(written, 'utf8'),
    `what was here before\n${lines[0]}\n{"missed":3}\n${lines[1]}\n`,
  );
  assert.deepEqual(
    errors.mock.calls.map((call) => call.arguments[0]),
    ['activity: line 3 could not be read: it is not JSON'],
  );
  const page = await first(running.url);
  assert.equal(page.notes.length, 1);
  assert.match(page.notes[0], /^1 line of the feed could not be read/);
  assert.equal(page.rows.filter((row) => row.stands === 'missed').length, 2);
});

test('a page open while the feed comes is sent each change, then that it ended', async (t) => {
  const dir = await folder(t);
  const feed = join(dir, 'feed.jsonl');
  await writeFile(feed, await readFile(example('megatron-east.jsonl')));
  const running = await activity({
    source: await recorded(feed, { instant: true }),
    said,
    port: 0,
    hold: true,
  });
  t.after(running.close);
  const stream = await fetch(events(running.url));
  assert.equal(stream.status, 200);
  const reader = stream.body.pipeThrough(new TextDecoderStream()).getReader();
  await running.done;
  let text = '';
  while (!text.includes('"about":"Replayed."')) text += (await reader.read()).value;
  await reader.cancel();
  const sent = text
    .trimEnd()
    .split('\n\n')
    .map((message) => message.split('\n'))
    .map(([event, data]) => [event.slice('event: '.length), JSON.parse(data.slice(6))]);
  // The whole page while it waited, that it started, a change a line, and its end.
  assert.deepEqual(
    sent.map(([event]) => event),
    ['all', ...Array(12).fill('change')],
  );
  assert.equal(sent[0][1].about, 'Waiting.');
  assert.deepEqual(sent[0][1].rows, []);
  assert.equal(sent[1][1].about, 'Replaying.');
  assert.deepEqual(
    sent.slice(2, 4).map(([, message]) => message.rows.map((row) => [row.n, row.stands])),
    [[[1, 'running']], [[1, 'answered']]],
  );
  assert.deepEqual(sent[2][1].people, [
    { name: 'Recorder', tally: '1 ask, 1 running', running: true },
  ]);
  // The second ask ends as the first did: the first row becomes a run of the
  // two, both placed under it, and the row the second began as goes.
  const [, folded] = sent[5];
  assert.deepEqual(
    folded.rows.map((row) => [row.n, row.times, row.asks.map((ask) => ask.n)]),
    [[1, 2, [1, 2]]],
  );
  assert.deepEqual(folded.gone, [{ list: 'asked-of-you', n: 2 }]);
  assert.deepEqual(sent.at(-1)[1].rows, []);
});

test('the page is served with a policy that runs only its own script and its own style', async (t) => {
  const running = await replayed(t, example('megatron-east.jsonl'));
  const page = await get(running.url, { host: new URL(running.url).host });
  assert.equal(page.status, 200);
  assert.match(page.body, /<h2 id="name-asked-of-you">Asked of you<\/h2>/);
  assert.match(
    page.headers['content-security-policy'],
    /^default-src 'none'; script-src 'self'; style-src 'sha256-[A-Za-z0-9+/]{43}='; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'$/,
  );
  assert.equal(page.headers['cache-control'], 'no-store');
  const script = await get(new URL('page.js', running.url), { host: new URL(running.url).host });
  assert.equal(script.headers['content-type'], 'text/javascript; charset=utf-8');
  for (const answer of [page, script, await get(new URL('events/', running.url))])
    assert.equal(answer.headers['access-control-allow-origin'], undefined);
});

test('only this address, asked by this page or by hand, is answered', async (t) => {
  const errors = t.mock.method(console, 'error', () => {});
  const running = await replayed(t, example('megatron-east.jsonl'));
  await running.done;
  const { host, port } = new URL(running.url);
  const status = async (path, headers, method) =>
    (await get(new URL(path, running.url), { host, ...headers }, method)).status;

  assert.equal(await status('', {}), 200);
  assert.equal(await status('', { 'sec-fetch-site': 'none' }), 200);
  assert.equal(await status('page.js', { 'sec-fetch-site': 'same-origin' }), 200);
  assert.equal(await status('', { origin: `http://${host}` }), 200);
  // A name that resolves to this computer is not this address.
  for (const other of [`localhost:${port}`, `evil.example:${port}`, '127.0.0.1', `[::1]:${port}`])
    for (const path of ['', 'page.js', 'events'])
      assert.equal(await status(path, { host: other }), 403);
  // Another site's page, by either header a browser sends.
  for (const path of ['', 'page.js', 'events']) {
    assert.equal(await status(path, { 'sec-fetch-site': 'cross-site' }), 403);
    assert.equal(await status(path, { 'sec-fetch-site': 'same-site' }), 403);
    assert.equal(await status(path, { origin: 'http://evil.example' }), 403);
  }
  const wrong = await get(running.url, { host: `evil.example:${port}` });
  assert.equal(
    wrong.body,
    `Activity answers only at http://${host}/ on this computer. Open that address.`,
  );
  assert.doesNotMatch(wrong.body, /Recorder/);
  assert.equal(await status('', {}, 'POST'), 405);
  assert.equal(await status('feed.mjs', {}), 404);
  // Each refusal is said on the terminal, the two that were not refusals are not.
  assert.equal(errors.mock.calls.length, 12 + 9 + 1 + 1);
});

test('the program listens on this computer alone', async (t) => {
  const running = await replayed(t, example('megatron-east.jsonl'));
  assert.match(running.url, /^http:\/\/127\.0\.0\.1:\d+\/#key=[\w-]{43}$/);
});

test('the stream is sent only with the key in the address it printed, which each run draws anew', async (t) => {
  const errors = t.mock.method(console, 'error', () => {});
  const [running, earlier] = await Promise.all([
    replayed(t, example('megatron-east.jsonl')),
    replayed(t, example('megatron-east.jsonl')),
  ]);
  await running.done;
  const { hash } = new URL(running.url);
  // Another account's program on this computer reaches 127.0.0.1 and sets any header it likes.
  for (const query of [
    '',
    '?key=',
    `?key=${hash.slice('#key='.length, -1)}`,
    `?${new URL(earlier.url).hash.slice(1)}`,
  ]) {
    const answer = await fetch(new URL(`events${query}`, running.url));
    assert.equal(answer.status, 403, query);
    assert.equal(
      await answer.text(),
      'This address has no key, or one from an earlier run, so nothing was sent. Open the address Activity printed, all of it.',
    );
  }
  assert.equal(errors.mock.calls.length, 4);
  // The page itself holds nothing of the feed, and is what reads the key.
  assert.equal((await fetch(running.url)).status, 200);
  assert.deepEqual((await first(running.url)).people, [
    { name: 'Recorder', tally: '5 asks', running: false },
  ]);
});

test('what it writes, and the names beside it, are yours alone, a file kept from before too', async (t) => {
  const dir = await folder(t);
  const written = join(dir, 'written.jsonl');
  // Left wider than yours alone: one written before, and a names file a stopped run left half made.
  await writeFile(written, 'what was here before\n');
  await writeFile(`${beside(written)}.new`, 'half');
  for (const path of [written, `${beside(written)}.new`]) await chmod(path, 0o644);
  const running = await replayed(t, example('megatron-east.jsonl'), { write: written });
  await running.done;
  const mode = async (path) => (await stat(path)).mode & 0o777;
  assert.equal(await mode(written), 0o600);
  assert.equal(await mode(beside(written)), 0o600);
  assert.deepEqual(await named(written), await named(example('megatron-east.jsonl')));
  assert.deepEqual((await readdir(dir)).sort(), ['written.jsonl', 'written.jsonl.names.json']);
  // A new one is made yours alone.
  const fresh = join(dir, 'fresh.jsonl');
  await (
    await replayed(t, example('megatron-east.jsonl'), { write: fresh })
  ).done;
  assert.equal(await mode(fresh), 0o600);
  assert.equal(await mode(beside(fresh)), 0o600);
});

test('what it is run with is read whole, or it says how it is run', async (t) => {
  const program = fileURLToPath(new URL('activity.mjs', import.meta.url));
  // Never this computer's own svrngs: a data dir with nothing in it.
  const env = { ...process.env, SVRNGS_DIR: await folder(t) };
  const run = (...args) =>
    promisify(execFile)(process.execPath, [program, ...args], { env }).then(
      () => assert.fail('it ran'),
      (error) => [error.code, error.stderr],
    );
  const usage =
    'node apps/activity/activity.mjs [--port PORT] [--write EVENTS.jsonl]\n' +
    'node apps/activity/activity.mjs --replay FEED.jsonl [--instant] [--port PORT] [--write EVENTS.jsonl]\n' +
    '--write also keeps the names of groups and lends, in EVENTS.jsonl.names.json. --replay reads FEED.jsonl.names.json when it is there.\n';
  for (const args of [
    ['--replay'],
    ['--port', '70000', '--replay', 'x'],
    ['--replay', 'a', '--replay', 'b'],
    ['--instant'],
    ['x'],
  ])
    assert.deepEqual(await run(...args), [1, usage], args.join(' '));
  const [code, missing] = await run('--replay', 'no-such-feed.jsonl');
  assert.equal(code, 1);
  assert.match(missing, /no such file or directory, open 'no-such-feed.jsonl'/);
});

/** What a program has printed once it prints `words`, however long this computer takes to run it. */
async function printed(stream, words) {
  let text = '';
  for await (const chunk of stream.setEncoding('utf8')) {
    text += chunk;
    if (text.includes(words)) return text;
  }
  return assert.fail(`it ended having printed ${JSON.stringify(text)}`);
}

test('run with no recording, it reads svrngs’s own feed, and says so when svrngs is not running', async (t) => {
  const program = fileURLToPath(new URL('activity.mjs', import.meta.url));
  const env = { ...process.env, SVRNGS_DIR: await folder(t) };
  const running = spawn(process.execPath, [program], { env, stdio: ['ignore', 'pipe', 'pipe'] });
  t.after(() => running.kill());
  const [out, err] = await Promise.all([
    printed(running.stdout, 'Activity is at http://127.0.0.1:'),
    printed(running.stderr, 'Trying again every 2 seconds.\n'),
  ]);
  assert.equal(
    err,
    'svrngs is not running on this computer. Start svrngs, and this page fills by itself. Trying again every 2 seconds.\n',
  );
  // Its page says the same, where a blank page would say nothing.
  const page = await first(out.match(/http:\S+/)[0]);
  assert.equal(page.about, err.trimEnd());
});

test('a replay reads the names kept beside its feed, keeps them beside what it writes, and is fine with none', async (t) => {
  const program = fileURLToPath(new URL('activity.mjs', import.meta.url));
  const dir = await folder(t);
  const [feed, out] = [join(dir, 'feed.jsonl'), join(dir, 'out.jsonl')];
  const lines = await readFile(example('megatron-recorder.jsonl'), 'utf8');
  const names = await readFile(beside(example('megatron-recorder.jsonl')), 'utf8');
  await writeFile(feed, lines);
  /** The page and the terminal's troubles once the program has replayed `feed` whole. */
  const replay = async (...more) => {
    const args = [program, '--replay', feed, '--instant', ...more];
    const running = spawn(process.execPath, args, { stdio: ['ignore', 'pipe', 'pipe'] });
    t.after(() => running.kill());
    let troubles = '';
    running.stderr.setEncoding('utf8').on('data', (text) => (troubles += text));
    const said = await printed(running.stdout, 'feed.jsonl has ended.');
    const page = await first(said.match(/http:\S+/)[0]);
    running.kill();
    return { lead: page.rows[0].lead, troubles };
  };

  // No names file: the feed replays, and says no name it was not told.
  assert.deepEqual(await replay('--write', out), {
    lead: "You asked one of workshop-camera's lends 26 times in 3.2 s.",
    troubles: '',
  });
  assert.equal(await readFile(out, 'utf8'), lines);
  await assert.rejects(readFile(beside(out)), { code: 'ENOENT' });

  // With one: its names are said, and kept beside what is written of the replay.
  await writeFile(beside(feed), names);
  assert.deepEqual(await replay('--write', out), {
    lead: "You asked workshop-camera's workshop-camera, lent to Workshop, 26 times in 3.2 s.",
    troubles: '',
  });
  assert.equal(await readFile(beside(out), 'utf8'), names);
  // What was written replays as the feed did, by the names kept beside it.
  await rm(beside(feed));
  await writeFile(feed, lines);
  await writeFile(beside(feed), await readFile(beside(out), 'utf8'));
  assert.match(
    (await replay()).lead,
    /^You asked workshop-camera's workshop-camera, lent to Workshop, /,
  );

  // One that is not names is said, and the replay goes on without it.
  await writeFile(beside(feed), '{"groups":{},"lends":["render-east"]}');
  assert.deepEqual(await replay(), {
    lead: "You asked one of workshop-camera's lends 26 times in 3.2 s.",
    troubles: `activity: ${beside(feed)} could not be read: it has no "lends", each name by its label. Its names are left out.\n`,
  });
});

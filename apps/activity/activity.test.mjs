// SPDX-License-Identifier: AGPL-3.0-or-later
// The program on a recorded feed: what its page is sent, what it writes, and
// whom it answers. Its own listener on 127.0.0.1, at a port the system picks;
// every replay here is instant, so nothing waits on a clock.
import assert from 'node:assert/strict';
import { execFile, spawn } from 'node:child_process';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import http from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';
import { activity, recorded } from './activity.mjs';
import { parse } from './feed.mjs';

const example = (name) => fileURLToPath(new URL(`examples/${name}`, import.meta.url));
const said = { waiting: 'Waiting.', during: 'Replaying.', after: 'Replayed.' };

async function replayed(t, path, options = {}) {
  const running = await activity({
    source: await recorded(path, { instant: true }),
    said,
    port: 0,
    ...options,
  });
  t.after(running.close);
  return running;
}

/** One request with exactly these headers, as fetch would not send a Host of our choosing. */
function get(url, headers = {}, method = 'GET') {
  return new Promise((done, failed) => {
    const { hostname, port, pathname } = new URL(url);
    const req = http.request({ hostname, port, path: pathname, method, headers }, (res) => {
      let body = '';
      res.setEncoding('utf8');
      res.on('data', (text) => (body += text));
      res.on('end', () => done({ status: res.statusCode, headers: res.headers, body }));
    });
    req.on('error', failed).end();
  });
}

/** The first thing a page's stream is sent: the whole page. */
async function first(url) {
  const stream = await fetch(new URL('events', url));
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

test('the recorder’s feed: 71 asks of three computers, one refused, none left running', async (t) => {
  const running = await replayed(t, example('megatron-recorder.jsonl'));
  await running.done;
  const page = await first(running.url);
  assert.equal(page.about, 'Replayed.');
  assert.equal(page.counts['you-asked'], '71 asks, none running.');
  assert.equal(page.counts['asked-of-you'], 'No one has asked this computer yet.');
  assert.deepEqual(page.notes, []);
  assert.deepEqual(page.people, [
    { name: 'workshop-camera', tally: '64 asks', running: false },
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
  // The camera's 58 answers that a clip is not there yet fold into the runs they
  // came in: 71 asks are 19 rows, and each ask is still under its run.
  assert.equal(page.rows.length, 19);
  const polls = page.rows.filter((row) => row.end.startsWith('Answered with status 404'));
  assert.deepEqual(
    polls.map((row) => row.times),
    [24, 1, 6, 14, 1, 7, 5],
  );
  assert.equal(
    `${polls[0].lead} ${polls[0].end}`,
    "You asked workshop-camera's workshop-camera, lent to Workshop, 24 times in 2.8 s. Answered with status 404 each time: a total of 336 bytes in, path not known.",
  );
  assert.equal(polls[0].asks.length, 24);
  assert.equal(
    `${polls[0].asks[0].lead} ${polls[0].asks[0].end}`,
    "You asked workshop-camera's workshop-camera, lent to Workshop. Answered with status 404: 14 bytes in, 4 ms, path not known.",
  );
  assert.equal(
    page.rows.reduce((asks, row) => asks + row.times, 0),
    71,
  );
  const last = page.rows.at(-1);
  assert.equal(
    `${last.lead} ${last.end}`,
    "You asked render-east's render-east, lent to Workshop. Answered: 24 KB in, 26 KB out, 284 ms, path not known.",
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
      'Recorder asked your render-east, lent to Workshop, 5 times in 6.7 s. Answered each time: a total of 132 KB in, 124 KB out, direct.',
    ],
  );
  assert.equal(
    `${page.rows[0].asks[0].lead} ${page.rows[0].asks[0].end}`,
    'Recorder asked your render-east, lent to Workshop. Answered: 27 KB in, 25 KB out, 296 ms, direct.',
  );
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
  const stream = await fetch(new URL('events', running.url));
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
    `Activity answers only at ${running.url} on this computer. Open that address.`,
  );
  assert.doesNotMatch(wrong.body, /Recorder/);
  assert.equal(await status('', {}, 'POST'), 405);
  assert.equal(await status('feed.mjs', {}), 404);
  // Each refusal is said on the terminal, the two that were not refusals are not.
  assert.equal(errors.mock.calls.length, 12 + 9 + 1 + 1);
});

test('the program listens on this computer alone', async (t) => {
  const running = await replayed(t, example('megatron-east.jsonl'));
  assert.match(running.url, /^http:\/\/127\.0\.0\.1:\d+\/$/);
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
    'node apps/activity/activity.mjs --replay FEED.jsonl [--instant] [--port PORT] [--write EVENTS.jsonl]\n';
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

test('run with no recording, it reads svrngs’s own feed, and says so when svrngs is not running', async (t) => {
  const program = fileURLToPath(new URL('activity.mjs', import.meta.url));
  const env = { ...process.env, SVRNGS_DIR: await folder(t) };
  const running = spawn(process.execPath, [program], { env, stdio: ['ignore', 'pipe', 'pipe'] });
  t.after(() => running.kill());
  // Each is waited for as it is printed, however long this computer takes to start a program.
  const printed = async (stream, words) => {
    let text = '';
    for await (const chunk of stream.setEncoding('utf8')) {
      text += chunk;
      if (text.includes(words)) return text;
    }
    return assert.fail(`it ended having printed ${JSON.stringify(text)}`);
  };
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

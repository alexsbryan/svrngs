// SPDX-License-Identifier: AGPL-3.0-or-later
// Activity: a page on this computer of what its svrngs door is doing, as it
// happens. The program reads a source of the feed's items, folds them into
// the page's state, and sends each change to the pages open on it.
//
// A source is anything `for await` reads items from: the feed's own
// (feed.mjs `parse`), a `gap` where the feed stopped and came back, and a
// `standing`, the source's own words for how it stands, which the page and
// the terminal say, `waiting` when it has no feed and is about to ask again. `live` reads svrngs's own feed, through svrngs.mjs beside
// this file (a copy of apps/client/svrngs.mjs); `recorded` replays a file.
//
// The feed names a group by its id and a lend this computer asks by its
// label. What people call them is asked of svrngs apart from the feed
// (`named`), kept apart from its lines (names.mjs), and said in their place.

import { createHash, randomBytes, timingSafeEqual } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { open, readFile, rename, rm, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { basename, resolve } from 'node:path';
import { setTimeout as wait } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';
import { fold, happened, line, parse, start } from './feed.mjs';
import { beside, ids, learned, merged, none, read, unknown, written } from './names.mjs';
import { svrngs } from './svrngs.mjs';
import { all, change, LIVE, RECORDED } from './words.mjs';

const usage = `node apps/activity/activity.mjs [--port PORT] [--write EVENTS.jsonl]
node apps/activity/activity.mjs --replay FEED.jsonl [--instant] [--port PORT] [--write EVENTS.jsonl]
--write also keeps the names of groups and lends, in EVENTS.jsonl.names.json. --replay reads FEED.jsonl.names.json when it is there.`;

const HERE = '127.0.0.1';
// A page that reads nothing is cut off at this much unsent, and sent the
// whole page when it opens again: nothing is lost, the state is all here.
const UNSENT_MOST = 1 << 20;
// How long after svrngs gave no feed, or its feed stopped, it is asked again.
// Asking costs a file read and a connection on this computer, so it is asked
// often enough that a restart of svrngs is seen at once; the page says the wait.
const AGAIN_MS = 2000;
// How long an ask for names may go unanswered before it is given up and
// said. svrngs answers /v1/lends/each by asking each group's computers at
// once, each within its 3 s (crates/svrngs-node/src/node.rs `ANSWER_WITHIN`),
// so five times that never cuts a slow answer that is coming.
const NAMED_WITHIN_MS = 15_000;

/** Each line of a stream of bytes, as text, as it comes; a last one with no end too. */
async function* lines(body) {
  let rest = '';
  for await (const text of body.pipeThrough(new TextDecoderStream())) {
    const whole = (rest + text).split('\n');
    rest = whole.pop();
    yield* whole;
  }
  if (rest !== '') yield rest;
}

/**
 * svrngs's own feed of its door, for as long as it is read: each line as its
 * item, and before the lines of each feed after the first, a `gap`. Every way
 * of having no feed is a `standing` with its words (words.mjs `LIVE`), then
 * `again()` is awaited and svrngs is asked again. It ends only when `signal`
 * says to stop.
 *
 * `client` is svrngs.mjs's `svrngs()`. Only what svrngs does after it is
 * asked comes: svrngs keeps none of it.
 */
export async function* live({
  client,
  signal,
  again = () => wait(AGAIN_MS, undefined, { signal }),
}) {
  const standing = (name, detail = {}) => ({
    kind: 'standing',
    standing: name,
    // Every standing but a feed being read is followed by a wait and another try.
    waiting: name !== 'live',
    words: LIVE[name]({ every: AGAIN_MS / 1000, ...detail }),
  });
  let number = 0;
  let before = false;
  while (!signal?.aborted) {
    let now;
    let reading = false;
    try {
      const answer = await client.fetch('/v1/activity', { signal });
      if (answer.status === 200) {
        reading = true;
        yield standing('live');
        if (before) yield { kind: 'gap' };
        before = true;
        for await (const text of lines(answer.body)) {
          number += 1;
          if (text.trim() !== '') yield { ...parse(text), line: number };
        }
        now = standing('stopped');
      } else {
        await answer.body?.cancel();
        // A svrngs from before the feed has no such route.
        now =
          answer.status === 404
            ? standing('no-feed')
            : standing('refused', { status: answer.status });
      }
    } catch (error) {
      if (signal?.aborted) return;
      // Its feed broken off is its feed stopped, however the connection said so.
      if (reading) now = standing('stopped');
      else if (error.withheld === 'away') now = standing('away');
      else now = standing(error.withheld ? 'withheld' : 'failed', { why: error.message });
    }
    yield now;
    try {
      await again();
    } catch (error) {
      if (signal?.aborted) return;
      throw error;
    }
  }
}

/**
 * What svrngs calls each group this computer is in, and each lend their
 * people lend, asked now as any program of this computer's may: the groups,
 * then in one ask what each group's people lend, which svrngs answers by
 * asking each of their computers once.
 */
export async function named(client, signal) {
  const groups = await asked(client, '/v1/groups', signal);
  const each = ids(groups).map(encodeURIComponent).join(',');
  const lends = each === '' ? {} : await asked(client, `/v1/lends/each?namespaces=${each}`, signal);
  return learned(groups, lends);
}

/**
 * svrngs's answer to `route`, parsed, as the client's `ask` gives it, but
 * ended with `signal`: `ask` takes none, and a lookup given up must not
 * leave its connection waiting.
 */
async function asked(client, route, signal) {
  const res = await client.fetch(route, { signal });
  const text = await res.text();
  let said = null;
  try {
    said = text ? JSON.parse(text) : null;
  } catch {
    said = text;
  }
  if (res.ok) return said;
  const why = typeof said?.error === 'string' ? said.error : text;
  throw new Error(`svrngs refused ${route.split('?')[0]}: ${res.status} ${why}`);
}

/** The names kept beside `path`, none when no file of them is there. One that cannot be read is said. */
async function kept(path) {
  let text;
  try {
    text = await readFile(beside(path), 'utf8');
  } catch (error) {
    if (error.code === 'ENOENT') return none();
    throw error;
  }
  try {
    return read(text);
  } catch (error) {
    console.error(
      `activity: ${beside(path)} could not be read: ${error.message}. Its names are left out.`,
    );
    return none();
  }
}

/**
 * A recorded feed, each line as its item, the line's number with it. Lines
 * come as far apart as the times they carry, or at once with `instant`. A
 * blank line is no line. Answers once the file is open, so a file that is
 * not there is said before any page is.
 */
export async function recorded(path, { instant = false } = {}) {
  return replayed(await open(path), instant);
}

async function* replayed(file, instant) {
  // This computer's clock less the feed's, set by the first line with a time.
  let ahead = null;
  let number = 0;
  // Read from here, as the first line is wanted: lines a reader made earlier
  // has already read are lost to whoever asks for them later.
  for await (const text of file.readLines({ encoding: 'utf8' })) {
    number += 1;
    if (text.trim() === '') continue;
    const item = { ...parse(text), line: number };
    const at = happened(item);
    if (!instant && at !== null) {
      ahead ??= Date.now() - at;
      const early = at + ahead - Date.now();
      if (early > 0) await wait(early);
    }
    yield item;
  }
}

/** The page's files and the policy its document is served with. */
function files() {
  const read = (name) => readFileSync(new URL(name, import.meta.url));
  const html = read('page.html');
  // The page's one style sheet is in its document, allowed by its digest
  // alone, so no other inline style runs there.
  const style = /<style>([\s\S]*?)<\/style>/.exec(html.toString())?.[1];
  if (style === undefined) throw new Error('page.html has no <style> to allow');
  const digest = createHash('sha256').update(style).digest('base64');
  const policy = [
    "default-src 'none'",
    "script-src 'self'",
    `style-src 'sha256-${digest}'`,
    "connect-src 'self'",
    "base-uri 'none'",
    "form-action 'none'",
    "frame-ancestors 'none'",
  ].join('; ');
  return new Map([
    [
      '/',
      {
        type: 'text/html; charset=utf-8',
        bytes: html,
        heads: { 'content-security-policy': policy, 'cross-origin-opener-policy': 'same-origin' },
      },
    ],
    ['/page.js', { type: 'text/javascript; charset=utf-8', bytes: read('page.js'), heads: {} }],
  ]);
}

/** Whether `given` is `key`, in a time that says nothing of either. */
const same = (given, key) =>
  timingSafeEqual(...[given, key].map((text) => createHash('sha256').update(text).digest()));

/**
 * Why a request is not answered, or null. The feed is this computer's alone:
 * a name that resolves here is not this address, and another site's page is
 * not this page. No answer carries a header that lets another origin read it.
 * The stream is the person's alone: every account on this computer reaches
 * 127.0.0.1 and sets any header, so it is sent only for the key drawn as this
 * program started, which the address it printed carries after its `#`.
 */
function refused(req, authority, key) {
  const address = `http://${authority}/`;
  if (req.headers.host !== authority)
    return [403, `Activity answers only at ${address} on this computer. Open that address.`];
  const site = req.headers['sec-fetch-site'];
  const typed = site === undefined || site === 'same-origin' || site === 'none';
  const origin = req.headers.origin;
  if (!typed || (origin !== undefined && origin !== `http://${authority}`))
    return [403, `Another site asked for this page, so nothing was sent. Open ${address} itself.`];
  if (req.method !== 'GET') return [405, 'This page only shows. It takes GET and nothing else.'];
  const asked = new URL(req.url, address);
  if (asked.pathname === '/events' && !same(asked.searchParams.get('key') ?? '', key))
    return [
      403,
      'This address has no key, or one from an earlier run, so nothing was sent. Open the address Activity printed, all of it.',
    ];
  return null;
}

/**
 * The page, listening on this computer alone. `show` sends a state to every
 * open page; `watched` resolves when the first page opens its stream.
 */
export async function serve({ port = 0, said = '', names: given = none() } = {}) {
  const served = files();
  const pages = new Set();
  let state = start();
  let names = given;
  let about = said;
  // Whether the source has no feed and waits to ask again: the page marks its line.
  let waiting = false;
  let authority;
  const key = randomBytes(32).toString('base64url');
  let firstPage;
  const watched = new Promise((opened) => (firstPage = opened));
  const heads = {
    'cache-control': 'no-store',
    'x-content-type-options': 'nosniff',
    'referrer-policy': 'no-referrer',
    'cross-origin-resource-policy': 'same-origin',
  };
  const send = (res, name, message) =>
    res.write(`event: ${name}\ndata: ${JSON.stringify({ about, waiting, ...message })}\n\n`);

  const server = createServer((req, res) => {
    const plain = (status, words) =>
      res.writeHead(status, { ...heads, 'content-type': 'text/plain; charset=utf-8' }).end(words);
    const no = refused(req, authority, key);
    if (no) {
      console.error(`activity: refused ${req.method} ${req.url} (${no[0]}): ${no[1]}`);
      return plain(...no);
    }
    const route = new URL(req.url, `http://${authority}`).pathname;
    if (route === '/events') {
      res.writeHead(200, { ...heads, 'content-type': 'text/event-stream' });
      send(res, 'all', all(state, names));
      pages.add(res);
      res.on('close', () => pages.delete(res));
      return firstPage();
    }
    const file = served.get(route);
    if (!file) return plain(404, `Nothing is here. The page is at http://${authority}/.`);
    res.writeHead(200, { ...heads, ...file.heads, 'content-type': file.type }).end(file.bytes);
  });
  await new Promise((done, failed) => server.once('error', failed).listen(port, HERE, done));
  authority = `${HERE}:${server.address().port}`;

  const tell = (name, message) => {
    for (const res of pages) {
      if (res.writableLength > UNSENT_MOST) {
        console.error('activity: a page stopped reading, so its stream was closed');
        res.destroy();
      } else send(res, name, message);
    }
  };
  return {
    // The key after the `#`, which a browser never sends: page.js asks its stream with it.
    url: `http://${authority}/#key=${key}`,
    watched,
    /** The state after one more item of the feed, to every open page. */
    show(next) {
      state = next;
      tell('change', change(state, names));
    },
    /** What the page says of its source from now on, to every open page. */
    say(words, waits = false) {
      about = words;
      waiting = waits;
      tell('change', change({ ...state, last: { rows: [], gone: [] } }, names));
    },
    /** What groups and lends are called from now on: every row is said again, to every open page. */
    name(next) {
      names = next;
      tell('all', all(state, names));
    },
    async close() {
      for (const res of pages) res.destroy();
      await new Promise((done) => server.close(done));
    },
  };
}

/**
 * Runs the page on a source. `said` is what the page says of the source
 * until the source says how it stands itself: `during`, and `after` once it
 * ends (and `waiting`, with `hold`, which keeps the source unread until a
 * page is watching). Each ask and missed count is appended to `write` as its
 * line: the file holds what svrngs said, and nothing this program made of it.
 * Answers once the page is up: `done` settles when the source ends.
 *
 * `names` are what groups and lends are called, as known at the start, and
 * `learn()` asks for them anew. It is asked each time the source's feed
 * starts, and when an ask names a group or lend with no name known that no
 * answer has yet been asked about: one ask at a time, so never one for each
 * ask of the feed. The names are kept beside `write` (names.mjs `beside`).
 */
export async function activity({
  source,
  said,
  port,
  write,
  hold = false,
  names = none(),
  learn,
  // Resolves once an ask for names has waited as long as it may; ended early by `signal`.
  within = (signal) => wait(NAMED_WITHIN_MS, undefined, { signal }),
}) {
  const out = write ? await open(write, 'a', 0o600) : null;
  let page;
  try {
    // Who asked what of whom, and when, is yours alone to read: a file kept
    // from before is made so too, before a line is added to it.
    await out?.chmod(0o600).catch((error) => {
      throw new Error(
        `${write} could not be made yours alone to read (${error.message}). Name a file of your own with --write.`,
      );
    });
    page = await serve({ port, said: hold ? said.waiting : said.during, names });
  } catch (error) {
    await out?.close();
    throw error;
  }
  let known = names;
  /**
   * The names kept whole beside what is written, the file never half of them,
   * and yours alone: made anew, so a file left at its name, or put there, is
   * never written into.
   */
  const keep = async () => {
    if (!write) return;
    try {
      await rm(`${beside(write)}.new`, { force: true });
      await writeFile(`${beside(write)}.new`, written(known), { flag: 'wx', mode: 0o600 });
      await rename(`${beside(write)}.new`, beside(write));
    } catch (error) {
      console.error(`activity: the names could not be kept in ${beside(write)}: ${error.message}`);
    }
  };
  if (known.groups.size + known.lends.size > 0) await keep();
  // Whether svrngs is being asked for names now; what it was asked about and
  // had no name for; and why the last ask failed, said once.
  let asking = false;
  const sought = new Set();
  let failed = null;
  const look = async (seeking) => {
    asking = true;
    // One that goes unanswered is ended at its bound, and fails as any other
    // does: said once, and asked again when an ask names one not known.
    const ended = new AbortController();
    const late = new Promise((_, fail) => {
      const seconds = NAMED_WITHIN_MS / 1000;
      const given = () => fail(new Error(`svrngs gave no answer within ${seconds} seconds`));
      within(ended.signal).then(given, () => {});
    });
    try {
      const answer = await Promise.race([learn(ended.signal), late]);
      const { names: next, changed } = merged(known, answer);
      if (failed !== null)
        console.log('activity: svrngs says what its groups and lends are called again.');
      failed = null;
      for (const key of seeking) sought.add(key);
      if (changed) {
        known = next;
        await keep();
        page.name(known);
        const count = (n, one) => `${n} ${one}${n === 1 ? '' : 's'}`;
        console.log(
          `activity: names known for ${count(known.groups.size, 'group')} and ${count(known.lends.size, 'lend')}.`,
        );
      }
    } catch (error) {
      if (error.message !== failed)
        console.error(
          `activity: svrngs did not say what its groups and lends are called: ${error.message}\nRows leave out the names not known. svrngs is asked again when an ask names one.`,
        );
      failed = error.message;
    } finally {
      ended.abort();
      asking = false;
    }
  };
  /** svrngs asked for names, unless it is being asked already, or `seeking` is all it had no name for. */
  const seek = (seeking, anew = false) => {
    if (learn === undefined || asking) return;
    if (anew) sought.clear();
    else if (seeking.every((key) => sought.has(key))) return;
    look(seeking);
  };
  let stands = null;
  /** How the source stands, said once each time it changes, here and on the page. */
  const standing = (item) => {
    if (item.words === stands) return;
    stands = item.words;
    if (item.standing === 'live') console.log(item.words);
    else console.error(item.words);
    page.say(item.words, item.waiting);
  };
  const read = async () => {
    let state = start();
    try {
      if (hold) await page.watched;
      if (hold) page.say(said.during);
      for await (const item of source) {
        if (item.kind === 'standing') {
          standing(item);
          // A feed that starts may be of a svrngs started again, in other groups.
          if (item.standing === 'live') seek([], true);
          continue;
        }
        if (item.kind === 'unreadable')
          console.error(`activity: line ${item.line} could not be read: ${item.why}`);
        if (item.kind === 'ask' || item.kind === 'missed') await out?.appendFile(`${line(item)}\n`);
        state = fold(state, item);
        page.show(state);
        if (item.kind === 'ask') seek(unknown(known, item));
      }
      if (said.after !== undefined) page.say(said.after);
    } finally {
      await out?.close();
    }
  };
  return { url: page.url, done: read(), close: page.close };
}

function options(args) {
  const takes = new Map([
    ['--replay', 'replay'],
    ['--port', 'port'],
    ['--write', 'write'],
  ]);
  const chosen = { instant: false };
  for (let at = 0; at < args.length; at++) {
    if (args[at] === '--instant') {
      chosen.instant = true;
      continue;
    }
    const name = takes.get(args[at]);
    const value = args[++at];
    if (name === undefined || name in chosen || value === undefined) throw new Error(usage);
    chosen[name] = value;
  }
  const port = chosen.port ?? '0';
  if (!/^(0|[1-9][0-9]{0,4})$/.test(port) || Number(port) > 65535) throw new Error(usage);
  // Only a recording has a timing to skip.
  if (chosen.instant && chosen.replay === undefined) throw new Error(usage);
  return { ...chosen, port: Number(port) };
}

/** The page on svrngs's own feed, until this program is stopped. */
async function watch({ port, write }) {
  const client = svrngs();
  const running = await activity({
    source: live({ client }),
    said: { during: LIVE.asking() },
    port,
    write,
    // What an earlier run kept beside the same file still names its lines.
    names: write ? await kept(write) : none(),
    learn: (signal) => named(client, signal),
  });
  console.log(`Activity is at ${running.url}`);
  await running.done;
}

/** The page on a recorded feed, which stays up after the recording ends. */
async function replay({ replay: path, instant, port, write }) {
  const name = basename(path);
  const source = await recorded(path, { instant });
  const names = merged(write ? await kept(write) : none(), await kept(path)).names;
  const running = await activity({
    source,
    said: Object.fromEntries(Object.entries(RECORDED).map(([when, say]) => [when, say(name)])),
    port,
    write,
    hold: !instant,
    names,
  });
  console.log(`Activity is at ${running.url}`);
  if (!instant) console.log(`${name} starts when that page opens.`);
  await running.done;
  console.log(`${name} has ended. The page stays until you stop this program.`);
}

async function main(args) {
  const chosen = options(args);
  await (chosen.replay === undefined ? watch(chosen) : replay(chosen));
}

if (process.argv[1] && fileURLToPath(import.meta.url) === resolve(process.argv[1])) {
  main(process.argv.slice(2)).catch((error) => {
    console.error(error.message);
    process.exit(1);
  });
}

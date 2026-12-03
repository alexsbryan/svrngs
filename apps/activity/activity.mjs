// SPDX-License-Identifier: AGPL-3.0-or-later
// Activity: a page on this computer of what its svrngs door is doing, as it
// happens. The program reads a source of the feed's items, folds them into
// the page's state, and sends each change to the pages open on it.
//
// A source is anything `for await` reads items from (feed.mjs `parse`). The
// one source so far is `recorded`, a file replayed. The one that reads
// svrngs's own feed belongs beside it, through apps/client/svrngs.mjs.

import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { open } from 'node:fs/promises';
import { createServer } from 'node:http';
import { basename, resolve } from 'node:path';
import { setTimeout as wait } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';
import { fold, happened, line, parse, start } from './feed.mjs';
import { all, change, RECORDED } from './words.mjs';

const usage = `node apps/activity/activity.mjs --replay FEED.jsonl [--instant] [--port PORT] [--write EVENTS.jsonl]`;

const HERE = '127.0.0.1';
// A page that reads nothing is cut off at this much unsent, and sent the
// whole page when it opens again: nothing is lost, the state is all here.
const UNSENT_MOST = 1 << 20;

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

/**
 * Why a request is not answered, or null. The feed is this computer's alone:
 * a name that resolves here is not this address, and another site's page is
 * not this page. No answer carries a header that lets another origin read it.
 */
function refused(req, authority) {
  const address = `http://${authority}/`;
  if (req.headers.host !== authority)
    return [403, `Activity answers only at ${address} on this computer. Open that address.`];
  const site = req.headers['sec-fetch-site'];
  const typed = site === undefined || site === 'same-origin' || site === 'none';
  const origin = req.headers.origin;
  if (!typed || (origin !== undefined && origin !== `http://${authority}`))
    return [403, `Another site asked for this page, so nothing was sent. Open ${address} itself.`];
  if (req.method !== 'GET') return [405, 'This page only shows. It takes GET and nothing else.'];
  return null;
}

/**
 * The page, listening on this computer alone. `show` sends a state to every
 * open page; `watched` resolves when the first page opens its stream.
 */
export async function serve({ port = 0, said = '' } = {}) {
  const served = files();
  const pages = new Set();
  let state = start();
  let about = said;
  let authority;
  let firstPage;
  const watched = new Promise((opened) => (firstPage = opened));
  const heads = {
    'cache-control': 'no-store',
    'x-content-type-options': 'nosniff',
    'referrer-policy': 'no-referrer',
    'cross-origin-resource-policy': 'same-origin',
  };
  const send = (res, name, message) =>
    res.write(`event: ${name}\ndata: ${JSON.stringify({ about, ...message })}\n\n`);

  const server = createServer((req, res) => {
    const plain = (status, words) =>
      res.writeHead(status, { ...heads, 'content-type': 'text/plain; charset=utf-8' }).end(words);
    const no = refused(req, authority);
    if (no) {
      console.error(`activity: refused ${req.method} ${req.url} (${no[0]}): ${no[1]}`);
      return plain(...no);
    }
    const route = new URL(req.url, `http://${authority}`).pathname;
    if (route === '/events') {
      res.writeHead(200, { ...heads, 'content-type': 'text/event-stream' });
      send(res, 'all', all(state));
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

  return {
    url: `http://${authority}/`,
    watched,
    show(next, saying = about) {
      state = next;
      about = saying;
      for (const res of pages) {
        if (res.writableLength > UNSENT_MOST) {
          console.error('activity: a page stopped reading, so its stream was closed');
          res.destroy();
        } else send(res, 'change', change(state));
      }
    },
    async close() {
      for (const res of pages) res.destroy();
      await new Promise((done) => server.close(done));
    },
  };
}

/**
 * Runs the page on a source. `said` is what the page says of the source, as
 * `during` and `after` (and `waiting`, with `hold`, which keeps the source
 * unread until a page is watching). Each ask and missed count is appended to
 * `write` as its line. Answers once the page is up: `done` settles when the
 * source ends.
 */
export async function activity({ source, said, port, write, hold = false }) {
  const out = write ? await open(write, 'a') : null;
  let page;
  try {
    page = await serve({ port, said: hold ? said.waiting : said.during });
  } catch (error) {
    await out?.close();
    throw error;
  }
  const read = async () => {
    let state = start();
    try {
      if (hold) await page.watched;
      page.show(state, said.during);
      for await (const item of source) {
        if (item.kind === 'unreadable')
          console.error(`activity: line ${item.line} could not be read: ${item.why}`);
        else await out?.appendFile(`${line(item)}\n`);
        state = fold(state, item);
        page.show(state);
      }
      page.show({ ...state, last: { rows: [], gone: [] } }, said.after);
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
  return { ...chosen, port: Number(port) };
}

async function main(args) {
  const { replay, instant, port, write } = options(args);
  if (replay === undefined)
    throw new Error(
      `Activity needs a recorded feed for now: svrngs does not offer a live one yet.\n${usage}`,
    );
  const name = basename(replay);
  const running = await activity({
    source: await recorded(replay, { instant }),
    said: Object.fromEntries(Object.entries(RECORDED).map(([when, say]) => [when, say(name)])),
    port,
    write,
    hold: !instant,
  });
  console.log(`Activity is at ${running.url}`);
  if (!instant) console.log(`${name} starts when that page opens.`);
  await running.done;
  console.log(`${name} has ended. The page stays until you stop this program.`);
}

if (process.argv[1] && fileURLToPath(import.meta.url) === resolve(process.argv[1])) {
  main(process.argv.slice(2)).catch((error) => {
    console.error(error.message);
    process.exit(1);
  });
}

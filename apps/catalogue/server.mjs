// SPDX-License-Identifier: AGPL-3.0-or-later
// A small catalogue a house governs: one fixed film, featured for a number of days. It keeps no list of who may
// feature it and asks no one: svrngs's door checks each change against the house's decision before it arrives
// (svrn-docs rings/current/APP_CONTRACT.md). It answers only on this computer, so only the door reaches it.
import { once } from 'node:events';
import { appendFile, mkdir, readFile, writeFile, rename } from 'node:fs/promises';
import { createServer } from 'node:http';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { debuglog, parseArgs } from 'node:util';

const LOOPBACK = '127.0.0.1';
const FILM = { id: 'the-general-1926', title: 'The General (1926)' };
const DAY = 24 * 60 * 60;
// The most this app itself takes; a lender offers a house no more than this in the lend's `governed` range.
const MOST_DAYS = 30;
const BODY_MOST = 1024;
const trace = debuglog('catalogue');
const HERE = dirname(fileURLToPath(import.meta.url));
// Its own page and script, each read once, served as files.
const FILES = {
  '/': ['page.html', 'text/html; charset=utf-8'],
  '/page.js': ['page.js', 'text/javascript; charset=utf-8'],
};

const json = (res, status, body) =>
  res
    .writeHead(status, { 'content-type': 'application/json; charset=utf-8' })
    .end(JSON.stringify(body));

async function body(req) {
  const chunks = [];
  let size = 0;
  for await (const chunk of req) {
    size += chunk.length;
    if (size > BODY_MOST) return null;
    chunks.push(chunk);
  }
  return Buffer.concat(chunks).toString('utf8');
}

// Each house the asking person is in that this is shared with, as svrngs's door tells it (`x-svrngs-pages`,
// `<house>=<page>` apart by spaces): an id to send back, and a label of its page's host, or the id's start.
export function housesOf(pages) {
  return (pages ?? '')
    .split(' ')
    .filter(Boolean)
    .map((pair) => {
      const [id, page = 'none'] = pair.split('=');
      const host = /^https?:/.test(page) ? new URL(page).host : null;
      return { id, label: host ?? `group ${id.slice(0, 8)}` };
    })
    .filter((h) => /^[0-9a-z-]+$/i.test(h.id));
}

// Exactly `{"days":N}`, N a whole number from 1 to MOST_DAYS; anything else is refused, never read loosely.
function days(text) {
  let asked;
  try {
    asked = JSON.parse(text);
  } catch {
    return null;
  }
  const keys =
    asked && typeof asked === 'object' && !Array.isArray(asked) ? Object.keys(asked) : [];
  const n = keys.length === 1 && keys[0] === 'days' ? asked.days : null;
  return Number.isInteger(n) && n >= 1 && n <= MOST_DAYS ? n : null;
}

export async function start({ port = 0, keep, now = () => Math.floor(Date.now() / 1000) }) {
  await mkdir(keep, { recursive: true });
  const saved = join(keep, 'featured.json');
  // Every change that reached it and what it did, one line each: what ran is the app's to report.
  const heard = join(keep, 'heard.jsonl');
  const read = async () => JSON.parse(await readFile(saved, 'utf8').catch(() => 'null'));
  const server = createServer(async (req, res) => {
    const url = new URL(req.url, 'http://catalogue');
    if (req.method === 'GET' && url.pathname === '/featured') {
      return json(res, 200, { film: FILM, featured: await read() });
    }
    if (req.method === 'GET' && url.pathname === '/houses') {
      return json(res, 200, { houses: housesOf(req.headers['x-svrngs-pages']) });
    }
    const file = req.method === 'GET' ? FILES[url.pathname] : undefined;
    if (file) {
      const text = await readFile(join(HERE, file[0]));
      return res.writeHead(200, { 'content-type': file[1], 'cache-control': 'no-store' }).end(text);
    }
    if (!url.pathname.startsWith('/ops/')) return json(res, 404, { error: 'Nothing here.' });
    const text = await body(req);
    const exact =
      req.method === 'POST' &&
      url.pathname === '/ops/v1/feature' &&
      url.search === '' &&
      text !== null;
    const n = exact ? days(text) : null;
    const line = {
      method: req.method,
      path: req.url,
      body: text,
      house: req.headers['x-svrngs-house'] ?? null,
      // The role a change named never reaches here: svrngs's door takes it off. Kept to show it did.
      role: req.headers['x-svrngs-role'] ?? null,
    };
    if (n === null) {
      trace('refused %o', line);
      await appendFile(heard, `${JSON.stringify({ ...line, did: 'refused' })}\n`);
      return json(res, 400, {
        error: 'This catalogue takes only POST /ops/v1/feature with {"days":N}.',
      });
    }
    const featured = { days: n, until: now() + n * DAY };
    await writeFile(`${saved}.new`, JSON.stringify(featured));
    await rename(`${saved}.new`, saved);
    await appendFile(heard, `${JSON.stringify({ ...line, did: 'saved' })}\n`);
    trace('featured %o', featured);
    return json(res, 200, { film: FILM, featured });
  });
  server.listen(port, LOOPBACK);
  await once(server, 'listening');
  return server;
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { values } = parseArgs({ options: { port: { type: 'string' }, keep: { type: 'string' } } });
  if (!values.keep) throw new Error('Say where to keep the catalogue: --keep <folder>.');
  const server = await start({ port: Number(values.port ?? 0), keep: values.keep });
  console.log(`Catalogue at http://${LOOPBACK}:${server.address().port}/`);
}

// SPDX-License-Identifier: AGPL-3.0-or-later
// A stand-in svrngs for a folder app, on loopback with no group: each app's
// files, and each call it makes at its own origin answered as the app
// contract, contract/svrngs.yaml, says, every answer held to its schema
// (client/standin.mjs `says`). Its people are the document's example's, and
// its record lives in memory until it stops.
//
//   node apps/preview.mjs [<folder> ...] [<port>]
//
// With no folder, Events and Money. It keeps no database and lends nothing,
// so it refuses `svrngs/sql` and a lend's calls as svrngs refuses them.
import { createHash } from 'node:crypto';
import { once } from 'node:events';
import { existsSync, readFileSync } from 'node:fs';
import { readFile } from 'node:fs/promises';
import http from 'node:http';
import { basename, extname, join, normalize, resolve, sep } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

import { ROUTE } from '../crates/svrngs-node/src/home/contract.js';
import { DOCUMENT, breaks, refused, says } from './client/standin.mjs';

const HOST = '127.0.0.1';
const HERE = fileURLToPath(new URL('.', import.meta.url));
const ACTS = DOCUMENT.paths[ROUTE.ACTS];
/** The document's example of `GET svrngs/acts`: its group, and its people, each at `/<app>/<name>/`. */
const CAST = ACTS.get.responses['200'].content['application/json'].example;
const PEOPLE = new Map(CAST.spans.map((span) => [span.person.toLowerCase(), span]));
const ACT = ACTS.post.requestBody.content['application/json'].schema;
const ENTRY = DOCUMENT.components['x-svrngs-limits'].entry.most;
const RESERVED = DOCUMENT.tags.find((tag) => tag.name === 'folder')['x-svrngs-reserved'];
const css = new URL('../crates/svrngs-node/src/home/look.css', import.meta.url);
// Both come beside each app that src/shelf.txt or pack.txt lists (carried.rs `brings`).
const BESIDE = { 'look.css': css, 'kit.js': new URL('./kit/kit.js', import.meta.url) };
const SHELF = ['../crates/svrngs-node/src/shelf.txt', 'pack.txt']
  .flatMap((list) => readFileSync(new URL(list, import.meta.url), 'utf8').split('\n'))
  .filter((line) => line && !line.startsWith('#'))
  .map((line) => join(HERE, line.split('\t')[1]));
const TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json',
  '.txt': 'text/plain; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.webp': 'image/webp',
  '.woff2': 'font/woff2',
};
const NOT_HERE = 'nothing is here by that name';
const UNLENT =
  'Nothing is lent in a preview, as it has no group. Try reading a lend in a group of your own.';
const NO_DATABASE =
  'The preview keeps no database. Try an app with a schema.sql in a group of your own: svrngs new <name>.';
const escaped = (text) => text.replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);

/** The folder at `dir` as the preview serves it; refused where it holds no folder app. */
function app(dir) {
  dir = resolve(dir);
  const page = join(dir, 'index.html');
  if (!existsSync(page))
    throw new Error(
      `${dir} has no index.html, so it isn't a folder app: give the folder that has it.`,
    );
  const title = /<title>([^<]*)<\/title>/i.exec(readFileSync(page, 'utf8'))?.[1].trim();
  return { dir, name: title || basename(dir), shelved: SHELF.includes(dir), ops: [] };
}

/** The preview's first page: each app as each person. */
function menu(apps) {
  const names = new Intl.ListFormat('en').format([...apps.values()].map((a) => escaped(a.name)));
  const each = [...apps].map(([label, { name }]) => {
    const as = [...PEOPLE].map(([at, { person }]) => {
      const said = `${escaped(name)} as ${escaped(person)}`;
      return `<li><a href="${encodeURIComponent(label)}/${at}/">${said}</a></li>`;
    });
    return `<section><h2>${escaped(name)}</h2><ul>${as.join('')}</ul></section>`;
  });
  return `<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Try ${names}</title><link rel="stylesheet" href="look.css"><main><h1>Try ${names}</h1>
<p>Pick a person. Open another person in a second tab to see what they see. Nothing leaves this preview; restarting clears it.</p>
${each.join('')}</main></html>`;
}

/** The request's body, or undefined past `most` characters. */
async function body(req, most) {
  let [text, over] = ['', false];
  for await (const chunk of req.setEncoding('utf8')) {
    if (!over) text += chunk;
    over ||= text.length > most;
  }
  return over ? undefined : text;
}

/** `text` as JSON, or undefined where it isn't. */
function parsed(text) {
  try {
    return JSON.parse(text);
  } catch {
    return undefined;
  }
}

/**
 * Each app at `dirs` answered as svrngs answers a folder app: an http
 * handler, so a test can serve it with no listener.
 */
export function folders(dirs = ['events', 'expenses'].map((a) => join(HERE, a))) {
  const apps = new Map(dirs.map((dir) => [basename(resolve(dir)), app(dir)]));
  const seqs = new Map();

  /** `GET svrngs/acts`, or one entry written as `me`, as the document's `readActs` and `writeAct` say. */
  async function acts(req, res, [at, label, held], me) {
    if (req.method === 'GET') {
      const [other] = [...PEOPLE].find(([, span]) => span !== me);
      const link = `${at}/${encodeURIComponent(label)}/${other}/`;
      const read = { ...CAST, you: me.person, you_key: me.person_key, page: `${at}/`, link };
      return says(res, [ROUTE.ACTS, 'get'], 200, { ...read, ops: held.ops });
    }
    if (req.method !== 'POST')
      return refused(res, 'path', 'svrngs/acts is read with GET, written with POST');
    if (req.headers.origin !== at)
      return refused(res, 'closed', 'Post from the preview’s own page.');
    const text = await body(req, 2 * ENTRY);
    const act = text === undefined ? undefined : parsed(text);
    if (text === undefined || Buffer.byteLength(JSON.stringify(act?.op ?? null)) > ENTRY)
      return refused(res, 'path', 'the act is too large, or came cut short');
    const broken = act === undefined ? 'it is not JSON' : breaks(act, ACT, 'the act');
    if (broken) return refused(res, 'path', `an act is JSON, {op} or {corrects, op}: ${broken}`);
    // A correction's target is one of this app's entries that says something (carried.rs `of_kind`).
    const target = held.ops.find((entry) => entry.id === act.corrects && entry.payload);
    if (act.corrects !== undefined && !target)
      return refused(res, 'closed', 'an app corrects only its own acts');
    const seq = seqs.get(me.person_key) ?? 0;
    seqs.set(me.person_key, seq + 1);
    const [actor, ts_unix] = [me.person_key, Math.floor(Date.now() / 1000)];
    const id = createHash('sha256').update(`${actor} ${seq}`).digest('hex');
    const entry = { id, actor, person: me.person, person_key: actor, seq, ts_unix, voided: false };
    if (target) {
      target.voided = true;
      entry.corrects = target.id;
    }
    if (act.op) entry.payload = act.op;
    held.ops.push(entry);
    const written = { id, seq, actor, ts_unix, namespace: CAST.group, op: act };
    return says(res, [ROUTE.ACTS, 'post'], 200, written);
  }

  /** A file of the app's, or one the shelf brings beside it. */
  async function file(res, held, path) {
    const asked = normalize(join(held.dir, path));
    if (!asked.startsWith(held.dir + sep)) return refused(res, 'unlent', NOT_HERE);
    const from = (held.shelved && !existsSync(asked) && BESIDE[path]) || asked;
    try {
      const bytes = await readFile(from);
      res.writeHead(200, { 'content-type': TYPES[extname(path)] ?? 'application/octet-stream' });
      return res.end(bytes);
    } catch (error) {
      console.debug('preview: no file to answer', path, error.code);
      return refused(res, 'unlent', NOT_HERE);
    }
  }

  return async (req, res) => {
    const at = `http://${HOST}:${req.socket.localPort}`;
    res.setHeader('cache-control', 'no-store');
    if (req.headers.host !== new URL(at).host)
      return refused(res, 'closed', 'Open the preview at its local address.');
    const url = new URL(req.url, at);
    const [, label = '', person, ...rest] = url.pathname.split('/');
    const path = `/${rest.join('/')}`;
    try {
      const [held, me] = [apps.get(decodeURIComponent(label)), PEOPLE.get(person)];
      if (url.pathname === '/' || url.pathname === '/look.css') {
        const [type, page] =
          url.pathname === '/' ? ['.html', menu(apps)] : ['.css', await readFile(css)];
        return res.writeHead(200, { 'content-type': TYPES[type] }).end(page);
      }
      if (!held || !me)
        return refused(res, 'unlent', 'Pick an app and a person on the preview’s first page.');
      if (path === ROUTE.ACTS) return await acts(req, res, [at, label, held], me);
      if (path === ROUTE.SQL)
        return refused(res, 'unlent', NO_DATABASE, { refused: 'not-here', words: NO_DATABASE });
      if (path === ROUTE.READS && req.method === 'GET')
        return says(res, [ROUTE.READS, 'get'], 200, { lends: [], unanswered: [] });
      const named = url.searchParams.has('lender') && url.searchParams.has('lend');
      if (path === ROUTE.TO && !named) return refused(res, 'path', 'name a lender and a lend');
      if (RESERVED.some((prefix) => path.startsWith(prefix))) return refused(res, 'unlent', UNLENT);
      if (req.method !== 'GET')
        return refused(res, 'path', 'A folder app’s own files are read with GET.');
      return await file(res, held, rest.join('/') || 'index.html');
    } catch (error) {
      console.debug('preview: request not answered', error);
      if (!res.headersSent) return refused(res, 'path', 'The preview couldn’t read that request.');
    }
  };
}

/** The preview of the apps at `dirs`, Events and Money where none, on `port` of 127.0.0.1. */
export async function preview(port = 4410, dirs = undefined) {
  const server = http.createServer(folders(dirs));
  server.listen(port, HOST);
  await once(server, 'listening');
  return server;
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  const given = process.argv.slice(2);
  const port = given.find((arg) => /^\d+$/.test(arg) && !existsSync(arg));
  const dirs = given.filter((arg) => arg !== port);
  try {
    const server = await preview(port && Number(port), dirs.length ? dirs : undefined);
    console.log(`Preview: http://${HOST}:${server.address().port}/`);
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}

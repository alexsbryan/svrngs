// SPDX-License-Identifier: AGPL-3.0-or-later
import { createHash, randomUUID } from 'node:crypto';
import { once } from 'node:events';
import { constants } from 'node:fs';
import { lstat, open, readdir, readFile, realpath, rename, rm, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { basename, dirname, join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { debuglog, parseArgs } from 'node:util';

const LOOPBACK = '127.0.0.1';
const NOTE_LIMIT = 1024 * 1024;
// JSON doubles at most a newline, quote or backslash; the rest is the path and field names.
const BODY_LIMIT = 2 * NOTE_LIMIT + 4096;
// Enough notes for a phone's list; past it the page says some are not listed.
const LISTED = 2000;
const DEEPEST = 12;
const PAGE = new Map([
  ['/', ['index.html', 'text/html; charset=utf-8']],
  ['/index.js', ['index.js', 'text/javascript; charset=utf-8']],
  ['/answer.js', ['answer.js', 'text/javascript; charset=utf-8']],
  ['/style.css', ['style.css', 'text/css; charset=utf-8']],
]);
const trace = debuglog('notes');

class Refused extends Error {
  constructor(status, words) {
    super(words);
    this.status = status;
  }
}

const json = (res, status, body) =>
  res
    .writeHead(status, { 'content-type': 'application/json; charset=utf-8' })
    .end(JSON.stringify(body));

const versionOf = (bytes) => createHash('sha256').update(bytes).digest('hex');

// A name never opened or listed: hidden ones (.obsidian/, .git/, `..`) and ones no path can name.
const hidden = (name) => name.startsWith('.') || /[\\\0]/.test(name);

// A note's path as the page names it: folders, then a name ending .md, apart by `/`.
function partsOf(path) {
  const named = typeof path === 'string' && path.length <= 1024 && path.endsWith('.md');
  const parts = named ? path.split('/') : [''];
  if (parts.some((part) => !part || hidden(part)))
    throw new Refused(400, 'Notes opens only Markdown notes (.md) inside its folder.');
  return parts;
}

// Each step is looked at, never followed: a link anywhere on the way is refused, so nothing outside is reached.
async function located(vault, path) {
  let at = vault;
  for (const part of partsOf(path)) {
    at = join(at, part);
    const info = await lstat(at).catch((error) => {
      if (error.code === 'ENOENT' || error.code === 'ENOTDIR') return null;
      throw error;
    });
    if (!info) throw new Refused(404, 'That note isn’t in the folder anymore.');
    if (info.isSymbolicLink())
      throw new Refused(403, 'Notes doesn’t open linked files or folders.');
  }
  return at;
}

async function readNote(at) {
  // O_NOFOLLOW: a link put in place after `located` looked is refused by the system, not read.
  const file = await open(at, constants.O_RDONLY | constants.O_NOFOLLOW).catch((error) => {
    if (error.code === 'ELOOP')
      throw new Refused(403, 'Notes doesn’t open linked files or folders.');
    if (error.code === 'ENOENT') throw new Refused(404, 'That note isn’t in the folder anymore.');
    throw error;
  });
  try {
    const info = await file.stat();
    if (!info.isFile()) throw new Refused(404, 'That isn’t a note.');
    if (info.size > NOTE_LIMIT) throw new Refused(413, 'That note is too long to edit here.');
    const bytes = await file.readFile();
    let text;
    try {
      text = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(bytes);
    } catch {
      throw new Refused(415, 'That note isn’t plain text, so Notes can’t edit it.');
    }
    return { text, version: versionOf(bytes), mode: info.mode & 0o777 };
  } finally {
    await file.close();
  }
}

async function listed(vault) {
  const notes = [];
  let more = false;
  async function walk(dir, prefix, depth) {
    for (const entry of await readdir(dir, { withFileTypes: true })) {
      if (more || hidden(entry.name) || entry.isSymbolicLink()) continue;
      const path = prefix + entry.name;
      if (entry.isDirectory() && depth < DEEPEST) {
        await walk(join(dir, entry.name), `${path}/`, depth + 1);
      } else if (entry.isFile() && entry.name.endsWith('.md')) {
        if (notes.length === LISTED) more = true;
        else notes.push({ path, at: (await lstat(join(dir, entry.name))).mtimeMs });
      }
    }
  }
  await walk(vault, '', 0);
  notes.sort((a, b) => b.at - a.at || a.path.localeCompare(b.path));
  return { notes, more };
}

async function readBody(req) {
  const tooBig = () => new Refused(413, 'That note is too long to save here.');
  if (Number(req.headers['content-length']) > BODY_LIMIT) throw tooBig();
  const chunks = [];
  let size = 0;
  // Leave the connection open long enough to tell the browser why we stopped.
  for await (const chunk of req.iterator({ destroyOnReturn: false })) {
    size += chunk.length;
    if (size > BODY_LIMIT) throw tooBig();
    chunks.push(chunk);
  }
  try {
    return JSON.parse(Buffer.concat(chunks, size).toString('utf8'));
  } catch {
    throw new Refused(400, 'That save could not be read. Try again.');
  }
}

// Written beside the note, then renamed over it: a reader sees the old note or the new one, never half.
async function replace(vault, path, text, sent) {
  const at = await located(vault, path);
  const now = await readNote(at);
  // A textarea gives back \n alone; a note written with \r\n keeps its own line ends.
  const bytes = Buffer.from(now.text.includes('\r\n') ? text.replace(/\r?\n/g, '\r\n') : text);
  if (bytes.length > NOTE_LIMIT) throw new Refused(413, 'That note is too long to save here.');
  const version = versionOf(bytes);
  // Already this text: a save sent again after its answer was lost, or nothing changed.
  if (version === now.version) return { version };
  if (!(now.mode & 0o200)) throw new Refused(403, 'That note is read-only on its computer.');
  if (sent !== now.version)
    throw new Refused(
      409,
      'This note changed since you opened it, so your edit wasn’t saved. Copy your text, then open the note again to see the newer one.',
    );
  const temp = join(dirname(at), `.${basename(at)}.${randomUUID()}.saving`);
  try {
    await writeFile(temp, bytes, { flag: 'wx', mode: now.mode });
    await rename(temp, at);
  } catch (error) {
    await rm(temp, { force: true });
    throw error;
  }
  return { version };
}

export async function serveNotes({ vault, port = 4410 }) {
  if (!vault) throw new Error('Say which folder of notes to lend with --vault <folder>.');
  const root = await realpath(vault).catch(() => null);
  if (!root || !(await lstat(root)).isDirectory()) throw new Error(`${vault} isn’t a folder.`);
  trace('notes: lending the Markdown notes in %s', root);
  // One save at a time, so two saves of one note cannot both pass the version check.
  let saving = Promise.resolve();

  async function save(req, res) {
    // A same-origin fetch can send this header, a form on another site cannot.
    if (req.headers['x-notes-save'] !== '1') throw new Refused(403, 'Save from the Notes page.');
    const { path, text, version } = await readBody(req);
    if (typeof text !== 'string' || typeof version !== 'string')
      throw new Refused(400, 'That save could not be read. Try again.');
    const done = saving.then(() => replace(root, path, text, version));
    saving = done.catch(() => {});
    const saved = await done;
    trace('notes: saved %s', path);
    json(res, 200, { path, ...saved });
  }

  async function handle(req, res) {
    res.setHeader('cache-control', 'no-store');
    res.setHeader('x-content-type-options', 'nosniff');
    if (!req.headers['x-svrngs-key'] || !req.headers['x-svrngs-person'])
      throw new Refused(403, 'Open Notes from your group’s page.');
    const url = new URL(req.url, 'http://localhost');
    if (url.pathname === '/api/note' && req.method === 'POST') return save(req, res);
    if (req.method === 'GET') {
      if (url.pathname === '/api/notes') return json(res, 200, await listed(root));
      if (url.pathname === '/api/note') {
        const path = url.searchParams.get('path');
        const { text, version } = await readNote(await located(root, path));
        return json(res, 200, { path, text, version });
      }
      const page = PAGE.get(url.pathname);
      if (page) {
        const bytes = await readFile(new URL(page[0], import.meta.url));
        return res.writeHead(200, { 'content-type': page[1] }).end(bytes);
      }
    }
    throw new Refused(404, 'Notes could not find that.');
  }

  const server = createServer({ requestTimeout: 60_000 }, (req, res) => {
    handle(req, res).catch((error) => {
      trace('notes: %s %s: %s', req.method, req.url, error.message);
      if (res.destroyed) return;
      if (res.headersSent) return res.destroy();
      if (!req.complete) res.shouldKeepAlive = false;
      const status = error instanceof Refused ? error.status : 500;
      json(res, status, {
        words: status === 500 ? 'The computer running Notes could not finish that.' : error.message,
      });
    });
  });
  server.listen(port, LOOPBACK);
  await once(server, 'listening');
  return server;
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  try {
    const { values } = parseArgs({
      options: { vault: { type: 'string' }, port: { type: 'string' } },
    });
    const server = await serveNotes({
      vault: values.vault,
      port: values.port === undefined ? undefined : Number(values.port),
    });
    const at = `http://${LOOPBACK}:${server.address().port}/`;
    console.log(`Notes is running at ${at}. Open it through svrngs.`);
  } catch (error) {
    console.error(`Notes: ${error.message}`);
    process.exitCode = 1;
  }
}

// SPDX-License-Identifier: AGPL-3.0-or-later
import { randomUUID } from 'node:crypto';
import { once } from 'node:events';
import { createReadStream } from 'node:fs';
import { mkdir, mkdtemp, readdir, readFile, rename, rm, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { pipeline } from 'node:stream/promises';
import { pathToFileURL } from 'node:url';
import { debuglog, parseArgs } from 'node:util';

const FILE_LIMIT = 25 * 1024 * 1024;
const NOTE_LIMIT = 500;
const LOOPBACK = '127.0.0.1';
// Room for two multipart fields, their headers and the UTF-8 note.
const FORM_OVERHEAD = 16 * 1024;
// Bound memory: the built-in multipart parser receives one held body.
const UPLOADS_AT_ONCE = 3;
const ID = /^[0-9a-f-]{36}$/;
const PAGE = new Map([
  ['/', ['index.html', 'text/html; charset=utf-8']],
  ['/index.js', ['index.js', 'text/javascript; charset=utf-8']],
  ['/style.css', ['style.css', 'text/css; charset=utf-8']],
]);
const trace = debuglog('drop');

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

function displayName(name) {
  const base = name
    .split(/[/\\]/)
    .at(-1)
    .replace(/\p{Cc}/gu, '')
    .trim();
  return base && base !== '.' && base !== '..' ? [...base].slice(0, 160).join('') : 'download';
}

function attachment(name) {
  const ascii = name.replace(/[^a-zA-Z0-9 ._()-]/g, '_');
  const utf8 = encodeURIComponent(name).replace(
    /['()*]/g,
    (c) => `%${c.charCodeAt(0).toString(16).toUpperCase()}`,
  );
  return `attachment; filename="${ascii}"; filename*=UTF-8''${utf8}`;
}

async function readPost(req, fileLimit) {
  const type = req.headers['content-type'];
  if (!type?.startsWith('multipart/form-data;'))
    throw new Refused(400, 'Choose a note or a file to post.');
  const cap = fileLimit + FORM_OVERHEAD;
  const tooBig = () => new Refused(413, 'That file is too big for this board.');
  if (Number(req.headers['content-length']) > cap) throw tooBig();
  const chunks = [];
  let size = 0;
  // Leave the connection open long enough to tell the browser why we stopped.
  for await (const chunk of req.iterator({ destroyOnReturn: false })) {
    size += chunk.length;
    if (size > cap) throw tooBig();
    chunks.push(chunk);
  }
  let form;
  try {
    form = await new Request('http://localhost', {
      method: 'POST',
      headers: { 'content-type': type },
      body: Buffer.concat(chunks, size),
    }).formData();
  } catch {
    throw new Refused(400, 'That upload could not be read. Try again.');
  }
  const rawNote = form.get('note');
  const file = form.get('file');
  if (
    [...form.keys()].some((k) => k !== 'file' && k !== 'note') ||
    form.getAll('file').length > 1 ||
    form.getAll('note').length > 1 ||
    (rawNote !== null && typeof rawNote !== 'string') ||
    (file !== null && !(file instanceof File))
  )
    throw new Refused(400, 'Post one note and up to one file.');
  const note = (rawNote ?? '').trim();
  if (note.length > NOTE_LIMIT)
    throw new Refused(400, `Keep the note to ${NOTE_LIMIT} characters.`);
  if (!note && !file) throw new Refused(400, 'Write a note or choose a file first.');
  if (file && file.size > fileLimit) throw tooBig();
  return { note, file };
}

// A directory rename publishes the note and its bytes together. A stopped
// upload can leave at most a staging directory, which is never on the board.
async function keepPost(keep, post, file) {
  const stage = await mkdtemp(join(keep, '.posting-'));
  try {
    if (file) await writeFile(join(stage, 'file'), file.stream(), { mode: 0o600 });
    await writeFile(join(stage, 'post.json'), JSON.stringify(post), { mode: 0o600 });
    await rename(stage, join(keep, post.id));
  } catch (error) {
    await rm(stage, { recursive: true, force: true });
    throw error;
  }
}

export async function serveDrop({ keep, port = 4400, fileLimit = FILE_LIMIT, preview = false }) {
  if (!keep) throw new Error('Say where to keep the board with --keep <folder>.');
  await mkdir(keep, { recursive: true, mode: 0o700 });
  const posts = new Map();
  for (const id of await readdir(keep)) {
    if (!ID.test(id)) continue;
    const post = JSON.parse(await readFile(join(keep, id, 'post.json'), 'utf8'));
    if (post.id !== id) throw new Error(`The saved post ${id} has the wrong ID.`);
    posts.set(id, post);
  }
  trace('drop: read %d saved posts', posts.size);
  let uploading = 0;
  // A same-origin fetch can send this header, a form on another site cannot.
  async function publish(req, res, author) {
    if (req.headers['x-drop-post'] !== '1') throw new Refused(403, 'Post from the Drop page.');
    if (uploading >= UPLOADS_AT_ONCE)
      throw new Refused(503, 'Other posts are uploading. Try again in a moment.');
    uploading++;
    try {
      const { note, file } = await readPost(req, fileLimit);
      const post = {
        id: randomUUID(),
        at: Date.now(),
        author,
        note,
        file: file ? { name: displayName(file.name), size: file.size } : null,
      };
      await keepPost(keep, post, file);
      posts.set(post.id, post);
      trace('drop: kept %s (%d attachment bytes)', post.id, post.file?.size ?? 0);
      json(res, 201, post);
    } finally {
      uploading--;
    }
  }

  async function handle(req, res) {
    res.setHeader('cache-control', 'no-store');
    res.setHeader('x-content-type-options', 'nosniff');
    const person = req.headers['x-svrngs-person'];
    const key = req.headers['x-svrngs-key'];
    if (preview) {
      // Only the literal local address works, even if another host resolves here.
      if (key || person || req.headers.host !== `${LOOPBACK}:${req.socket.localPort}`)
        throw new Refused(403, 'Open the preview at its address on this computer.');
    } else if (!key || !person) {
      throw new Refused(403, 'Open Drop from your group’s page.');
    }
    const path = new URL(req.url, 'http://localhost').pathname;
    if (path === '/api/posts' && req.method === 'POST') {
      return publish(req, res, preview ? 'You' : Buffer.from(person, 'latin1').toString('utf8'));
    }
    if (req.method === 'GET') {
      if (path === '/api/posts') {
        const newest = [...posts.values()].reverse().sort((a, b) => b.at - a.at);
        return json(res, 200, {
          posts: newest,
          limits: { note: NOTE_LIMIT, file: fileLimit },
          preview,
        });
      }
      const page = PAGE.get(path);
      if (page) {
        const bytes = await readFile(new URL(page[0], import.meta.url));
        return res.writeHead(200, { 'content-type': page[1] }).end(bytes);
      }
      const id = path.startsWith('/api/files/') ? path.slice('/api/files/'.length) : '';
      const file = posts.get(id)?.file;
      if (file) {
        const stream = createReadStream(join(keep, id, 'file'));
        await once(stream, 'open');
        trace('drop: sending attachment %s (%d bytes)', id, file.size);
        res.writeHead(200, {
          'content-type': 'application/octet-stream',
          'content-disposition': attachment(file.name),
          'content-length': file.size,
        });
        return pipeline(stream, res);
      }
    }
    throw new Refused(404, 'Drop could not find that.');
  }

  const server = createServer({ requestTimeout: 120_000 }, (req, res) => {
    handle(req, res).catch((error) => {
      trace('drop: %s %s: %s', req.method, req.url, error.message);
      if (res.destroyed) return;
      if (res.headersSent) return res.destroy();
      if (!req.complete) res.shouldKeepAlive = false;
      const status = error instanceof Refused ? error.status : 500;
      json(res, status, {
        words: status === 500 ? 'The computer running Drop could not finish that.' : error.message,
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
      options: { keep: { type: 'string' }, port: { type: 'string' }, preview: { type: 'boolean' } },
    });
    if (values.preview && values.keep !== undefined) {
      throw new Error('Preview starts with an empty board. Leave out --keep.');
    }
    const server = await serveDrop({
      keep: values.preview ? await mkdtemp(join(tmpdir(), 'drop-preview-')) : values.keep,
      port: values.port === undefined ? undefined : Number(values.port),
      preview: values.preview,
    });
    const at = `http://${LOOPBACK}:${server.address().port}/`;
    console.log(
      values.preview ? `Drop preview: ${at}` : `Drop is running at ${at}. Open it through svrngs.`,
    );
  } catch (error) {
    console.error(`Drop: ${error.message}`);
    process.exitCode = 1;
  }
}

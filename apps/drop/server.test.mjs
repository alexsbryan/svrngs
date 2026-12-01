// SPDX-License-Identifier: AGPL-3.0-or-later
import assert from 'node:assert/strict';
import { once } from 'node:events';
import { mkdtemp, readdir, rm } from 'node:fs/promises';
import { request } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { serveDrop } from './server.mjs';

const who = (name, key = 'a') => ({
  'x-svrngs-key': key.repeat(64),
  'x-svrngs-person': Buffer.from(name).toString('latin1'),
});

async function board(t, { keep, ...options } = {}) {
  if (!keep) {
    keep = await mkdtemp(join(tmpdir(), 'drop-'));
    t.after(() => rm(keep, { recursive: true, force: true }));
  }
  const server = await serveDrop({ keep, port: 0, ...options });
  const at = `http://127.0.0.1:${server.address().port}`;
  const close = () => new Promise((resolve) => server.close(resolve));
  t.after(close);
  function post(note, file, name, headers = who('Zoë')) {
    const body = new FormData();
    if (note !== undefined) body.set('note', note);
    if (file) body.set('file', file, name);
    return fetch(`${at}/api/posts`, {
      method: 'POST',
      headers: { 'x-drop-post': '1', ...headers },
      body,
    });
  }
  return { at, keep, close, post };
}

async function posts(at) {
  const res = await fetch(`${at}/api/posts`, { headers: who('Ren', 'b') });
  assert.equal(res.status, 200);
  return (await res.json()).posts;
}

test('notes, files and captions arrive under the door’s name and survive a restart', async (t) => {
  const a = await board(t);
  assert.equal((await a.post('Demos at 4:30')).status, 201);
  const bytes = Buffer.from([0, 128, 9, 255, 1]);
  const file = new Blob([bytes], { type: 'text/html' });
  const filename = 'démo (1).html';
  assert.equal((await a.post(undefined, file, filename)).status, 201);
  assert.equal(
    (await a.post('Use this one', new Blob(['different']), filename, who('Ren', 'b'))).status,
    201,
  );
  await a.close();
  const { at } = await board(t, { keep: a.keep });
  const [newer, older, note] = await posts(at);
  assert.equal(note.note, 'Demos at 4:30');
  assert.equal(note.file, null);
  assert.equal(older.author, 'Zoë');
  assert.equal(older.note, '');
  assert.deepEqual(older.file, { name: filename, size: bytes.length });
  assert.equal(newer.author, 'Ren');
  assert.equal(newer.note, 'Use this one');
  assert.notEqual(newer.id, older.id);
  const download = (id) => fetch(`${at}/api/files/${id}`, { headers: who('Ren', 'b') });
  const res = await download(older.id);
  assert.equal(res.status, 200);
  assert.equal(res.headers.get('content-type'), 'application/octet-stream');
  assert.match(
    res.headers.get('content-disposition'),
    /^attachment; .*filename\*=UTF-8''d%C3%A9mo%20%281%29\.html$/,
  );
  assert.deepEqual(Buffer.from(await res.arrayBuffer()), bytes);
  assert.equal(await (await download(newer.id)).text(), 'different');
});

test('unnamed requests cannot post, list or download; a second instance has its own board', async (t) => {
  const a = await board(t);
  const b = await board(t);
  assert.equal((await a.post(undefined, new Blob(['a']), '../demo.zip')).status, 201);
  const [saved] = await posts(a.at);
  assert.equal(saved.file.name, 'demo.zip');
  const path = `/api/files/${saved.id}`;
  assert.equal((await a.post('not named', undefined, undefined, {})).status, 403);
  assert.equal((await fetch(`${a.at}/api/posts`)).status, 403);
  assert.equal((await fetch(`${a.at}${path}`)).status, 403);
  assert.deepEqual(await posts(b.at), []);
  assert.equal((await fetch(`${b.at}${path}`, { headers: who('Ren', 'b') })).status, 404);
});

test('a preview accepts direct loopback posts and refuses requests through a lend or another host', async (t) => {
  const preview = await board(t, { preview: true });
  assert.equal((await fetch(preview.at)).status, 200);
  const res = await preview.post('Trying Drop', new Blob(['preview bytes']), 'preview.txt', {});
  assert.equal(res.status, 201);
  const saved = await res.json();
  assert.equal(saved.author, 'You');
  const file = await fetch(`${preview.at}/api/files/${saved.id}`);
  assert.equal(await file.text(), 'preview bytes');

  assert.equal((await fetch(preview.at, { headers: who('Ren') })).status, 403);
  const elsewhere = request(`${preview.at}/api/posts`, { headers: { host: 'elsewhere.invalid' } });
  const response = once(elsewhere, 'response');
  elsewhere.end();
  const [refused] = await response;
  refused.resume();
  assert.equal(refused.statusCode, 403);
});

test('invalid, oversized and cross-site form posts leave nothing behind', async (t) => {
  const a = await board(t, { fileLimit: 8 });
  assert.equal((await a.post('   ')).status, 400);
  assert.equal((await a.post('x'.repeat(501))).status, 400);
  assert.equal((await a.post('note', new Blob(['123456789']), 'big')).status, 413);
  // The announced size alone is enough for a refusal; send no body.
  const tooBig = request(`${a.at}/api/posts`, {
    method: 'POST',
    headers: {
      ...who('Ren'),
      'x-drop-post': '1',
      'content-type': 'multipart/form-data; boundary=drop-test',
      'content-length': 64 * 1024,
    },
  });
  const answered = once(tooBig, 'response');
  tooBig.flushHeaders();
  const [refusal] = await answered;
  refusal.resume();
  assert.equal(refusal.statusCode, 413);
  tooBig.destroy();
  const body = new FormData();
  body.set('note', 'Not a post from Drop');
  assert.equal(
    (await fetch(`${a.at}/api/posts`, { method: 'POST', headers: who('Ren'), body })).status,
    403,
  );
  assert.deepEqual(await posts(a.at), []);
  assert.deepEqual(await readdir(a.keep), []);
});

test('an interrupted upload leaves no partial file or post', async (t) => {
  const a = await board(t);
  const req = request(`${a.at}/api/posts`, {
    method: 'POST',
    headers: {
      ...who('Ren'),
      'x-drop-post': '1',
      'content-type': 'multipart/form-data; boundary=drop-test',
      'content-length': 200,
    },
  });
  const closed = new Promise((resolve) => req.once('close', resolve));
  req.on('error', (error) => assert.equal(error.code, 'ECONNRESET'));
  const socket = once(req, 'socket');
  req.write(
    '--drop-test\r\nContent-Disposition: form-data; name="file"; filename="partial.zip"\r\n\r\nabc',
  );
  await socket;
  // Close after the partial request was flushed, not while still connecting.
  await new Promise((resolve) => req.write('d', resolve));
  req.destroy();
  await closed;
  await a.close();
  assert.deepEqual(await readdir(a.keep), []);
  const reopened = await board(t, { keep: a.keep });
  assert.deepEqual(await posts(reopened.at), []);
});

// SPDX-License-Identifier: AGPL-3.0-or-later
import assert from 'node:assert/strict';
import { mkdir, mkdtemp, readdir, readFile, rm, symlink, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { AWAY, NONE, answerOf, listSays } from './answer.js';
import { serveNotes } from './server.mjs';

const who = { 'x-svrngs-key': 'a'.repeat(64), 'x-svrngs-person': 'Sam' };

async function folder(t, name) {
  const dir = await mkdtemp(join(tmpdir(), name));
  t.after(() => rm(dir, { recursive: true, force: true }));
  return dir;
}

async function lent(t) {
  const vault = await folder(t, 'notes-');
  await mkdir(join(vault, 'Trips'));
  await mkdir(join(vault, '.obsidian'));
  await writeFile(join(vault, 'Groceries.md'), 'eggs\n');
  await writeFile(join(vault, 'Trips', 'Lisbon.md'), 'pastéis\r\nfado\r\n');
  await writeFile(join(vault, '.obsidian', 'app.md'), 'settings');
  await writeFile(join(vault, 'board.json'), '{}');
  const server = await serveNotes({ vault, port: 0 });
  t.after(() => new Promise((resolve) => server.close(resolve)));
  const at = `http://127.0.0.1:${server.address().port}`;
  const get = (path, headers = who) => fetch(`${at}${path}`, { headers });
  const note = (path) => get(`/api/note?${new URLSearchParams({ path })}`);
  const save = (body, headers = { 'x-notes-save': '1', ...who }) =>
    fetch(`${at}/api/note`, { method: 'POST', headers, body: JSON.stringify(body) });
  return { vault, at, get, note, save };
}

test('it lists the folder’s Markdown notes, never hidden folders, other files or links', async (t) => {
  const notes = await lent(t);
  const outside = await folder(t, 'outside-');
  await writeFile(join(outside, 'secret.md'), 'not lent');
  await symlink(join(outside, 'secret.md'), join(notes.vault, 'Linked.md'));
  await symlink(outside, join(notes.vault, 'Elsewhere'));
  const res = await notes.get('/api/notes');
  assert.equal(res.status, 200);
  const { notes: listed, more } = await res.json();
  assert.deepEqual(listed.map((n) => n.path).sort(), ['Groceries.md', 'Trips/Lisbon.md']);
  assert.equal(more, false);
  const lisbon = await (await notes.note('Trips/Lisbon.md')).json();
  assert.equal(lisbon.text, 'pastéis\r\nfado\r\n');
  assert.match(lisbon.version, /^[0-9a-f]{64}$/);
});

test('a path out of the folder, hidden, linked or not Markdown is refused', async (t) => {
  const notes = await lent(t);
  const outside = await folder(t, 'outside-');
  await writeFile(join(outside, 'secret.md'), 'not lent');
  await symlink(join(outside, 'secret.md'), join(notes.vault, 'Linked.md'));
  await symlink(outside, join(notes.vault, 'Elsewhere'));
  for (const [path, status] of [
    ['../secret.md', 400],
    ['Trips/../../secret.md', 400],
    [join(outside, 'secret.md'), 400],
    ['.obsidian/app.md', 400],
    ['board.json', 400],
    ['Trips\\Lisbon.md', 400],
    ['Linked.md', 403],
    ['Elsewhere/secret.md', 403],
    ['Missing.md', 404],
  ]) {
    const res = await notes.note(path);
    assert.equal(res.status, status, path);
    assert.ok((await res.json()).words, path);
    const saved = await notes.save({ path, text: 'overwritten', version: 'x' });
    assert.equal(saved.status, status, `save ${path}`);
  }
  assert.equal(await readFile(join(outside, 'secret.md'), 'utf8'), 'not lent');
  assert.equal(await readFile(join(notes.vault, '.obsidian', 'app.md'), 'utf8'), 'settings');
  assert.equal(await readFile(join(notes.vault, 'board.json'), 'utf8'), '{}');
});

test('a save replaces the file whole and keeps its line ends; a stale one is refused', async (t) => {
  const notes = await lent(t);
  const opened = await (await notes.note('Trips/Lisbon.md')).json();
  const res = await notes.save({
    path: 'Trips/Lisbon.md',
    text: 'tram 28\n',
    version: opened.version,
  });
  assert.equal(res.status, 200);
  const saved = await res.json();
  assert.equal(await readFile(join(notes.vault, 'Trips', 'Lisbon.md'), 'utf8'), 'tram 28\r\n');
  assert.notEqual(saved.version, opened.version);
  assert.deepEqual(
    (await readdir(join(notes.vault, 'Trips'))).sort(),
    ['Lisbon.md'],
    'no temporary file is left beside it',
  );

  // Ana edits it on the computer; a phone still holding the first version is refused.
  await writeFile(join(notes.vault, 'Trips', 'Lisbon.md'), 'Ana’s edit\n');
  const stale = await notes.save({ path: 'Trips/Lisbon.md', text: 'mine', version: saved.version });
  assert.equal(stale.status, 409);
  assert.match((await stale.json()).words, /changed since you opened it/);
  assert.equal(await readFile(join(notes.vault, 'Trips', 'Lisbon.md'), 'utf8'), 'Ana’s edit\n');

  // A save sent again, after its answer was lost, finds its own text and is not refused.
  const again = await notes.save({ path: 'Trips/Lisbon.md', text: 'Ana’s edit\n', version: 'old' });
  assert.equal(again.status, 200);
});

test('requests not through svrngs, and saves not from the page, are refused', async (t) => {
  const notes = await lent(t);
  assert.equal((await notes.get('/api/notes', {})).status, 403);
  assert.equal((await notes.get('/', {})).status, 403);
  const opened = await (await notes.note('Groceries.md')).json();
  const body = { path: 'Groceries.md', text: 'from another site', version: opened.version };
  assert.equal((await notes.save(body, who)).status, 403);
  assert.equal(await readFile(join(notes.vault, 'Groceries.md'), 'utf8'), 'eggs\n');
  assert.equal((await notes.get('/')).status, 200);
});

// The plant for a computer asleep: svrngs answers in its place, and the page says it can't be reached.
test('a computer that can’t be reached is said so, never as an empty folder', async () => {
  const words = 'The computer lending this did not answer, so it may be off. Try again later.';
  const phone = new Response(words, {
    status: 502,
    headers: { 'content-type': 'text/plain; charset=utf-8', 'x-svrngs-refused': 'away' },
  });
  const door = Response.json(
    { error: words, kind: 'away' },
    { status: 502, headers: { 'x-svrngs-refused': 'away' } },
  );
  for (const res of [phone, door]) {
    const answer = await answerOf(res);
    assert.equal(answer.words, AWAY);
    assert.equal(listSays(answer), AWAY);
  }
  assert.equal(listSays({ body: { notes: [], more: false } }), NONE);
  assert.equal(listSays({ body: { notes: [{ path: 'a.md' }], more: false } }), '');
});

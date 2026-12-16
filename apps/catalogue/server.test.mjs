// SPDX-License-Identifier: AGPL-3.0-or-later
import assert from 'node:assert/strict';
import { mkdtemp, readFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { housesOf, start } from './server.mjs';

const T = 1_800_000_000;

async function open() {
  const keep = await mkdtemp(join(tmpdir(), 'catalogue-'));
  const server = await start({ keep, now: () => T });
  const at = `http://127.0.0.1:${server.address().port}`;
  const post = (path, body) =>
    fetch(`${at}${path}`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body,
    });
  const heard = async () =>
    (await readFile(join(keep, 'heard.jsonl'), 'utf8').catch(() => ''))
      .split('\n')
      .filter(Boolean)
      .map(JSON.parse);
  return { server, at, post, heard };
}

test('a feature period is saved from exactly {"days":N}, and any reader sees the last one saved', async (t) => {
  const { server, at, post, heard } = await open();
  t.after(() => server.close());
  assert.deepEqual((await (await fetch(`${at}/featured`)).json()).featured, null);
  assert.equal((await post('/ops/v1/feature', '{"days":2}')).status, 200);
  const seen = await (await fetch(`${at}/featured`)).json();
  assert.deepEqual(seen.featured, { days: 2, until: T + 2 * 86400 });
  assert.equal(seen.film.id, 'the-general-1926');
  assert.deepEqual(
    (await heard()).map((h) => h.did),
    ['saved'],
  );
});

test('anything but the one declared change is refused and leaves the saved period as it was', async (t) => {
  const { server, at, post, heard } = await open();
  t.after(() => server.close());
  await post('/ops/v1/feature', '{"days":1}');
  // Planted: each of these, read loosely, would save a period.
  for (const [path, body] of [
    ['/ops/v1/feature', '{"days":2.5}'],
    ['/ops/v1/feature', '{"days":"2"}'],
    ['/ops/v1/feature', '{"days":2,"role":"curator"}'],
    ['/ops/v1/feature', '{"days":31}'],
    ['/ops/v1/feature?days=3', '{"days":3}'],
    ['/ops/v1/unfeature', '{}'],
  ]) {
    assert.equal((await post(path, body)).status, 400, `${path} ${body}`);
  }
  assert.deepEqual((await (await fetch(`${at}/featured`)).json()).featured.days, 1);
  assert.deepEqual(
    (await heard()).map((h) => h.did),
    ['saved', ...Array(6).fill('refused')],
  );
});

test('its own page offers each house svrngs says the person is in, and says role and house before the click', async (t) => {
  const { server, at } = await open();
  t.after(() => server.close());
  const page = await (await fetch(`${at}/`)).text();
  assert.match(page, /Feature it for <input id="days"/);
  const script = await (await fetch(`${at}/page.js`)).text();
  assert.match(script, /'x-svrngs-role': ROLE/);
  assert.match(page, /as curator<\/label>/);
  assert.doesNotMatch(script, /holders|appoint/, 'it reads nothing about who holds a role');
  const told = await fetch(`${at}/houses`, {
    headers: { 'x-svrngs-pages': 'ab12cd34ef56=none 9f9f9f9f00=https://elm.example/ bad!id=none' },
  });
  assert.deepEqual((await told.json()).houses, [
    { id: 'ab12cd34ef56', label: 'group ab12cd34' },
    { id: '9f9f9f9f00', label: 'elm.example' },
  ]);
  assert.deepEqual(housesOf(undefined), []);
});

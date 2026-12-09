// SPDX-License-Identifier: AGPL-3.0-or-later
// "Its code" on a lend's page (lend-code.js SHOWING): a yes is only ever to
// the list just drawn, by its token.
import assert from 'node:assert/strict';
import { register } from 'node:module';
import { test } from 'node:test';

register('./pages/layout.mjs', import.meta.url);
const { SHOWING } =
  await import('../../crates/svrngs-node/src/home/page/lend-code.js?v=__VERSION__');

const machine = (home = () => {}) => SHOWING('plotter', home);
const listed = { folder: '~/dev/plotter', files: [], held: [], token: 'seen' };
const read = { at: { code: 'read' }, folder: '~/dev/plotter', said: '' };

// Plant: `typed` keeping the list, so a yes would send the token of a folder no longer named.
test('a folder typed again drops the list, so its yes needs another look', () => {
  const { step } = machine();
  const shown = step(read, { type: 'listed', listed }).state;
  assert.equal(shown.listed, listed);
  const typed = step(shown, { type: 'typed', field: 'folder', value: '~/dev/other' }).state;
  assert.equal(typed.listed, undefined);
});

// Plant: `refused` keeping the list it had, so the list drawn is not the one a press would send.
test('a list that changed while read is drawn again in its place, with why', () => {
  const { step } = machine();
  const stale = step(read, { type: 'listed', listed }).state;
  const again = { ...listed, token: 'now' };
  const why = 'The folder changed while you read the list. Here it is again.';
  const refused = step(stale, { type: 'refused', why, listed: again }).state;
  assert.deepEqual([refused.listed?.token, refused.said, refused.at.code], ['now', why, 'read']);
  const pressing = step(refused, { type: 'press', to: 'stop' });
  assert.equal(
    step(pressing.state, { type: 'press', to: 'stop' }).refused,
    'a press is being answered',
  );
});

test('a press posts the lend and what was pressed; a yes kept has the page read again', async () => {
  const posted = [];
  globalThis.fetch = async (_, init) => {
    posted.push(JSON.parse(init.body));
    return new Response(null, { status: 204 });
  };
  const told = [];
  const { io } = machine((message) => told.push(message.type));
  const yes = { yes: { folder: listed.folder, token: listed.token } };
  assert.deepEqual(await io.press({ run: 'press', to: yes, failed: 'refused' }), { type: 'done' });
  assert.deepEqual(posted, [{ lend: 'plotter', to: yes }]);
  assert.deepEqual(told, ['again']);
  globalThis.fetch = async () =>
    Response.json({ error: 'changed', kind: 'closed', list: listed }, { status: 409 });
  const refused = await io.press({ run: 'press', to: yes, failed: 'refused' });
  assert.deepEqual(refused, { type: 'refused', why: 'changed', listed });
});

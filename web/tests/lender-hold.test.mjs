// SPDX-License-Identifier: AGPL-3.0-or-later
// A lender using their own lend, on the home page (svrn-docs
// rings/current/LENDER_HOLD.md §3.7, §3.10): a member's words drawn from
// the node's decision, never a limit compared here, and the row's machine
// asking, pausing and holding for an hour.
import assert from 'node:assert/strict';
import { register } from 'node:module';
import { test } from 'node:test';

register('./pages/layout.mjs', import.meta.url);
const { inUse, clock } =
  await import('../../crates/svrngs-node/src/home/question.js?v=__VERSION__');
const { CHANGE } =
  await import('../../crates/svrngs-node/src/home/page/lend-change.js?v=__VERSION__');

// Planted, watched failing: one place said from `limit` rather than the
// node's `held` (the lend's limit is 9 here, its places 4).
test('a member is told who is using it, from the node’s decision', () => {
  const at = 1_791_100_000;
  const lock = { back: { at }, held: 'lock' };
  assert.equal(
    inUse({ person: 'Lin', mine: lock }),
    ` Lin is using it. Try again after ${clock(at)}.`,
  );
  assert.equal(inUse({ person: 'Lin', mine: { back: 'done', held: 'lock' } }), ' Lin is using it.');
  const place = { back: 'done', held: { place: 3 }, limit: 9 };
  assert.equal(
    inUse({ person: 'Lin', mine: place, limit: 9 }),
    ' Lin is using one of its 4 places.',
  );
  assert.equal(inUse({ person: 'Lin' }), '');
});

// Planted, watched failing: `pause` sent without `pauses`.
test('the row holds for an hour from the press, and asks before it pauses sharing', () => {
  const { step } = CHANGE('films', () => {});
  const idle = { at: { change: 'idle' }, said: '', groups: [] };
  const before = Math.floor(Date.now() / 1000);
  const {
    effects: [hour],
  } = step(idle, { type: 'hour' });
  assert.equal(hour.run, 'change');
  assert.ok(Math.abs(hour.to.mine.at - (before + 3600)) <= 2, JSON.stringify(hour));
  const to = { limit: null };
  const { state: asked } = step(idle, {
    type: 'ask',
    words: 'This pauses sharing while you use it.',
    to,
  });
  assert.deepEqual(asked.asking, { words: 'This pauses sharing while you use it.', to });
  const {
    effects: [paused],
  } = step(asked, { type: 'pause', to });
  assert.deepEqual(paused, { run: 'change', to, pauses: true, failed: 'refused' });
  const { state: cancelled } = step(asked, { type: 'changed', why: 'not paused' });
  assert.equal(cancelled.asking, undefined);
});

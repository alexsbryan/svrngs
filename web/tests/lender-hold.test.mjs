// SPDX-License-Identifier: AGPL-3.0-or-later
// A lender using their own lend, on the home page (svrn-docs
// rings/current/LENDER_HOLD.md §3.7, §3.10): a member's words drawn from
// the node's decision, never a limit compared here, and the row's machine
// asking, pausing and holding for an hour; and the most per change it sets
// (CONCENTRIC_ACCESS.md, the owner's layer), judged by the node.
import assert from 'node:assert/strict';
import { register } from 'node:module';
import { test } from 'node:test';

register('./pages/layout.mjs', import.meta.url);
const { inUse, clock, nextAt } =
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

// A Unix second at `hour`:`minute`, `days` from today on this clock.
const on = (/** @type {number} */ days, /** @type {number} */ hour, minute = 0) => {
  const day = new Date();
  day.setDate(day.getDate() + days);
  day.setHours(hour, minute, 0, 0);
  return Math.floor(day.getTime() / 1000);
};
const time = (/** @type {number} */ at) =>
  new Date(at * 1000).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });

// Planted, watched failing: `clock` saying the bare time of any day, so a
// hold of 48 hours read as today's.
test('a time not today says its day', () => {
  assert.equal(clock(on(0, 23, 59)), time(on(0, 23, 59)));
  assert.equal(clock(on(1, 21)), `tomorrow at ${time(on(1, 21))}`);
  const later = clock(on(2, 21));
  assert.ok(later.endsWith(` at ${time(on(2, 21))}`) && !later.startsWith('tomorrow'), later);
});

// Planted, watched failing: a time already past today kept as today's.
test('a typed time is the next instant it names, past midnight too', () => {
  const now = new Date(2026, 10, 30, 23, 30);
  const at = (/** @type {Date} */ d) => Math.floor(d.getTime() / 1000);
  assert.equal(nextAt('23:45', now), at(new Date(2026, 10, 30, 23, 45)));
  assert.equal(nextAt('00:15', now), at(new Date(2026, 11, 1, 0, 15)));
  assert.equal(nextAt('23:30', now), at(new Date(2026, 11, 1, 23, 30)), 'now is past');
});

// Planted, watched failing: the end's instant taken when the row was drawn
// (no `until` press for the machine to read the typed time at).
test('Until a time sends the instant the typed time names when pressed', () => {
  const { step } = CHANGE('films', () => {});
  const state = { at: { change: 'idle' }, said: '', groups: [], until: '00:15' };
  const {
    effects: [until],
  } = step(state, { type: 'until' });
  assert.equal(until.run, 'change');
  assert.equal(until.to.mine.at, nextAt('00:15'));
  assert.ok(until.to.mine.at > Date.now() / 1000, JSON.stringify(until));
});

// Planted, watched failing: `pause` sent without `yes`.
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
  assert.deepEqual(paused, { run: 'change', to, yes: true, failed: 'refused' });
  const { state: cancelled } = step(asked, { type: 'changed', why: 'not paused' });
  assert.equal(cancelled.asking, undefined);
});

// Planted, watched failing: the most sent as typed, a string, which home.rs
// `LendChange::Most` refuses to read.
test('the most per change is sent as its verb, a number and its unit; a word is refused here', () => {
  const { step } = CHANGE('films', () => {});
  const idle = { at: { change: 'idle' }, said: '', groups: [] };
  const typed = step(idle, { type: 'typed', field: 'most feature', value: '2' }).state;
  assert.equal(typed['most feature'], '2');
  const {
    state,
    effects: [sent],
  } = step(typed, { type: 'most', verb: 'feature', unit: 'days', value: '2' });
  assert.equal(state.at.change, 'changing');
  assert.deepEqual(sent, {
    run: 'change',
    to: { most: ['feature', 2, 'days'] },
    failed: 'refused',
  });
  const word = step(idle, { type: 'most', verb: 'feature', unit: 'days', value: 'two' });
  assert.deepEqual(
    [word.state.at.change, word.state.said, word.effects ?? []],
    ['refused', ' Say a whole number.', []],
  );
});

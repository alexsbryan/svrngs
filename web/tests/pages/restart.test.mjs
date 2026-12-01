// The home page across a restart, drawn over twin.mjs with no browser: a
// page whose files a restart cut off as they loaded (twin.mjs `cut`) waits
// for svrngs to answer again and reloads by itself (home.js), and one whose
// files fail with svrngs still running keeps its words. Apart from
// home-states.test.mjs, whose update laws leave pages polling the epoch
// on the window's clock, which these hold.
//
// Plants, each watched failing in its product module, then put back:
// named in the commit that brought these laws.

import assert from 'node:assert/strict';
import { test } from 'node:test';
import { open } from './twin.mjs';

const AT = 'http://svrngs.localhost:4000';
const alone = (more) => ({
  'GET /v1/groups': { groups: [], key: 'a1'.repeat(32) },
  'GET /update': { state: 'current' },
  ...more,
});
const text = (at) => at.text().join('\n');

// A clock for the page's waits of `ms` or more (routes.js `back`'s half
// second): each held until `run` lets it go, the shorter on the real one.
const held = (ms = 500) => {
  const real = { setTimeout: globalThis.setTimeout, clearTimeout: globalThis.clearTimeout };
  const waits = new Map();
  globalThis.setTimeout = (run, wait = 0, ...args) => {
    if (wait < ms) return real.setTimeout(run, wait, ...args);
    const id = { wait };
    waits.set(id, () => run(...args));
    return id;
  };
  globalThis.clearTimeout = (id) => (waits.has(id) ? waits.delete(id) : real.clearTimeout(id));
  return {
    held: () => waits.size,
    run: () => {
      const due = [...waits.values()];
      waits.clear();
      for (const run of due) run();
    },
    restore: () => Object.assign(globalThis, real),
  };
};
const CUT = 'This computer cannot read your groups: Failed to fetch dynamically imported module';

// A page whose files a restart cut off as they loaded (SW_UPDATES's form
// journey: the words stayed until a reload by hand) waits for svrngs to
// answer again and, under a new epoch, reloads by itself (home.js).
test('a page whose files a restart cut off reloads by itself once svrngs is back', async () => {
  const clock = held();
  try {
    const epochs = ['e1', { status: 503, body: undefined }, 'e2'];
    const answers = alone({ 'GET /svrngs-session-epoch': () => epochs.shift() ?? 'e2' });
    const at = await open(`${AT}/?ui=a`, answers, 'play');
    assert.ok(text(at).startsWith(CUT), text(at));
    for (let turn = 0; turn < 2 && !at.went.length; turn++) {
      clock.run();
      await at.settle();
    }
    assert.deepEqual(at.went, [['reload']]);
  } finally {
    clock.restore();
  }
});

// A failure that is no restart, svrngs answering under the epoch the page
// opened under, keeps its words and never reloads; the page stops asking
// after a minute (routes.js `back`, 120 turns).
test('a page whose files fail with svrngs still running keeps its words, never reloading', async () => {
  const clock = held();
  try {
    const answers = alone({ 'GET /svrngs-session-epoch': 'e1' });
    const at = await open(`${AT}/?ui=a`, answers, 'play');
    for (let turn = 0; turn < 120; turn++) {
      clock.run();
      await at.settle();
    }
    assert.deepEqual([at.went, clock.held()], [[], 0]);
    assert.ok(text(at).startsWith(CUT), text(at));
  } finally {
    clock.restore();
  }
});

// An update waits for the new svrngs, never the old one: the old node may
// answer once more before it stops (home.rs `update_apply` exits 250 ms
// after its answer), under the epoch read before the update was posted, and
// the page waits on; under a new one, the new svrngs, it reloads (update.js
// `update`, `wait`).
test('an update reloads under the new svrngs, never on the old one’s last answer', async () => {
  const clock = held();
  try {
    let epoch = 'old';
    const answers = alone({
      'GET /update': { state: 'available' },
      'POST /update': { state: 'updated' },
      'GET /svrngs-session-epoch': () => epoch,
    });
    const at = await open(`${AT}/?ui=a`, answers);
    await at.press('#update button', 'Update and restart');
    for (let turn = 0; turn < 3; turn++) {
      clock.run();
      await at.settle();
    }
    assert.deepEqual(at.went, [], 'the old svrngs answered');
    epoch = 'new';
    clock.run();
    await at.settle();
    assert.deepEqual(at.went, [['reload']]);
  } finally {
    clock.restore();
  }
});

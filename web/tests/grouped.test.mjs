// SPDX-License-Identifier: AGPL-3.0-or-later
import assert from 'node:assert/strict';
import { register } from 'node:module';
import { test } from 'node:test';

register('./pages/layout.mjs', import.meta.url);
const { address, exposes, GroupPlaces } =
  await import('../../crates/svrngs-node/src/home/page/grouped.js?v=__VERSION__');
const { PLACES } = await import('../../crates/svrngs-node/src/home/page/group.js?v=__VERSION__');
const { HOME, first } =
  await import('../../crates/svrngs-node/src/home/page/home-reading.js?v=__VERSION__');

test('B places every original group capability exactly once', () => {
  const placed = [];
  GroupPlaces({
    draw: (names) => {
      placed.push(...names);
      return null;
    },
    s: { at: { people: 'reading', lends: 'reading' }, id: 'house' },
  });
  assert.deepEqual(placed.toSorted(), [...PLACES].sort());
});

test('B destinations retain stable ids and refuse unknown views without exposing controls', () => {
  assert.equal(address('groups', 'a&b'), '/?group=a%26b');
  assert.equal(address(), '/');
  assert.equal(address('computer'), '/?view=computer');
  assert.equal(exposes({ q: { view: 'computer' } }, 'acts'), true);
  assert.equal(exposes({ q: {} }, 'connection'), false);
  assert.equal(exposes({ q: { view: 'computer' } }, 'connection'), true);
  for (const view of ['constructor', '__proto__', 'missing']) {
    assert.equal(exposes({ q: { view } }, 'acts'), false);
  }
  assert.equal(exposes({ q: { group: 'a', view: 'computer' } }, 'acts'), false);
});

// HOME's `again` with what was done (join.js, make.js, leaving.js) lands
// where its address opens the page: All your groups, the form or the group
// left behind. One with none leaves the page where it is, as a removal on
// a group's page does.
test('making, joining and leaving land on All your groups, leaving the form or group behind', () => {
  const { step } = HOME({});
  const state = { at: { groups: 'read', said: 'none' } };
  const done = { joined: { joined: 'House' }, made: { made: 'New' }, left: { left: 'Trip' } };
  for (const [said, q] of Object.entries(done)) {
    for (const from of [{ view: 'join' }, { view: 'make' }, { group: 'trip' }]) {
      const next = step({ ...state, q: from }, { type: 'again', q }).state;
      assert.deepEqual([next.q, next.at.said], [q, said]);
    }
  }
  const stays = step({ ...state, q: { group: 'trip' } }, { type: 'again' }).state;
  assert.deepEqual([stays.q, stays.at.said], [{ group: 'trip' }, 'none']);
});

// One layout (A went 2026-12-04): an old bookmark of either opens the page
// as the address says, `ui` read as nothing.
test('an old bookmark of either layout opens the one page', () => {
  const at = (search) => first({ pathname: '/', search, origin: 'http://x', hash: '' });
  for (const search of ['?ui=a', '?ui=b']) {
    assert.deepEqual([at(search).at.said, 'grouped' in at(search)], ['none', false]);
    assert.equal(at(`${search}&view=computer`).q.view, 'computer');
  }
});

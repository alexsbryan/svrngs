// SPDX-License-Identifier: AGPL-3.0-or-later
import assert from 'node:assert/strict';
import { register } from 'node:module';
import { test } from 'node:test';

register('./pages/layout.mjs', import.meta.url);
const { address, exposes, GroupPlaces, withTips } =
  await import('../../crates/svrngs-node/src/home/page/grouped.js?v=__VERSION__');
const { PLACES } = await import('../../crates/svrngs-node/src/home/page/group.js?v=__VERSION__');
const { HOME, first } =
  await import('../../crates/svrngs-node/src/home/page/home-reading.js?v=__VERSION__');
const { open } = await import('./pages/twin.mjs');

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
  assert.equal(exposes({ grouped: true, q: { view: 'computer' } }, 'acts'), true);
  assert.equal(exposes({ grouped: true, q: {} }, 'connection'), false);
  assert.equal(exposes({ grouped: true, q: { view: 'computer' } }, 'connection'), true);
  assert.equal(exposes({ grouped: false, q: {} }, 'connection'), true, 'A has it all on one page');
  for (const view of ['constructor', '__proto__', 'missing']) {
    assert.equal(exposes({ grouped: true, q: { view } }, 'acts'), false);
  }
  assert.equal(exposes({ grouped: true, q: { group: 'a', view: 'computer' } }, 'acts'), false);
});

// HOME's `again` with what was done (join.js, make.js, leaving.js) lands
// where its address opens the page: All your groups, the form or the group
// left behind. One with none leaves the page where it is, as a removal on
// a group's page does.
test('making, joining and leaving land on All your groups, leaving the form or group behind', () => {
  const { step } = HOME({});
  const state = { at: { groups: 'read', said: 'none' }, grouped: true };
  const done = { joined: { joined: 'House' }, made: { made: 'New' }, left: { left: 'Trip' } };
  for (const [said, q] of Object.entries(done)) {
    for (const from of [{ view: 'join' }, { view: 'make' }, { group: 'trip' }]) {
      const next = step({ ...state, q: from }, { type: 'again', q }).state;
      assert.deepEqual([next.q, next.at.said], [q, said]);
      assert.equal(next.grouped, true, 'the layout is held apart from the address');
    }
    const a = step({ ...state, grouped: false, q: { joined: 'Old' } }, { type: 'again', q });
    assert.deepEqual(a.state.q, q, 'A retains its original notice replacement');
  }
  const stays = step({ ...state, q: { group: 'trip' } }, { type: 'again' }).state;
  assert.deepEqual([stays.q, stays.at.said], [{ group: 'trip' }, 'none']);
});

test('the layout is decided once, by the address: only `ui=a` is A', () => {
  const at = (search) => first({ pathname: '/', search, origin: 'http://x', hash: '' }).grouped;
  assert.equal(at(''), true);
  assert.equal(at('?ui=b'), true, 'an old bookmark of B opens B');
  assert.equal(at('?view=computer&moved'), true);
  assert.equal(at('?ui=a'), false);
});

const words = (v) =>
  v == null || typeof v === 'boolean'
    ? ''
    : typeof v !== 'object'
      ? String(v)
      : Array.isArray(v)
        ? v.map(words).join('')
        : words(v.props?.children);

test('withTips adds plain-English tooltips for jargon without altering text content', () => {
  const lines = [
    'The public way answers, so nothing changed.',
    'Direct connections are off for this WiFi. Lends reach this computer the way they usually do.',
    'This computer can’t reach the place House usually meets, so it’s reaching House through the public way for now.',
    'Neither the public way nor anywhere your groups usually meet answered, so this computer is reachable through its backup for now.',
  ];
  for (const line of lines) {
    const out = withTips(line);
    assert.equal(words(out), line, 'text content stays exact');
    const spans = (Array.isArray(out) ? out : [out]).filter(
      (node) => typeof node === 'object' && node?.props?.class === 'tip',
    );
    assert.ok(spans.length >= 2, `expected tooltips in: ${line}`);
    for (const span of spans) {
      assert.equal(span.props.tabindex, '0');
      assert.ok(span.props['data-tip'].length > 10);
      assert.ok(!/relay|node|key/i.test(span.props['data-tip']), span.props['data-tip']);
    }
  }
  assert.equal(withTips('Plain sentence.'), 'Plain sentence.');
});

test('This computer separates Connection from permissions, labels groups, and explains scanning and lending', async () => {
  const group = {
    id: 'demo',
    name: 'tkreek-demo-1',
    person: 'Alex',
    removed: false,
    removals: [],
    left: false,
    keeps: true,
    made: null,
    folders: [],
    waiting: [],
    visiting: [],
    fallback: null,
  };
  const answers = {
    'GET /v1/groups': { groups: [group], key: 'a'.repeat(64), share: null },
    'GET /v1/rail/people?namespace=demo': {
      people: [{ key: 'a'.repeat(64), person: 'Alex', device: 'computer', joined: 'started' }],
    },
    'GET /v1/lends?namespace=demo': {
      lent: [],
      unanswered: [],
      unheard: [],
      refused: [],
      older: [],
      shelf: [],
      changed: [],
    },
    'GET /publication?group=demo': { published: false },
    'GET /lent': { lent: [], signing: [], readers: {} },
    'GET /reaching': {},
    'GET /v1/room': [],
    'GET /v1/direct': {
      on: false,
      said: 'Direct connections are off for this WiFi. Lends reach this computer the way they usually do.',
    },
    'GET /v1/play': [],
    'GET /update': { state: 'current' },
    'GET /run': { rows: [] },
  };
  const page = await open('http://svrngs.localhost:9/?view=computer&stayed', answers);
  assert.equal(
    page.text('#home > p').some((p) => p.includes('The public way')),
    false,
    'connection check result does not print at top of page',
  );
  assert.ok(
    page.text('#connection p').some((p) => p === 'The public way answers, so nothing changed.'),
    'connection check result prints inside #connection',
  );
  assert.equal(
    page.text('#acts').join().includes('Direct connections'),
    false,
    'Direct connections is not buried under What acts as you',
  );
  assert.ok(
    page.text('#connection').join().includes('Direct connections'),
    'Direct connections lives under Connection',
  );
  assert.ok(page.all('#connection .tip').length >= 3, 'jargon phrases have tooltips');
  assert.ok(
    page.text('#acts').join().includes('Identity permission:'),
    'Knows who you are explains permission context',
  );
  assert.ok(
    page.text('#acts').join().includes('approve or stop app permissions'),
    'Can decide for you explains permission context',
  );
  assert.ok(
    page.text('#running p.hint')[0]?.includes('Scans local ports'),
    'Already running here explains what it scans for and why',
  );
  assert.ok(
    page.text('#lent p.hint')[0]?.includes('Already running here'),
    'What you lend hints how to lend when empty',
  );
  assert.deepEqual(page.text('#group-demo > h1 .kind'), ['Group']);
  const overview = await open('http://svrngs.localhost:9/', answers);
  assert.deepEqual(overview.text('.group-list .kind'), ['Group']);
});

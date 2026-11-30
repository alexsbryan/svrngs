// Leaving a group that this computer's person keeps the order of removals
// in (crates/svrngs-node/src/home/page/leave-group.js `Leave`), drawn over
// twin.mjs with no browser: the keeper is offered to hand the order on to
// another person with a computer, told what leaving without handing it on
// does, and each press posts its own route; a hand-on waiting for this
// person says so, with Accept it. home.test.mjs holds the leave itself.
//
// Plants, each watched failing in leave-group.js, then put back: named in
// the commit that brought these laws.

import assert from 'node:assert/strict';
import { test } from 'node:test';
import { open, words } from './twin.mjs';

const AT = 'http://svrngs.localhost:4000';
const [ADA, BO, CY] = ['a1', 'b2', 'c3'].map((k) => k.repeat(32));
const row = (person, key, device = 'computer') => ({
  person,
  person_key: key,
  key,
  device,
  joined: { at: 1_791_000_000 },
});
const PEOPLE = [row('ada', ADA), row('bo', BO), row('cy', CY, 'phone')];
const house = (more = {}, answers = {}) => ({
  'GET /v1/groups': {
    groups: [
      {
        id: 'house',
        name: 'house',
        person: 'ada',
        removed: false,
        removals: [],
        left: false,
        keeps: true,
        made: null,
        folders: [],
        waiting: [],
        visiting: [],
        fallback: null,
        ...more,
      },
    ],
    key: ADA,
  },
  'GET /v1/rail/people?namespace=house': { people: PEOPLE },
  'GET /v1/lends?namespace=house': {
    lent: [],
    unanswered: [],
    unheard: [],
    refused: [],
    older: [],
    shelf: [],
    changed: [],
  },
  'GET /publication?group=house': { published: false },
  'GET /lent': { lent: [], signing: [], readers: {} },
  'GET /reaching': {},
  'GET /v1/room': [],
  'GET /v1/direct': { on: false, said: 'Direct connections are off for this WiFi.' },
  'GET /v1/play': [],
  'GET /update': { state: 'current' },
  ...answers,
});
// The parts of the leave: each paragraph holding one of its buttons.
const parts = (page) =>
  page
    .all('#home section p')
    .filter((p) =>
      page
        .all('button')
        .some(
          (b) => b.parentNode === p && /^(Hand it on|Leave |Accept it|Take it back)/.test(words(b)),
        ),
    )
    .map(words);

// Planted, watched failing: leave-group.js's Hand it on renamed; `vacates`
// said as ''.
test('the keeper is offered to hand the order on to a person with a computer, and told what leaving without it does', async () => {
  const posted = [];
  const page = await open(
    `${AT}/?ui=a`,
    house({ vacates: true }, { 'POST /v1/handovers': (body) => (posted.push(body), {}) }),
  );
  const [handOn, leave] = parts(page);
  assert.ok(
    handOn.startsWith(
      'You keep the order of removals in house. Choose who keeps it after you, then leave:',
    ),
    handOn,
  );
  assert.ok(handOn.includes('Hand it on'), handOn);
  // A phone cannot keep the order, so cy, on a phone alone, is not offered.
  assert.deepEqual(page.all('#home section select option').map(words), ['bo']);
  assert.ok(
    leave.startsWith(
      'If you leave without handing it on, nobody keeps the order of removals until the others agree on who does. Leaving house stops it reaching you, and stops what you lend reaching its people. What you have of it stays on this computer, its folder too. Rejoining needs a new invitation, and this computer can’t rejoin yet. Leave house',
    ),
    leave,
  );
  await page.press('#home section button', 'Hand it on');
  assert.equal(posted.length, 1);
  assert.deepEqual([posted[0].group, posted[0].person_key], ['house', BO]);
});

// Left, the page says so and what leaving leaves: rejoining takes a new
// invitation, and not from this computer yet. Planted, watched failing:
// home-page.js `SAID.left` without its second sentence.
test('a group left is said with what rejoining takes', async () => {
  let gone = false;
  const answers = house({}, { 'POST /v1/leaves': () => ((gone = true), { outcome: 'left' }) });
  const groups = answers['GET /v1/groups'];
  answers['GET /v1/groups'] = () =>
    gone ? { ...groups, groups: [{ ...groups.groups[0], left: true }] } : groups;
  const page = await open(`${AT}/?ui=a`, answers);
  await page.press('#home section button', 'Leave house');
  assert.ok(
    page
      .text('#home > p')
      .includes(
        'You left house. Rejoining needs a new invitation, and this computer can’t rejoin yet.',
      ),
    page.text('#home > p').join('\n'),
  );
});

test('a hand-on waiting for this person says whose, with Accept it', async () => {
  const posted = [];
  const page = await open(
    `${AT}/?ui=a`,
    house(
      { keeps: false, offered: { to_you: true, person: 'bo' } },
      { 'POST /v1/accepts': (body) => (posted.push(body), {}) },
    ),
  );
  const [offer] = parts(page);
  assert.ok(
    offer.startsWith(
      'bo handed you the order of removals in house. It is yours once you accept it:',
    ),
    offer,
  );
  await page.press('#home section button', 'Accept it');
  assert.deepEqual(posted, [{ group: 'house' }]);
});

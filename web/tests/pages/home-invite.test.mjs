// What inviting says and sends on the home page, beyond the publication's
// phases (publication.test.mjs): a guest's link is asked for as a guest's,
// never as a device that joins as you; an ended invitation says what
// stays; and a short address not ready says what to do. Drawn over
// twin.mjs with no browser, each route answered as the node writes it
// (src publication.rs `status`, home.rs `link`).
//
// Plants, each watched failing in group-link.js or group-links.js, then
// put back: named in the commit that brought these laws.

import assert from 'node:assert/strict';
import { test } from 'node:test';
import { open, words } from './twin.mjs';

const AT = 'http://svrngs.localhost:4000';
const ADA = 'a1'.repeat(32);
const group = {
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
};
const receipt = (state) => ({
  id: 'p1',
  state,
  phrase: 'acorn-basil-cabin-daisy-eagle',
  address: 'https://join.example/acorn-basil-cabin-daisy-eagle',
  until: 1_791_000_000,
  ...(['pending', 'open'].includes(state) && {
    link: 'https://group.example/#ordinary_invitation',
    qr: { size: 29, path: 'M4 4h1v1h-1z' },
  }),
});
const ada = (more = {}) => ({
  'GET /v1/groups': { groups: [group], key: ADA },
  'GET /v1/rail/people?namespace=house': {
    people: [{ person: 'ada', person_key: ADA, key: ADA, device: 'computer', joined: 'started' }],
  },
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
  'GET /asks/terms': { days: 7, at_once: 5 },
  ...more,
});
const controls = (page) => words(page.all('.publication')[0]);

// A guest's link lets one person in for a while, as a guest everyone sees;
// a device's joins as you. So the guest's is asked for with `device:
// false` and the hours chosen, and said as a guest's, never with the
// device link's warning. Planted, watched failing: group-link.js `make`
// posting `device: true` for every link.
test('a guest’s link is asked for as a guest’s, for the hours chosen, and said as one', async () => {
  const posted = [];
  const page = await open(
    `${AT}/`,
    ada({
      'POST /link': (body) => (
        posted.push(body),
        { client: 'svrngs://join/GUEST', https: 'https://group.example/#guest', device: false }
      ),
    }),
  );
  await page.press('#home section button', 'Have a guest');
  const hours = page.all('#home section select[name=visit] option').map(words);
  assert.deepEqual(hours, ['48 hours', '24 hours', '6 hours']);
  await page.press('#home section button', 'Make a link for your guest');
  assert.deepEqual(posted, [{ group: 'house', device: false, visit: 172800 }]);
  const said = words(page.all('#home section p.link')[0]);
  assert.ok(said.startsWith('Send this link to your guest, in any chat:'), said);
  assert.ok(said.includes('For 48 hours from then they can open what you lend'), said);
  assert.ok(said.includes('everyone in house sees they are your guest'), said);
  assert.ok(!said.includes('joins as you'), said);
});

// An ended invitation is said with what stays, so a host does not think
// the people it let in are out. Planted, watched failing: group-links.js
// `publicationInfo` saying "This invitation ended." alone.
test('an ended invitation says everyone already in stays, and offers inviting again', async () => {
  const page = await open(`${AT}/`, ada({ 'GET /publication?group=house': receipt('ended') }));
  const said = controls(page);
  assert.ok(said.includes('This invitation ended. Everyone already in stays.'), said);
  assert.ok(
    page.all('.publication button').some((b) => words(b) === 'Invite people'),
    said,
  );
});

// A short address not ready is a refusal: what (it isn't ready), why (the
// service that makes it didn't answer) and the fix (retry in a minute,
// from this computer). Planted, watched failing: group-links.js
// `publicationInfo` without its last sentence.
test('a short address not ready says what, why and how to retry', async () => {
  const page = await open(`${AT}/`, ada({ 'GET /publication?group=house': receipt('pending') }));
  assert.ok(
    controls(page).includes(
      'The short address isn’t ready: the service that makes it didn’t answer. Retry it in a minute from this computer.',
    ),
    controls(page),
  );
});

// Someone held at an ended invitation is listed with the name they typed
// and their code, and Let in posts that key for that group (home.rs
// `let_in`), said in place, the row gone. Planted, watched failing:
// group-links.js `Asks` not drawn in `Links`.
test('who asks to join is listed with their code, and Let in lets that key in', async () => {
  const posted = [];
  const asking = [['k1', 'Dee', '482 913']];
  const page = await open(
    `${AT}/`,
    ada({
      'GET /v1/groups': { groups: [{ ...group, asking }], key: ADA },
      'POST /asks': (body) => (posted.push(body), 1_791_000_000),
    }),
  );
  const row = words(page.all('ul.asks li')[0]);
  assert.equal(row, '“Dee” asks to join. Their code: 482 913. Let Dee in');
  await page.press('ul.asks button', 'Let Dee in');
  assert.deepEqual(posted, [['house', 'k1']]);
  assert.equal(page.all('ul.asks li').length, 0);
  assert.ok(page.all('[role=status]').some((p) => words(p) === 'Dee is in.'));
});

// How long an ended invitation takes asks, and how many at once, are this
// computer's named defaults (redeem.rs `Setting`), shown as read and kept
// as chosen (home.rs `set`). Planted, watched failing: group-links.js
// `Asking` posting the number as it was read.
test('the days people can ask to join, and how many at once, are chosen here', async () => {
  const posted = [];
  const page = await open(
    `${AT}/`,
    ada({
      'GET /publication?group=house': receipt('open'),
      'POST /asks/terms': (body) => (posted.push(body), body),
    }),
  );
  const [days] = page.all('select[name=days]');
  assert.equal(days.value, '7');
  assert.equal(page.all('select[name=at_once]')[0].value, '5');
  await page.type('select[name=days]', '14');
  assert.deepEqual(posted, [{ days: 14, at_once: 5 }]);
  assert.equal(page.all('select[name=days]')[0].value, '14');
});

// The friend's story: a member pastes an invitation that ended into Join a
// group. Each answer naming groups held here (home.rs `opening`: already
// in, the sender's computer off, an ended short address) is said with a
// link to open each, one press, never a name asked. Planted, watched
// failing: join.js `check` dropping `groups` from its refusal.
test('an ended or already-joined invitation links the groups held here, asking no name', async () => {
  const short = 'https://join.example/acorn-basil-cabin-0042';
  const long = 'https://group.example/#ENDED';
  const asked = (link) => `GET /join?${new URLSearchParams({ link })}`;
  const refused = (error, groups) => ({ status: 409, body: { error, groups } });
  const page = await open(
    `${AT}/`,
    ada({
      [asked(short)]: {
        status: 410,
        body: {
          error:
            'This invitation ended. Already in its group? Open it below. New to it? Ask whoever invited you for a new link.',
          groups: [['house', 'house']],
        },
      },
      [asked(long)]: refused(
        'You’re already in house with sam. If this invitation is for another group, try again once sam’s computer is on.',
        [
          ['house', 'house'],
          ['trip', 'trip'],
        ],
      ),
    }),
  );
  const opens = () => page.all('#join li a').map((a) => [words(a), a.attributes.href]);
  await page.type('#join input[name=link]', short);
  assert.ok(
    words(page.all('#join')[0]).includes(
      'This invitation ended. Already in its group? Open it below.',
    ),
  );
  assert.deepEqual(opens(), [['Open house', '/?group=house']]);
  await page.type('#join input[name=link]', long);
  assert.ok(words(page.all('#join')[0]).includes('You’re already in house with sam.'));
  assert.deepEqual(
    opens().map(([said]) => said),
    ['Open house', 'Open trip'],
  );
  assert.equal(page.all('#join button').length, 0, 'no Join to press');
});

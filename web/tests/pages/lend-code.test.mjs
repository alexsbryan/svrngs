// SPDX-License-Identifier: AGPL-3.0-or-later
// "Its code" on a lend's own page (lend-code.js), drawn over twin.mjs with
// no browser, GET and POST /code answered as source/page.rs writes them:
// the folder suggested, its list, the yes by that list's token; and, shown,
// whose it is, what waits, each with its own press.
//
// Plants, each watched failing in its product module, then put back:
// named in the commit that brought these laws.

import assert from 'node:assert/strict';
import { test } from 'node:test';
import { open } from './twin.mjs';

const AT = 'http://svrngs.localhost:4000';
const ADA = 'a1'.repeat(32);
const plotter = (more = {}) => ({
  key: ADA,
  name: 'plotter',
  kind: 'plotter',
  person: 'ada',
  group: null,
  origin: 'http://plotter0lbl.localhost:4000/',
  limit: null,
  using: 0,
  groups: ['house'],
  reads: [],
  version: 9,
  ...more,
});
const answers = (lend, code, more = {}) => ({
  'GET /v1/groups': {
    groups: [
      {
        id: 'house',
        name: 'House',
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
      },
    ],
    key: ADA,
    share: null,
  },
  'GET /v1/rail/people?namespace=house': {
    people: [{ person: 'ada', person_key: ADA, key: ADA, device: 'computer', joined: 'started' }],
  },
  'GET /publication?group=house': { published: false },
  'GET /lent': { lent: [lend], signing: [], readers: {} },
  'GET /reaching': {},
  'GET /v1/room': [],
  'GET /v1/direct': { on: false, said: 'Direct connections are off for this WiFi.' },
  'GET /v1/play': [],
  'GET /update': { state: 'current' },
  'GET /code?lend=plotter': code,
  ...more,
});
const page = (lend, code, more) =>
  open(`${AT}/?view=computer&lend=plotter`, answers(lend, code, more));
const part = (opened) =>
  opened
    .all('#lent .parts > div')
    .find((div) => div.childNodes.some((n) => n.textContent === 'Its code'));
const listed = {
  folder: '~/dev/plotter',
  files: [{ path: 'plotter.mjs', bytes: 12_034, changed: 1_765_170_000 }],
  held: [['.env', 'named like a secrets file']],
  token: 'seen',
};

// The folder svrngs suggests is filled in; See lists every file and what's
// held back; the yes sends the token of that list, and no other. Planted,
// watched failing: lend-code.js `Unshown` sending the folder typed with no token.
test('the yes to a lend’s code is to the list just shown, by its token', async () => {
  const opened = await page(
    plotter(),
    { suggested: '~/dev/plotter' },
    {
      'POST /code': (body) => (body.to.look ? listed : { status: 204 }),
    },
  );
  const its = part(opened);
  assert.ok(its, opened.text().join('\n'));
  assert.equal(opened.all('#code-folder')[0]?.value, '~/dev/plotter');
  await opened.press('#lent .parts button', 'See what would be shown');
  const said = opened.text('#lent .parts').join('\n');
  for (const words of [
    'plotter.mjs',
    '.env: named like a secrets file',
    'Nothing is copied to them.',
  ])
    assert.ok(said.includes(words), said);
  await opened.press('#lent .parts button', 'Show this code to House');
  const posted = opened.asked.filter(([method, path]) => method === 'POST' && path === '/code');
  assert.deepEqual(
    posted.map(([, , body]) => body.to),
    [{ look: '~/dev/plotter' }, { yes: { folder: '~/dev/plotter', token: 'seen' } }],
  );
});

// Shown, the line says so inside the list; the part names its readers and
// folder, the files added since and the group added since, each with its
// own press by its token. Planted, watched failing: lent-row.js `line`
// without ` · code shown`.
test('a lend whose code is shown says so on its line, and what waits in its part', async () => {
  const shown = {
    folder: '~/dev/plotter',
    groups: 'House',
    files: listed.files,
    held: listed.held,
    waiting: ['notes.txt'],
    unasked: 'Lab',
    tokens: ['files-seen', 'groups-seen'],
    refused: null,
    unoffered: null,
  };
  const opened = await page(
    plotter({ source: { since: 1_765_180_000, files: '/v1/source?x' } }),
    { shown },
    {
      'POST /code': { status: 204 },
    },
  );
  assert.ok(opened.text('#lent h1')[0].endsWith('· code shown'), opened.text('#lent h1')[0]);
  const said = opened.text('#lent .parts').join('\n');
  for (const words of [
    'House can read plotter’s code, from ~/dev/plotter on this computer',
    '1 new file isn’t shown: notes.txt.',
    'Lab can’t read it yet',
  ])
    assert.ok(said.includes(words), said);
  await opened.press('#lent .parts button', 'Show it to Lab too');
  const posted = opened.asked.filter(([method, path]) => method === 'POST' && path === '/code');
  assert.deepEqual(
    posted.map(([, , body]) => body.to),
    [{ groups: 'groups-seen' }],
  );
});

// What an agent's share proposed: the line says so inside the list, the
// part opens with it and its folder filled in, and Not now drops it.
// Planted, watched failing: lent-read.js not carrying `proposed` to its lend.
test('what an agent proposed is on its line and opens the part, and Not now drops it', async () => {
  const opened = await page(
    plotter(),
    { suggested: null },
    {
      'GET /lent': {
        lent: [plotter()],
        signing: [],
        readers: {},
        proposed: { plotter: '~/dev/plotter' },
      },
      'POST /code': { status: 204 },
    },
  );
  assert.ok(opened.text('#lent h1')[0].endsWith('· code suggested'), opened.text('#lent h1')[0]);
  const said = opened.text('#lent .parts').join('\n');
  assert.ok(
    said.includes('Your agent suggested showing plotter’s code to House, from ~/dev/plotter.'),
    said,
  );
  assert.equal(opened.all('#code-folder')[0]?.value, '~/dev/plotter');
  await opened.press('#lent .parts button', 'Not now');
  const posted = opened.asked.filter(([method, path]) => method === 'POST' && path === '/code');
  assert.deepEqual(
    posted.map(([, , body]) => body.to),
    ['not-now'],
  );
});

// A device lent by its ticket says so on its line, by its key, from the
// lender's own list alone. Planted, watched failing: lent-read.js not
// carrying `devices` to its lend.
test('a device lent by its ticket says so on its line', async () => {
  const opened = await page(plotter(), null, {
    'GET /lent': {
      lent: [plotter()],
      signing: [],
      readers: {},
      devices: { plotter: '3ad86739ab' },
    },
  });
  assert.ok(
    opened.text('#lent h1')[0].includes('· a device, 3ad86739ab'),
    opened.text('#lent h1')[0],
  );
});

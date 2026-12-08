// SPDX-License-Identifier: AGPL-3.0-or-later
// A lend's code on a borrower's home page (code-view.js), drawn over
// twin.mjs with no browser, /v1/source answered as source/served.rs
// writes it: the Code link beside Address where a row carries `source`,
// the view under All your groups, its files a table, a file as text in a
// <pre>, and a refusal in the lender's computer's words.
//
// Plants, each watched failing in its product module, then put back:
// named in the commit that brought these laws.

import assert from 'node:assert/strict';
import { test } from 'node:test';
import { open } from './twin.mjs';

const AT = 'http://svrngs.localhost:4000';
const [ADA, DEE] = ['a1', 'd5'].map((k) => k.repeat(32));
const ROUTE = `/v1/source?namespace=house&key=${DEE}&name=plotter`;
const plotter = {
  key: DEE,
  name: 'plotter',
  kind: 'plotter',
  person: 'Dee',
  group: null,
  origin: 'http://plotter0lbl.localhost:4000/',
  limit: null,
  using: 0,
  groups: ['house'],
  reads: [],
  version: 9,
  source: { since: 1_765_180_000, files: ROUTE },
};
const listed = {
  person: 'Dee',
  name: 'plotter',
  read_at: 1_765_181_234,
  waiting: 2,
  files: [
    { path: 'README.md', bytes: 2011, changed: 1_764_900_000, read: `${ROUTE}&path=README.md` },
    {
      path: 'lib/gcode.mjs',
      bytes: 9000,
      changed: 1_764_900_000,
      read: `${ROUTE}&path=lib%2Fgcode.mjs`,
    },
    { path: 'logo.png', bytes: 18_211, changed: 1_764_900_000, shown: false, why: 'binary' },
  ],
};
// Ada's computer in house, where Dee lends plotter, its code shown; `more`
// answers each route in its place.
const answers = (more = {}) => ({
  'GET /v1/groups': {
    groups: [
      {
        id: 'house',
        name: 'house',
        person: 'ada',
        removed: false,
        removals: [],
        left: false,
        keeps: false,
        made: null,
        folders: [],
        waiting: [],
        visiting: [],
        fallback: null,
      },
    ],
    key: ADA,
  },
  'GET /v1/rail/people?namespace=house': {
    people: ['ada', 'Dee'].map((person, i) => ({
      person,
      person_key: [ADA, DEE][i],
      key: [ADA, DEE][i],
      device: 'computer',
      joined: 'started',
    })),
  },
  'GET /v1/lends?namespace=house': {
    lent: [plotter],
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
  [`GET ${ROUTE}`]: listed,
  [`GET ${ROUTE}&path=README.md`]: {
    path: 'README.md',
    bytes: 11,
    changed: 1_764_900_000,
    text: '# Plotter <script>x</script>\n',
  },
  [`GET ${ROUTE}&path=lib%2Fgcode.mjs`]: {
    path: 'lib/gcode.mjs',
    bytes: 11,
    changed: 1_764_900_000,
    text: 'export {};\n',
  },
  ...more,
});
const code = `/?view=code&namespace=house&key=${DEE}&name=plotter`;

// A row carrying `source` gets Code after Address, named for whose it is;
// one without gets none. Planted, watched failing: lend-name.js drawing no
// `CodeLink`.
test('a lend whose code is shown has a Code link in its group, after Address', async () => {
  const page = await open(`${AT}/?group=house`, answers());
  const links = page
    .all('#home .index a')
    .filter((a) => a.attributes['aria-label'] === 'Code of Dee’s plotter');
  assert.equal(links.length, 1, page.text().join('\n'));
  assert.equal(links[0].attributes.href, code);
  const without = await open(
    `${AT}/?group=house`,
    answers({
      'GET /v1/lends?namespace=house': {
        lent: [{ ...plotter, source: null }],
        unanswered: [],
        unheard: [],
        refused: [],
        older: [],
        shelf: [],
        changed: [],
      },
    }),
  );
  assert.equal(
    without.all('#home .index a').filter((a) => a.attributes['aria-label']?.startsWith('Code'))
      .length,
    0,
  );
});

// The view: under All your groups, its files a table, the README open as
// text, never markup; a file not shown named with why. Planted, watched
// failing: code-view.js drawing the file with `dangerouslySetInnerHTML`.
test('a lend’s code is a table of its files and one file as text', async () => {
  const page = await open(`${AT}${code}`, answers());
  assert.deepEqual(page.text('nav.trail li'), ['All your groups', 'Dee’s plotter: its code']);
  assert.equal(page.text('#home h1')[0], 'Dee’s plotter: its code');
  const said = page.text('#home p').join('\n');
  assert.ok(
    said.includes(
      'Read from Dee’s computer just now. 2 files, 12 KB. You can read it here; nothing you do changes it. 2 more files aren’t shown yet.',
    ),
    said,
  );
  assert.deepEqual(page.text('#home table th'), ['File', 'Size', 'Changed']);
  assert.ok(page.text('#home td').includes('logo.png not shown: a picture or other binary file'));
  const pre = page.all('#home pre')[0];
  assert.equal(pre.attributes['aria-label'], 'README.md');
  assert.equal(pre.textContent, '# Plotter <script>x</script>\n');
  assert.equal(page.all('#home pre script').length, 0);
  const open_ = page.all('#home table a').find((a) => a.attributes['aria-current'] === 'page');
  assert.equal(open_?.textContent, 'README.md');
  const other = await open(`${AT}${code}&file=lib%2Fgcode.mjs`, answers());
  assert.equal(other.all('#home pre')[0].textContent, 'export {};\n');
});

// A refusal is said in the words its computer wrote, a sentence; nothing
// else is drawn. Planted, watched failing: code-view.js drawing a fixed
// sentence in place of the refusal's.
test('a lend’s code that can’t be read says why in its computer’s words', async () => {
  const away =
    "Dee's computer didn't answer, so it may be off. The code is read from that computer while it's on: try again then.";
  const page = await open(
    `${AT}${code}`,
    answers({ [`GET ${ROUTE}`]: { status: 502, body: { error: away, kind: 'away' } } }),
  );
  assert.ok(page.text('#home p.bad').includes(away), page.text().join('\n'));
  assert.equal(page.all('#home table').length, 0);
});

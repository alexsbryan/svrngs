// The borrower's side of the home page, with no browser (twin.mjs,
// harness 5): a library's link pasted into the box that takes a group's
// link is kept, nothing asked, and what it opens is on the page from then
// on (home/page/join.js JOIN and BORROWED, join-form.js `Lent`; svrn-docs
// rings/current/LENDING_CLUB_BORROW.md, "What the borrower does" 1 to 4,
// B7). `POST /join`'s row and `GET /join`'s rows are recorded in the shape
// home.rs `row` writes; tests/door/borrow.rs
// `the_home_page_keeps_a_pasted_link_and_lists_it` and
// `the_home_page_removes_a_kept_link_and_its_stopped_mark` hold the node's
// half.
//
// Plants, watched failing in join.js, then put back, named in the commits
// that brought these laws: a pasted borrow link treated as a group's; a
// Remove that asks nothing of the node.

import assert from 'node:assert/strict';
import { test } from 'node:test';
import { open, words } from './twin.mjs';

const AT = 'http://svrngs.localhost:4000';
const BO = 'b2'.repeat(32);
const LABEL = 'a'.repeat(52) + 'mdl';
const LINK = 'svrngs://borrow/tok3n?lend=model&from=Elm+Street+Library&to=Film+Club';
const ROW = [LABEL, 'model', 'Elm Street Library', 'Film Club', null];
const SAYS = 'model, lent to “Film Club” by “Elm Street Library”.';
const STOPPED =
  'The library this link names, “Elm Street Library”, does not take it for “Film Club”: it was stopped, or never lent. Ask them for a new link.';

// Bo's computer, in no group, keeping `kept.rows`; each answer replaced by `more`.
const bo = (kept, more = {}) => ({
  'GET /v1/groups': { groups: [], key: BO },
  'GET /join': () => kept.rows,
  'GET /run': { rows: [], lending: false },
  'GET /running': { rows: [] },
  'GET /update': { state: 'current' },
  'GET /v1/play': [],
  'GET /v1/room': [],
  ...more,
});
const borrowed = (page) => page.all('#borrowed')[0];

for (const layout of ['/', '/?ui=a'])
  test(`a borrow link pasted is kept, nothing asked, and opens from the page after (${layout})`, async () => {
    const kept = { rows: [] };
    const page = await open(
      `${AT}${layout}`,
      bo(kept, {
        'POST /join': ({ link }) => {
          assert.equal(link, LINK);
          kept.rows = [ROW];
          return ROW;
        },
      }),
    );
    assert.equal(borrowed(page), undefined, 'nothing drawn while no link is kept');
    if (layout === '/') await page.press('a', 'Join a group');
    await page.type('input[name=link]', ` ${LINK} `);
    const asked = page.asked.filter(([, path]) => path.startsWith('/join'));
    assert.deepEqual(
      asked.map(([method, path, body]) => [method, path, body]),
      [
        ['GET', '/join', undefined],
        ['POST', '/join', { link: LINK }],
        ['GET', '/join', undefined],
      ],
      'kept as pasted; never asked of as a group’s link',
    );
    const join = words(page.all('#join')[0]);
    const buttons = page.all('#join button').map(words);
    assert.ok(!buttons.some((b) => b.startsWith('Join')), `no Join asked: ${buttons}`);
    assert.ok(
      join.includes(
        `${SAYS} Open it below. Anyone with the link can use model as “Film Club”: pass it only to your group.`,
      ),
      join,
    );
    assert.equal(page.all('input[name=link]')[0].value, '', 'the box is empty again');
    if (layout === '/') await page.press('a', 'Groups');
    assert.equal(words(borrowed(page).querySelector('ul')), `${SAYS} Open model Remove`);
    await page.press('#borrowed a', 'Open model');
    assert.deepEqual(page.went.at(-1), ['link', `/to?lend=${LABEL}`, '_blank']);
    assert.deepEqual(page.unanswered, []);
  });

test('a link its library stopped says so in its Open’s place, pasted or listed', async () => {
  const stopped = [...ROW.slice(0, 4), STOPPED];
  const kept = { rows: [stopped] };
  const page = await open(`${AT}/?ui=a`, bo(kept, { 'POST /join': () => stopped }));
  assert.equal(words(borrowed(page).querySelector('ul')), `${STOPPED} Remove`);
  assert.deepEqual(page.all('#borrowed a'), [], 'nothing to open');
  await page.type('input[name=link]', LINK);
  assert.equal(words(page.all('#join p')[1]), STOPPED);
  assert.equal(page.asked.filter(([m, p]) => m === 'GET' && p.startsWith('/join?')).length, 0);
});

test('a link that could not be kept is said below the box, in the node’s words', async () => {
  const why =
    'This computer could not keep a link a library sent (disk full). Paste the link again.';
  const page = await open(
    `${AT}/?ui=a`,
    bo({ rows: [] }, { 'POST /join': { status: 500, body: { error: why } } }),
  );
  await page.type('input[name=link]', LINK);
  assert.equal(words(page.all('#join p')[1]), why);
  assert.equal(borrowed(page), undefined);
});

test('the list names each Open, shows no key, pass, address or other group, and holds at the large fixture', async () => {
  const many = Array.from({ length: 40 }, (_, i) => [
    `${'b'.repeat(52)}${String(i).padStart(3, '0')}`,
    `thing${i}`,
    'Elm Street Library',
    'Film Club',
    null,
  ]);
  const outside = async (rows) => {
    const page = await open(`${AT}/?ui=a`, bo({ rows }));
    const all = borrowed(page);
    return [
      page,
      words(all)
        .replace(words(all.querySelector('ul')), '')
        .trim(),
    ];
  };
  const [one] = await outside([ROW]);
  const [page, said] = await outside(many);
  assert.equal(said, (await outside([ROW]))[1]);
  assert.equal(said, 'Lent to your group');
  const links = page.all('#borrowed a');
  assert.equal(links.length, 40);
  const removes = page.all('#borrowed button');
  assert.equal(removes.length, 40);
  for (const [i, a] of links.entries()) {
    assert.equal(words(a), `Open thing${i}`);
    assert.equal(words(removes[i]), 'Remove');
    assert.equal(removes[i].attributes['aria-label'], `Remove thing${i}, lent to Film Club`);
    assert.equal(removes[i].attributes.type, 'button');
    const by = page.document.getElementById(a.attributes['aria-describedby']);
    assert.equal(words(by), `thing${i}, lent to “Film Club” by “Elm Street Library”.`);
  }
  const shown = words(borrowed(one));
  for (const never of [BO, LABEL, 'key', 'pass', 'localhost', '://', 'Waller'])
    assert.ok(!shown.toLowerCase().includes(never.toLowerCase()), `${never}: ${shown}`);
});

test('Remove takes a kept link off this computer, working or stopped, and the row goes at once', async () => {
  const waller = [`${'c'.repeat(52)}mdl`, 'model', 'Elm Street Library', 'Waller Block', STOPPED];
  const kept = { rows: [ROW, waller] };
  const page = await open(
    `${AT}/?ui=a`,
    bo(kept, {
      'POST /join': ({ remove }) => {
        kept.rows = kept.rows.filter(([label]) => label !== remove);
        return kept.rows;
      },
    }),
  );
  const names = page.all('#borrowed button').map((b) => b.attributes['aria-label']);
  assert.deepEqual(names, [
    'Remove model, lent to Film Club',
    'Remove model, lent to Waller Block',
  ]);
  const reads = page.asked.length;
  await page.press('#borrowed button', 'Remove');
  assert.deepEqual(
    page.asked.slice(reads),
    [['POST', '/join', { remove: LABEL }]],
    'nothing else asked',
  );
  assert.equal(words(borrowed(page).querySelector('ul')), `${STOPPED} Remove`);
  assert.deepEqual(kept.rows, [waller], 'its link no longer kept');
  await page.press('#borrowed button', 'Remove');
  assert.equal(borrowed(page), undefined, 'the last one removed, nothing is drawn');
  assert.deepEqual(kept.rows, []);
  assert.deepEqual(page.unanswered, []);
});

test('a link that could not be removed stays listed, and why is said below the list', async () => {
  const why =
    'This computer could not remove a link a library sent (disk full). Press Remove again.';
  const page = await open(
    `${AT}/?ui=a`,
    bo({ rows: [ROW] }, { 'POST /join': { status: 500, body: { error: why } } }),
  );
  await page.press('#borrowed button', 'Remove');
  assert.equal(words(borrowed(page).querySelector('ul')), `${SAYS} Open model Remove`);
  assert.equal(words(page.all('#borrowed p')[0]), why);
});

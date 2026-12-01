// "Join a group from a link" as a person sees it on the home page
// (crates/svrngs-node/src/home/page/join-form.js `JoinForm`), drawn over
// twin.mjs with no browser: while the link is asked of the computer that
// sent it, the page says so; a link that names whom it joins as (a
// device's own link, home.rs `join`'s answer `[group, person]`) asks no
// name, its button naming both; a link that names nobody asks one.
// home-join.test.mjs holds JOIN's steps as data; this holds what is drawn.
//
// Plants, each watched failing in join.js or join-form.js, then put back:
// named in the commit that brought these laws.

import assert from 'node:assert/strict';
import { test } from 'node:test';
import { open, shown, words } from './twin.mjs';

const AT = 'http://svrngs.localhost:4000';
const ADA = 'a1'.repeat(32);
const LINK = 'svrngs://join/TRIP';
const asked = `GET /join?${new URLSearchParams({ link: LINK })}`;
// A computer in no group, so the join form is on the page's first screen.
const alone = (more) => ({
  'GET /v1/groups': { groups: [], key: ADA },
  'GET /lent': { lent: [], signing: [], readers: {} },
  'GET /reaching': {},
  'GET /v1/room': [],
  'GET /v1/direct': { on: false, said: 'Direct connections are off for this WiFi.' },
  'GET /v1/play': [],
  'GET /update': { state: 'current' },
  ...more,
});
const join = (page) => page.all('#join')[0];
// Whether the name box is drawn for a person to see (`hidden` is HTML's).
const nameShown = (page) =>
  page
    .all('#join label')
    .filter((label) => words(label).startsWith('Your name in it'))
    .map((label) => label.attributes.hidden === undefined || label.attributes.hidden === false);

// Planted, watched failing: join.js `typed` asking with `why: ''`.
test('while a link is asked of the computer that sent it, the form says so', async () => {
  let answer;
  const page = await open(
    `${AT}/?ui=a`,
    alone({ [asked]: () => new Promise((give) => (answer = give)) }),
  );
  await page.type('#join input[name=link]', LINK);
  assert.ok(
    words(join(page)).includes('Asking the computer that sent it what it is for…'),
    words(join(page)),
  );
  answer(['Trip', null]);
  await page.settle();
  assert.ok(!words(join(page)).includes('Asking the computer'), words(join(page)));
});

// A device's link joins as the person who made it: no name is asked, and
// the button says whom. Planted, watched failing: join-form.js drawing the
// name box `hidden=${false}`.
test('a link that names whom it joins as asks no name, and its button says both', async () => {
  const page = await open(`${AT}/?ui=a`, alone({ [asked]: ['Trip', 'Sam'] }));
  await page.type('#join input[name=link]', LINK);
  assert.deepEqual(nameShown(page), [false]);
  assert.ok(page.all('#join button').map(words).includes('Join Trip as Sam'), shown(join(page)));
});

test('a link that names nobody asks a name, and the button takes it', async () => {
  const page = await open(`${AT}/?ui=a`, alone({ [asked]: ['Trip', null] }));
  await page.type('#join input[name=link]', LINK);
  assert.deepEqual(nameShown(page), [true]);
  assert.ok(page.all('#join button').map(words).includes('Join Trip'), words(join(page)));
  await page.type('#join input[name=person]', 'Bo');
  assert.ok(page.all('#join button').map(words).includes('Join Trip as Bo'), words(join(page)));
});

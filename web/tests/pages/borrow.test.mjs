// The librarian's row on the home page, with no browser (twin.mjs,
// harness 5): a lend's groups lent to by a link (home/page/lent-borrow.js,
// lend-change.js CHANGE; svrn-docs rings/current/LENDING_CLUB_BORROW.md,
// "What the librarian does" 1 to 4, B7). `GET /lent`'s `borrowing` and
// `POST /lent`'s `borrow` and `at-once` are recorded in the shapes home.rs
// `lent` and `borrowing` write; tests/door/borrow.rs
// `the_home_page_lends_stops_and_counts_each_group` holds the node's half.
//
// Plants, each watched failing in lent-borrow.js, then put back, named in
// the commit that brought these laws.

import assert from 'node:assert/strict';
import { test } from 'node:test';
import { open, words } from './twin.mjs';

const AT = 'http://svrngs.localhost:4000';
const [ADA, BO] = ['a1', 'b2'].map((k) => k.repeat(32));
const LINK = 'svrngs://borrow/tok3n?lend=model&from=Elm+Street+Library&to=Film+Club';
const FRESH = 'svrngs://borrow/fr3sh?lend=model&from=Elm+Street+Library&to=Waller+Block';
// The short of it, then, behind its "?", the example (ui/parts.js `More`).
const BEFORE = 'Anyone with the link can use model, with the same limits.';
const EXAMPLE =
  'Like a library: say a book club you’re not in wants model. Type Book club below, send them the link, and they use it as you lend it, never your files, your other programs, or who else borrows it. Stop it here any time.';

// A lend as /lent lists it (home.rs `lent`, door.rs `offered`), as
// again.test.mjs `lend` records it, lent from a port here.
const lend = (name) => ({
  key: ADA,
  name,
  kind: 'k',
  person: 'ada',
  group: null,
  origin: `http://${name}0lbl.localhost:4000/`,
  limit: null,
  using: 0,
  groups: ['house'],
  reads: [],
  version: 9,
  trusts: [],
});
const person = (name, key) => ({
  person: name,
  person_key: key,
  key,
  device: 'computer',
  joined: 'started',
});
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
// A group a key lets in, as home.rs `lent` lists it under `borrowing`.
const line = (name, used, at_once = null) => ({ name, at_once, used });

// Ada's computer lending `lent`, `held.borrowing` its borrowing groups,
// with `people` in house; each answer replaced by `more`.
const ada = (held, { lent = [lend('model')], people = [person('ada', ADA)], ...more } = {}) => ({
  'GET /v1/groups': { groups: [group], key: ADA },
  'GET /v1/rail/people?namespace=house': { people },
  'GET /v1/lends?namespace=house': {
    lent,
    unanswered: [],
    unheard: [],
    refused: [],
    older: [],
    shelf: [],
    changed: [],
  },
  'GET /publication?group=house': { published: false },
  'GET /lent': () => ({
    lent,
    signing: [],
    readers: {},
    headers: {},
    borrowing: { model: held.borrowing },
  }),
  'GET /reaching': {},
  'GET /v1/room': [],
  'GET /v1/direct': { on: false, said: 'Direct connections are off for this WiFi.' },
  'GET /v1/play': [],
  'GET /update': { state: 'current' },
  ...more,
});
// The model's own page (grouped.js `lendShown`), where its settings are,
// and its groups' lines.
const home = (answers) => open(`${AT}/?view=computer&lend=model`, answers);
const row = (page) => page.all('#lent')[0];
const lines = (page) =>
  row(page)
    .querySelector('ul')
    ?.childNodes.filter((kid) => kid.localName === 'li') ?? [];
const posted = (page) =>
  page.asked
    .filter(([method, path]) => method === 'POST' && path === '/lent')
    .map(([, , body]) => body.to);

test('Lend to a group says what they can and cannot do first, then gives the link to copy', async () => {
  const held = { borrowing: [] };
  const page = await home(
    ada(held, {
      'POST /lent': ({ to }) => {
        held.borrowing = [line(to.borrow[0], [0, 0, null])];
        return { to: to.borrow[0], stop: false, stopped: null, link: LINK };
      },
    }),
  );
  const before = words(row(page));
  assert.ok(before.includes(BEFORE), before);
  // Planted, watched failing: lent-borrow.js at 75697d7c5, the whole
  // example in the line.
  const more = page.all('[popover]').find((box) => box.attributes.id === 'link-model');
  assert.equal(words(more), `${EXAMPLE}Close`);
  assert.ok(!before.includes('svrngs://'), 'no link before anything is lent');
  await page.type('input[name=group]', 'Film Club');
  await page.type('input[name=library]', 'Elm Street Library');
  await page.press('button', 'Lend to a group');
  assert.deepEqual(posted(page), [{ borrow: ['Film Club', 'Elm Street Library', false] }]);
  const after = words(row(page));
  assert.ok(after.includes(`Send Film Club this link: ${LINK} Copy the link`), after);
  assert.ok(after.includes('Film Club: not used since svrngs last started here.'), after);
  assert.equal(page.all('input[name=group]')[0].value, '', 'the group’s name cleared once lent');
  assert.equal(
    page.all('input[name=library]')[0].value,
    'Elm Street Library',
    'the library’s kept for the next',
  );
  await page.press('button', 'Copy the link');
  assert.deepEqual(page.copied, [LINK]);
  assert.deepEqual(page.went, [], 'nothing reloaded');
});

test('each group’s line says its use and never whose; Stop asks once, then says what stopped', async () => {
  const held = { borrowing: [line('Film Club', [6, 0, 180]), line('Waller Block', [1, 1, 5], 2)] };
  const page = await home(
    ada(held, {
      'POST /lent': ({ to }) => {
        if (to['at-once']) return { status: 204 };
        const [name, from] = to.borrow;
        held.borrowing = held.borrowing.filter((kept) => kept.name !== name);
        if (from) held.borrowing.push(line(name, [0, 0, null]));
        return { to: name, stop: true, stopped: from ? 0 : 1, link: from ? FRESH : null };
      },
    }),
  );
  assert.deepEqual(
    lines(page).map((li) => words(li.childNodes.find((kid) => kid.localName === 'p'))),
    [
      'Film Club: used from 6 computers, last used 3 minutes ago.',
      'Waller Block: used from 1 computer, in use now, 2 computers at once at most.',
    ],
  );
  // B7: no computer's key, no address, on the row.
  const said = words(row(page));
  for (const shown of [ADA, BO, 'localhost', '127.0.0.1', '://'])
    assert.ok(!said.includes(shown), `${shown} on the row: ${said}`);
  // The limit, empty until the librarian fills it, then set.
  const boxes = lines(page).map((li) => li.querySelector('input'));
  assert.deepEqual(
    boxes.map((box) => box.value),
    ['', '2'],
  );
  await page.type('#lent .links li input', 'two');
  await page.press('#lent .links li button', 'Set');
  assert.ok(words(row(page)).includes('Say how many computers: 1 or more, or none for no limit.'));
  await page.type('#lent .links li input', '3');
  await page.press('#lent .links li button', 'Set');
  // Stop is asked inside its own fold, and only Yes sends it.
  const [stop] = lines(page)[0].childNodes.filter((kid) => kid.localName === 'details');
  assert.equal(words(stop.querySelector('summary')), 'Stop lending');
  assert.ok(
    words(stop).includes(
      'Stop lending model to Film Club? Their link stops working, and any answer open under it ends.',
    ),
  );
  await page.press('#lent .links li details button', 'Yes, stop lending');
  assert.deepEqual(posted(page), [
    { 'at-once': ['Film Club', 3] },
    { borrow: ['Film Club', null, true] },
  ]);
  assert.ok(
    words(row(page)).includes(
      'Film Club can no longer use model. 1 answer was stopped. Waller Block is unaffected.',
    ),
    words(row(page)),
  );
  assert.deepEqual(
    lines(page).map((li) => words(li).split(':')[0]),
    ['Waller Block'],
  );
  await page.type('input[name=library]', 'Elm Street Library');
  await page.press('#lent .links li button', 'New link');
  assert.deepEqual(posted(page)[2], { borrow: ['Waller Block', 'Elm Street Library', true] });
  assert.ok(
    words(row(page)).includes(
      `Waller Block’s old link no longer works. No answer was open. Send Waller Block this link: ${FRESH}`,
    ),
    words(row(page)),
  );
  assert.deepEqual(page.went, [], 'nothing reloaded');
});

// Each control's name, as a screen reader is given it: its label, else
// its words.
const named = (el) => el.attributes['aria-label'] ?? words(el);

test('every control of a group’s line is named, and names its group', async () => {
  const held = { borrowing: [line('Film Club', [6, 0, 180]), line('Waller Block', [1, 1, 5])] };
  const page = await home(ada(held));
  // Each tag in turn, in the order a reader meets it.
  const controls = (li) =>
    ['button', 'summary', 'label'].flatMap((tag) => page.all(tag).filter((el) => within(el, li)));
  const names = lines(page).map((li) => controls(li).map(named));
  assert.deepEqual(names, [
    [
      'Set how many computers Film Club may use it from at once',
      'Yes, stop lending',
      'New link for Film Club',
      'Stop lending to Film Club',
      'At once:',
    ],
    [
      'Set how many computers Waller Block may use it from at once',
      'Yes, stop lending',
      'New link for Waller Block',
      'Stop lending to Waller Block',
      'At once:',
    ],
  ]);
  // Each box is inside its words, the form's two and each line's.
  const boxes = page
    .all('#lent input')
    .filter((box) => within(box, row(page)) && box.attributes.type !== 'checkbox');
  assert.ok(boxes.length >= 4, `${boxes.length} boxes`);
  for (const box of boxes)
    assert.ok(box.parentNode.localName === 'label' && words(box.parentNode), named(box));
  // A line's box says At once, short, as twelve lines are read down the
  // page; its name says whose (the operator, 2026-12-05: flex to scale).
  // Planted, watched failing: lent-borrow.js at 75697d7c5.
  const atOnce = boxes.filter((box) => lines(page).some((li) => within(box, li))).map(named);
  assert.deepEqual(atOnce, [
    'Computers Film Club may use it from at once',
    'Computers Waller Block may use it from at once',
  ]);
  const form = boxes
    .filter((box) => ['group', 'library'].includes(box.attributes.name))
    .map((box) => words(box.parentNode));
  assert.deepEqual(form, [
    'The group’s name:',
    'Your name or your library’s, as they will see it:',
  ]);
});

// Friction found reading v1.14.0 to this build: nothing said the block is
// for a group its lender is not in. Planted, watched failing: the button
// posting whatever name is typed.
test('a group this computer is in is sent to its box above, and no link is made', async () => {
  const page = await home(ada({ borrowing: [] }));
  await page.type('input[name=group]', ' House ');
  await page.type('input[name=library]', 'Ada');
  await page.press('button', 'Lend to a group');
  assert.deepEqual(posted(page), [], 'a link was made for a group this computer is in');
  const said =
    'You’re in house on this computer. To lend model to it, check house under “Who can open it”, above, and press Save who can open this. A link is for a group you’re not in.';
  assert.ok(words(row(page)).includes(said), words(row(page)));
});

// A lend made before its chat was a send (home.rs `lent`, `unsent`): the
// row says apps can't send to it yet, never that its borrowers can't, and
// one button, described by those words, posts its lender's yes; the links
// are not made again. Planted, watched failing: the row saying nothing of
// `unsent`; the row saying people who borrow it by a link can't send.
test('a lend apps can’t send to yet says so, and one button allows it', async () => {
  const held = {
    borrowing: [{ ...line('Film Club', [1, 0, 60]), unsent: ['POST /v1/chat/completions'] }],
  };
  const page = await home(
    ada(held, {
      'POST /lent': () => {
        held.borrowing = [line('Film Club', [1, 0, 60])];
        return null;
      },
    }),
  );
  const waits =
    'Apps your friends open can’t send to model at /v1/chat/completions yet. If you let them, they can, each only after the friend who opened it says yes. The links you’ve given out stay the same.';
  assert.ok(words(row(page)).includes(waits), words(row(page)));
  assert.ok(!words(row(page)).includes('by a link can'), words(row(page)));
  const button = page.all('button').find((b) => words(b) === 'Let them send');
  const described = page
    .all('p')
    .find((p) => p.attributes.id === button.attributes['aria-describedby']);
  assert.equal(words(described), waits);
  await page.press('button', 'Let them send');
  assert.deepEqual(posted(page), ['sends']);
  assert.ok(!words(row(page)).includes('can’t send to model'), words(row(page)));
  assert.ok(words(row(page)).includes('Film Club: used from 1 computer'), 'its line is kept');
});

const within = (el, root) => (!el ? false : el === root ? true : within(el.parentNode, root));

// The door opens a lend that gives each person an amount only to a person in a group (door.rs `forward`), so the
// page never says a link has "the same limits" there. Planted, watched failing: the one sentence for every lend.
test('a lend that gives each person an amount says a link can’t open it yet', async () => {
  const allowance = { measure: 'http-body-out', per_person: 10e9, reset: 'explicit' };
  const measured = { can: [], readings: [], conditions: [], set: [allowance] };
  const page = await home(ada({ borrowing: [] }, { lent: [{ ...lend('model'), measured }] }));
  const said = words(row(page));
  assert.ok(!said.includes(BEFORE), said);
  const wants =
    'A link opens model only once you take away what you give each person: a link doesn’t say who is using it.';
  assert.ok(said.includes(wants), said);
});

test('at the large fixture, the row’s words outside its list of groups do not grow with it', async () => {
  const people = Array.from({ length: 28 }, (_, i) => person(`p${i}`, String(i).padStart(64, '0')));
  const lent = [lend('model'), ...Array.from({ length: 39 }, (_, i) => lend(`thing${i}`))];
  const outside = async (groups) => {
    const page = await home(ada({ borrowing: groups }, { lent, people }));
    const all = words(row(page));
    return all.replace(words(row(page).querySelector('ul')), '');
  };
  const one = await outside([line('Film Club', [6, 0, 180])]);
  const many = await outside(
    Array.from({ length: 28 }, (_, i) => line(`Group ${i}`, [i, 0, 60 * i])),
  );
  assert.ok(one.includes(BEFORE), one);
  assert.equal(many, one);
});

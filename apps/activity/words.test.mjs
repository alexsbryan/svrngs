// SPDX-License-Identifier: AGPL-3.0-or-later
// The page's words: every row's two sentences, and that what the page says
// outside its lists does not grow with the people and lends in them.
import assert from 'node:assert/strict';
import test from 'node:test';
import { STATUS } from '../../crates/svrngs-node/src/home/contract.js';
import { KEPT, fold, parse, start } from './feed.mjs';
import { none } from './names.mjs';
import { LIVE, RECORDED, all, change, size, time } from './words.mjs';

const ana = { name: 'Ana', key: 'k1ana' };
const cy = { name: 'Cy', key: 'k1cy' };
// As the feed names them: a group by its id, and a lend this computer asks by its label.
const HOUSE = 'f15cb92ae0af6d8ce791aece958a434c422e78655edd56955768f9a533606c14';
const MODEL = '6mhk2n01ugkxw5959t5n4w8l9jf4ztcamqq2kl1ctsp2qf28wj7t9m7f0djg91';
const names = { groups: new Map([[HOUSE, 'House']]), lends: new Map([[MODEL, 'model']]) };

function began(fields = {}) {
  return JSON.stringify({
    id: 12,
    at: '2026-12-03T19:04:05.123Z',
    direction: 'asked-of-you',
    person: ana,
    group: HOUSE,
    lend: 'trees',
    state: 'began',
    path: 'direct',
    ...fields,
  });
}

function ended(fields = {}) {
  const answered = fields.outcome === undefined ? { outcome: 'answered', status: 200 } : {};
  return began({ state: 'ended', ...answered, in: 412, out: 1203441, ms: 340, ...fields });
}

const asked = (fields) => ({ direction: 'you-asked', person: cy, lend: MODEL, ...fields });
const after = (lines) => lines.reduce((now, text) => fold(now, parse(text)), start());
/** The one row a line makes, as its two sentences, with the names known, or those given. */
function said(text, known = names) {
  const [row] = all(after([text]), known).rows;
  return `${row.lead} ${row.end}`;
}

test('sizes and lengths of time are said as people say them', () => {
  assert.deepEqual(
    [0, 1, 412, 999, 1000, 25412, 999_999, 1_203_441, 48_000_000, 3_200_000_000].map(size),
    [
      '0 bytes',
      '1 byte',
      '412 bytes',
      '999 bytes',
      '1.0 KB',
      '25 KB',
      '1.0 MB',
      '1.2 MB',
      '48 MB',
      '3.2 GB',
    ],
  );
  assert.deepEqual([0, 340, 999, 1000, 1240, 9949, 9950, 59_400, 125_000, 3_840_000].map(time), [
    '0 ms',
    '340 ms',
    '999 ms',
    '1.0 s',
    '1.2 s',
    '9.9 s',
    '10 s',
    '59 s',
    '2 min 5 s',
    '1 h 4 min',
  ]);
});

test('an ask of you says who asked what, and how it stands', () => {
  assert.equal(said(began()), 'Ana asked your trees, lent to House. Running, direct.');
  assert.equal(
    said(ended()),
    'Ana asked your trees, lent to House. Answered: 412 bytes in, 1.2 MB out, 340 ms, direct.',
  );
  assert.equal(
    said(ended({ group: undefined, in: 0, path: 'relayed' })),
    'Ana asked your trees. Answered: 1.2 MB out, 340 ms, relayed.',
  );
  assert.equal(
    said(ended({ status: 404, in: 0, out: 14, ms: 4 })),
    'Ana asked your trees, lent to House. Answered with status 404: 14 bytes out, 4 ms, direct.',
  );
  assert.equal(
    said(ended({ outcome: 'cut', ms: 12_300 })),
    'Ana asked your trees, lent to House. Cut off before it finished: 412 bytes in, 1.2 MB out, 12 s, direct.',
  );
  assert.equal(
    said(began({ person: null, group: undefined })),
    'Someone this computer does not know asked your trees. Running, direct.',
  );
});

test('an ask you made says whose lend, and what came of it', () => {
  assert.equal(
    said(ended(asked({ outcome: 'unreached', why: 'asleep', in: 0, out: 0, ms: 10_000 }))),
    "You asked Cy's model, lent to House. Cy's computer is asleep. Waited 10 s.",
  );
  assert.equal(
    said(ended(asked({ in: 48_000, out: 2100, ms: 2400, path: 'unknown' }))),
    "You asked Cy's model, lent to House. Answered: 48 KB in, 2.1 KB out, 2.4 s, path not known.",
  );
  assert.equal(
    said(began(asked({ person: null }))),
    'You asked model, lent to House by someone this computer does not know. Running, direct.',
  );
  assert.equal(
    said(began(asked({ person: null, group: undefined }))),
    'You asked model, lent by someone this computer does not know. Running, direct.',
  );
});

test('a group is said by its name and a lend you asked by its name, in both lists', () => {
  // Each name is what this computer was told, whatever the id or label beside it.
  const other = { groups: new Map([[HOUSE, 'Workshop']]), lends: new Map([[MODEL, 'camera']]) };
  assert.equal(said(began(), other), 'Ana asked your trees, lent to Workshop. Running, direct.');
  assert.equal(
    said(began(asked()), other),
    "You asked Cy's camera, lent to Workshop. Running, direct.",
  );
  assert.equal(
    said(began(asked({ person: null })), other),
    'You asked camera, lent to Workshop by someone this computer does not know. Running, direct.',
  );
});

test('a group or a lend with no name known is said without one, never by its id or label', () => {
  const group = { groups: names.groups, lends: new Map() };
  const lend = { groups: new Map(), lends: names.lends };
  // An ask of you: the lend's name is the feed's own, and the group is left out.
  assert.equal(said(began(), none()), 'Ana asked your trees. Running, direct.');
  // An ask you made, with neither known, then with each alone.
  assert.equal(said(began(asked()), none()), "You asked one of Cy's lends. Running, direct.");
  assert.equal(
    said(began(asked()), group),
    "You asked one of Cy's lends, lent to House. Running, direct.",
  );
  assert.equal(said(began(asked()), lend), "You asked Cy's model. Running, direct.");
  assert.equal(
    said(began(asked({ person: null })), none()),
    'You asked a lend, lent by someone this computer does not know. Running, direct.',
  );
  assert.equal(
    said(began(asked({ person: null })), group),
    'You asked a lend, lent to House by someone this computer does not know. Running, direct.',
  );
  // A run of them reads the same way.
  const polls = [0, 1, 2].map((id) => ended(asked({ id, in: 14, out: 0, ms: 100 })));
  const [run] = all(after(polls), none()).rows;
  assert.equal(run.lead, "You asked one of Cy's lends 3 times in 100 ms.");
  assert.equal(
    all(after(polls), group).rows[0].lead,
    "You asked one of Cy's lends, lent to House, 3 times in 100 ms.",
  );

  // Nothing the page is sent holds an id, a label, or a person's key, with names known or not.
  const lines = [began(), ended(asked({ id: 1 })), ...polls, began({ id: 7, person: null })];
  for (const known of [none(), group, lend, names]) {
    for (const message of [all(after(lines), known), change(after(lines), known)]) {
      const sent = JSON.stringify(message);
      for (const word of [HOUSE, MODEL, ana.key, cy.key]) assert.equal(sent.includes(word), false);
    }
  }
});

test('asks fold by what the feed says of them, never by what they are called', () => {
  const RADIO = 'p555h9prv3pkfvczmrm9cwtqwzfu2hg6213f5z09pa52bshj0rbah9hmlm2j4g';
  const SHED = '0a'.repeat(32);
  const lines = [
    ended(asked({ id: 0 })),
    ended(asked({ id: 1, lend: RADIO })),
    ended(asked({ id: 2, lend: RADIO, group: SHED })),
  ];
  // With no name known the three read alike, and are still three rows.
  const bare = all(after(lines), none()).rows;
  assert.deepEqual(
    bare.map((row) => [row.times, row.lead]),
    [1, 1, 1].map((times) => [times, "You asked one of Cy's lends."]),
  );
  // Two lends and two groups called the same are still not one.
  const twins = {
    groups: new Map([HOUSE, SHED].map((id) => [id, 'House'])),
    lends: new Map([MODEL, RADIO].map((at) => [at, 'model'])),
  };
  assert.deepEqual(
    all(after(lines), twins).rows.map((row) => [row.times, row.lead]),
    [1, 1, 1].map((times) => [times, "You asked Cy's model, lent to House."]),
  );
});

test('a path that is not known is said so, never guessed', () => {
  assert.match(said(began({ path: 'unknown' })), /Running, path not known\.$/);
  assert.match(said(ended({ path: 'unknown' })), /340 ms, path not known\.$/);
});

test('every refusal says what stopped it, to the lender and to the asker', () => {
  const here = (refusal) => all(after([ended({ outcome: 'refused', refusal })])).rows[0].end;
  const there = (refusal, person = cy) =>
    all(after([ended(asked({ outcome: 'refused', refusal, person }))])).rows[0].end;
  // The contract's words, each said: the door's, a word it never feeds as svrngs gave it, and one added later.
  const words = [...Object.keys(STATUS), 'a-word-added-later'];
  assert.deepEqual(words.map(here), [
    'Refused: the program you lend it from did not answer.',
    'Refused: their pass does not open it now.',
    'Refused: their pass was not accepted, for its time, its app, or a removal.',
    'Refused: it is not open to them.',
    'Refused: you lend nothing by that name.',
    'Refused: it does not answer at that address.',
    'Refused: as many people as its limit allows were using it.',
    'Refused: this computer could not read its own records.',
    'Refused: you have not said yes to the app that asked.',
    'Refused: you stopped the app that asked.',
    'Refused: they were removed from the group.',
    'Refused: their visit has ended.',
    'Refused: the app that asked has reached its limit for now.',
    'Refused: this computer has used its share of the relay, so a large answer waits.',
    'Refused: you are using it yourself for now.',
    'Refused: you keep that address back.',
    'Refused: svrngs said “gone”.',
    'Refused: svrngs said “unproven”.',
    'Refused: svrngs said “room”.',
    'Refused: svrngs said “unheld”.',
    'Refused: svrngs said “older”.',
    'Refused: svrngs said “unsaved”.',
    'Refused: svrngs said “a-word-added-later”.',
  ]);
  assert.deepEqual(
    words.map((refusal) => there(refusal)),
    [
      "Refused: Cy's computer, or the program it lends, did not answer.",
      'Refused: your pass does not open it now.',
      'Refused: your pass was not accepted, for its time, its app, or a removal.',
      'Refused: it is not open to you.',
      'Refused: nothing is lent there by that name.',
      'Refused: it does not answer at that address.',
      'Refused: as many people as its limit allows are using it.',
      "Refused: Cy's computer could not read its own records.",
      'Refused: Cy has not said yes to the app that asked.',
      'Refused: Cy stopped the app that asked.',
      'Refused: you were removed from the group.',
      'Refused: your visit has ended.',
      'Refused: the app that asked has reached its limit for now.',
      "Refused: Cy's computer has used its share of the relay, so a large answer waits.",
      'Refused: Cy is using it for now.',
      'Refused: Cy keeps that address back.',
      'Refused: svrngs said “gone”.',
      'Refused: svrngs said “unproven”.',
      'Refused: svrngs said “room”.',
      'Refused: svrngs said “unheld”.',
      'Refused: svrngs said “older”.',
      'Refused: svrngs said “unsaved”.',
      'Refused: svrngs said “a-word-added-later”.',
    ],
  );
  assert.equal(
    there('away', null),
    "Refused: the lender's computer, or the program it lends, did not answer.",
  );
  assert.equal(there('using', null), 'Refused: the lender is using it for now.');
});

test('every way of not reaching a computer is a sentence about that computer', () => {
  const unreached = (why, person = cy) =>
    all(after([ended(asked({ outcome: 'unreached', why, person, ms: 1500 }))])).rows[0].end;
  assert.deepEqual(
    ['no-path', 'not-admitted', 'asleep', 'late', 'failed', 'later'].map((why) => unreached(why)),
    [
      "No way to Cy's computer was found. Waited 1.5 s.",
      "Cy's computer did not let this one in. Waited 1.5 s.",
      "Cy's computer is asleep. Waited 1.5 s.",
      "Cy's computer is on, but its answer took too long. Waited 1.5 s.",
      "The ask did not get through to Cy's computer. Waited 1.5 s.",
      "The ask did not get through to Cy's computer, “later”. Waited 1.5 s.",
    ],
  );
  assert.equal(unreached('asleep', null), "The lender's computer is asleep. Waited 1.5 s.");
});

test('each row says how it stands in one word, which its sentences say too', () => {
  const state = after([
    began({ id: 1 }),
    ended({ id: 2 }),
    ended({ id: 3, outcome: 'refused', refusal: 'closed' }),
    ended({ id: 4, outcome: 'cut' }),
    ended({ id: 5, outcome: 'unreached', why: 'failed' }),
    '{"missed":1}',
  ]);
  const rows = all(state).rows.filter((row) => row.list === 'asked-of-you');
  assert.deepEqual(
    rows.map((row) => row.stands),
    ['running', 'answered', 'refused', 'cut', 'unreached', 'missed'],
  );
  assert.deepEqual(
    rows.map((row) => row.at),
    [...Array(5).fill('2026-12-03T19:04:05.123Z'), null],
  );
});

test('missed updates are said in both lists, and that rows near them may be wrong', () => {
  const { rows } = all(after([began(), '{"missed":14}']));
  const missed = rows.filter((row) => row.stands === 'missed');
  assert.deepEqual(
    missed.map((row) => row.list),
    ['asked-of-you', 'you-asked'],
  );
  assert.equal(
    `${missed[0].lead} ${missed[0].end}`,
    'This program fell behind here and missed 14 updates from svrngs. Asks near here may not be shown, or may still say running.',
  );
  assert.match(all(after(['{"missed":1}'])).rows[0].lead, /missed 1 update from svrngs\.$/);
});

test('each list says its count, and a line that could not be read is said', () => {
  const none = all(start());
  assert.deepEqual(none.counts, {
    'asked-of-you': 'No one has asked this computer yet.',
    'you-asked': 'This computer has asked no one yet.',
  });
  assert.deepEqual(none.notes, []);
  assert.deepEqual(none.capped, { 'asked-of-you': null, 'you-asked': null });

  const some = all(after([began({ id: 1 }), began({ id: 2 }), ended({ id: 2 }), 'nothing']));
  assert.equal(some.counts['asked-of-you'], '2 asks, 1 running.');
  assert.deepEqual(some.notes, [
    '1 line of the feed could not be read, so it is not shown. The terminal running this program says why.',
  ]);
  const more = all(after([ended(asked()), 'nothing', '{}']));
  assert.equal(more.counts['you-asked'], '1 ask, none running.');
  assert.deepEqual(more.notes, [
    '2 lines of the feed could not be read, so they are not shown. The terminal running this program says why.',
  ]);
});

test('a list past what it keeps says so, in asks, with how many it let go', () => {
  const lines = [];
  for (let id = 1; id <= KEPT + 1; id++) lines.push(ended({ id, lend: `lend-${id}` }));
  const one = after(lines);
  assert.equal(
    all(one).capped['asked-of-you'],
    `The newest ${KEPT} asks are shown. 1 older ask is no longer on this page.`,
  );
  assert.equal(all(one).capped['you-asked'], null);
  assert.equal(all(one).rows.length, KEPT);
  assert.deepEqual(change(one).gone, [{ list: 'asked-of-you', n: 1 }]);
  const two = fold(one, parse(ended({ id: KEPT + 2 })));
  assert.match(all(two).capped['asked-of-you'], /2 older asks are no longer on this page\.$/);

  // Asks that fold into one row are still counted one by one.
  const alike = [];
  for (let id = 1; id <= KEPT + 5; id++) alike.push(ended({ id }));
  const run = all(after(alike));
  assert.equal(run.rows.length, 1);
  assert.equal(run.rows[0].times, KEPT);
  assert.match(run.capped['asked-of-you'], /^The newest 200 asks are shown\. 5 older asks are /);
});

test('a change carries only the rows the last line touched', () => {
  const state = after([began({ id: 1 }), began({ id: 2 }), ended({ id: 1 })]);
  const { rows, gone } = change(state);
  assert.deepEqual(gone, []);
  assert.deepEqual(
    rows.map((row) => [row.list, row.n, row.stands]),
    [['asked-of-you', 1, 'answered']],
  );
  assert.deepEqual(change(fold(state, parse('nothing'))).rows, []);
});

test('a run says how many times, over how long, how each ended, and what moved in all', () => {
  const at = (seconds) => `2026-12-03T19:04:${String(seconds).padStart(2, '0')}.000Z`;
  const polls = (fields) =>
    [0, 1, 2].map((id) => ended({ id, at: at(id), in: 0, out: 14, ms: 100, ...fields }));
  const run = (lines) => {
    const { rows } = all(after(lines), names);
    assert.equal(rows.length, 1);
    return rows[0];
  };
  const said = (lines) => `${run(lines).lead} ${run(lines).end}`;

  // From the first one's start to the last one's end: 2 s and 100 ms.
  assert.equal(
    said(polls({ status: 404 })),
    'Ana asked your trees, lent to House, 3 times in 2.1 s. Answered with status 404 each time: a total of 42 bytes out, direct.',
  );
  assert.equal(
    said(polls({ group: undefined, in: 500, out: 400_000, path: 'relayed' })),
    'Ana asked your trees 3 times in 2.1 s. Answered each time: a total of 1.5 KB in, 1.2 MB out, relayed.',
  );
  assert.equal(
    said(polls(asked({ group: undefined, status: 404, in: 14, out: 0, path: 'unknown' }))),
    "You asked Cy's model 3 times in 2.1 s. Answered with status 404 each time: a total of 42 bytes in, path not known.",
  );
  assert.equal(
    said(polls(asked({ person: null }))),
    'You asked model, lent to House by someone this computer does not know, 3 times in 2.1 s. Answered each time: a total of 42 bytes out, direct.',
  );
  assert.equal(
    said(polls({ person: null, group: undefined, in: 0, out: 0 })),
    'Someone this computer does not know asked your trees 3 times in 2.1 s. Answered each time: direct.',
  );
  assert.equal(
    said(polls({ outcome: 'refused', refusal: 'full' })),
    'Ana asked your trees, lent to House, 3 times in 2.1 s. Refused each time: as many people as its limit allows were using it.',
  );
  assert.equal(
    said(polls(asked({ outcome: 'refused', refusal: 'using' }))),
    "You asked Cy's model, lent to House, 3 times in 2.1 s. Refused each time: Cy is using it for now.",
  );
  assert.equal(
    said(polls({ outcome: 'cut', out: 2_000_000 })),
    'Ana asked your trees, lent to House, 3 times in 2.1 s. Cut off before it finished each time: a total of 6.0 MB out, direct.',
  );
  assert.equal(
    said(polls(asked({ outcome: 'unreached', why: 'asleep', out: 0, ms: 10_000 }))),
    "You asked Cy's model, lent to House, 3 times in 12 s. Cy's computer is asleep each time.",
  );

  const row = run(polls({ status: 404 }));
  assert.equal(row.times, 3);
  assert.equal(row.stands, 'answered');
  assert.equal(row.at, at(0));
});

test('under a run, each of its asks reads exactly as a row of one reads', () => {
  const lines = [1, 2, 3].map((id) => ended({ id, ms: 300 + id }));
  const [run] = all(after(lines)).rows;
  const alone = lines.map((text) => all(after([text])).rows[0]);
  assert.deepEqual(
    run.asks.map((ask) => [ask.at, ask.stands, ask.lead, ask.end]),
    alone.map((row) => [row.at, row.stands, row.lead, row.end]),
  );
  assert.deepEqual(
    run.asks.map((ask) => ask.n),
    [1, 2, 3],
  );
  assert.match(run.asks[2].end, /^Answered: 412 bytes in, 1\.2 MB out, 303 ms, direct\.$/);
  // A row of one says once, carries nothing under it, and is no run.
  assert.deepEqual(
    alone.map((row) => [row.times, row.asks, row.dropped]),
    Array(3).fill([1, [], []]),
  );
});

test('a change to a run carries only the asks newly under it, and those let go', () => {
  const one = after([ended({ id: 1 })]);
  const two = fold(one, parse(ended({ id: 2 })));
  const three = fold(two, parse(ended({ id: 3 })));
  // One ask becoming a run places both; a run growing places the new one.
  assert.deepEqual(
    change(two).rows.map((row) => [row.n, row.times, row.asks.map((ask) => ask.n)]),
    [[1, 2, [1, 2]]],
  );
  assert.deepEqual(
    change(three).rows.map((row) => [row.n, row.times, row.asks.map((ask) => ask.n)]),
    [[1, 3, [3]]],
  );
  // An end heard alone was never a row of its own on the page, so no row is gone.
  assert.deepEqual(change(three).gone, []);
  assert.equal(all(three).rows[0].asks.length, 3);

  const lines = [];
  for (let id = 1; id <= KEPT; id++) lines.push(ended({ id }));
  const over = fold(after(lines), parse(began({ id: KEPT + 1, lend: 'films' })));
  const [run, begun] = change(over).rows;
  assert.deepEqual([run.times, run.asks, run.dropped], [KEPT - 1, [], [1]]);
  assert.equal(begun.stands, 'running');
});

test('the counts above a list and in the picture are of asks, not of rows', () => {
  const state = after([ended({ id: 1 }), ended({ id: 2 }), ended({ id: 3 }), began({ id: 4 })]);
  const page = all(state);
  assert.equal(page.rows.length, 2);
  assert.equal(page.counts['asked-of-you'], '4 asks, 1 running.');
  assert.deepEqual(page.people, [{ name: 'Ana', tally: '4 asks, 1 running', running: true }]);
});

test('the picture has each person once, with their asks and whether one is running', () => {
  const state = after([
    began({ id: 1 }),
    ended({ id: 2 }),
    ended(asked({ id: 3 })),
    began({ id: 4, person: null }),
    began({ id: 5, person: { name: 'Bartholomew Fitzgerald-Okonkwo', key: 'k1long' } }),
  ]);
  assert.deepEqual(all(state).people, [
    { name: 'Ana', tally: '2 asks, 1 running', running: true },
    { name: 'Cy', tally: '1 ask', running: false },
    { name: 'Not known', tally: '1 ask, 1 running', running: true },
    { name: 'Bartholomew Fitzger…', tally: '1 ask, 1 running', running: true },
  ]);
});

test('with 28 people and 40 lends the words outside the lists are no longer than with one', () => {
  const crowd = [];
  const alone = [];
  for (let id = 0; id < 40; id++) {
    const person = { name: `Person ${id % 28}`, key: `k1person${id % 28}` };
    const lend = `lend-${id}`;
    crowd.push(began({ id, person, lend }), ...(id % 4 ? [ended({ id, person, lend })] : []));
    alone.push(began({ id }), ...(id % 4 ? [ended({ id })] : []));
  }
  const [many, one] = [all(after(crowd)), all(after(alone))];
  const outside = ({ counts, capped, notes }) => ({ counts, capped, notes });
  assert.deepEqual(outside(many), outside(one));
  assert.equal(many.counts['asked-of-you'], '40 asks, 10 running.');
  assert.equal(many.rows.length, 40);
  assert.equal(many.people.length, 28);
  assert.equal(one.people.length, 1);
  // The picture says a name and a tally for each person, and no more than that.
  for (const person of many.people) assert.ok(person.name.length + person.tally.length < 40);
});

test('an ask lost when the feed stopped says so, and the place the feed broke is said in each list', () => {
  const state = fold(after([began({ id: 1 }), began(asked({ id: 2 }))]), { kind: 'gap' });
  const page = all(state, names);
  assert.deepEqual(
    page.rows.map((row) => [row.list, row.stands, row.at === null, `${row.lead} ${row.end}`]),
    [
      [
        'asked-of-you',
        'lost',
        false,
        'Ana asked your trees, lent to House. Not known how it ended: the feed stopped while it was running.',
      ],
      [
        'asked-of-you',
        'gap',
        true,
        "svrngs's feed stopped here and came back. What its door did in between is not shown.",
      ],
      [
        'you-asked',
        'lost',
        false,
        "You asked Cy's model, lent to House. Not known how it ended: the feed stopped while it was running.",
      ],
      [
        'you-asked',
        'gap',
        true,
        "svrngs's feed stopped here and came back. What its door did in between is not shown.",
      ],
    ],
  );
  // A lost ask runs no more: no count and no line of the picture says it does.
  assert.equal(page.counts['asked-of-you'], '1 ask, none running.');
  assert.deepEqual(page.people, [
    { name: 'Ana', tally: '1 ask', running: false },
    { name: 'Cy', tally: '1 ask', running: false },
  ]);
  assert.deepEqual(
    change(state).rows.map((row) => row.stands),
    ['lost', 'gap', 'lost', 'gap'],
  );
});

test('every way the source stands has its words, and each trouble says what to do and that it tries again', () => {
  const every = 2;
  // What svrngs.mjs says is a sentence; what a broken connection says is not.
  const why = { withheld: 'Why svrngs was not asked.', failed: 'socket hang up' };
  assert.deepEqual(
    Object.fromEntries(
      Object.entries(LIVE).map(([standing, words]) => [
        standing,
        words({ every, status: 503, why: why[standing] }),
      ]),
    ),
    {
      asking: 'Asking svrngs on this computer for its feed.',
      live: 'Live from svrngs on this computer: each ask shows here as it happens. Asks from before this program was listening are not shown.',
      away: 'svrngs is not running on this computer. Start svrngs, and this page fills by itself. Trying again every 2 seconds.',
      'no-feed':
        'The svrngs running on this computer is older than this page and has no feed for it to read. Update svrngs and restart it, and this page fills by itself. Trying again every 2 seconds.',
      stopped:
        "svrngs's feed stopped: svrngs stopped or is starting again. What is shown stays. If svrngs stays stopped, start it, and this page carries on by itself. Trying again every 2 seconds.",
      withheld: 'Why svrngs was not asked. Trying again every 2 seconds.',
      refused:
        'svrngs answered 503 when asked for its feed, so there is nothing new to show. Run `svrngs restart`. If it answers the same, update svrngs. Trying again every 2 seconds.',
      failed:
        'Asking svrngs for its feed failed: socket hang up. If svrngs is not running, start it. Trying again every 2 seconds.',
    },
  );
  assert.equal(LIVE.away({ every: 1 }).endsWith('Trying again every 1 second.'), true);
  assert.deepEqual(
    Object.values(RECORDED).map((words) => words('feed.jsonl')),
    [
      'feed.jsonl, a recorded feed, starts when this page opens.',
      'Replaying feed.jsonl, a recorded feed.',
      'Replayed feed.jsonl, a recorded feed. It has ended, so nothing more will come.',
    ],
  );
});

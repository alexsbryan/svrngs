// SPDX-License-Identifier: AGPL-3.0-or-later
// The page's words: every row's two sentences, and that what the page says
// outside its lists does not grow with the people and lends in them.
import assert from 'node:assert/strict';
import test from 'node:test';
import { KEPT, REFUSALS, WHYS, fold, parse, start } from './feed.mjs';
import { all, change, size, time } from './words.mjs';

const ana = { name: 'Ana', key: 'k1ana' };
const cy = { name: 'Cy', key: 'k1cy' };

function began(fields = {}) {
  return JSON.stringify({
    id: 12,
    at: '2026-12-03T19:04:05.123Z',
    direction: 'asked-of-you',
    person: ana,
    group: 'House',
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

const asked = (fields) => ({ direction: 'you-asked', person: cy, lend: 'model', ...fields });
const after = (lines) => lines.reduce((now, text) => fold(now, parse(text)), start());
/** The one row a line makes, as its two sentences. */
function said(text) {
  const [row] = all(after([text])).rows;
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

test('a path that is not known is said so, never guessed', () => {
  assert.match(said(began({ path: 'unknown' })), /Running, path not known\.$/);
  assert.match(said(ended({ path: 'unknown' })), /340 ms, path not known\.$/);
});

test('every refusal says what stopped it, to the lender and to the asker', () => {
  const here = (refusal) => all(after([ended({ outcome: 'refused', refusal })])).rows[0].end;
  const there = (refusal, person = cy) =>
    all(after([ended(asked({ outcome: 'refused', refusal, person }))])).rows[0].end;
  assert.deepEqual(REFUSALS.map(here), [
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
  ]);
  assert.deepEqual(
    REFUSALS.map((refusal) => there(refusal)),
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
    WHYS.map((why) => unreached(why)),
    [
      "No way to Cy's computer was found. Waited 1.5 s.",
      "Cy's computer did not let this one in. Waited 1.5 s.",
      "Cy's computer is asleep. Waited 1.5 s.",
      "The ask did not get through to Cy's computer. Waited 1.5 s.",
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

test('a list past what it keeps says so, with how many rows it let go', () => {
  const lines = [];
  for (let id = 1; id <= KEPT + 1; id++) lines.push(ended({ id }));
  const one = after(lines);
  assert.equal(
    all(one).capped['asked-of-you'],
    `The newest ${KEPT} rows are shown. 1 older row is no longer on this page.`,
  );
  assert.equal(all(one).capped['you-asked'], null);
  assert.equal(all(one).rows.length, KEPT);
  assert.deepEqual(change(one).gone, [{ list: 'asked-of-you', n: 1 }]);
  const two = fold(one, parse(ended({ id: KEPT + 2 })));
  assert.match(all(two).capped['asked-of-you'], /2 older rows are no longer on this page\.$/);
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

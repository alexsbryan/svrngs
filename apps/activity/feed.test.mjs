// SPDX-License-Identifier: AGPL-3.0-or-later
// The feed's laws: a line is an item whole or it is unreadable, and the page's
// state is a fold of the items. No file, no socket, no clock.
import assert from 'node:assert/strict';
import test from 'node:test';
import { STATUS } from '../../crates/svrngs-node/src/home/contract.js';
import { DIRECTIONS, KEPT, fold, happened, line, parse, start } from './feed.mjs';

const ana = { name: 'Ana', key: 'k1ana' };
const cy = { name: 'Cy', key: 'k1cy' };

/** A line of the feed as svrngs writes it, with the fields a test names changed. */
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

const after = (lines, state = start()) =>
  lines.reduce((now, text) => fold(now, parse(text)), state);
const rows = (state, list = 'asked-of-you') => state.rows[list];
/** A list as its rows: the ids of a row's asks, how many updates one says were missed, or a gap. */
const folded = (state, list = 'asked-of-you') =>
  rows(state, list).map((row) => {
    if (row.kind === 'asks') return row.asks.map((ask) => ask.id);
    return row.kind === 'missed' ? `missed ${row.count}` : row.kind;
  });
/** A list's asks one by one, whatever rows hold them. */
const each = (state, list = 'asked-of-you') => rows(state, list).flatMap((row) => row.asks ?? []);
/** An ask that began and ended, as its two lines. */
const whole = (fields) => [began(fields), ended(fields)];

test('a line that began is an ask with the line’s own fields', () => {
  assert.deepEqual(parse(began()), {
    kind: 'ask',
    id: 12,
    at: '2026-12-03T19:04:05.123Z',
    direction: 'asked-of-you',
    person: ana,
    group: 'House',
    lend: 'trees',
    state: 'began',
    path: 'direct',
  });
});

test('a person the door does not know is null, and a group may be absent', () => {
  const ask = parse(began({ person: null, group: undefined }));
  assert.equal(ask.person, null);
  assert.equal('group' in ask, false);
});

test('each outcome carries its own one more field, and no other’s', () => {
  assert.equal(parse(ended()).status, 200);
  assert.equal(parse(ended({ outcome: 'refused', refusal: 'away' })).refusal, 'away');
  assert.equal(parse(ended({ outcome: 'unreached', why: 'asleep' })).why, 'asleep');
  assert.equal(parse(ended({ outcome: 'cut' })).outcome, 'cut');
  // A word svrngs adds later is an ask refused, never a line that can't be read (ruling C). Planted: a closed set.
  for (const refusal of [...Object.keys(STATUS), 'a-word-added-later'])
    assert.equal(parse(ended({ outcome: 'refused', refusal })).kind, 'ask', refusal);
  for (const why of ['no-path', 'not-admitted', 'asleep', 'late', 'failed', 'a-why-added-later'])
    assert.equal(parse(ended({ outcome: 'unreached', why })).kind, 'ask', why);
  assert.equal(parse(began({ path: 'a-path-added-later' })).kind, 'ask');
  const mixed = parse(ended({ outcome: 'refused', refusal: 'away', status: 502 }));
  assert.deepEqual(mixed, {
    kind: 'unreadable',
    why: 'an ask that was refused has no field "status"',
  });
});

test('a line that does not fit the shape is unreadable, with its reason', () => {
  const unreadable = [
    ['{"id":12,', 'it is not JSON'],
    ['[1]', 'it is not a JSON object'],
    ['"began"', 'it is not a JSON object'],
    [began({ url: '/trees/oak' }), 'an ask that began has no field "url"'],
    [began({ outcome: 'answered' }), 'an ask that began has no field "outcome"'],
    [
      began({ direction: 'sideways' }),
      '"direction" is "sideways", not one of: asked-of-you, you-asked',
    ],
    [began({ state: 'paused' }), '"state" is "paused", not one of: began, ended'],
    [began({ path: '' }), '"path" is "", not a name'],
    [began({ id: '12' }), '"id" is "12", not a whole number'],
    [began({ id: undefined }), '"id" is missing, not a whole number'],
    [began({ at: 'yesterday' }), '"at" is "yesterday", not a time'],
    [began({ lend: '' }), '"lend" is "", not a name'],
    [began({ person: 'Ana' }), '"person" is "Ana", not a person or null'],
    [began({ person: { name: 'Ana' } }), '"key" is missing, not a name'],
    [began({ person: { ...ana, email: 'a@b.c' } }), 'a person has no field "email"'],
    [ended({ status: undefined }), '"status" is missing, not a whole number'],
    [ended({ status: 99 }), '"status" is 99, not an HTTP status'],
    [ended({ ms: -1 }), '"ms" is -1, not a whole number'],
    [ended({ out: 1.5 }), '"out" is 1.5, not a whole number'],
    [
      ended({ outcome: 'lost' }),
      '"outcome" is "lost", not one of: answered, refused, cut, unreached',
    ],
    [ended({ outcome: 'unreached', why: 7 }), '"why" is 7, not a name'],
    [ended({ outcome: 'refused', refusal: '' }), '"refusal" is "", not a name'],
    ['{"missed":0}', '"missed" is 0, which misses nothing'],
    ['{"missed":"14"}', '"missed" is "14", not a whole number'],
    ['{"missed":14,"id":3}', 'a count of missed lines has no field "id"'],
  ];
  for (const [text, why] of unreadable)
    assert.deepEqual(parse(text), { kind: 'unreadable', why }, text);
});

test('a refusal word this program does not know ends its ask as refused (ruling C)', () => {
  const item = parse(ended({ outcome: 'refused', refusal: 'sleepy' }));
  assert.equal(item.refusal, 'sleepy');

  const state = after([began(), ended({ outcome: 'refused', refusal: 'sleepy' })]);
  assert.equal(state.unreadable, 0);
  assert.equal(each(state).length, 1);
  assert.equal(each(state)[0].state, 'ended');
  assert.equal(state.running.size, 0);
});

test('an ask and a missed count are written as the line they were read from', () => {
  const lines = [
    began(),
    began({ person: null, group: undefined, path: 'unknown' }),
    ended(),
    ended({ outcome: 'refused', refusal: 'full' }),
    ended({ outcome: 'unreached', why: 'no-path', direction: 'you-asked' }),
    ended({ outcome: 'cut' }),
    '{"missed":14}',
  ];
  for (const text of lines) assert.deepEqual(JSON.parse(line(parse(text))), JSON.parse(text));
  // In the feed's own order of fields, as svrngs writes them.
  const whole =
    '{"id":12,"at":"2026-12-03T19:04:05.123Z","direction":"asked-of-you","person":{"name":"Ana","key":"k1ana"},"group":"House","lend":"trees","state":"ended","outcome":"answered","status":200,"in":412,"out":1203441,"ms":340,"path":"direct"}';
  assert.equal(line(parse(whole)), whole);
  assert.throws(() => line(parse('nothing')), /only an ask or a missed count has a line/);
});

test('a line happened when its ask began, or that long after for an end', () => {
  const at = Date.parse('2026-12-03T19:04:05.123Z');
  assert.equal(happened(parse(began())), at);
  assert.equal(happened(parse(ended())), at + 340);
  assert.equal(happened(parse('{"missed":2}')), null);
  assert.equal(happened(parse('nothing')), null);
});

test('an ask that began is a running row, and its end is the same row, ended', () => {
  const running = after([began()]);
  assert.deepEqual(rows(running), [{ n: 1, kind: 'asks', asks: [{ ...parse(began()), n: 1 }] }]);
  assert.deepEqual(
    [...running.running],
    [[1, { id: 12, at: '2026-12-03T19:04:05.123Z', direction: 'asked-of-you', who: 'k1ana' }]],
  );
  const drawn = { rows: [{ list: 'asked-of-you', n: 1, placed: [], dropped: [] }], gone: [] };
  assert.deepEqual(running.last, drawn);

  const done = fold(running, parse(ended()));
  assert.deepEqual(rows(done), [{ n: 1, kind: 'asks', asks: [{ ...parse(ended()), n: 1 }] }]);
  assert.equal(done.running.size, 0);
  assert.equal(done.asks['asked-of-you'], 1);
  assert.deepEqual(done.last, drawn);
  // The state before is as it was: a fold changes nothing it was given.
  assert.equal(each(running)[0].state, 'began');
  assert.equal(running.running.size, 1);
});

test('an end with no start is a row whole, counted once', () => {
  const state = after([ended({ id: 7 })]);
  assert.deepEqual(folded(state), [[7]]);
  assert.equal(each(state)[0].outcome, 'answered');
  assert.equal(each(state)[0].out, 1203441);
  assert.equal(state.asks['asked-of-you'], 1);
  assert.equal(state.running.size, 0);
  assert.deepEqual(state.people.get('k1ana'), { name: 'Ana', asks: 1 });
});

test('an ask that never ends stays running while others come and go', () => {
  const state = after([began({ id: 1 }), began({ id: 2 }), ended({ id: 2 }), ended({ id: 3 })]);
  assert.deepEqual(
    each(state).map((ask) => [ask.id, ask.state]),
    [
      [1, 'began'],
      [2, 'ended'],
      [3, 'ended'],
    ],
  );
  assert.deepEqual([...state.running.keys()], [1]);
  assert.equal(state.asks['asked-of-you'], 3);
});

test('the two lists number their asks apart: the same id in each is two asks', () => {
  const state = after([
    began({ id: 5 }),
    began({ id: 5, direction: 'you-asked', person: cy }),
    ended({ id: 5, direction: 'you-asked', person: cy }),
  ]);
  assert.equal(each(state, 'asked-of-you')[0].state, 'began');
  assert.equal(each(state, 'you-asked')[0].state, 'ended');
  assert.equal(state.running.size, 1);
});

test('an id that begins again is a new row, and an end closes the newest', () => {
  const state = after([began({ id: 9 }), began({ id: 9 }), ended({ id: 9 })]);
  assert.deepEqual(
    each(state).map((ask) => ask.state),
    ['began', 'ended'],
  );
  assert.equal(state.running.size, 1);
});

test('asks that end alike, one after another, are one row, which keeps its number', () => {
  const two = after([...whole({ id: 1 }), ...whole({ id: 2 })]);
  assert.deepEqual(folded(two), [[1, 2]]);
  assert.equal(rows(two)[0].n, 1);
  // The row was one ask and is now a run: both its asks are placed under it,
  // and the row the second ask began as is gone.
  assert.deepEqual(two.last, {
    rows: [{ list: 'asked-of-you', n: 1, placed: [1, 2], dropped: [] }],
    gone: [{ list: 'asked-of-you', n: 2 }],
  });

  const three = after(whole({ id: 3 }), two);
  assert.deepEqual(folded(three), [[1, 2, 3]]);
  assert.deepEqual(three.last, {
    rows: [{ list: 'asked-of-you', n: 1, placed: [3], dropped: [] }],
    gone: [{ list: 'asked-of-you', n: 3 }],
  });
  // Each ask is kept whole, and each is still counted.
  assert.deepEqual(each(three)[1], { ...parse(ended({ id: 2 })), n: 2 });
  assert.equal(three.asks['asked-of-you'], 3);
  assert.deepEqual(three.people.get('k1ana'), { name: 'Ana', asks: 3 });
});

test('a run of one is a row as it was before any run', () => {
  const state = after([...whole({ id: 1 }), ...whole({ id: 2, lend: 'films' })]);
  assert.deepEqual(folded(state), [[1], [2]]);
  assert.deepEqual(rows(state)[0], {
    n: 1,
    kind: 'asks',
    asks: [{ ...parse(ended({ id: 1 })), n: 1 }],
  });
});

test('asks fold only when they are alike in person, group, lend, how they ended, and path', () => {
  const apart = [
    { person: cy },
    { person: null },
    { group: 'Workshop' },
    { group: undefined },
    { lend: 'films' },
    { path: 'relayed' },
    { outcome: 'cut' },
    { status: 404 },
    { outcome: 'refused', refusal: 'full' },
  ];
  for (const fields of apart) {
    const state = after([ended({ id: 1 }), ended({ id: 2, ...fields })]);
    assert.deepEqual(folded(state), [[1], [2]], JSON.stringify(fields));
  }
  const detail = [
    [
      { outcome: 'refused', refusal: 'away' },
      { outcome: 'refused', refusal: 'full' },
    ],
    [
      { outcome: 'unreached', why: 'asleep' },
      { outcome: 'unreached', why: 'failed' },
    ],
  ];
  for (const [one, other] of detail) {
    assert.deepEqual(folded(after([ended({ id: 1, ...one }), ended({ id: 2, ...other })])), [
      [1],
      [2],
    ]);
    assert.deepEqual(folded(after([ended({ id: 1, ...one }), ended({ id: 2, ...one })])), [[1, 2]]);
  }
  // What differs from ask to ask does not hold them apart, nor does a new name for one key.
  const alike = { at: '2026-12-03T19:09:00.000Z', in: 0, out: 7, ms: 2 };
  const renamed = { person: { name: 'Ana B', key: 'k1ana' } };
  assert.deepEqual(folded(after([ended({ id: 1 }), ended({ id: 2, ...alike, ...renamed })])), [
    [1, 2],
  ]);
  // The two lists never fold into each other.
  const lists = after([ended({ id: 1 }), ended({ id: 2, direction: 'you-asked' })]);
  assert.deepEqual([folded(lists), folded(lists, 'you-asked')], [[[1]], [[2]]]);
});

test('a running ask never folds, and holds the asks either side of it apart until it ends', () => {
  const lines = [ended({ id: 1 }), began({ id: 2 }), ended({ id: 3 }), began({ id: 4 })];
  // Two running side by side, alike in all they say so far, are two rows.
  const held = after([...lines, began({ id: 5 })]);
  assert.deepEqual(folded(held), [[1], [2], [3], [4], [5]]);
  assert.deepEqual([...held.running.keys()], [2, 4, 5]);

  const closed = fold(held, parse(ended({ id: 2 })));
  assert.deepEqual(folded(closed), [[1, 2, 3], [4], [5]]);
  assert.equal(rows(closed)[0].n, 1);
  assert.deepEqual(closed.last, {
    rows: [{ list: 'asked-of-you', n: 1, placed: [1, 2, 3], dropped: [] }],
    gone: [
      { list: 'asked-of-you', n: 2 },
      { list: 'asked-of-you', n: 3 },
    ],
  });
  assert.equal(each(closed).at(-1).state, 'began');
});

test('a missed count is a row in both lists, where it fell, and breaks a run', () => {
  const state = after([
    ...whole({ id: 1 }),
    '{"missed":14}',
    ...whole({ id: 2 }),
    ...whole({ id: 3 }),
  ]);
  assert.deepEqual(folded(state), [[1], 'missed 14', [2, 3]]);
  assert.deepEqual(rows(state, 'you-asked'), [{ kind: 'missed', count: 14, n: 2 }]);
  assert.equal(state.asks['you-asked'], 0);
});

test('two missed counts with nothing between them are one count', () => {
  const state = after(['{"missed":14}', '{"missed":3}', ended({ id: 1 }), '{"missed":2}']);
  assert.deepEqual(folded(state), ['missed 17', [1], 'missed 2']);
  assert.deepEqual(folded(state, 'you-asked'), ['missed 19']);
  assert.equal(rows(state, 'you-asked')[0].n, 1);
});

test('a line that could not be read is counted, changes no row, and breaks a run', () => {
  const before = after([ended({ id: 1 }), began({ id: 2 })]);
  const state = fold(before, parse('{"id":12,'));
  assert.equal(state.unreadable, 1);
  assert.deepEqual(folded(state), folded(before));
  assert.deepEqual(state.last, { rows: [], gone: [] });
  // The ask that began before it folds back; the asks after it do not fold across it.
  const later = after([ended({ id: 2 }), ...whole({ id: 3 }), ...whole({ id: 4 })], state);
  assert.deepEqual(folded(later), [
    [1, 2],
    [3, 4],
  ]);
  // In the other list too, where the line may as well have belonged.
  const lists = after([
    ended({ id: 1, direction: 'you-asked' }),
    'nothing',
    ended({ id: 2, direction: 'you-asked' }),
  ]);
  assert.deepEqual(folded(lists, 'you-asked'), [[1], [2]]);
});

test('where the feed stopped and came back, each running ask is lost and each list says so', () => {
  const theirs = { direction: 'you-asked', person: cy };
  const before = after([...whole({ id: 1 }), began({ id: 2 }), began({ id: 3, ...theirs })]);
  const state = fold(before, { kind: 'gap' });
  assert.deepEqual(
    rows(state).map((row) => row.asks?.map((ask) => [ask.id, ask.state]) ?? row.kind),
    [[[1, 'ended']], [[2, 'lost']], 'gap'],
  );
  assert.deepEqual(
    rows(state, 'you-asked').map((row) => row.asks?.map((ask) => [ask.id, ask.state]) ?? row.kind),
    [[[3, 'lost']], 'gap'],
  );
  // Nothing runs that this program knows of; every ask is still counted, and kept whole.
  assert.equal(state.running.size, 0);
  assert.deepEqual([...state.lost.keys()], [2, 3]);
  assert.deepEqual(state.asks, before.asks);
  assert.deepEqual(state.people, before.people);
  assert.deepEqual(each(state)[1], { ...parse(began({ id: 2 })), n: 2, state: 'lost' });
  const [gap] = rows(state).slice(-1);
  assert.deepEqual(state.last, {
    rows: [
      { list: 'asked-of-you', n: 2, placed: [], dropped: [] },
      { list: 'asked-of-you', n: gap.n, placed: [], dropped: [] },
      { list: 'you-asked', n: 3, placed: [], dropped: [] },
      { list: 'you-asked', n: gap.n, placed: [], dropped: [] },
    ],
    gone: [],
  });
  // The state before is as it was.
  assert.equal(before.running.size, 2);
  assert.equal(each(before)[1].state, 'began');

  // A second gap with nothing since is the same gap; and no run folds across one.
  assert.deepEqual(folded(fold(state, { kind: 'gap' })), folded(state));
  const later = after([...whole({ id: 4 }), ...whole({ id: 5 })], state);
  assert.deepEqual(
    rows(later).map((row) => row.asks?.map((ask) => ask.id) ?? row.kind),
    [[1], [2], 'gap', [4, 5]],
  );
});

test('lost asks are each a row, never a run', () => {
  const state = fold(after([began({ id: 1 }), began({ id: 2 })]), { kind: 'gap' });
  assert.deepEqual(
    rows(state).map((row) => row.asks?.map((ask) => ask.state) ?? row.kind),
    [['lost'], ['lost'], 'gap'],
  );
});

test('an ask lost to a gap is closed by its own end, said after all, and by no other', () => {
  const later = '2026-12-03T19:30:00.000Z';
  const lost = fold(after([began({ id: 2 })]), { kind: 'gap' });
  // svrngs kept running: the same ask's end, with the time it began.
  const closed = fold(lost, parse(ended({ id: 2 })));
  assert.deepEqual(
    rows(closed).map((row) => row.asks?.map((ask) => [ask.n, ask.state]) ?? row.kind),
    [[[1, 'ended']], 'gap'],
  );
  assert.equal(closed.asks['asked-of-you'], 1);
  assert.equal(closed.lost.size, 0);
  assert.deepEqual(closed.people.get('k1ana'), { name: 'Ana', asks: 1 });
  // svrngs started again and numbers from the start: the same id, begun at another time, is another ask.
  const other = fold(lost, parse(ended({ id: 2, at: later, lend: 'films' })));
  assert.deepEqual(
    rows(other).map((row) => row.asks?.map((ask) => [ask.id, ask.state]) ?? row.kind),
    [[[2, 'lost']], 'gap', [[2, 'ended']]],
  );
  assert.equal(other.asks['asked-of-you'], 2);
});

test('an end closes only the ask that began when it says it began', () => {
  const later = '2026-12-03T19:30:00.000Z';
  const state = after([began({ id: 9 }), ended({ id: 9, at: later, lend: 'films' })]);
  assert.deepEqual(
    each(state).map((ask) => [ask.at === later, ask.state]),
    [
      [false, 'began'],
      [true, 'ended'],
    ],
  );
  assert.equal(state.running.size, 1);
  assert.equal(state.asks['asked-of-you'], 2);
});

test('people are met by key, under the name said last, with their asks counted', () => {
  const state = after([
    began({ id: 1 }),
    ended({ id: 1 }),
    began({ id: 2, direction: 'you-asked', person: cy }),
    began({ id: 3, person: { name: 'Ana B', key: 'k1ana' } }),
    began({ id: 4, person: null }),
    began({ id: 5, person: { name: 'Ana', key: 'k1other' } }),
  ]);
  assert.deepEqual(
    [...state.people],
    [
      ['k1ana', { name: 'Ana B', asks: 2 }],
      ['k1cy', { name: 'Cy', asks: 1 }],
      [null, { name: null, asks: 1 }],
      ['k1other', { name: 'Ana', asks: 1 }],
    ],
  );
});

test('a list keeps its newest asks, and says how many it let go', () => {
  const lines = [];
  for (let id = 1; id <= KEPT + 3; id++) lines.push(began({ id }));
  const state = after(lines);
  assert.equal(rows(state).length, KEPT);
  assert.equal(each(state)[0].id, 4);
  assert.equal(state.older['asked-of-you'], 3);
  assert.equal(state.asks['asked-of-you'], KEPT + 3);
  assert.deepEqual(state.last.gone, [{ list: 'asked-of-you', n: 3 }]);
  // An ask whose row was let go is still running, and its end is a new row,
  // on the page again, so one fewer is said to be off it.
  assert.equal(state.running.size, KEPT + 3);
  const closed = fold(state, parse(ended({ id: 1 })));
  assert.equal(closed.running.size, KEPT + 2);
  assert.equal(each(closed).at(-1).id, 1);
  assert.equal(each(closed).at(-1).state, 'ended');
  assert.equal(each(closed).length, KEPT);
  assert.equal(closed.older['asked-of-you'], 3);
  assert.equal(closed.asks['asked-of-you'], KEPT + 3);
  // The same of one lost to a gap: its end said after all is of an ask already counted.
  const lost = fold(state, { kind: 'gap' });
  const found = fold(lost, parse(ended({ id: 1 })));
  assert.deepEqual([lost.lost.size, found.lost.size], [KEPT + 3, KEPT + 2]);
  assert.equal(each(found).at(-1).id, 1);
  assert.equal(found.asks['asked-of-you'], KEPT + 3);
  assert.deepEqual(found.people.get('k1ana'), state.people.get('k1ana'));
});

test('what a list keeps is counted in asks, however its rows fold them', () => {
  const lines = ['{"missed":5}', ...whole({ id: 0, lend: 'films' })];
  for (let id = 1; id <= KEPT - 1; id++) lines.push(...whole({ id }));
  const full = after(lines);
  // One row of one ask, one run of the rest, and the missed count before them: all kept.
  assert.deepEqual(
    rows(full).map((row) => row.asks?.length ?? 'missed'),
    ['missed', 1, KEPT - 1],
  );
  assert.equal(full.older['asked-of-you'], 0);

  // One ask more lets the oldest ask go, and the missed count that came before it.
  const over = after(whole({ id: KEPT }), full);
  assert.deepEqual(
    rows(over).map((row) => row.asks?.length),
    [KEPT],
  );
  assert.equal(over.older['asked-of-you'], 1);
  // The next takes the run's own oldest ask from under it as it begins, and
  // is placed under the run as it ends; the run keeps its number throughout.
  const run = rows(over)[0];
  const begun = fold(over, parse(began({ id: KEPT + 1 })));
  assert.equal(begun.older['asked-of-you'], 2);
  assert.deepEqual(begun.last.rows, [
    { list: 'asked-of-you', n: run.n, placed: [], dropped: [run.asks[0].n] },
    { list: 'asked-of-you', n: begun.next - 1, placed: [], dropped: [] },
  ]);
  const next = fold(begun, parse(ended({ id: KEPT + 1 })));
  assert.equal(each(next).length, KEPT);
  assert.equal(each(next)[0].id, 2);
  assert.deepEqual(
    rows(next).map((row) => row.n),
    [run.n],
  );
  assert.deepEqual(next.last, {
    rows: [{ list: 'asked-of-you', n: run.n, placed: [begun.next - 1], dropped: [] }],
    gone: [{ list: 'asked-of-you', n: begun.next - 1 }],
  });
  assert.equal(next.asks['asked-of-you'], KEPT + 2);
});

test('the lists are the feed’s two directions', () => {
  assert.deepEqual(Object.keys(start().rows), DIRECTIONS);
});

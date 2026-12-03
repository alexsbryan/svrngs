// SPDX-License-Identifier: AGPL-3.0-or-later
// The feed's laws: a line is an item whole or it is unreadable, and the page's
// state is a fold of the items. No file, no socket, no clock.
import assert from 'node:assert/strict';
import test from 'node:test';
import { DIRECTIONS, KEPT, REFUSALS, WHYS, fold, happened, line, parse, start } from './feed.mjs';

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
  for (const refusal of REFUSALS)
    assert.equal(parse(ended({ outcome: 'refused', refusal })).kind, 'ask', refusal);
  for (const why of WHYS)
    assert.equal(parse(ended({ outcome: 'unreached', why })).kind, 'ask', why);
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
    [began({ path: 'tunnel' }), '"path" is "tunnel", not one of: direct, relayed, unknown'],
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
    [
      ended({ outcome: 'unreached', why: 'weather' }),
      '"why" is "weather", not one of: no-path, not-admitted, asleep, failed',
    ],
    ['{"missed":0}', '"missed" is 0, which misses nothing'],
    ['{"missed":"14"}', '"missed" is "14", not a whole number'],
    ['{"missed":14,"id":3}', 'a count of missed lines has no field "id"'],
  ];
  for (const [text, why] of unreadable)
    assert.deepEqual(parse(text), { kind: 'unreadable', why }, text);
});

test('a refusal word this program does not know makes its line unreadable, not half a row', () => {
  const item = parse(ended({ outcome: 'refused', refusal: 'sleepy' }));
  assert.equal(item.kind, 'unreadable');
  assert.match(item.why, /^"refusal" is "sleepy", not one of: away, pass, /);

  const state = after([began(), ended({ outcome: 'refused', refusal: 'sleepy' })]);
  assert.equal(state.unreadable, 1);
  assert.equal(rows(state).length, 1);
  assert.equal(rows(state)[0].state, 'began');
  assert.equal(state.running.size, 1);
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
  assert.equal(rows(running).length, 1);
  assert.equal(rows(running)[0].state, 'began');
  assert.deepEqual(
    [...running.running.values()],
    [{ id: 12, direction: 'asked-of-you', who: 'k1ana' }],
  );
  assert.deepEqual(running.last, { rows: [{ list: 'asked-of-you', n: 1 }], gone: [] });

  const done = fold(running, parse(ended()));
  assert.equal(rows(done).length, 1);
  assert.equal(rows(done)[0].n, 1);
  assert.equal(rows(done)[0].outcome, 'answered');
  assert.equal(done.running.size, 0);
  assert.equal(done.asks['asked-of-you'], 1);
  assert.deepEqual(done.last, { rows: [{ list: 'asked-of-you', n: 1 }], gone: [] });
  // The state before is as it was: a fold changes nothing it was given.
  assert.equal(rows(running)[0].state, 'began');
  assert.equal(running.running.size, 1);
});

test('an end with no start is a row whole, counted once', () => {
  const state = after([ended({ id: 7 })]);
  assert.equal(rows(state).length, 1);
  assert.equal(rows(state)[0].outcome, 'answered');
  assert.equal(rows(state)[0].out, 1203441);
  assert.equal(state.asks['asked-of-you'], 1);
  assert.equal(state.running.size, 0);
  assert.deepEqual(state.people.get('k1ana'), { name: 'Ana', asks: 1 });
});

test('an ask that never ends stays running while others come and go', () => {
  const state = after([began({ id: 1 }), began({ id: 2 }), ended({ id: 2 }), ended({ id: 3 })]);
  assert.deepEqual(
    rows(state).map((row) => [row.id, row.state]),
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
  assert.equal(rows(state, 'asked-of-you')[0].state, 'began');
  assert.equal(rows(state, 'you-asked')[0].state, 'ended');
  assert.equal(state.running.size, 1);
});

test('an id that begins again is a new row, and an end closes the newest', () => {
  const state = after([began({ id: 9 }), began({ id: 9 }), ended({ id: 9 })]);
  assert.deepEqual(
    rows(state).map((row) => row.state),
    ['began', 'ended'],
  );
  assert.equal(state.running.size, 1);
});

test('a missed count is a row in both lists, where it fell', () => {
  const state = after([began({ id: 1 }), '{"missed":14}', ended({ id: 2 })]);
  assert.deepEqual(
    rows(state).map((row) => row.kind),
    ['ask', 'missed', 'ask'],
  );
  assert.deepEqual(rows(state, 'you-asked'), [{ kind: 'missed', count: 14, n: 2 }]);
  assert.equal(state.asks['you-asked'], 0);
});

test('an unreadable line is counted and changes no row', () => {
  const before = after([began()]);
  const state = fold(before, parse('{"id":12,'));
  assert.equal(state.unreadable, 1);
  assert.deepEqual(state.rows, before.rows);
  assert.deepEqual(state.last, { rows: [], gone: [] });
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

test('a list keeps its newest rows, and says how many it let go', () => {
  const lines = [];
  for (let id = 1; id <= KEPT + 3; id++) lines.push(began({ id }));
  const state = after(lines);
  assert.equal(rows(state).length, KEPT);
  assert.equal(rows(state)[0].id, 4);
  assert.equal(state.older['asked-of-you'], 3);
  assert.equal(state.asks['asked-of-you'], KEPT + 3);
  assert.deepEqual(state.last.gone, [{ list: 'asked-of-you', n: 3 }]);
  // An ask whose row was let go is still running, and its end is a new row.
  assert.equal(state.running.size, KEPT + 3);
  const closed = fold(state, parse(ended({ id: 1 })));
  assert.equal(closed.running.size, KEPT + 2);
  assert.equal(rows(closed).at(-1).id, 1);
  assert.equal(rows(closed).at(-1).state, 'ended');
  assert.equal(closed.asks['asked-of-you'], KEPT + 3);
});

test('the lists are the feed’s two directions', () => {
  assert.deepEqual(Object.keys(start().rows), DIRECTIONS);
});

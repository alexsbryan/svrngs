// Group rules' laws (svrn-docs rings/current/CANON_IN_SVRNGS.md §3, §8): what the page reads of a group's record
// through eudoxia's lean engine (house.js `view`), its prose rules and ways of deciding as canon judges them in the
// vendored build, run under node as the page runs it. Each law is red on a plant its commit names.

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { CHOICES, OFFERS, ROOT, agree, decide, object, payload, propose, view } from './house.js';

const G = 'g1';
const DAY = 86_400;
const span = (person, joined = null, left = null) => ({
  person,
  joined,
  left,
  person_key: `${person}-key`,
});
const founders = (...people) => people.map((p) => span(p));
let n = 0;
/** A Group rules entry, `act` written by `person`'s computer for `as`. */
const rec = (ts, person, act, as = person) => ({
  id: `r${++n}`,
  ts_unix: ts,
  person,
  person_key: `${person}-key`,
  on_behalf_of: as,
  voided: false,
  payload: payload(act),
});
/** The same, without the page's check of what it writes: what a changed page could record. */
const raw = (ts, person, act, as = person) => ({
  ...rec(ts, person, propose('')),
  on_behalf_of: as,
  payload: { kind: 'act', app: 'canon', act },
});
const read = (spans, ops) => ({
  you: spans[0].person,
  you_key: spans[0].person_key,
  group: G,
  spans,
  ops,
});
/** The id the engine gives `act`, written by `by` at `ts`: an act's own, whatever else the record holds. */
const idOf = (ts, by, act) =>
  view(read(founders(by), [rec(ts, by, act)]), ts).state.proposals[0].act;
const QUIET = propose('Quiet hours are 10pm to 7am');
const rule = (v, id) => v.proposals.find((p) => p.id === id);
const status = (v, id) => rule(v, id)?.state;
test('canon’s actor is the record’s person, never the act’s text; writing for another is said as via', () => {
  const spans = founders('ana', 'bo', 'kim');
  const q = idOf(2000, 'ana', QUIET);
  const ops = [
    rec(1000, 'ana', decide('everyone')),
    rec(2000, 'ana', QUIET),
    rec(2100, 'kim', agree(q)),
    raw(2200, 'kim', { ...agree(q), actor: 'human:bo' }),
  ];
  const v = view(read(spans, ops), 3000);
  assert.equal(status(v, q), 'proposed', 'kim’s act naming bo is not bo’s agreement');
  // Compatibility only: admission hands on no entry signed for another (svrngs-core authority/evidence.rs `delegated`).
  const through = view(read(spans, [...ops, rec(2300, 'kim', agree(q), 'bo')]), 3000);
  assert.equal(
    status(through, q),
    'agreed',
    'bo’s agreement, written through kim’s computer, is bo’s',
  );
  assert.deepEqual(
    rule(through, q).answers.map((s) => [s.by, s.via ?? null]),
    [
      ['kim-key', null],
      ['bo-key', 'kim-key'],
    ],
  );
});

test('a rule’s standing is the build’s, never counted in the page', () => {
  const spans = founders('ana', 'bo', 'kim');
  const q = idOf(2000, 'ana', QUIET);
  const ops = [
    rec(1000, 'ana', decide('everyone')),
    rec(2000, 'ana', QUIET),
    rec(2010, 'kim', object(q, 'It is too early for the night shift.')),
    rec(2020, 'bo', agree(q)),
    rec(2030, 'kim', agree(q)),
  ];
  const p = rule(view(read(spans, ops), 3000), q);
  // Three of three agree by the end, and it is turned down: kim objected first.
  assert.deepEqual([p.state, p.why], ['not in effect', 'refused']);
  assert.deepEqual(
    p.answers.filter((s) => !s.agrees).map((s) => [s.by, s.because]),
    [['kim-key', 'It is too early for the night shift.']],
  );
});

test('a person outside the group has no say', () => {
  const spans = founders('ana', 'bo');
  const q = idOf(2000, 'ana', QUIET);
  const ops = [
    rec(1000, 'ana', decide('consent')),
    rec(2000, 'ana', QUIET),
    rec(2100, 'dee', object(q, 'I never agreed to this.')),
  ];
  assert.equal(
    status(view(read(spans, ops), 2000 + 3 * DAY), q),
    'agreed',
    'dee’s objection does not count',
  );
});

test('the first question’s answer is the whole group’s rule', () => {
  assert.deepEqual(Object.keys(CHOICES), ['consent', 'most', 'everyone']);
  assert.deepEqual(decide('consent').rule, { rule: 'consent', days: 2 });
  assert.deepEqual(decide('most').rule, { rule: 'majority' });
  assert.deepEqual(decide('everyone').rule, { rule: 'unanimous' });
  const spans = founders('ana', 'bo', 'kim', 'dee');
  assert.equal(view(read(spans, []), 3000).procedures[''], undefined, 'no rule nobody chose');
  const v = view(read(spans, [rec(1000, 'ana', decide('most'))]), 3000);
  assert.deepEqual(v.procedures, { '': { rule: 'majority' } });
  // A way of its own for shared things is the scope's alone, never the whole group's.
  const apart = decide('everyone', ROOT);
  assert.deepEqual([apart.scope, apart.governs], [ROOT, 'all']);
});

test('an act that speaks as the group, or as anyone but its writer, is refused', () => {
  const spans = founders('ana', 'bo');
  const q = idOf(2000, 'ana', QUIET);
  const ops = [
    rec(1000, 'ana', decide('consent')),
    rec(2000, 'ana', QUIET),
    raw(2000 + 3 * DAY, 'dee', { op: 'retract', target: q, actor: `house:${G}` }),
  ];
  assert.equal(status(view(read(spans, ops), 2000 + 4 * DAY), q), 'agreed');
});

test('under “unless someone objects”, a person’s objection counts', () => {
  const spans = founders('ana', 'bo');
  const q = idOf(2000, 'ana', QUIET);
  const ops = [
    rec(1000, 'ana', decide('consent')),
    rec(2000, 'ana', QUIET),
    rec(2100, 'bo', object(q, 'Not on Fridays.')),
  ];
  const p = rule(view(read(spans, ops), 2000 + 3 * DAY), q);
  assert.deepEqual([p.state, p.why], ['not in effect', 'refused']);
  assert.deepEqual(
    p.answers.map((s) => [s.by, s.agrees, s.because, s.at]),
    [['bo-key', false, 'Not on Fridays.', 2100]],
  );
});

test('a past rule keeps its agreement when someone joins later', () => {
  const q = idOf(2000, 'ana', QUIET);
  const ops = [
    rec(1000, 'ana', decide('most')),
    rec(2000, 'ana', QUIET),
    rec(2100, 'bo', agree(q)),
  ];
  assert.equal(status(view(read(founders('ana', 'bo', 'kim'), ops), 3000), q), 'agreed');
  const spans = [...founders('ana', 'bo', 'kim'), span('cy', 5000)];
  assert.equal(status(view(read(spans, ops), 6000), q), 'agreed', 'cy joining does not undo it');
  const later = [...ops, rec(6000, 'bo', propose('Lights out at midnight'))];
  assert.ok(
    view(read(spans, later), 6100).proposals.at(-1).unanswered.includes('cy-key'),
    'cy has a say from the day she joined',
  );
});

test('a name with a dot is a person, never a corner of someone else’s', () => {
  const spans = founders('ana', 'jo.b');
  const q = idOf(2000, 'ana', QUIET);
  const ops = [
    rec(1000, 'ana', decide('everyone')),
    rec(2000, 'ana', QUIET),
    rec(2100, 'jo.b', agree(q)),
  ];
  assert.equal(status(view(read(spans, ops), 3000), q), 'agreed', 'jo.b’s agreement counts');
});

test('the group’s reading is the same, ids included, however its people are listed', () => {
  const spans = [span('ana'), span('bo', 1500), span('cy', 1600, 1700), span('cy', 1800)];
  const q = idOf(2000, 'ana', QUIET);
  const ops = [
    rec(1000, 'ana', decide('most')),
    rec(2000, 'ana', QUIET),
    rec(2100, 'bo', agree(q)),
  ];
  // The digest is of the evidence as listed; what it reads is not.
  const reading = (spans) => ({ ...view(read(spans, ops), 3000).state, evidence: null });
  assert.deepEqual(reading([...spans].reverse()), reading(spans));
  assert.equal(rule(view(read(spans, ops), 3000), q).state, 'agreed');
});

test('nothing dated before the group began counts', () => {
  assert.deepEqual(view(read(founders('ana'), [rec(1, 'ana', QUIET)]), 3000).proposals, []);
});

// A key canon's own CLI bound to human:bo (`canon identify`, canon 0.3.0), signed by a key made for this test alone.
const BO_KEY = {
  id: 'can-90fed5154eb2',
  v: 3,
  ts_unix: 1792264278,
  actor: 'human:bo',
  op: 'key',
  keys: ['ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIAhBEC1SeADABEZM6+h800BS4f3kJ9S20Dc+V7nkEB7x'],
  sig: 'U1NIU0lHAAAAAQAAADMAAAALc3NoLWVkMjU1MTkAAAAgCEEQLVJ4AMAERkzr6HzTQFLh/eQn1LbQNz5XueQQHvEAAAAFY2Fub24AAAAAAAAABnNoYTUxMgAAAFMAAAALc3NoLWVkMjU1MTkAAABAgk1OJMq5U0ADTsuBrFWOpV8SArnpkM0/7hhLGaa5CBjhPT7K8NlB7zADnd1E3vCx44wFO72xxRGruKvZAMrNCQ==',
};

test('no key is bound: the page writes none, and one in the record leaves answers counted, as at the door', () => {
  assert.throws(() => payload({ op: 'key', keys: BO_KEY.keys }), /never writes key/);
  const spans = founders('ana', 'bo');
  const q = idOf(2000, 'ana', QUIET);
  const ops = [
    rec(1000, 'ana', decide('everyone')),
    rec(2000, 'ana', QUIET),
    raw(BO_KEY.ts_unix, 'bo', BO_KEY),
    rec(2100, 'bo', agree(q)),
  ];
  assert.equal(
    status(view(read(spans, ops), BO_KEY.ts_unix + 1), q),
    'agreed',
    'bo’s agreement still counts',
  );
});

test('the group is never said as a person', () => {
  const spans = founders('ana', 'bo');
  const q = idOf(2000, 'ana', QUIET);
  const v = view(
    read(spans, [
      rec(1000, 'ana', decide('consent')),
      rec(2000, 'ana', QUIET),
      rec(2100, 'bo', agree(q)),
    ]),
    3000,
  );
  for (const p of v.proposals) {
    assert.match(p.by, /^(ana|bo)-key$/);
    for (const s of p.answers) assert.match(s.by, /^(ana|bo)-key$/);
  }
});

test('no draw, rotation or subsidiarity is offered', () => {
  for (const op of ['draw_commit', 'draw_secret', 'draw_reveal', 'allot', 'allocation', 'policy']) {
    assert.ok(!OFFERS.includes(op), `${op} is offered`);
    assert.throws(() => payload({ op }), /never writes/);
  }
});

// The group's grant of bo's say in g1 from its founding, as eudoxia's record reader mints it (group/record.rs `membership`).
const BOS = 'can-b733d4145bab';

test('no say over the group is granted or taken but by joining and leaving', () => {
  for (const op of ['grant', 'withdraw', 'revert'])
    assert.ok(!OFFERS.includes(op), `${op} is offered`);
  const spans = founders('ana', 'bo');
  const q = idOf(3000, 'ana', QUIET);
  const ops = [
    rec(1000, 'ana', decide('consent')),
    raw(1500, 'ana', { op: 'grant', holder: 'human:dee', scope: ROOT }),
    raw(1600, 'ana', { op: 'revert', targets: [BOS] }),
    raw(1700, 'ana', { op: 'withdraw', holder: 'human:bo', scope: ROOT }),
    rec(3000, 'ana', QUIET),
    rec(3100, 'dee', object(q, 'Too strict.')),
  ];
  assert.equal(status(view(read(spans, ops), 3000 + 3 * DAY), q), 'agreed', 'dee was given no say');
  // Bo was stood down by nobody: his objection still turns it down.
  const objected = [...ops, rec(3200, 'bo', object(q, 'Too strict.'))];
  assert.equal(status(view(read(spans, objected), 3000 + 3 * DAY), q), 'not in effect');
});

for (const [chose, to] of [
  ['everyone', 'most'],
  ['most', 'everyone'],
]) {
  test(`a group that shrinks can still change how it decides (${CHOICES[chose].words})`, () => {
    // Four answer; kim leaves; the three left propose another way and all three agree. A change is judged by the rule
    // in force (canon ratify.rs:19-29), so a count of four would hold it for ever.
    const spans = [...founders('ana', 'bo', 'dee'), span('kim', null, 5000)];
    const change = decide(to);
    const c = idOf(6000, 'ana', change);
    const ops = [
      rec(1000, 'ana', decide(chose)),
      rec(6000, 'ana', change),
      rec(6100, 'bo', agree(c)),
      rec(6200, 'dee', agree(c)),
    ];
    const v = view(read(spans, ops), 7000);
    assert.equal(status(v, c), 'agreed', 'the three change their rule');
    assert.equal(rule(v, c).kind, 'procedure');
    assert.deepEqual(v.procedures[''], change.rule);
  });
}

test('someone who joins after a rule is proposed is not counted toward it', () => {
  const spans = [
    ...founders('ana', 'bo', 'dee'),
    span('eve', null, 1500),
    span('fay', null, 1600),
    span('cy', 2500),
  ];
  const q = idOf(2000, 'ana', QUIET);
  const ops = [
    rec(1000, 'ana', decide('most')),
    rec(2000, 'ana', QUIET),
    rec(2550, 'cy', object(q, 'I was not asked.')),
    rec(2600, 'bo', agree(q)),
  ];
  assert.equal(
    status(view(read(spans, ops), 3000), q),
    'agreed',
    'ana and bo are more than half of the three',
  );
});

test('the page answers at this computer’s clock: an entry dated ahead of it is not counted until its time', () => {
  const spans = founders('ana', 'bo', 'cy');
  const change = decide('everyone');
  const c = idOf(2000, 'ana', change);
  const ops = [
    rec(1000, 'ana', decide('most')),
    rec(2000, 'ana', change),
    rec(2100, 'bo', agree(c)),
  ];
  const before = view(read(spans, ops), 2099);
  assert.deepEqual(
    [status(before, c), before.procedures[''], before.behind],
    ['proposed', { rule: 'majority' }, 1],
  );
  const at = view(read(spans, ops), 2100);
  assert.deepEqual([status(at, c), at.procedures['']], ['agreed', change.rule]);
});

test('a consent wait ends at its deadline to the second, not a second before', () => {
  const spans = founders('ana', 'bo');
  const q = idOf(2000, 'ana', QUIET);
  const ops = [rec(1000, 'ana', decide('consent')), rec(2000, 'ana', QUIET)];
  const deadline = 2000 + 2 * DAY;
  assert.equal(status(view(read(spans, ops), deadline - 1), q), 'proposed');
  assert.equal(status(view(read(spans, ops), deadline), q), 'agreed');
});

test('an answer the page could not read is said as unread, never as a group whose people are unsettled', () => {
  const traced = [];
  assert.deepEqual(
    view({ ...read(founders('ana'), []), spans: null }, 3000, (w, f) => traced.push([w, f])),
    { unsettled: true },
  );
  assert.deepEqual(traced, [['unsettled', { group: G }]]);
  assert.throws(
    () => view({}, 3000),
    /^Error: this computer’s answer doesn’t say who is in your group$/,
  );
});

/** Ada (first key A) and Cathy (C); `act` at `ts` by `person`, first key `key`: as this page writes it when `keyed`,
 * else as a page before keys did. */
const TWINS = [
  ['Ada', 'A'],
  ['A', 'B'],
  ['Cathy', 'C'],
].map(([person, key]) => ({ ...span(person), person_key: key }));
const by = (ts, person, key, act, keyed = false) => ({
  ...raw(ts, person, act),
  person_key: key,
  payload: keyed ? payload(act) : { kind: 'act', app: 'canon', act },
});
const SAME = propose('The same rule');
// Ada's SAME at 2000 as a page before keys named it, by her name (canon's id for it as `human:Ada`).
const ADAS = 'can-e6a8764d4833';

test('an older reference to a voided act stays on it, never moved to what corrected it', () => {
  const p = { ...by(2000, 'Ada', 'A', SAME), voided: true };
  const fix = { ...by(2050, 'Ada', 'A', propose('The right rule'), true), corrects: p.id };
  const vote = by(2100, 'Cathy', 'C', agree(ADAS));
  const most = by(1000, 'Ada', 'A', decide('most'), true);
  const v = view(read(TWINS, [most, p, fix, vote]), 3000);
  const right = v.proposals.find((x) => x.text === 'The right rule');
  assert.deepEqual(right.answers, [], 'Cathy’s yes was to the voided one');
  // Unvoided, the same yes is Ada's rule's: the name the old page wrote is read as her first key.
  const kept = view(read(TWINS, [most, { ...p, voided: false }, vote]), 3000);
  const same = kept.proposals.find((x) => x.text === 'The same rule');
  assert.deepEqual(
    same.answers.map((s) => s.by),
    ['C'],
  );
});

test('a correction is its writer’s undoing, the corrected line kept, as door/house.rs reads it', () => {
  const most = by(1000, 'Ada', 'A', decide('most'), true);
  const p = { ...by(2000, 'Ada', 'A', SAME, true), voided: true };
  const fix = { ...by(2050, 'Ada', 'A', SAME, true), payload: null, corrects: p.id };
  const prose = (ops) => view(read(TWINS, ops), 3000).proposals.filter((x) => x.kind === 'prose');
  assert.deepEqual(prose([most, p, fix]), []);
  assert.equal(prose([most, { ...p, voided: false }]).length, 1);
});

test('a newcomer who takes a leaver’s name never answers in the leaver’s place', () => {
  // Two standing people never share a name (register.rs NameTaken), but a name frees when its person leaves. The
  // first sam's yes, given while he stood, stays his; the second sam joined after it was proposed.
  const spans = [...founders('ana', 'kim', 'leo', 'eve'), span('sam', null, 1250)];
  spans.push({ ...span('sam', 1300), person_key: 'second-sam-key' });
  const q = idOf(1100, 'ana', QUIET);
  const second = { ...rec(1350, 'sam', object(q, 'I wasn’t here.')), person_key: 'second-sam-key' };
  const ops = [
    rec(1000, 'ana', decide('most')),
    rec(1100, 'ana', QUIET),
    rec(1200, 'sam', agree(q)),
    second,
    rec(1400, 'kim', agree(q)),
  ];
  const v = view(read(spans, ops), 2000);
  assert.equal(status(v, q), 'agreed', 'ana, the first sam and kim: 3 of 5');
  assert.deepEqual(
    rule(v, q).answers.map((s) => [s.by, s.agrees]),
    [
      ['sam-key', true],
      ['second-sam-key', false],
      ['kim-key', true],
    ],
  );
  // Written for "sam" by someone else's computer once two have been called sam: it can't be told whose, so no one's.
  const through = view(read(spans, [...ops, rec(1500, 'leo', agree(q), 'sam')]), 2000);
  assert.equal(rule(through, q).answers.length, 3);
  // Written for "sam" before the second sam joined: the first sam's, whoever takes the name later.
  const then = view(read(spans, [...ops, rec(1210, 'leo', agree(q), 'sam')]), 2000);
  assert.deepEqual(
    rule(then, q)
      .answers.filter((x) => x.via)
      .map((x) => [x.by, x.via]),
    [['sam-key', 'leo-key']],
  );
});

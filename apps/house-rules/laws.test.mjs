// House rules' laws (row canon-house; svrn-docs rings/current/CANON_IN_SVRNGS.md
// §3, §8): what the glue (house.js) hands the build the door asks, and what it
// hands back, held against that build itself (vendor/canon.js, Eudoxia's group
// fold with canon judging inside it), run under node as the page runs it.
// Each law is red on a plant its commit names.

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { bind } from './vendor/call.mjs';
import * as canonJs from './vendor/canon.js';
import { CHOICES, OFFERS, agree, decide, fold, object, payload, propose } from './house.js';

const call = bind(canonJs);
const G = 'g1';
const DAY = 86_400;
const key = (person) => `${person}-key`;
const human = (person) => `human:${person}`;
const span = (person, joined = null, left = null) => ({
  person,
  joined,
  left,
  person_key: key(person),
});
const founders = (...people) => people.map((p) => span(p));
let n = 0;
/** An entry as svrngs admits one, `payload` written by `person`'s computer for `as`: signed by that computer's key. */
const entry = (ts, person, payload, as) => ({
  id: `r${++n}`,
  actor: `${person}-device`,
  seq: n,
  ts_unix: ts,
  person,
  person_key: key(person),
  on_behalf_of: as,
  voided: false,
  payload,
});
/** A record of House rules, `act` written by `person`'s computer for `as`. */
const rec = (ts, person, act, as = person) => entry(ts, person, payload(act), as);
/** The same, without the page's check of what it writes: what a changed page could record. */
const raw = (ts, person, act, as = person) =>
  entry(ts, person, { kind: 'act', app: 'canon', act }, as);
const read = (spans, ops) => ({
  you: spans[0].person,
  group: G,
  people: spans.filter((s) => s.left == null).map((s) => s.person),
  spans,
  ops,
});
/** The id the page names `act` recorded at `ts` for `by` by: canon's, made by their name, as every page makes it. */
const idOf = (ts, by, act) =>
  JSON.parse(call({ call: 'act', kind: act, ts_unix: ts, actor: human(by) })).id;
/** What a page before Eudoxia derives (house.js at e87c00941:66-84, :268-307): the house's membership, then each act
 * as its writer's name, handed to canon. */
const before = (spans, ops, now) => {
  const house = `house:${G}`;
  const mint = (kind, ts, actor) => call({ call: 'act', kind, ts_unix: ts, actor }).trim();
  const members = [mint({ op: 'grant', holder: house, scope: 'house' }, 0, house)];
  for (const s of spans)
    members.push(
      mint({ op: 'grant', holder: human(s.person), scope: 'house' }, s.joined ?? 1, house),
    );
  const order = (a, b) => JSON.parse(a).ts_unix - JSON.parse(b).ts_unix || (a < b ? -1 : 1);
  const acts = ops.map((o) => mint(o.payload.act, o.ts_unix, human(o.on_behalf_of ?? o.person)));
  return call({ call: 'derive', acts: [...members.sort(order), ...acts].join('\n'), now });
};

const QUIET = propose('Quiet hours are 10pm to 7am');
const status = (view, id) => view.rules.find((r) => r.id === id)?.status.status;

test('an act is its writer’s, never its text’s; another computer’s writing for someone is never theirs alone', () => {
  const spans = founders('ana', 'bo', 'kim');
  const q = idOf(2000, 'ana', QUIET);
  const ops = [
    rec(1000, 'ana', decide('everyone')),
    rec(2000, 'ana', QUIET),
    rec(2100, 'kim', agree(q)),
    raw(2200, 'kim', { ...agree(q), actor: human('bo') }),
  ];
  const view = fold(call, read(spans, ops), 3000);
  assert.equal(status(view, q), 'proposed', 'kim’s act naming bo is not bo’s agreement');
  assert.deepEqual(
    view.dropped.map((d) => [d.by, d.why]),
    [['kim', 'it speaks as someone other than who wrote it']],
  );
  const through = fold(call, read(spans, [...ops, rec(2300, 'kim', agree(q), 'bo')]), 3000);
  // Tied to kim's key, not bo's: it could be bo's agreement or nobody's, so the rule waits, as at the door.
  assert.equal(
    status(through, q),
    'unsure',
    'bo’s agreement, written through kim’s computer, leaves the rule undecided',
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
  const view = fold(call, read(spans, ops), 3000);
  // Three of three agree by the end, and canon refuses it: kim objected first.
  assert.deepEqual(
    view.rules.map((r) => r.status),
    [{ status: 'refused', by: 'kim', why: 'It is too early for the night shift.' }],
  );
});

test('a person outside the house has no say', () => {
  const spans = founders('ana', 'bo');
  const q = idOf(2000, 'ana', QUIET);
  const ops = [
    rec(1000, 'ana', decide('consent')),
    rec(2000, 'ana', QUIET),
    rec(2100, 'dee', object(q, 'I never agreed to this.')),
  ];
  const view = fold(call, read(spans, ops), 2000 + 3 * DAY);
  assert.equal(status(view, q), 'active', 'dee’s objection is said and does not count');
  assert.equal(view.rules[0].said.length, 1);
});

test('the first question’s answer is the whole house’s rule', () => {
  assert.deepEqual(Object.keys(CHOICES), ['consent', 'most', 'everyone']);
  assert.deepEqual(decide('consent').rule, { rule: 'consent', days: 2 });
  assert.deepEqual(decide('most').rule, { rule: 'majority' });
  assert.deepEqual(decide('everyone').rule, { rule: 'unanimous' });
  const spans = founders('ana', 'bo', 'kim', 'dee');
  const before = fold(call, read(spans, []), 3000);
  assert.equal(before.rule, null, 'no rule nobody chose');
  const view = fold(call, read(spans, [rec(1000, 'ana', decide('most'))]), 3000);
  assert.deepEqual(view.rule, { rule: 'majority' });
});

test('an act that speaks as the house, or as anyone but its writer, is refused', () => {
  const spans = founders('ana', 'bo');
  const q = idOf(2000, 'ana', QUIET);
  const ops = [
    rec(1000, 'ana', decide('consent')),
    rec(2000, 'ana', QUIET),
    raw(2000 + 3 * DAY, 'dee', { op: 'retract', target: q, actor: `house:${G}` }),
  ];
  const view = fold(call, read(spans, ops), 2000 + 4 * DAY);
  assert.equal(status(view, q), 'active');
  assert.deepEqual(
    view.dropped.map((d) => d.why),
    ['it speaks as someone other than who wrote it'],
  );
});

test('under “unless someone objects”, a person’s objection counts', () => {
  const spans = founders('ana', 'bo');
  const q = idOf(2000, 'ana', QUIET);
  const ops = [
    rec(1000, 'ana', decide('consent')),
    rec(2000, 'ana', QUIET),
    rec(2100, 'bo', object(q, 'Not on Fridays.')),
  ];
  const view = fold(call, read(spans, ops), 2000 + 3 * DAY);
  assert.deepEqual(view.rules[0].status, { status: 'refused', by: 'bo', why: 'Not on Fridays.' });
});

test('a past rule keeps its agreement when someone joins later', () => {
  const q = idOf(2000, 'ana', QUIET);
  const ops = [
    rec(1000, 'ana', decide('most')),
    rec(2000, 'ana', QUIET),
    rec(2100, 'bo', agree(q)),
  ];
  const then = fold(call, read(founders('ana', 'bo', 'kim'), ops), 3000);
  assert.equal(status(then, q), 'active');
  const later = fold(call, read([...founders('ana', 'bo', 'kim'), span('cy', 5000)], ops), 6000);
  assert.equal(status(later, q), 'active', 'cy joining does not undo it');
  assert.deepEqual(later.deciding, ['ana', 'bo', 'kim', 'cy']);
});

test('a name with a dot is a person, never a corner of someone else’s', () => {
  const spans = founders('ana', 'jo.b');
  const q = idOf(2000, 'ana', QUIET);
  const ops = [
    rec(1000, 'ana', decide('everyone')),
    rec(2000, 'ana', QUIET),
    rec(2100, 'jo.b', agree(q)),
  ];
  const view = fold(call, read(spans, ops), 3000);
  assert.equal(status(view, q), 'active', 'jo.b’s agreement counts');
  assert.deepEqual(view.deciding, ['ana', 'jo.b']);
});

test('what the house holds is the same, ids included, however its people are listed', () => {
  const spans = [span('ana'), span('bo', 1500), span('cy', 1600, 1700), span('dee', 1800)];
  const q = idOf(2000, 'ana', QUIET);
  const ops = [
    rec(1000, 'ana', decide('most')),
    rec(2000, 'ana', QUIET),
    rec(2100, 'bo', agree(q)),
  ];
  const once = fold(call, read(spans, ops), 3000);
  const reversed = fold(call, { ...read(spans, ops), spans: [...spans].reverse() }, 3000);
  assert.deepEqual(reversed.rules, once.rules);
  assert.deepEqual(reversed.rule, once.rule);
});

test('an entry dated at or before the house began is not counted', () => {
  const view = fold(call, read(founders('ana'), [rec(1, 'ana', QUIET)]), 3000);
  assert.deepEqual(
    view.dropped.map((d) => d.why),
    ['it is dated before your house began'],
  );
  assert.deepEqual(view.rules, []);
});

// A key canon's own CLI bound to human:bo (`canon identify`, canon 0.3.0),
// signed by a key made for this test alone.
const BO_KEY = {
  id: 'can-90fed5154eb2',
  v: 3,
  ts_unix: 1792264278,
  actor: 'human:bo',
  op: 'key',
  keys: ['ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIAhBEC1SeADABEZM6+h800BS4f3kJ9S20Dc+V7nkEB7x'],
  sig: 'U1NIU0lHAAAAAQAAADMAAAALc3NoLWVkMjU1MTkAAAAgCEEQLVJ4AMAERkzr6HzTQFLh/eQn1LbQNz5XueQQHvEAAAAFY2Fub24AAAAAAAAABnNoYTUxMgAAAFMAAAALc3NoLWVkMjU1MTkAAABAgk1OJMq5U0ADTsuBrFWOpV8SArnpkM0/7hhLGaa5CBjhPT7K8NlB7zADnd1E3vCx44wFO72xxRGruKvZAMrNCQ==',
};

test('no key is bound: the page writes none, and one in the record is set aside, and said', () => {
  assert.throws(() => payload({ op: 'key', keys: BO_KEY.keys }), /never writes key/);
  const spans = founders('ana', 'bo');
  const q = idOf(2000, 'ana', QUIET);
  const ops = [
    rec(1000, 'ana', decide('everyone')),
    rec(2000, 'ana', QUIET),
    raw(BO_KEY.ts_unix, 'bo', BO_KEY),
    rec(2100, 'bo', agree(q)),
  ];
  const view = fold(call, read(spans, ops), BO_KEY.ts_unix + 1);
  assert.equal(status(view, q), 'active', 'bo’s agreement still counts');
  assert.deepEqual(
    view.dropped.map((d) => [d.id, d.by, d.why]),
    [[ops[2].id, 'bo', 'it ties a sign-in to a name, which House rules never checks']],
    'set aside as canon finds it unverified, and said',
  );
});

test('an answer the page writes is read by a page from before Eudoxia', () => {
  // Others' computers may run an older page: every answer this one writes must name what that page names.
  const spans = founders('ana', 'bo');
  const ops = [rec(1000, 'ana', decide('most')), rec(2000, 'ana', QUIET)];
  const q = fold(call, read(spans, ops), 2001).rules[0].id;
  ops.push(rec(2100, 'bo', agree(q)));
  const old = before(spans, ops, 3000);
  const quiet = old.commitments.find((c) => c.text === QUIET.text);
  const yes = old.positions.find((p) => p.about === quiet.id);
  assert.equal(yes?.position.pull, 'toward', 'bo’s yes reaches the rule there');
  assert.equal(status(fold(call, read(spans, ops), 3000), q), 'active', 'and here');
});

test('a setting put where nobody in the house has a say binds nothing, and is said', () => {
  // Typed by hand into Propose a rule (index.js), its scope outside the house: the fold never reads it in force.
  const spans = founders('ana', 'bo');
  const lends = propose(
    'eudoxia.group-setting/1 {"scope":"lends","value":{"limit":{"at_once":1}}}',
  );
  const inside = propose(
    'eudoxia.group-setting/1 {"scope":"house.lends","value":{"limit":{"at_once":1}}}',
  );
  const ops = [rec(1000, 'ana', decide('most')), rec(2000, 'ana', lends), rec(2100, 'ana', inside)];
  const view = fold(call, read(spans, ops), 3000);
  assert.deepEqual(
    view.dropped.map((d) => [d.id, d.why]),
    [[ops[1].id, 'it is about something nobody in your house decides']],
    'outside the house: no effect, and said',
  );
  assert.equal(view.rules.length, 1, 'inside the house: a proposal like any other');
});

test('the house is never said as a person', () => {
  const spans = founders('ana', 'bo');
  const view = fold(
    call,
    read(spans, [rec(1000, 'ana', decide('consent')), rec(2000, 'ana', QUIET)]),
    3000,
  );
  assert.deepEqual(view.deciding, ['ana', 'bo']);
  assert.deepEqual(view.dropped, []);
});

test('no draw, rotation or subsidiarity is offered: canon 0.5.0 counts the house in their pools', () => {
  for (const op of ['draw_commit', 'draw_secret', 'draw_reveal', 'allot', 'allocation', 'policy']) {
    assert.ok(!OFFERS.includes(op), `${op} is offered`);
    assert.throws(() => payload({ op }), /never writes/);
  }
});

test('no say over the house is granted or taken but by joining and leaving', () => {
  for (const op of ['grant', 'withdraw']) assert.ok(!OFFERS.includes(op), `${op} is offered`);
  const spans = founders('ana', 'bo');
  const q = idOf(3000, 'ana', QUIET);
  const ops = [
    rec(1000, 'ana', decide('consent')),
    raw(1500, 'ana', { op: 'grant', holder: human(key('dee')), scope: 'house' }),
    raw(1700, 'ana', { op: 'withdraw', holder: human(key('bo')), scope: 'house' }),
    rec(3000, 'ana', QUIET),
    rec(3100, 'dee', object(q, 'Too strict.')),
  ];
  const view = fold(call, read(spans, ops), 3000 + 3 * DAY);
  assert.equal(status(view, q), 'active', 'dee was given no say');
  assert.deepEqual(view.deciding, ['ana', 'bo'], 'bo was stood down by nobody');
  assert.deepEqual(
    view.dropped.map((d) => d.why),
    Array(2).fill('it gives or takes a say in the house, which only joining or leaving it does'),
  );
});

for (const [chose, to] of [
  ['everyone', 'most'],
  ['most', 'everyone'],
]) {
  test(`a house that shrinks can still change how it decides (${CHOICES[chose].words})`, () => {
    // Four answer; kim leaves; the three left propose another way and all
    // three agree. A change is judged by the rule in force (canon
    // ratify.rs:19-29), so a count of four would hold it for ever.
    const spans = [...founders('ana', 'bo', 'dee'), span('kim', null, 5000)];
    const change = decide(to);
    const c = idOf(6000, 'ana', change);
    const ops = [
      rec(1000, 'ana', decide(chose)),
      rec(6000, 'ana', change),
      rec(6100, 'bo', agree(c)),
      rec(6200, 'dee', agree(c)),
    ];
    const view = fold(call, read(spans, ops), 7000);
    assert.equal(
      view.changes.find((x) => x.id === c)?.verdict.verdict,
      'active',
      'the three change their rule',
    );
    assert.deepEqual(view.rule, change.rule);
  });
}

test('someone who joins after a rule is proposed is not counted toward it', () => {
  // Five answer "most of you agree"; eve and fay leave; ana proposes, and the
  // three in the house then decide it. cy joins after and objects: more than
  // half of the three agreed, so it holds.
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
  const view = fold(call, read(spans, ops), 3000);
  assert.equal(status(view, q), 'active', 'ana and bo are more than half of the three');
  assert.deepEqual(view.deciding, ['ana', 'bo', 'dee', 'cy']);
});

test('one answer has one clock: an agreement timed ahead of the browser’s clock is in force when the page asks', () => {
  // svrngs times a new act after every act it holds (crates/svrngs-core/src/
  // command.rs:243-250), so bo's agreement, written in the second of ana's
  // change, is timed a second ahead of the browser's clock; the page asks
  // right after, at that clock (index.js, `Date.now()`), and says the rule
  // the agreement passed (#206; svrn-docs rings/demo/runs/canon/2026-10-17-house/same_second.mjs).
  const spans = founders('ana', 'bo', 'cy');
  const change = decide('everyone');
  const c = idOf(2000, 'ana', change);
  const ops = [
    rec(1000, 'ana', decide('most')),
    rec(2000, 'ana', change),
    rec(2100, 'bo', agree(c)),
  ];
  const view = fold(call, read(spans, ops), 2099);
  assert.equal(view.changes.find((x) => x.id === c)?.verdict.verdict, 'active');
  assert.deepEqual(
    view.rule,
    change.rule,
    'the rule bo’s agreement passed, not the one it replaced',
  );
});

test('a line timed more than 300 s ahead is judged as the door judges it: from then, never now', () => {
  // The page and the door ask octavia one moment (group::judged_at; door/governed/house.rs `held_at`, its test
  // a_record_is_judged_at_the_newest_time_it_holds_within_reach): the newest entry up to 300 s past the clock.
  const spans = founders('ana', 'bo', 'cy');
  const change = decide('everyone');
  const c = idOf(2000, 'ana', change);
  const by = (yes) => [
    rec(1000, 'ana', decide('most')),
    rec(2000, 'ana', change),
    rec(yes, 'bo', agree(c)),
  ];
  const verdict = (yes) => {
    const traced = [];
    const view = fold(call, read(spans, by(yes)), 2000, (what, f) => traced.push([what, f]));
    const at = traced.find(([what]) => what === 'fold asked')[1].at;
    return [view.changes.find((x) => x.id === c)?.verdict.verdict, at];
  };
  assert.deepEqual(verdict(2300), ['active', 2300], 'bo’s yes 300 s ahead: held, so in force');
  assert.deepEqual(
    verdict(2301),
    ['proposed', 2000],
    'bo’s yes 301 s ahead: from then, as at the door',
  );
});

test('an answer the page could not read is said as unread, never as a house whose people are unsettled', () => {
  // svrngs says a house whose people are unsettled as `spans: null`
  // (crates/svrngs-node/src/carried.rs `acts`); an answer with no `spans` at
  // all, as index.js made of a body that was not JSON (`{}`), is one the page
  // could not read, and says so (#209).
  assert.deepEqual(fold(call, { ...read(founders('ana'), []), spans: null }, 3000), {
    unsettled: true,
  });
  assert.throws(
    () => fold(call, {}, 3000),
    /^Error: this computer’s answer doesn’t say who is in your house$/,
  );
});

test('every decision the glue makes is traced, what isn’t counted with why', () => {
  // AGENTS.md 1: what the page says to a person is also said, at debug, to
  // whoever reads why (#210).
  const traced = [];
  const trace = (what, fields) => traced.push([what, fields]);
  const spans = founders('ana', 'bo', 'kim');
  const q = idOf(2000, 'ana', QUIET);
  const ops = [
    rec(1000, 'ana', decide('most')),
    rec(2000, 'ana', QUIET),
    raw(2100, 'bo', { op: 'assert' }),
    raw(2200, 'kim', { ...agree(q), actor: human('bo') }),
    rec(2300, 'bo', agree(q)),
  ];
  fold(call, read(spans, ops), 2099, trace);
  const [, , refused, speaks, agreed] = ops;
  assert.deepEqual(
    traced.filter(([what]) => what === 'not counted').map(([, f]) => f),
    [
      {
        id: refused.id,
        by: 'bo',
        via: null,
        why: 'this version of House rules can’t read it',
      },
      {
        id: speaks.id,
        by: 'kim',
        via: null,
        why: 'it speaks as someone other than who wrote it',
      },
    ],
  );
  assert.deepEqual(traced.find(([what]) => what === 'fold asked')?.[1], {
    asked: 2099,
    at: agreed.ts_unix,
  });
  assert.deepEqual(traced.find(([what]) => what === 'how the house decides')?.[1], {
    rule: { rule: 'majority' },
  });
  const unsettled = [];
  fold(call, { ...read(spans, []), spans: null }, 3000, (what, fields) =>
    unsettled.push([what, fields]),
  );
  assert.deepEqual(unsettled, [['unsettled', { group: G }]]);
});

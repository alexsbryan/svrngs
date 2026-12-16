// Group rules' settings (svrn-docs rings/current/CONCENTRIC_ACCESS.md; eudoxia-access-model-report lean-plan §1.1, §3.2):
// what the page writes for the door (crates/svrngs-node/src/door/house.rs) to enforce, one typed proposal per setting,
// read back through eudoxia's lean engine (vendor/decide/), the door's own, and held against eudoxia's vectors
// (vendor/decide/conformance/group.json).

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import {
  ROOT,
  SETTING,
  agree,
  decide,
  group,
  jobOf,
  limitOf,
  object,
  payload,
  proposeSetting,
  sayNeeds,
  sayRule,
  saySetting,
  seatOf,
  settingText,
  view,
} from './house.js';

const DAY = 86_400;
const spans = ['ana', 'bo', 'cy'].map((p) => ({
  person: p,
  joined: null,
  left: null,
  person_key: `${p}-key`,
}));
const KEYS = spans.map((s) => s.person_key);
let n = 0;
const rec = (ts, person, act) => ({
  id: `r${++n}`,
  ts_unix: ts,
  person,
  person_key: `${person}-key`,
  on_behalf_of: person,
  voided: false,
  payload: payload(act),
});
/** Ada's films, five at once, featuring for at most 3 days; Bo's printer. */
const SHARED = {
  lends: [
    {
      name: 'films',
      thing: 'films',
      label: 'f',
      lender: 'ada',
      lender_key: 'ada-key',
      at_once: 5,
      guests: true,
      governed: [{ verb: 'feature', unit: 'days', most: 3 }],
    },
    {
      name: 'printer',
      thing: 'printer',
      label: 'p',
      lender: 'bo',
      lender_key: 'bo-key',
      at_once: null,
      guests: true,
      governed: [],
    },
  ],
  unlisted: [],
};
const read = (ops) => ({ you: 'ana', you_key: 'ana-key', group: 'g1', spans, shared: SHARED, ops });
/** The id of the proposal `by` filed at `ts`, as the engine folded `ops`. */
const idAt = (ops, ts, by) =>
  view(read(ops), ts).state.proposals.find((p) => p.filed === ts && p.by === `${by}-key`).act;
/** A group deciding by most of it. */
const most = () => [rec(1000, 'ana', decide('most'))];
/** Setting `value` proposed by `by` at `ts`, replacing `old`, under `scope`: its id. */
function put(ops, value, ts, { by = 'ana', old = [], scope = null } = {}) {
  const act = proposeSetting(settingText(value, scope), old);
  ops.push(rec(ts, by, act));
  return idAt(ops, ts, by);
}
const films = (at_once) => ({ limit: { thing: 'films', at_once } });
const of = (v, id) => v.proposals.find((p) => p.id === id);
const thing = (v, name = 'films') => v.things.find((t) => t.name === name);
const ctxOf = (v) => ({
  names: Object.fromEntries(spans.map((s) => [s.person_key, s.person])),
  you: 'ana-key',
  things: new Map(v.things.map((t) => [t.id, t])),
  jobs: new Map([...v.held.values()].filter((h) => h.value?.job).map((h) => [h.act, h.value.job])),
  held: v.held,
});

test('a setting is one act, its text the exact terms eudoxia writes, and nothing else carries them', () => {
  assert.equal(
    settingText(limitOf({ thing: 'films', at_once: 2, members: ['cy-key', 'bo-key'] }, KEYS)),
    `${SETTING}{"value":{"limit":{"thing":"films","at_once":2,"members":["bo-key","cy-key"]}}}`,
  );
  // eudoxia's own texts (Setting::text), as its vectors hold them, written alike by the page's builders.
  const texts = new Set(
    JSON.parse(
      readFileSync(new URL('./vendor/decide/conformance/group.json', import.meta.url), 'utf8'),
    ).vectors.flatMap((v) =>
      v.input.fold.record.entries
        .map((e) => e.payload?.act?.text)
        .filter((t) => t?.startsWith(SETTING)),
    ),
  );
  for (const mine of [
    settingText(films(2), ROOT),
    settingText({ limit: { thing: 'films', most: { feature: { unit: 'days', value: 2 } } } }, ROOT),
    settingText(
      jobOf({
        thing: 'films',
        name: 'curator',
        may: ['feature'],
        starts: 'on_acceptance',
        takes: 'named',
      }),
      ROOT,
    ),
  ])
    assert.ok(texts.has(mine), mine);
  const ops = most();
  const id = put(ops, films(2), 1300);
  assert.equal(ops.length, 2, 'one entry');
  assert.deepEqual(of(view(read(ops), 1350), id).state, 'proposed');
  ops.push(rec(1400, 'bo', agree(id)));
  const v = view(read(ops), 1500);
  assert.deepEqual(
    [of(v, id).state, of(v, id).setting],
    ['agreed', { value: { limit: { at_once: 2, thing: 'films' } } }],
  );
  assert.ok(
    !v.proposals.some((p) => p.kind === 'prose'),
    'a setting is not said again among the rules',
  );
});

test('no authority before assent: proposed alone, a setting narrows nothing', () => {
  const ops = most();
  const id = put(ops, films(2), 1300);
  const before = view(read(ops), 1350);
  assert.equal(thing(before).layers.group.at_once, null);
  assert.equal(of(before, id).state, 'proposed');
  ops.push(rec(1400, 'bo', agree(id)));
  assert.equal(thing(view(read(ops), 1400)).layers.group.at_once, 2);
});

test('a setting filed before any procedure, or in the second one was chosen, never counts, however answered', () => {
  for (const filed of [900, 1000]) {
    const ops = [];
    const id = put(ops, films(2), filed);
    ops.push(rec(1000, 'ana', decide('most')));
    ops.push(rec(1100, 'bo', agree(id)), rec(1101, 'cy', agree(id)));
    const p = of(view(read(ops), 1200), id);
    assert.deepEqual([p.state, p.why], ['not in effect', 'no_procedure'], `filed ${filed}`);
    assert.equal(thing(view(read(ops), 1200)).layers.group.at_once, null);
  }
});

test('a yes in the second of the proposal, or dated before it, counts for nothing; a later one counts', () => {
  for (const at of [1300, 1299]) {
    const ops = most();
    const id = put(ops, films(2), 1300);
    ops.push(rec(at, 'bo', agree(id)));
    assert.equal(of(view(read(ops), 1500), id).state, 'proposed', `yes at ${at}`);
    ops.push(rec(1301, 'bo', agree(id)));
    assert.equal(of(view(read(ops), 1500), id).state, 'agreed');
  }
});

test('a setting filed before its group adopted a way of its own for shared things stays out; filed afresh, it counts', () => {
  // The reviewer's playground re-anchored (lean-plan §3.2): a scope with no procedure adopted before filing decides nothing.
  const ops = most();
  const early = put(ops, films(2), 1050, { scope: ROOT });
  const apart = decide('most', ROOT);
  ops.push(rec(1100, 'ana', apart));
  ops.push(rec(1200, 'bo', agree(idAt(ops, 1100, 'ana'))));
  ops.push(rec(1400, 'bo', agree(early)));
  let v = view(read(ops), 1500);
  assert.equal(v.scope, ROOT, 'settings are now proposed under their own way');
  assert.deepEqual([of(v, early).state, of(v, early).why], ['not in effect', 'no_procedure']);
  const fresh = put(ops, films(2), 1600, { scope: ROOT });
  ops.push(rec(1700, 'bo', agree(fresh)), rec(1701, 'cy', agree(fresh)));
  v = view(read(ops), 1800);
  assert.equal(of(v, fresh).state, 'agreed');
  assert.deepEqual(
    of(v, fresh).answers.map((s) => s.at),
    [1700, 1701],
  );
});

test('a change replaces exactly the settings it names, and only once agreed', () => {
  const ops = most();
  const old = put(ops, films(2), 1300);
  ops.push(rec(1400, 'bo', agree(old)));
  assert.deepEqual(proposeSetting('x', [old]), { op: 'supersede', text: 'x', old: [old] });
  const id = put(ops, films(3), 1500, { old: [old] });
  assert.equal(
    thing(view(read(ops), 1550)).layers.group.at_once,
    2,
    'the old one holds while the change waits',
  );
  ops.push(rec(1600, 'bo', agree(id)));
  const v = view(read(ops), 1700);
  assert.deepEqual(
    [old, id].map((x) => [of(v, x).state, of(v, x).why]),
    [
      ['not in effect', 'superseded'],
      ['agreed', null],
    ],
  );
  assert.equal(thing(v).layers.group.at_once, 3);
});

test('a value that fails is never proposed; one written by hand that the engine can’t read closes what it names', () => {
  for (const [v, why] of [
    [{ at_once: 0 }, /whole number, 1 or more/],
    [{ at_once: 2.5 }, /whole number/],
    [{ at_once: -1 }, /whole number/],
    [{ at_once: Number.NaN }, /whole number/],
    [{ at_once: 70000 }, /70000 is more than a group can set/],
    [{ members: ['dee-key'] }, /has left your group: untick them/],
    [{ members: ['ana'] }, /has left your group: untick them/],
    [
      { most: { feature: { value: 0, unit: 'days' } } },
      /the most has to be a whole number, 1 or more/,
    ],
    [{ most: { feature: { value: 1.5, unit: 'days' } } }, /the most has to be a whole number/],
    [{}, /set how many at once, no guests, or who may use it/],
  ])
    assert.throws(() => limitOf({ thing: 'films', ...v }, KEYS), why, JSON.stringify(v));
  assert.throws(
    () => jobOf({ thing: 'films', name: 'curator', may: [] }),
    /choose what the job may do/,
  );
  assert.throws(() => jobOf({ thing: 'films', name: ' ', may: ['feature'] }), /name the job/);
  assert.throws(
    () => seatOf({ job: 'can-1', member: 'dee-key' }, KEYS),
    /choose someone in your group/,
  );
  // No one is a choice of its own, never read as everyone.
  assert.deepEqual(limitOf({ thing: 'films', members: [] }, KEYS).limit.members, []);
  // Hours per use, guests at once, guests let in, anything else: no picker writes them, and the engine reads none.
  for (const bad of [
    { thing: 'films', guests: true },
    { thing: 'films', longest: 3600 },
    { thing: 'films', guest_slots: 1 },
    { thing: 'films', colour: 'red' },
    { thing: 'films', at_once: 0 },
    { thing: 'films', at_once: 70000 },
  ]) {
    const ops = most();
    const text = `${SETTING}${JSON.stringify({ value: { limit: bad } })}`;
    ops.push(rec(1300, 'ana', { op: 'assert', text }));
    const id = idAt(ops, 1300, 'ana');
    ops.push(rec(1400, 'bo', agree(id)));
    const v = view(read(ops), 1500);
    assert.deepEqual(
      [of(v, id).state, of(v, id).setting],
      ['agreed, can’t apply', null],
      JSON.stringify(bad),
    );
    assert.deepEqual([thing(v).you.decision, thing(v).you.reason], ['refused', 'unreadable']);
    assert.match(sayRule(of(v, id), ctxOf(v))[0], /can’t apply it, so it is closed for now/);
    assert.equal(thing(v, 'printer').you.decision, 'permit', 'what it doesn’t name stays open');
  }
});

test('a clock behind the newest entry is measured', () => {
  const ops = [rec(1200, 'ana', decide('most'))];
  assert.equal(view(read(ops), 1200 - 301).behind, 301);
  assert.equal(view(read(ops), 5000).behind, -3800);
});

test('one submission counts once: the same proposal written again while open is inert; once settled, afresh', () => {
  // A reply lost after the entry was written, the press repeated a second later: a new id, the same submission.
  const ops = most();
  const first = put(ops, films(2), 1300);
  const again = put(ops, films(2), 1301);
  assert.notEqual(first, again);
  ops.push(rec(1400, 'bo', agree(again)));
  let v = view(read(ops), 1500);
  assert.deepEqual(
    v.proposals.filter((p) => p.kind === 'setting').map((p) => p.id),
    [first],
    'one proposal said',
  );
  assert.deepEqual(v.state.proposals.find((p) => p.act === again).state, {
    state: 'not_in_effect',
    why: 'already_proposed',
  });
  assert.equal(of(v, first).state, 'proposed', 'a yes to the copy is no yes to it');
  ops.push(rec(1410, 'bo', agree(first)));
  v = view(read(ops), 1500);
  assert.equal(of(v, first).state, 'agreed', 'never completes twice: one in force');
  assert.equal(v.held.get(again)?.standing ?? 'out', 'out');
  // Another writer's same words are their own proposal.
  const cys = put(ops, films(2), 1420, { by: 'cy' });
  assert.equal(of(view(read(ops), 1500), cys).state, 'proposed');
  // Settled, the same again is asked afresh.
  const fresh = put(ops, films(2), 1600);
  assert.equal(of(view(read(ops), 1700), fresh).state, 'proposed');
  ops.push(rec(1650, 'bo', agree(fresh)));
  assert.equal(of(view(read(ops), 1700), fresh).state, 'agreed');
});

test('settings dated ahead of this clock are not counted until their time, as at the door', () => {
  const ops = most();
  const id = put(ops, films(2), 1300);
  ops.push(rec(1400, 'bo', agree(id)));
  assert.equal(of(view(read(ops), 1299), id), undefined, 'held back');
  assert.equal(of(view(read(ops), 1399), id).state, 'proposed');
  assert.equal(of(view(read(ops), 1400), id).state, 'agreed');
  // The page's layers are the door's: the same check of the same record at the same second.
  for (const at of [1399, 1400]) {
    const v = view(read(ops), at);
    const door = group({
      check: {
        state: v.state,
        offer: thing(v).lent,
        use: { who: { member: 'cy-key' }, thing: 'films' },
      },
    });
    assert.deepEqual(door.layers.group, thing(v).layers.group, `at ${at}`);
  }
});

test('a consent wait ends at its deadline to the second, and the page says when', () => {
  const ops = [rec(1000, 'ana', decide('consent'))];
  const id = put(ops, films(2), 1301);
  const deadline = 1301 + 2 * DAY;
  assert.equal(of(view(read(ops), deadline - 1), id).state, 'proposed');
  assert.equal(of(view(read(ops), deadline - 1), id).deadline, deadline);
  assert.equal(view(read(ops), deadline - 1).state.recheck, deadline);
  assert.equal(of(view(read(ops), deadline), id).state, 'agreed');
});

// The reviewer's 13 cases, as eudoxia's lean vectors hold them: the page writes each house's entries itself, and the
// engine's answer to the vector's own use, read from them, is the vector's.
const VECTORS = JSON.parse(
  readFileSync(new URL('./vendor/decide/conformance/group.json', import.meta.url), 'utf8'),
).vectors.filter((v) => v.name.startsWith('pages.json: '));
function cases() {
  const out = [];
  const house = (rule) => {
    const ops = most();
    const apart = { ...decide('most', ROOT), rule };
    ops.push(rec(1100, 'ana', apart));
    ops.push(rec(1200, 'bo', agree(idAt(ops, 1100, 'ana'))));
    return ops;
  };
  for (const [placed, voted, now] of [
    [1301, 1400, 1399],
    [1301, 1400, 1400],
    [1500, 1400, 1600],
    [1400, 1400, 1600],
  ]) {
    const ops = house({ rule: 'majority' });
    const id = put(ops, films(2), placed, { scope: ROOT });
    ops.push(rec(voted, 'bo', agree(id)));
    out.push([`majority ${placed}/${voted}/${now}`, ops, id, now]);
  }
  for (const placed of [1300, 1301, 87701]) {
    const ops = house({ rule: 'consent', days: 1 });
    const id = put(ops, films(2), placed, { scope: ROOT });
    for (const now of [placed, placed + DAY - 1, placed + DAY])
      out.push([`consent ${placed}/${now}`, ops, id, now]);
  }
  return out;
}
const without = (a) => ({
  ...a,
  ...(a.layers && { layers: { ...a.layers, basis: a.layers.basis.length } }),
});

test('the page’s own entries for each of the reviewer’s 13 houses give the vectors’ answers, and say their states', () => {
  const all = cases();
  assert.equal(all.length, 13);
  assert.deepEqual(
    all.map(([name]) => `pages.json: ${name}`),
    VECTORS.map((v) => v.name),
  );
  for (const [[name, ops, id, now], vec] of all.map((c, i) => [c, VECTORS[i]])) {
    const v = view(
      { ...read(ops), shared: { lends: [{ ...SHARED.lends[0], governed: [] }] } },
      now,
    );
    const answer = group({ check: { state: v.state, offer: vec.input.offer, use: vec.input.use } });
    // Act ids differ (the page's own words for its ways of deciding); the decision, layers and what they rest on don't.
    assert.deepEqual(without(answer), without(vec.answer), name);
    const agreed = vec.answer.layers.group.at_once === 2;
    assert.equal(of(v, id).state, agreed ? 'agreed' : 'proposed', name);
    assert.deepEqual(answer.layers.basis, agreed ? [id] : [], name);
  }
});

const LEND_STATES = ['proposed', 'agreed', 'agreed, can’t apply', 'not in effect', 'can’t tell'];
/** The engine's reasons a proposal doesn't count, the page's (`WHY`) each. */
const NOT_IN_EFFECT = ['refused', 'superseded', 'withdrawn', 'no_procedure'];

test('a setting’s state is one of a closed few, its reason one of the engine’s, never that it is in effect', () => {
  const ops = most();
  const ids = [put(ops, films(2), 1300), put(ops, films(3), 1310), put(ops, films(4), 1320)];
  ops.push(rec(1400, 'bo', agree(ids[0])), rec(1401, 'bo', agree(ids[1])));
  const v = view(read(ops), 1500);
  assert.deepEqual(
    ids.map((id) => of(v, id).state),
    ['agreed', 'agreed', 'proposed'],
  );
  for (const p of v.proposals) {
    assert.ok(LEND_STATES.includes(p.state), p.state);
    if (p.why) assert.ok(NOT_IN_EFFECT.includes(p.why), p.why);
  }
});

test('what each of the 13 cases reads: agreed only where the group did, and never “in effect”', () => {
  const said = Object.fromEntries(
    cases().map(([name, ops, id, now]) => {
      const v = view(read(ops), now);
      return [name, [of(v, id), sayRule(of(v, id), ctxOf(v)).join('\n')]];
    }),
  );
  const apart = ' Agreed the way your group agrees its shared things.';
  for (const [name, [p, words]] of Object.entries(said)) {
    if (p.state !== 'agreed')
      assert.match(
        words,
        /^(Waiting|Can’t tell yet whether your group agreed|Turned down|Not counted): /,
        name,
      );
    assert.doesNotMatch(
      words,
      /in effect|keeps to it|ask whoever|confirmed/,
      `${name}: never says it is in effect`,
    );
  }
  // Said from its terms, never from words its proposer wrote.
  assert.equal(said['consent 1301/87700'][1], `Waiting: Films: up to 2 at once.${apart}`);
  assert.equal(said['consent 1301/87701'][1], `Films: up to 2 at once.${apart}`);
  assert.equal(
    said['majority 1500/1400/1600'][1],
    `Waiting: Films: up to 2 at once.${apart}`,
    'a yes before it is none',
  );
  const any = said['majority 1301/1400/1399'][0];
  const ctx = { ...ctxOf(view(read(most()), 1500)), names: { 'bo-key': 'bo' } };
  for (const why of NOT_IN_EFFECT) {
    const [line] = sayRule(
      { ...any, state: 'not in effect', why, by: 'bo-key', refused: null },
      ctx,
    );
    assert.match(line, /^(Not counted|Turned down): Films: up to 2 at once\. .+\.$/, why);
  }
});

test('what the group agreed is the engine’s, never the page’s: each state the page says is the state it folded', () => {
  for (const [name, ops, , now] of cases()) {
    const v = view(read(ops), now);
    for (const p of v.proposals.filter((x) => x.kind === 'setting')) {
      const e = v.state.proposals.find((x) => x.act === p.id);
      assert.equal(
        p.state,
        { proposed: 'proposed', agreed: 'agreed', not_in_effect: 'not in effect' }[e.state.state],
        name,
      );
      assert.deepEqual([p.unanswered, p.needs ?? null], [e.unanswered, e.needs ?? null], name);
    }
  }
});

test('a setting says how many more yeses carry it and from whom, who turned it down, and what replaced it', () => {
  const ops = most();
  const two = put(ops, films(2), 1300);
  const at = () => view(read(ops), 1600);
  const said = (id) => {
    const v = at();
    return [of(v, id), ctxOf(v)];
  };
  const needs = (id) => sayNeeds(said(id)[0].needs, said(id)[1]);
  assert.deepEqual(needs(two), ['Needs one more yes, from bo or cy.']);
  ops.push(rec(1400, 'bo', object(two, 'too few')));
  assert.deepEqual(needs(two), ['Needs one more yes, from cy.']);
  ops.push(rec(1401, 'cy', object(two, 'still too few')));
  assert.deepEqual(sayRule(...said(two)), [
    'Turned down: Films: up to 2 at once. Too many said no (bo and cy).',
  ]);
  const three = put(ops, films(3), 1500);
  ops.push(rec(1510, 'bo', agree(three)));
  const four = put(ops, films(4), 1520, { old: [three] });
  ops.push(rec(1530, 'bo', agree(four)));
  const v = at();
  assert.deepEqual([of(v, three).why, of(v, four).state], ['superseded', 'agreed']);
  assert.deepEqual(sayRule(of(v, three), ctxOf(v)), [
    'Not counted: Films: up to 3 at once. A newer one replaced it.',
  ]);
});

test('two proposals with different settings never share a yes', () => {
  const ops = most();
  const two = put(ops, films(2), 1300);
  const three = put(ops, films(3), 1301);
  const guests = put(ops, { limit: { thing: 'films', at_once: 2, no_guests: true } }, 1302);
  ops.push(rec(1400, 'bo', agree(two)));
  const v = view(read(ops), 1500);
  assert.deepEqual(
    [two, three, guests].map((id) => of(v, id).state),
    ['agreed', 'proposed', 'proposed'],
  );
  assert.deepEqual(of(v, three).unanswered, ['bo-key', 'cy-key']);
  assert.equal(thing(v).layers.group.no_guests, false);
});

test('no two things a person could agree to read alike: distinct terms are said in distinct words', () => {
  // Every limit, job, choice of someone and pair of jobs together the page's builders can make, under the main way of
  // deciding or the shared things' own, exhaustive where the space is finite, and where it isn't (names, numbers,
  // things), values chosen to collide: a name two people share, two things of one name, a thing named but for its case.
  const names = { 'aaaa1111-kim': 'kim', 'bbbb2222-kim': 'kim', 'cccc3333-bo': 'bo' };
  const keys = Object.keys(names);
  const things = new Map([
    ['f1', { name: 'films', lender: 'ada' }],
    ['f2', { name: 'films', lender: 'bo' }],
    ['F', { name: 'Films', lender: 'cy' }],
    ['p', { name: 'printer', lender: 'bo' }],
  ]);
  const jobs = new Map([
    ['can-j1', { thing: 'f1', name: 'curator' }],
    ['can-j2', { thing: 'f1', name: 'keeper' }],
    ['can-j3', { thing: 'f2', name: 'curator' }],
    ['can-j4', { thing: 'F', name: 'curator' }],
    ['can-j5', { thing: 'p', name: 'curator' }],
  ]);
  const ctx = { names, you: null, things, jobs };
  const some = (xs) => xs.flatMap((x, i) => [[x], ...some(xs.slice(i + 1)).map((r) => [x, ...r])]);
  const said = new Map();
  const each = (build) => {
    let value;
    try {
      value = build();
    } catch {
      return;
    }
    for (const scope of [null, ROOT]) {
      const text = settingText(value, scope);
      const words = saySetting(JSON.parse(text.slice(SETTING.length)), ctx);
      const was = said.get(words);
      assert.ok(was == null || was === text, `“${words}” says both ${was} and ${text}`);
      said.set(words, text);
    }
  };
  const mosts = [
    {},
    { feature: { value: 1, unit: 'days' } },
    { feature: { value: 2, unit: 'days' } },
    { feature: { value: 1, unit: 'hours' } },
    { list: { value: 1, unit: 'days' } },
    { feature: { value: 1, unit: 'days' }, list: { value: 1, unit: 'days' } },
  ];
  for (const thing of [null, ...things.keys()])
    for (const at_once of [null, 1, 2, 65535])
      for (const no_guests of [false, true])
        for (const members of [null, [], ...some(keys)])
          for (const most of mosts)
            each(() => limitOf({ thing, at_once, no_guests, members, most }, keys));
  for (const thing of things.keys())
    for (const name of ['curator', 'keeper'])
      for (const may of some(['feature', 'list']))
        for (const starts of ['on_decision', 'on_acceptance'])
          for (const takes of ['named', 'held'])
            each(() => jobOf({ thing, name, may, starts, takes }));
  for (const job of jobs.keys())
    for (const member of keys) each(() => seatOf({ job, member }, keys));
  for (const thing of things.keys())
    for (const op of ['feature', 'list'])
      for (const jobs_ of some(['curator', 'keeper', 'editor']).filter((j) => j.length > 1))
        each(() => ({ together: { thing, op, jobs: jobs_ } }));
  // Words to terms is one to one.
  assert.equal(new Set(said.values()).size, said.size);
  assert.ok(said.size > 600, `${said.size} said`);
});

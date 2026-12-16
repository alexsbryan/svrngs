// Group rules' jobs (svrn-docs rings/current/HOUSE_ACCESS_WORK "2. Who can change the catalogue?"; HOUSE_ACCESS_RIGOR
// two curator lifecycles): every step of eudoxia's curator run and its named-job variant (vendor/decide/conformance/
// group.json, `curator.json: …` and `taking_up.json: …`) read by the page from the record the vector's group wrote: the
// engine's answer is the vector's, and the jobs, holders and those awaiting the page shows are the seats it stood on.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import {
  KEYED,
  accept,
  agree,
  decide,
  group,
  jobOf,
  jobWays,
  line,
  object,
  payload,
  proposeSetting,
  sayJob,
  sayRule,
  seatOf,
  settingText,
  view,
  withdraw,
} from './house.js';

const VECTORS = JSON.parse(
  readFileSync(new URL('./vendor/decide/conformance/group.json', import.meta.url), 'utf8'),
).vectors.filter((v) => /^(curator|taking_up)\.json: /.test(v.name));

/** The page's read of a vector's group: its entries as svrngs carries the page's, its offer as svrngs lists it. */
function readOf(v) {
  const { record } = v.input.fold;
  const ops = record.entries.map((e) => ({
    ...e,
    payload: e.payload && { ...e.payload, app: 'canon' },
  }));
  const o = v.input.offer;
  const governed = Object.entries(o.ops).map(([verb, d]) =>
    d.amount ? { verb, unit: d.amount.unit, most: d.amount.most } : { verb },
  );
  const lend = {
    name: 'films',
    thing: o.thing,
    label: 'f',
    lender: 'ada',
    lender_key: 'ada-key',
    at_once: o.at_once,
    guests: o.guests,
    governed,
  };
  return {
    you: 'ana',
    you_key: 'ana-key',
    group: record.group,
    spans: record.spans,
    shared: { lends: [lend], unlisted: [] },
    ops,
  };
}

test('the page reads each of the curator run’s 65 groups as the engine answers them, and shows the seats it stood on', () => {
  assert.equal(VECTORS.length, 65);
  for (const vec of VECTORS) {
    const v = view(readOf(vec), vec.input.fold.at);
    const { offer, use } = vec.input;
    assert.deepEqual(group({ check: { state: v.state, offer, use } }), vec.answer, vec.name);
    const t = v.things[0];
    const who = use.who.member;
    const named = use.jobs[0]?.job ?? null;
    const seats = (j) => j.holders.map((h) => ({ job: j.id, seat: h.seat, accepted: h.accepted }));
    if (vec.answer.decision === 'permit')
      for (const w of vec.answer.witness)
        assert.ok(
          t.jobs
            .flatMap(seats)
            .some((s) => s.job === w.job && s.seat === w.seat && s.accepted === w.accepted),
          `${vec.name}: ${JSON.stringify(w)} shown`,
        );
    const of = (j) => named == null || j.name === named;
    if (vec.answer.reason === 'awaiting_acceptance')
      assert.ok(
        t.jobs.filter(of).some((j) => j.awaiting.some((h) => h.key === who)),
        `${vec.name}: shown awaiting`,
      );
    if (
      ['withdrawn', 'nobody_holds', 'not_appointed', 'awaiting_acceptance'].includes(
        vec.answer.reason,
      )
    )
      assert.ok(
        !t.jobs.filter(of).some((j) => j.holders.some((h) => h.key === who)),
        `${vec.name}: never shown holding`,
      );
  }
});

// A group of ana, bo, cy and kim deciding by most, Ada's films shared with it.
const DAY = 86_400;
const spans = ['ana', 'bo', 'cy', 'kim'].map((p) => ({
  person: p,
  joined: null,
  left: null,
  person_key: `${p}-key`,
}));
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
const FILMS = {
  name: 'films',
  thing: 'films',
  label: 'f',
  lender: 'ada',
  lender_key: 'ada-key',
  at_once: 4,
  guests: true,
  governed: [{ verb: 'feature', unit: 'days', most: 3 }],
};
const read = (ops, you = 'ana') => ({
  you,
  you_key: `${you}-key`,
  group: 'g1',
  spans,
  shared: { lends: [FILMS], unlisted: [] },
  ops,
});
/** `act` written by `by` at `ts`; the id of the proposal it filed, as the engine folded `ops`. */
const put = (ops, ts, by, act) => (
  ops.push(rec(ts, by, act)),
  view(read(ops), ts).state.proposals.find((p) => p.filed === ts && p.by === `${by}-key`)?.act
);
const set = (ops, ts, by, value, old = []) =>
  put(ops, ts, by, proposeSetting(settingText(value), old));
const yes = (ops, ts, id, ...who) => who.forEach((w, i) => ops.push(rec(ts + i, w, agree(id))));
const ctxOf = (v, you = 'ana-key') => ({
  names: Object.fromEntries(spans.map((s) => [s.person_key, s.person])),
  you,
  things: new Map(v.things.map((t) => [t.id, t])),
  jobs: new Map([...v.held.values()].filter((h) => h.value?.job).map((h) => [h.act, h.value.job])),
  held: v.held,
});
/** Group B: curator, started once accepted; Kim chosen; and how far along it is by `until`. */
function curated(until) {
  const ops = [rec(1000, 'ana', decide('most'))];
  const job = set(
    ops,
    1300,
    'ana',
    jobOf({ thing: 'films', name: 'curator', may: ['feature'], starts: 'on_acceptance' }),
  );
  yes(ops, 1310, job, 'bo', 'cy');
  const seat = set(ops, 1400, 'ana', seatOf({ job, member: 'kim-key' }, ['kim-key']));
  if (until >= 1) yes(ops, 1410, seat, 'bo', 'cy');
  if (until >= 2) put(ops, 1500, 'kim', accept(seat));
  return { ops, job, seat };
}

test('each job reads in one line as who holds it and what it may do, then whom the group waits on', () => {
  const chosen = curated(1);
  let v = view(read(chosen.ops), 2000);
  let [j] = v.things[0].jobs;
  assert.deepEqual(sayJob(j, ctxOf(v)), [
    'Nobody is curator now: the curator may feature it.',
    'Your group chose kim as curator, and is waiting for kim to accept.',
  ]);
  assert.deepEqual(
    sayJob(j, ctxOf(v, 'kim-key')).at(-1),
    'Your group chose you as curator, and is waiting for you to accept.',
  );
  assert.equal(
    jobWays(j, ctxOf(v)),
    'Films: whoever your group chooses as curator starts once they accept.',
  );
  v = view(read(curated(2).ops), 2000);
  [j] = v.things[0].jobs;
  assert.deepEqual(sayJob(j, ctxOf(v)), ['Kim is curator: may feature it.']);
  assert.deepEqual(sayJob(j, ctxOf(v, 'kim-key')), ['You are curator: may feature it.']);
  assert.equal(
    line(v.things[0], ctxOf(v)),
    'Up to 4 at once from away · guests welcome · feature up to 3 days at a time · kim is curator',
  );
  // Holding it is enough: said where it differs from a new job's.
  const held = [rec(1000, 'ana', decide('most'))];
  const h = set(
    held,
    1300,
    'ana',
    jobOf({ thing: 'films', name: 'keeper', may: ['feature'], takes: 'held' }),
  );
  yes(held, 1310, h, 'bo', 'cy');
  const hv = view(read(held), 2000);
  assert.equal(
    jobWays(hv.things[0].jobs[0], ctxOf(hv)),
    'Films: holding the keeper job is enough to make its changes.',
  );
});

test('each job setting reads in plain words, by its state', () => {
  const { ops, job, seat } = curated(0);
  let v = view(read(ops), 1420);
  const of = (id) => v.proposals.find((p) => p.id === id);
  assert.deepEqual(sayRule(of(job), ctxOf(v)), [
    'Films: a job, curator, who may feature it; whoever your group chooses starts once they accept, and each change says it’s made as curator.',
  ]);
  assert.deepEqual(sayRule(of(seat), ctxOf(v)), ['Waiting: Films: Kim as curator.']);
  assert.deepEqual(sayRule(of(seat), ctxOf(v, 'kim-key')), ['Waiting: Films: You as curator.']);
  // The job changed: what was chosen under the old one is said as not counted, never as held.
  const changed = set(
    ops,
    1450,
    'ana',
    jobOf({ thing: 'films', name: 'curator', may: ['feature'], starts: 'on_decision' }),
    [job],
  );
  yes(ops, 1460, changed, 'bo', 'cy');
  yes(ops, 1470, seat, 'bo', 'cy');
  v = view(read(ops), 2000);
  assert.deepEqual(sayRule(of(job), ctxOf(v)), [
    'Not counted: Films: a job, curator, who may feature it; whoever your group chooses starts once they accept, and each change says it’s made as curator. A newer one replaced it.',
  ]);
  assert.deepEqual(
    v.things[0].jobs.map((j) => [j.id, j.holders.length, j.awaiting.length]),
    [[changed, 0, 0]],
    'a choice under the old job is no seat in the new one',
  );
  assert.equal(
    group({
      check: {
        state: v.state,
        offer: v.things[0].lent,
        use: {
          who: { member: 'kim-key' },
          thing: 'films',
          jobs: [{ job: 'curator' }],
          op: { op: 'feature', amount: { value: 1, unit: 'days' } },
        },
      },
    }).reason,
    'mixed_revisions',
  );
});

test('a proposal to take someone off a job says so while it waits, and who turned it down', () => {
  const { ops, seat } = curated(2);
  const off = put(ops, 1600, 'ana', withdraw(seat));
  let v = view(read(ops), 1700);
  const of = (id) => v.proposals.find((p) => p.id === id);
  assert.deepEqual(sayRule(of(off), ctxOf(v)), ['Waiting: take kim off the curator job.']);
  ops.push(
    rec(1610, 'bo', object(off, 'Kim is doing well.')),
    rec(1620, 'cy', object(off, 'Keep her.')),
  );
  v = view(read(ops), 1700);
  assert.deepEqual(sayRule(of(off), ctxOf(v)), [
    'Turned down: take kim off the curator job. Too many said no (bo and cy).',
  ]);
  assert.deepEqual(
    v.things[0].jobs[0].holders.map((h) => h.key),
    ['kim-key'],
  );
  // Agreed: she holds it no more, and the door refuses her as taken back.
  const again = put(ops, 1800, 'ana', withdraw(seat));
  yes(ops, 1810, again, 'bo', 'cy');
  v = view(read(ops), 1900 + DAY);
  assert.deepEqual(v.things[0].jobs[0].holders, []);
  const use = {
    who: { member: 'kim-key' },
    thing: 'films',
    jobs: [{ job: 'curator' }],
    op: { op: 'feature', amount: { value: 1, unit: 'days' } },
  };
  assert.equal(
    group({ check: { state: v.state, offer: v.things[0].lent, use } }).reason,
    'withdrawn',
  );
});

test('the entries the page writes to take someone off a job and to accept one', () => {
  assert.deepEqual(payload(withdraw('can-1')), {
    kind: 'act',
    app: 'canon',
    act: { op: 'retract', target: 'can-1' },
    refs: KEYED,
  });
  assert.deepEqual(payload(accept('can-2')), {
    kind: 'act',
    app: 'canon',
    act: { op: 'svrngs.accepts/1', appointment: 'can-2' },
    refs: KEYED,
  });
});

test('a job and a choice of someone are checked before they are written, or refused with why', () => {
  assert.throws(
    () => jobOf({ thing: 'films', name: 'curator', may: [] }),
    /^Error: choose what the job may do$/,
  );
  assert.throws(
    () => jobOf({ thing: 'films', name: '', may: ['feature'] }),
    /^Error: name the job$/,
  );
  assert.throws(
    () => seatOf({ job: 'can-1', member: 'dee-key' }, ['kim-key']),
    /^Error: choose someone in your group$/,
  );
  assert.deepEqual(jobOf({ thing: 'films', name: ' curator ', may: ['feature', 'feature'] }), {
    job: {
      thing: 'films',
      name: 'curator',
      may: ['feature', 'feature'],
      starts: undefined,
      takes: undefined,
    },
  });
  assert.equal(
    settingText(jobOf({ thing: 'films', name: 'curator', may: ['feature', 'feature'] })),
    'eudoxia.group-setting/1 {"value":{"job":{"thing":"films","name":"curator","may":["feature"],"starts":"on_decision","takes":"named"}}}',
    'the defaults written whole, as eudoxia writes them',
  );
});

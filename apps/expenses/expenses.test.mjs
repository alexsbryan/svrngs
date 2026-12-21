// rewritten in E0 from commonwealth-ai sovereign/apps/ring-doc/expenses.test.mjs@96261aa71;
// not a fork, so scripts/ports.py does not pair it.
// The money rules, pinned. Each name says which mistake loses money. What is
// not tested here is order: every copy folding the same acts in the same order
// is the record's property (svrngs-core `admit`), not the reducer's. The laws
// every reducer holds are `laws.test.mjs`.

import assert from 'node:assert/strict';
import { test } from 'node:test';

import {
  EXACT,
  EXPENSE,
  NOT_IN,
  actsOf,
  called,
  SETTLE,
  SHARE,
  init,
  money,
  parseCents,
  reduce,
  splitShares,
  transfers,
  validate,
} from './expenses.js';

const [SAM, AMA, BO, CY] = ['discord:1', 'discord:2', 'discord:3', 'discord:4'];
const DAY = 86400;

let n = 0;
const act = (by, op, ts = 1000) => ({ id: `act-${++n}`, ts, by, op });
const paid = (by, cents, what = 'pizza', ts) =>
  act(by, { kind: EXPENSE, amount_cents: cents, description: what }, ts);
const share = (by, expense, ts) => act(by, { kind: SHARE, expense }, ts);
const named = (by, cents, people, what = 'pizza') =>
  act(by, { kind: EXPENSE, amount_cents: cents, description: what, named: people });
const notIn = (by, expense) => act(by, { kind: NOT_IN, expense });
const exact = (by, cents, parts, what = 'dinner') =>
  act(by, { kind: EXACT, amount_cents: cents, description: what, parts });
const settle = (by, to, cents, ts) => act(by, { kind: SETTLE, to, amount_cents: cents }, ts);
const fold = (acts) => acts.reduce(reduce, init());
const sum = (state) => Object.values(state.balances).reduce((a, b) => a + b, 0);

test('ten dollars three ways keeps the penny and gives it to the first name', () => {
  assert.deepEqual(splitShares(1000, ['a', 'b', 'c']), [
    ['a', 334],
    ['b', 333],
    ['c', 333],
  ]);
});

test('shares always sum to the amount, whatever order the people came in', () => {
  const people = ['g', 'a', 'f', 'b', 'e', 'c', 'd'];
  for (let k = 1; k <= people.length; k++) {
    for (const amount of [1, 2, 3, 99, 100, 1000, 1001, 123457]) {
      const shares = splitShares(amount, people.slice(0, k));
      assert.equal(
        shares.reduce((a, [, c]) => a + c, 0),
        amount,
      );
      assert.deepEqual(shares, splitShares(amount, people.slice(0, k).reverse()));
    }
  }
});

test('the pizza: whoever confirms is in, and every fold sums to zero', () => {
  const pizza = paid(SAM, 6000);
  const acts = [pizza, share(AMA, pizza.id), share(BO, pizza.id), share(CY, pizza.id)];
  const state = fold(acts);
  assert.deepEqual(state.balances, { [SAM]: 4500, [AMA]: -1500, [BO]: -1500, [CY]: -1500 });
  for (let k = 0; k <= acts.length; k++) assert.equal(sum(fold(acts.slice(0, k))), 0);
});

test('confirming twice is confirming once', () => {
  const pizza = paid(SAM, 6000);
  const once = fold([pizza, share(AMA, pizza.id)]);
  const twice = fold([pizza, share(AMA, pizza.id), share(AMA, pizza.id)]);
  assert.deepEqual(twice.balances, once.balances);
  assert.equal(twice.counted, once.counted);
});

test('the payer is in on their own expense and cannot be added twice', () => {
  const pizza = paid(SAM, 6000);
  assert.deepEqual(fold([pizza, share(SAM, pizza.id)]).balances, { [SAM]: 0 });
});

test('a settlement recorded twice on one day is counted once, and on another day twice', () => {
  const pizza = paid(SAM, 6000);
  const base = [pizza, share(AMA, pizza.id)];
  const once = fold([...base, settle(AMA, SAM, 3000, 5000)]);
  assert.deepEqual(once.balances, { [SAM]: 0, [AMA]: 0 });
  assert.deepEqual(
    fold([...base, settle(AMA, SAM, 3000, 5000), settle(AMA, SAM, 3000, 6000)]).balances,
    once.balances,
  );
  const later = fold([...base, settle(AMA, SAM, 1000, 5000), settle(AMA, SAM, 1000, 5000 + DAY)]);
  assert.deepEqual(later.balances, { [SAM]: 1000, [AMA]: -1000 });
});

test('a share of an expense that is not in the book is refused, not guessed', () => {
  const state = fold([share(AMA, 'act-nowhere')]);
  assert.deepEqual(state.balances, {});
  assert.equal(state.gaps[0].code, 'no_expense');
});

test('a non-positive or fractional amount is refused whole', () => {
  for (const cents of [0, -100, 12.5, '600', null, 1e12]) {
    const state = fold([paid(SAM, cents)]);
    assert.deepEqual(state.balances, {}, `${cents}`);
    assert.equal(state.gaps[0].code, 'bad_amount');
  }
});

test('paying yourself back is refused', () => {
  assert.equal(validate(init(), settle(SAM, SAM, 100))[0].code, 'bad_settle');
});

test('an act from a newer version is reported, not misread', () => {
  const state = fold([act(SAM, { kind: 'loan', amount_cents: 500 })]);
  assert.deepEqual(state.balances, {});
  assert.equal(state.gaps[0].code, 'unknown_kind');
});

test('an act no one in the chat wrote moves no money', () => {
  const state = fold([paid(null, 6000)]);
  assert.deepEqual(state.balances, {});
  assert.equal(state.gaps[0].code, 'no_one');
});

test('a person named __proto__ cannot make money vanish', () => {
  const pizza = paid(SAM, 6000);
  const state = fold([pizza, share('__proto__', pizza.id), settle(SAM, '__proto__', 100)]);
  assert.deepEqual(state.balances, { [SAM]: 0 });
});

test('amounts are read the way people type them', () => {
  assert.equal(parseCents('60'), 6000);
  assert.equal(parseCents('$12.50'), 1250);
  assert.equal(parseCents('7,5'), 750);
  assert.equal(parseCents(' 0.01 '), 1);
  for (const bad of ['', '0', 'sixty', '1.234', '-5', '1e3', undefined])
    assert.equal(parseCents(bad), null, bad);
});

test('money renders the way a person reads it', () => {
  assert.equal(money(0), '$0.00');
  assert.equal(money(5), '$0.05');
  assert.equal(money(-1234), '-$12.34');
});

test('who owes whom settles every balance in a few payments', () => {
  const balances = { a: 4500, b: -1500, c: -1500, d: -1500 };
  const out = transfers(balances);
  assert.equal(out.length, 3);
  for (const t of out) {
    balances[t.from] += t.cents;
    balances[t.to] -= t.cents;
  }
  assert.deepEqual(Object.values(balances), [0, 0, 0, 0]);
});

test("the record's log: `by` is whom an app wrote for, else the computer's person; voided and empty ops are not acts", () => {
  const op = (id, extra) => ({
    id,
    actor: 'k1',
    person: 'sam',
    seq: 0,
    ts_unix: 7,
    voided: false,
    ...extra,
  });
  const pizza = { kind: EXPENSE, amount_cents: 6000, description: 'pizza' };
  const log = {
    ops: [
      op('o1', {}), // the group's own act: no payload
      op('o2', { payload: pizza }),
      op('o3', { payload: { kind: SHARE, expense: 'o2' }, on_behalf_of: 'bo' }),
      op('o4', { payload: pizza, voided: true }),
      op('o5', { corrects: 'o4' }), // voids, states nothing
    ],
  };
  assert.deepEqual(actsOf(log), [
    { id: 'o2', ts: 7, by: 'sam', key: null, via: null, op: pizza },
    { id: 'o3', ts: 7, by: 'bo', key: null, via: 'sam', op: { kind: SHARE, expense: 'o2' } },
  ]);
  assert.throws(() => actsOf({ error: 'not held' }), /no list of acts/);
});

test('which computer wrote it is kept: `via` is its person when it wrote for another, else null; the sums unchanged', () => {
  // svrn-docs rings/ralph/FINDING_ON_BEHALF_OF.md's scene: Cy's computer writes "Bo paid $400" in Bo's name.
  const op = (id, extra) => ({ id, actor: 'k1', seq: 0, ts_unix: 7, voided: false, ...extra });
  const rent = { kind: EXPENSE, amount_cents: 40000, description: 'the rent' };
  const log = {
    ops: [
      op('o1', { person: 'cy', on_behalf_of: 'bo', payload: rent }),
      op('o2', { person: 'ama', on_behalf_of: 'ama', payload: { kind: SHARE, expense: 'o1' } }),
      op('o3', { person: 'cy', payload: { kind: SHARE, expense: 'o1' } }),
      // A correction's replacement, through another's computer: kept with its own `via`.
      op('o4', {
        person: 'cy',
        on_behalf_of: 'ama',
        corrects: 'o9',
        payload: { kind: SETTLE, to: 'bo', amount_cents: 100 },
      }),
    ],
  };
  const acts = actsOf(log);
  assert.deepEqual(
    acts.map((a) => [a.id, a.by, a.via]),
    [
      ['o1', 'bo', 'cy'],
      ['o2', 'ama', null],
      ['o3', 'cy', null],
      ['o4', 'ama', 'cy'],
    ],
  );
  const state = fold(acts);
  const untold = fold(acts.map(({ via, ...a }) => a));
  assert.deepEqual(
    [state.balances, state.counted],
    [untold.balances, untold.counted],
    'via moves no money',
  );
  assert.deepEqual(
    state.expenses.o1.vias,
    { bo: 'cy' },
    "the expense keeps whose computer wrote each person's part",
  );
});

// The record voids an act whoever corrects it (svrngs-core admit.rs, `voided`),
// so Money, as Events does (apps/events/events.js, `voids`), reads the voided
// ones too and judges each correction by its author: Cy cannot erase what Sam
// paid, or replace it with something smaller, by correcting it.
test("a correction counts only from its author: another member's leaves the expense counted, and is shown as not theirs", () => {
  const op = (id, extra) => ({ id, actor: 'k1', seq: 0, ts_unix: 7, voided: false, ...extra });
  const pizza = { kind: EXPENSE, amount_cents: 6000, description: 'pizza' };
  const log = {
    ops: [
      op('o1', { person: 'sam', payload: pizza, voided: true }),
      op('o2', { person: 'ama', payload: { kind: SHARE, expense: 'o1' } }),
      op('o3', {
        person: 'cy',
        corrects: 'o1',
        payload: { kind: EXPENSE, amount_cents: 1, description: 'pizza' },
      }),
      op('o4', { person: 'cy', corrects: 'o2' }),
    ],
  };
  const state = fold(actsOf(log));
  assert.deepEqual(
    state.balances,
    { sam: 3000, ama: -3000 },
    "Sam's pizza and Ama's share still count",
  );
  assert.deepEqual(Object.keys(state.expenses), ['o1']);
  assert.deepEqual(
    state.gaps.map((g) => [g.code, g.id]),
    [
      ['not_theirs', 'o3'],
      ['not_theirs', 'o4'],
    ],
  );
  assert.match(state.gaps[0].message, /cy tried to change sam’s entry, which only sam can change/);
});

test('settlement history identifies each counted payment and the duplicate records to undo', () => {
  const entry = (id, person, payload, corrects) => ({ id, person, payload, corrects, ts_unix: 7 });
  const paid = { kind: SETTLE, to: 'sam', amount_cents: 1800 };
  const ops = [entry('a', 'ana', paid), entry('b', 'ana', paid)];
  const book = (extra = []) => fold(actsOf({ ops: [...ops, ...extra] }));
  const [payment] = Object.values(book().settled);
  assert.deepEqual(payment, {
    from: 'ana',
    to: 'sam',
    cents: 1800,
    at: 7,
    ids: ['a', 'b'],
    via: null,
  });
  assert.deepEqual(book([entry('c', 'sam', null, 'a')]).balances, { ana: 1800, sam: -1800 });
  assert.deepEqual(book([entry('c', 'ana', null, 'a'), entry('d', 'ana', null, 'b')]).balances, {});
});

// Two people of one name are two authors (capability-keys; svrn-docs
// rings/current/WHAT_CAN_ACT_AS_YOU.md §7.4): the record says each op's
// writer by their first key, `person_key`, beside the name two may share.
test("a correction from another person of the same name counts for nothing; one from the author's other device counts", () => {
  const op = (id, extra) => ({ id, actor: 'k1', seq: 0, ts_unix: 7, voided: false, ...extra });
  const pizza = (cents) => ({ kind: EXPENSE, amount_cents: cents, description: 'pizza' });
  const log = {
    ops: [
      op('o1', { person: 'sam', person_key: 'p1', payload: pizza(6000), voided: true }),
      op('o2', { person: 'sam', person_key: 'p2', actor: 'k2', corrects: 'o1', payload: pizza(1) }),
      op('o3', {
        person: 'sam',
        person_key: 'p1',
        actor: 'k3',
        corrects: 'o1',
        payload: pizza(4000),
      }),
    ],
  };
  const state = fold(actsOf(log));
  assert.deepEqual(
    state.gaps.map((g) => [g.code, g.id]),
    [['not_theirs', 'o2']],
  );
  assert.deepEqual(
    Object.entries(state.expenses).map(([id, e]) => [id, e.amount_cents]),
    [['o3', 4000]],
    "the first Sam's own change, from her phone, is hers",
  );
});

// The book keeps each person by their first key (keys-names): two people of
// one name are two balances, and one person's computer, phone and old
// entries one.
test("two people of one name keep two balances; one person's devices and the old entries a computer wrote for them keep one", () => {
  const op = (id, extra) => ({ id, actor: 'k1', seq: 0, ts_unix: 7, voided: false, ...extra });
  const log = {
    ops: [
      op('o1', {
        person: 'sam',
        person_key: 'p1',
        payload: { kind: EXPENSE, amount_cents: 6000, description: 'pizza' },
      }),
      op('o2', {
        person: 'sam',
        person_key: 'p2',
        actor: 'k2',
        payload: { kind: SHARE, expense: 'o1' },
      }),
      // Cy's computer wrote bo's share, as a phone's was before capability-signed.
      op('o3', {
        person: 'cy',
        person_key: 'pc',
        actor: 'k3',
        on_behalf_of: 'bo',
        on_behalf_of_key: 'pb',
        payload: { kind: SHARE, expense: 'o1' },
      }),
      op('o4', {
        person: 'bo',
        person_key: 'pb',
        actor: 'k4',
        payload: { kind: EXPENSE, amount_cents: 300, description: 'cups' },
      }),
    ],
  };
  const state = fold(actsOf(log));
  assert.deepEqual(
    state.balances,
    { p1: 4000, p2: -2000, pb: -2000 },
    'the second Sam owes the first; Bo is one person, his cups his own',
  );
  assert.deepEqual(state.names, { p1: 'sam', p2: 'sam', pb: 'bo' });
  assert.equal(sum(state), 0);
});

test("a payment names whom it pays by key; an older Money's, by name, pays the one person of that name, and is not counted where two have it", () => {
  const pizza = { ...paid('sam', 6000), key: 'p1' };
  const shared = [pizza, { ...share('bo', pizza.id), key: 'pb' }];
  const back = { ...settle('bo', 'sam', 3000), key: 'pb' };
  assert.deepEqual(
    fold([...shared, back]).balances,
    { p1: 0, pb: 0 },
    'by the name alone, while one Sam is in the book',
  );
  const second = { ...share('sam', pizza.id), key: 'p2' };
  const state = fold([...shared, second, back]);
  assert.equal(state.gaps[0].code, 'which_payee');
  assert.match(state.gaps[0].message, /two people are called sam/);
  const keyed = fold([...shared, second, { ...back, op: { ...back.op, to_key: 'p1' } }]);
  assert.deepEqual(keyed.gaps, []);
  assert.deepEqual(
    keyed.balances,
    { p1: 1000, pb: 1000, p2: -2000 },
    'the payment names the first Sam by key',
  );
  assert.equal(
    validate(keyed, {
      ...settle('sam', 'sam', 100),
      key: 'p2',
      op: { kind: SETTLE, to: 'sam', to_key: 'p2', amount_cents: 100 },
    })[0].code,
    'bad_settle',
  );
});

test('the penny still goes to the first name, whatever their keys', () => {
  const names = { zz: 'alex', mm: 'bo', aa: 'cy' };
  assert.deepEqual(splitShares(1000, ['aa', 'mm', 'zz'], names), [
    ['zz', 334],
    ['mm', 333],
    ['aa', 333],
  ]);
  const lunch = { ...paid('cy', 1000), key: 'aa' };
  const state = fold([
    lunch,
    { ...share('alex', lunch.id), key: 'zz' },
    { ...share('bo', lunch.id), key: 'mm' },
  ]);
  assert.deepEqual(state.balances, { aa: 667, zz: -334, mm: -333 });
  assert.deepEqual(
    state.expenses[lunch.id].participants,
    ['zz', 'mm', 'aa'],
    'in the order of their names',
  );
});

test('a person is said by name, and where two share it, with when each joined', () => {
  const spans = [
    { person: 'sam', person_key: 'p1', joined: null, left: null },
    { person: 'sam', person_key: 'p2', joined: Date.UTC(2026, 9, 3, 12) / 1000, left: null },
    { person: 'bo', person_key: 'pb', joined: 100, left: null },
  ];
  assert.deepEqual(
    ['p1', 'p2', 'pb'].map((k) => called(spans, k, spans.find((s) => s.person_key === k).person)),
    ['sam (started the group)', 'sam (joined 3 Oct)', 'bo'],
  );
  assert.equal(called(null, 'sam', 'sam'), 'sam', 'an older svrngs names no stretch');
});

test('a correction from its author still counts: the expense they replace is gone, and so is one they take back', () => {
  const op = (id, extra) => ({ id, actor: 'k1', seq: 0, ts_unix: 7, voided: false, ...extra });
  const log = {
    ops: [
      op('o1', {
        person: 'sam',
        payload: { kind: EXPENSE, amount_cents: 6000, description: 'pizza' },
        voided: true,
      }),
      op('o2', {
        person: 'sam',
        corrects: 'o1',
        payload: { kind: EXPENSE, amount_cents: 4000, description: 'pizza' },
      }),
      op('o3', {
        person: 'cy',
        on_behalf_of: 'ama',
        payload: { kind: SETTLE, to: 'sam', amount_cents: 500 },
        voided: true,
      }),
      op('o4', { person: 'cy', on_behalf_of: 'ama', corrects: 'o3' }),
    ],
  };
  const state = fold(actsOf(log));
  assert.deepEqual(
    Object.entries(state.expenses).map(([id, e]) => [id, e.amount_cents]),
    [['o2', 4000]],
  );
  assert.deepEqual(
    state.balances,
    { sam: 0 },
    "Sam paid for, and had, the pizza; Ama's taken-back payment moves nothing",
  );
  assert.deepEqual(state.gaps, []);
});

test("who the payer names waits on their own yes: naming moves no one's money, and a share counts as it always did", () => {
  const pizza = named(SAM, 3600, [AMA, BO]);
  const waiting = fold([pizza]);
  assert.deepEqual(
    waiting.balances,
    { [SAM]: 0 },
    'Sam named Ama and Bo, and nobody owes anything for it',
  );
  assert.deepEqual(waiting.expenses[pizza.id].participants, [SAM]);
  assert.deepEqual(waiting.expenses[pizza.id].waiting, { [AMA]: true, [BO]: true });
  const yes = fold([pizza, share(AMA, pizza.id)]);
  assert.deepEqual(yes.balances, { [SAM]: 1800, [AMA]: -1800 }, "Ama's own yes is her half");
  assert.deepEqual(yes.expenses[pizza.id].waiting, { [BO]: true });
  const unnamed = fold([pizza, share(CY, pizza.id)]);
  assert.deepEqual(
    unnamed.balances,
    { [SAM]: 1800, [CY]: -1800 },
    'someone not named still says they were in on it',
  );
  assert.deepEqual(unnamed.expenses[pizza.id].waiting, { [AMA]: true, [BO]: true });
});

test('"not me" ends the wait and moves nothing; a yes after it clears it', () => {
  const pizza = named(SAM, 3600, [AMA]);
  const state = fold([pizza, notIn(AMA, pizza.id)]);
  assert.deepEqual(state.balances, { [SAM]: 0 });
  assert.deepEqual(state.expenses[pizza.id].waiting, {});
  assert.deepEqual(state.expenses[pizza.id].not, { [AMA]: true });
  assert.deepEqual(
    fold([pizza, notIn(BO, pizza.id)]).expenses[pizza.id].not,
    {},
    'only someone named can say not me',
  );
  assert.deepEqual(
    validate(init(), notIn(AMA, 'nothing')).map((g) => g.code),
    ['no_expense'],
  );
  assert.deepEqual(
    fold([pizza, notIn(AMA, pizza.id), share(AMA, pizza.id)]).expenses[pizza.id].not,
    {},
  );
});

test('the payer names people by name, never themselves, never twice: else the expense is refused whole', () => {
  for (const people of [[SAM], [AMA, AMA], ['__proto__'], [''], [{ key: AMA }], AMA]) {
    const pizza = named(SAM, 3600, people);
    assert.deepEqual(
      validate(init(), pizza).map((g) => g.code),
      ['bad_named'],
      JSON.stringify(people),
    );
    assert.deepEqual(fold([pizza]).balances, {});
  }
});

// The record's log, as `GET /v1/rail/log` answers it: each op by `person`, at `ts_unix` 7 unless said.
const logged = (id, person, extra) => ({ id, actor: 'k1', person, seq: 0, ts_unix: 7, ...extra });

test('an expense its payer takes back goes with every yes and "not me" to it, and leaves no gap', () => {
  const pizza = { kind: EXPENSE, amount_cents: 6000, description: 'pizza', named: ['ama', 'bo'] };
  const log = {
    ops: [
      logged('o1', 'sam', { payload: pizza, voided: true }),
      logged('o2', 'ama', { payload: { kind: SHARE, expense: 'o1' } }),
      logged('o3', 'bo', { payload: { kind: NOT_IN, expense: 'o1' } }),
      logged('o4', 'sam', { corrects: 'o1' }),
      // An expense named by a list is no expense, and still a gap.
      logged('o5', 'cy', { payload: { kind: SHARE, expense: ['o1'] } }),
    ],
  };
  const state = fold(actsOf(log));
  assert.deepEqual([state.balances, state.expenses], [{}, {}]);
  assert.deepEqual(
    state.gaps.map((g) => [g.code, g.id]),
    [['no_expense', 'o5']],
  );
});

test('a changed expense asks again: a yes to the old amount counts for nothing, and the new one waits on whom it names', () => {
  const pizza = (cents, extra) => ({
    kind: EXPENSE,
    amount_cents: cents,
    description: 'pizza',
    ...extra,
  });
  const ops = [
    logged('o1', 'sam', { payload: pizza(6000), voided: true }),
    logged('o2', 'ama', { payload: { kind: SHARE, expense: 'o1' } }),
    logged('o3', 'sam', { corrects: 'o1', payload: pizza(9000, { named: ['ama'] }) }),
  ];
  const changed = fold(actsOf({ ops }));
  assert.deepEqual(changed.balances, { sam: 0 }, 'Ama said yes to $60.00, not to $90.00');
  assert.deepEqual(changed.gaps, []);
  assert.deepEqual(Object.keys(changed.expenses), ['o3']);
  assert.deepEqual(changed.expenses.o3.waiting, { ama: true });
  const yes = logged('o4', 'ama', { payload: { kind: SHARE, expense: 'o3' } });
  assert.deepEqual(fold(actsOf({ ops: [...ops, yes] })).balances, { sam: 4500, ama: -4500 });
});

test('each expense keeps when it was written, from its own act', () => {
  const pizza = paid(SAM, 6000, 'pizza', 1_792_000_000);
  assert.equal(fold([pizza]).expenses[pizza.id].at, 1_792_000_000);
});

test('an exact split: each part counts once its person says yes; until then, and after "not me", the payer carries it', () => {
  const dinner = exact(SAM, 6000, { [AMA]: 2000, [BO]: 2500 });
  const asked = fold([dinner]);
  assert.deepEqual(asked.balances, { [SAM]: 0 }, 'naming a part moves no one’s money');
  assert.deepEqual(asked.expenses[dinner.id].waiting, { [AMA]: true, [BO]: true });
  const acts = [dinner, share(AMA, dinner.id), notIn(BO, dinner.id)];
  assert.deepEqual(fold(acts).balances, { [SAM]: 2000, [AMA]: -2000 });
  assert.deepEqual(
    fold([...acts, share(CY, dinner.id), share(AMA, dinner.id)]).balances,
    { [SAM]: 2000, [AMA]: -2000 },
    'someone unnamed has no part to say yes to, and a yes twice is one',
  );
  const all = fold([...acts, share(BO, dinner.id)]);
  assert.deepEqual(all.balances, { [SAM]: 4500, [AMA]: -2000, [BO]: -2500 });
  assert.equal(all.counted, 4);
  assert.equal(sum(all), 0);
});

test('an exact part is said yes to once: a second person of its name has none of their own', () => {
  const dinner = { ...exact('sam', 6000, { ama: 2000 }), key: 'p1' };
  const first = { ...share('ama', dinner.id), key: 'p2' };
  const second = { ...share('ama', dinner.id), key: 'p3' };
  assert.deepEqual(fold([dinner, first, second]).balances, { p1: 2000, p2: -2000 });
});

test('an exact split names its parts in whole cents, never the payer, and no more than was paid: else it is refused whole', () => {
  for (const parts of [
    {},
    [],
    null,
    { [AMA]: 0 },
    { [AMA]: 12.5 },
    { [AMA]: '600' },
    { [SAM]: 100 },
    { ['__proto__']: 100 },
    { [AMA]: 4000, [BO]: 2001 },
  ]) {
    const dinner = exact(SAM, 6000, parts);
    assert.deepEqual(
      validate(init(), dinner).map((g) => g.code),
      ['bad_parts'],
      JSON.stringify(parts),
    );
    assert.deepEqual(fold([dinner]).balances, {});
  }
  assert.deepEqual(validate(init(), exact(SAM, 6000, { [AMA]: 4000, [BO]: 2000 })), []);
  assert.deepEqual(
    validate(init(), act(SAM, { kind: EXACT, amount_cents: 600, parts: { [AMA]: 100 } })).map(
      (g) => g.code,
    ),
    ['no_description'],
  );
});

test('an exact split its payer takes back goes with its yeses, and leaves no gap', () => {
  const dinner = { kind: EXACT, amount_cents: 6000, description: 'dinner', parts: { ama: 2000 } };
  const log = {
    ops: [
      logged('o1', 'sam', { payload: dinner, voided: true }),
      logged('o2', 'ama', { payload: { kind: SHARE, expense: 'o1' } }),
      logged('o3', 'sam', { corrects: 'o1' }),
    ],
  };
  const state = fold(actsOf(log));
  assert.deepEqual([state.balances, state.gaps], [{}, []]);
});

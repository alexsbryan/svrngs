// rewritten in E0 from commonwealth-ai sovereign/apps/ring-doc/expenses.js@96261aa71;
// not a fork, so scripts/ports.py does not pair it.
// Expenses: who paid for what, who was in on it, and who owes whom. This file
// is the app; the runtime folds its acts and has never heard of an expense.
//
// `reduce` folds this app's acts as the record orders them on every copy,
// with the ones their own author corrected gone: `actsOf` reads them from the record a member's node
// serves over loopback (`GET /v1/rail/log`, DESIGN §3). Each act is
// `{id, ts, by, via, op}`: `by` is the person the act speaks for — the person an
// app named when it wrote for someone the door verified, else the person
// whose computer wrote it (in E0, tag e0-bot, the chat speaker) — or null
// when no one did; `via` is the person whose computer wrote it when that is
// someone else, else null, so a page can say whose computer it came through
// (svrn-docs rings/ralph/FINDING_ON_BEHALF_OF.md). It moves no money. So a reducer cannot disagree with another copy about which
// acts it saw or in what order. What it CAN get wrong is the arithmetic, which
// is why the arithmetic is here, in one file, with tests (`expenses.test.mjs`)
// and the laws (`laws.test.mjs`); `canary.mjs` folds two computers' copies.
//
// ── the rules worth reading before you change anything ──
//
// **The person is the act's speaker, never a name in the payload.** Whoever
// wrote the expense paid; whoever wrote a share of it was in on it. No one can
// write an expense in someone else's name, because the op has nowhere to put one.
//
// **A person is their first key, never their name** (keys-names; svrn-docs
// rings/current/WHAT_CAN_ACT_AS_YOU.md §7.4): two people called sam are two
// balances, and one person's computer and phone are one. The name is for
// saying, `state.names`; an answer from an older svrngs names no key, and is
// kept by name, as it always was.
//
// **A correction counts only from the person whose act it corrects.** The
// record voids an act whoever corrects it (svrngs-core admit.rs, `voided`), so
// `actsOf` reads every act, voided ones too, and decides the voids itself, as
// Events' fold does (apps/events/events.js, `voids`): Sam can fix the amount
// he paid, and no one else can erase it. Anyone else's correction is a gap,
// and changes nothing. A payer's correction takes the expense back, with every
// yes and "not me" to it: those answered an amount that is gone, so they are
// void, never a gap. A change is a new expense under the correction's id, and
// asks again whom it names: the page names whoever said yes or had yet to say.
//
// **The remainder goes to whoever sorts first.** $10.00 three ways is
// 334/333/333, never 333/333/333 with a penny evaporating. The rule is
// arbitrary; what matters is that it is computable from the acts alone.
//
// **Who shares an expense is who confirmed it, never who is in the group.**
// The moment a split reads "everyone here", the same acts divide differently
// once someone joins, and a newcomer silently re-divides every old expense.
// The payer may name who was in on it (`named`, each by name, as the page
// lists the group's people: `svrngs/acts` gives their names, and keys only
// of those who acted): a name moves no one's money, and is only who the
// expense waits on, until each says so themselves (a share) or says not
// them (`NOT_IN`). The payer names; they never sign for anyone.
//
// **An exact split is its own kind, `EXACT`, never fields on an expense.** An
// older Money ignores a field it doesn't know and would split it equally, a
// wrong balance with no warning; a kind it doesn't know it says it can't read.
// The payer gives each person named their part (`parts`, by name); each part
// counts once its person says yes, and until then, or after "not me", the
// payer carries it, as they carry whatever the parts leave.
//
// **The state is JSON and nothing else** (tag e0-bot, DESIGN C4): no Set, no Map, no
// Date, and nothing kept between calls in a module variable.

export const EXPENSE = 'expense';
export const SHARE = 'share';
export const SETTLE = 'settle';
export const REMINDED = 'reminded';
export const NOT_IN = 'not-in';
export const EXACT = 'exact';
const MAX_CENTS = 100_000_000;
const MAX_WORDS = 100;

/**
 * The one derivation of a settlement's idempotency key: the same payment
 * recorded twice on one day collapses into one. `day` counts whole days since
 * 1970 from the act's own timestamp, so no clock is read. The accepted cost:
 * two genuinely separate identical payments between one pair on one day
 * collapse; record the second with a different amount if that ever happens.
 */
export function settleKey(from, to, cents, ts) {
  return JSON.stringify({ from, to, cents, day: Math.floor(ts / 86400) });
}

/**
 * `people` in the order of their names, `names` saying each one's, then of
 * themselves: the order the remainder goes in, so a book by key gives the
 * penny to whom a book by name gave it. Never `localeCompare`, which a
 * browser's locale moves.
 */
const byName = (people, names = {}) => {
  const said = (p) => [has(names, p) ? names[p] : p, p];
  return [...people].sort((a, b) =>
    said(a)[0] < said(b)[0] ? -1 : said(a)[0] > said(b)[0] ? 1 : a < b ? -1 : a > b ? 1 : 0,
  );
};

/** Divide `cents` between `people` (non-empty, no repeats), to the cent. */
export function splitShares(cents, people, names) {
  const sorted = byName(people, names);
  const base = Math.trunc(cents / sorted.length);
  const remainder = cents - base * sorted.length;
  return sorted.map((person, i) => [person, base + (i < remainder ? 1 : 0)]);
}

export function money(cents) {
  const sign = cents < 0 ? '-' : '';
  const a = Math.abs(cents);
  return `${sign}$${Math.trunc(a / 100)}.${String(a % 100).padStart(2, '0')}`;
}

/** "60", "$12.50", "7,5" as cents; null for anything else. */
export function parseCents(text) {
  const m = /^\s*\$?\s*(\d{1,7})(?:[.,](\d{1,2}))?\s*$/.exec(String(text ?? ''));
  if (!m) return null;
  const cents = Number(m[1]) * 100 + Number((m[2] ?? '').padEnd(2, '0'));
  return cents > 0 ? cents : null;
}

const isObject = (v) => v !== null && typeof v === 'object' && !Array.isArray(v);
const isCents = (c) => Number.isSafeInteger(c) && c > 0 && c <= MAX_CENTS;
// A key of the state's maps. `__proto__` as a key would set a prototype
// rather than store a value, and money would vanish from a sum.
const isKey = (k) => typeof k === 'string' && k.length > 0 && k.length <= 200 && k !== '__proto__';
const has = (map, k) => typeof k === 'string' && Object.prototype.hasOwnProperty.call(map, k);
/** Whom an act is by: their first key, else, from an older svrngs, their name. */
export const who = (act) => act.key ?? act.by;

/**
 * Whom a settlement pays: `to_key`, else the one person this book holds by
 * the name `to`, as an older Money wrote it, else that name; null when two
 * people of the book have it, since which is not said.
 */
function payee(state, op) {
  if (op.to_key !== undefined) return op.to_key;
  const named = Object.keys(state.names).filter((k) => state.names[k] === op.to);
  return named.length > 1 ? null : (named[0] ?? op.to);
}

// A day from seconds, "3 Oct", in this computer's time, as svrngs's own
// pages say it (crates/svrngs-node/src/home/question.js `day`).
const day = (t, d = new Date(t * 1000)) =>
  `${d.getDate()} ${'Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec'.split(' ')[d.getMonth()]}`;

/**
 * How a page says the person whose first key is `key`, called `name`: by
 * name, and where another of `spans` (`svrngs/acts`) has it too, with when
 * they joined, "sam (joined 3 Oct)", as svrngs's own pages tell them apart
 * (question.js `called`). No spans, from an older svrngs, is the name.
 */
export function called(spans, key, name) {
  const same = (spans ?? []).filter((s) => s.person === name);
  const s = same.find((x) => x.person_key === key);
  return same.length > 1 && s
    ? `${name} (${s.joined == null ? 'started the group' : `joined ${day(s.joined)}`})`
    : name;
}

/** A gap that keeps its act from counting at all. */
const gap = (code, message) => ({ code, fatal: true, message });

/**
 * Everything wrong with one act, as gaps. **The one validator**, for a writer
 * before anything is written and for `reduce` on what was: two copies would be
 * two answers to "is this act writable". A fatal gap means the act
 * is not applied at all — half an expense is not a cautious reading of it, it
 * is a wrong number.
 */
export function validate(state, act) {
  if (isObject(act) && isObject(act.uncounted)) return [act.uncounted];
  if (!isObject(act) || !isObject(act.op) || !isKey(act.id) || !Number.isSafeInteger(act.ts)) {
    return [gap('not_an_act', 'an entry with nothing in it')];
  }
  const { op, by } = act;
  if (op.kind === REMINDED) {
    return isKey(op.due) ? [] : [gap('no_due', 'a reminder for nothing')];
  }
  if (!isKey(by) || !isKey(who(act)))
    return [gap('no_one', 'an entry that no one in the chat wrote')];
  if (op.kind === SHARE || op.kind === NOT_IN) {
    return has(state.expenses, op.expense)
      ? []
      : [gap('no_expense', 'a share of an expense that is not in the book')];
  }
  if (op.kind !== EXPENSE && op.kind !== EXACT && op.kind !== SETTLE) {
    return [gap('unknown_kind', 'an entry a newer version of Expenses may know how to read')];
  }
  const gaps = [];
  if (!isCents(op.amount_cents)) {
    gaps.push(
      gap(
        'bad_amount',
        'an amount that is not a whole number of cents between one cent and $1,000,000',
      ),
    );
  }
  const words = op.description;
  if (op.kind !== SETTLE && (typeof words !== 'string' || !words.trim()))
    gaps.push(gap('no_description', 'an expense for nothing in particular'));
  if (op.kind !== SETTLE && typeof words === 'string' && words.length > MAX_WORDS)
    gaps.push(gap('long_description', `a description over ${MAX_WORDS} characters`));
  const named = op.kind === EXPENSE && op.named !== undefined ? op.named : [];
  if (
    !Array.isArray(named) ||
    named.some((p, i) => !isKey(p) || p === by || named.indexOf(p) !== i)
  )
    gaps.push(gap('bad_named', 'naming someone who was in on it by no name, twice, or the payer'));
  const parts = op.kind === EXACT && isObject(op.parts) ? Object.entries(op.parts) : [];
  if (
    op.kind === EXACT &&
    (!parts.length ||
      parts.some(([p, c]) => !isKey(p) || p === by || !isCents(c)) ||
      parts.reduce((sum, [, c]) => sum + c, 0) > op.amount_cents)
  )
    gaps.push(
      gap(
        'bad_parts',
        'parts that are not amounts, name no one or the payer, or come to more than was paid',
      ),
    );
  if (
    op.kind === SETTLE &&
    (!isKey(op.to) ||
      (op.to_key !== undefined && !isKey(op.to_key)) ||
      payee(state, op) === who(act))
  ) {
    gaps.push(gap('bad_settle', 'paying back no one, or yourself'));
  } else if (op.kind === SETTLE && payee(state, op) === null) {
    gaps.push(gap('which_payee', `a payment to ${op.to}, and two people are called ${op.to}`));
  }
  return gaps;
}

/**
 * The acts `reduce` folds, from the record's answer to `GET /v1/rail/log`: its
 * ops in the record's order, less every op its own author's correction voided
 * and every op that carries nothing for an app (the group's own acts, and a
 * correction that only voids) — the record's `voided` is not read, as it
 * voids whoever corrects. A correction's replacement is an act of its own,
 * under the correction's id. A correction that counts for nothing is kept,
 * carrying as `uncounted` the gap `validate` answers for it, so the page says
 * so. `by` is `on_behalf_of` when the op names one, else its `person`, and `key`
 * that person's first key: the writer's, or, when `on_behalf_of` names
 * another, theirs where the record could say whose (`on_behalf_of_key`), else
 * null; `via` is the `person` when `on_behalf_of` names another, else null.
 * A log with no list of ops is an error, never an empty book.
 */
export function actsOf(log) {
  if (!Array.isArray(log?.ops))
    throw new Error(`the record answered no list of acts: ${JSON.stringify(log)}`);
  const other = (o) => o.on_behalf_of != null && o.on_behalf_of !== o.person;
  const acts = log.ops
    .filter((o) => o.payload != null || o.corrects != null)
    .map((o) => ({
      id: o.id,
      ts: o.ts_unix,
      by: o.on_behalf_of ?? o.person,
      key: (other(o) ? o.on_behalf_of_key : o.person_key) ?? null,
      via: other(o) ? o.person : null,
      op: o.payload ?? null,
      corrects: o.corrects ?? null,
    }));
  const { voided, uncounted } = voids(acts);
  // A yes or a "not me" to an expense its payer took back or changed answered what is gone: gone with it, never a gap.
  const moot = (a) =>
    (a.op?.kind === SHARE || a.op?.kind === NOT_IN) &&
    has(voided, a.op.expense) &&
    [EXPENSE, EXACT].includes(voided[a.op.expense]);
  return acts
    .filter((a) => !has(voided, a.id) && !moot(a) && (a.op != null || has(uncounted, a.id)))
    .map(({ corrects, ...a }) => (has(uncounted, a.id) ? { ...a, uncounted: uncounted[a.id] } : a));
}

// The same author, by first key where both acts carry one (capability-keys;
// svrn-docs rings/current/WHAT_CAN_ACT_AS_YOU.md §7.4), so two people of one
// name are two and one person's devices one; else by name, as an act written
// for someone through another's computer, or an older svrngs's, always was.
const same = (a, b) => (a.key && b.key ? a.key === b.key : a.by === b.by);

/**
 * The acts voided, each by its own author's correction, with the kind each
 * was, and the corrections that count for nothing, each with its gap: one by
 * someone else, or of an act this copy does not hold.
 */
function voids(acts) {
  const byId = {};
  const voided = {};
  const uncounted = {};
  for (const c of acts) {
    if (isKey(c.id) && !has(byId, c.id)) byId[c.id] = c;
    if (c.corrects == null) continue;
    const was = has(byId, c.corrects) ? byId[c.corrects] : null;
    if (was && same(was, c)) {
      voided[c.corrects] = was.op?.kind ?? null;
    } else {
      uncounted[c.id] = was
        ? gap(
            'not_theirs',
            `${c.by} tried to change ${was.by}’s entry, which only ${was.by} can change`,
          )
        : gap('changes_unheld', `${c.by} changed an entry this copy does not hold yet`);
    }
  }
  return { voided, uncounted };
}

/** The empty book. */
export function init() {
  return {
    balances: {},
    expenses: {},
    settled: {},
    reminded: {},
    names: {},
    gaps: [],
    counted: 0,
  };
}

/**
 * Apply one act. Every arm is zero-sum: what one person is owed, others owe.
 * An act that cannot be applied is a gap, never a throw (the totality law).
 */
export function reduce(state, act) {
  const gaps = validate(state, act);
  for (const g of gaps)
    state.gaps.push({ ...g, id: isObject(act) && typeof act.id === 'string' ? act.id : null });
  if (gaps.length) return state;
  const { op, by, ts, id, via } = act;
  const me = who(act);
  if (op.kind !== REMINDED) state.names[me] = by;
  const move = (person, cents) => {
    state.balances[person] = (state.balances[person] || 0) + cents;
  };
  const split = (e, sign) => {
    move(e.payer, sign * e.amount_cents);
    for (const [person, share] of splitShares(e.amount_cents, e.participants, state.names))
      move(person, -sign * share);
  };

  if (op.kind === EXPENSE || op.kind === EXACT) {
    // `vias`: whose computer wrote each person's part, where it was someone else's; `at`, the act's own time.
    const e = {
      payer: me,
      amount_cents: op.amount_cents,
      description: op.description.trim(),
      at: ts,
      participants: [me],
      vias: via ? { [me]: via } : {},
      waiting: {},
      not: {},
    };
    if (op.kind === EXACT) e.parts = { ...op.parts };
    for (const p of op.kind === EXACT ? Object.keys(op.parts) : (op.named ?? []))
      e.waiting[p] = true;
    state.expenses[id] = e;
    split(e, 1);
  } else if (op.kind === SHARE) {
    const e = state.expenses[op.expense];
    const asked = has(e.waiting, by) || has(e.not, by);
    for (const said of [e.waiting, e.not]) delete said[by];
    // Confirming twice is confirming once; a part is said yes to once, by one of its name, never by someone unnamed.
    if (e.participants.includes(me) || (e.parts && !asked)) return state;
    if (!e.parts) split(e, -1);
    e.participants = byName([...e.participants, me], state.names);
    if (via) e.vias[me] = via;
    if (!e.parts) split(e, 1);
    else {
      move(e.payer, e.parts[by]);
      move(me, -e.parts[by]);
    }
  } else if (op.kind === NOT_IN) {
    const e = state.expenses[op.expense];
    if (!has(e.waiting, by)) return state;
    e.not[by] = true;
    delete e.waiting[by];
  } else if (op.kind === SETTLE) {
    const to = payee(state, op);
    const key = settleKey(me, to, op.amount_cents, ts);
    if (has(state.settled, key)) {
      if (!state.settled[key].ids.includes(id)) state.settled[key].ids.push(id);
      return state;
    }
    state.settled[key] = {
      from: me,
      to,
      cents: op.amount_cents,
      at: ts,
      ids: [id],
      via: via ?? null,
    };
    // `by` hands money over, so their debt shrinks; `to` receives it.
    move(me, op.amount_cents);
    move(to, -op.amount_cents);
  } else {
    if (has(state.reminded, op.due)) return state;
    state.reminded[op.due] = true;
  }
  state.counted += 1;
  return state;
}

/** Who pays whom to settle everything, fewest payments first by size, then by name. */
export function transfers(balances, names) {
  const order = byName(Object.keys(balances), names);
  const side = (sign) =>
    order
      .filter((p) => sign * balances[p] > 0)
      .map((p) => [p, Math.abs(balances[p])])
      .sort((a, b) => b[1] - a[1] || order.indexOf(a[0]) - order.indexOf(b[0]));
  const owers = side(-1);
  const owed = side(1);
  const out = [];
  for (let i = 0, j = 0; i < owers.length && j < owed.length;) {
    const cents = Math.min(owers[i][1], owed[j][1]);
    out.push({ from: owers[i][0], to: owed[j][0], cents });
    owers[i][1] -= cents;
    owed[j][1] -= cents;
    if (owers[i][1] === 0) i++;
    if (owed[j][1] === 0) j++;
  }
  return out;
}

// SPDX-License-Identifier: AGPL-3.0-or-later
// Money's page, carried in a group (v1ui-shelf (b); svrngs DESIGN §3, "Or a
// folder the group carries"): what you owe or are owed, who pays whom to
// settle, each expense, and a form to add one. It reads the group at its own
// origin, `svrngs/acts` — you, the people in the group, and Money's own
// entries in the shape the group's record gives them, which expenses.js
// folds unchanged (`actsOf`, `reduce`) — and writes there; svrngs writes each
// entry as you, so nothing here names who wrote it. An entry another
// person's computer wrote in someone's name says so: "bo, through cy’s
// computer" (gv-via; the phone's own words, web/app.js). Each entry is
// checked by expenses.js's one validator before it is sent. Each person is
// kept by their first key, you by `you_key`, and said by name, two of one
// name told apart by when each joined (`called`; keys-names). It is drawn
// again when the group's money changes, by anyone's computer or phone, so
// a share someone names you in is asked of you on the page you have open
// (demo/xenia/findings/index.md, the fifth set: Ana never asked, 0 of 6).
import {
  EXPENSE,
  NOT_IN,
  SETTLE,
  SHARE,
  actsOf,
  called,
  init,
  money,
  parseCents,
  reduce,
  splitShares,
  transfers,
  validate,
} from './expenses.js';

const ACTS = 'svrngs/acts';
const app = document.getElementById('app');
const el = (tag, text, ...kids) => {
  const e = document.createElement(tag);
  e.append(text ?? '', ...kids);
  return e;
};
const button = (text, id, act) => Object.assign(el('button', text), { id, onclick: act });
const field = (words, name, value, inputMode) =>
  el('label', words, Object.assign(el('input'), { id: name, name, value, inputMode }));
const said = Object.assign(el('p'), { id: 'said', role: 'status' });
const reading = Object.assign(el('p'), { role: 'status' });

// What the page last drew from, so a read that finds nothing new draws nothing.
let drawn = null;
let saving = false;
let readNumber = 0;
// With `again`, a look for someone else's change: drawn only when the money
// changed, and never under a person filling in the form, whose words a
// redraw would lose.
async function show(again = false) {
  if (again && saving) return;
  const n = ++readNumber;
  let text, read;
  try {
    const r = await fetch(ACTS);
    text = await r.text();
    read = JSON.parse(text);
    if (!r.ok || !Array.isArray(read.ops))
      throw new Error(read.words ?? read.error ?? `it answered ${r.status}`);
  } catch (e) {
    if (n !== readNumber) return;
    console.debug('money: could not read', e);
    if (!app.contains(reading)) app.replaceChildren(el('h1', 'Money'), reading);
    reading.textContent =
      drawn === null
        ? 'Money can’t be read just now. Trying again…'
        : 'Can’t check for changes. Showing the last balances we saw.';
    return;
  }
  if (n !== readNumber || (again && saving)) return;
  reading.textContent = '';
  const old = app.querySelector('#expense-form');
  const draft = old ? new FormData(old) : new FormData();
  const filling =
    [...draft.values()].some(Boolean) || document.activeElement?.matches('#expense-form input');
  if (again && (text === drawn || filling)) return;
  drawn = text;
  const { you, you_key, people, spans } = read;
  document.title = `Money · ${you}`;
  const me = you_key ?? you;
  const state = actsOf(read).reduce(reduce, init());
  const nameOf = (p) => (Object.hasOwn(state.names, p) ? state.names[p] : p);
  const name = (p) => called(spans, p, nameOf(p));
  // An entry checked as expenses.js would read it, then sent; the page
  // drawn again once it is saved, or why not said.
  const write = async (bodies, reset) => {
    if (saving) return;
    for (const { op } of bodies) {
      if (!op) continue; // An undo names a live payment of ours from the fold below.
      const gaps = validate(state, { id: 'new', ts: 0, by: you, key: you_key ?? null, op });
      if (gaps.length)
        return said.replaceChildren(`That isn’t saved: ${gaps.map((g) => g.message).join('; ')}.`);
    }
    saving = true;
    said.textContent = 'Saving…';
    let written = 0;
    try {
      for (const body of bodies) {
        const w = await fetch(ACTS, {
          method: 'POST',
          headers: { 'content-type': 'application/json' },
          body: JSON.stringify(body),
        });
        if (!w.ok) {
          const answer = await w.json().catch(() => ({}));
          said.textContent = `${written ? 'Only part was saved' : 'That isn’t saved'}: ${answer.words ?? answer.error ?? `it answered ${w.status}`}.`;
          if (written) await show();
          return;
        }
        written++;
      }
      reset?.();
      said.textContent = 'Saved.';
      await show();
    } catch (e) {
      console.debug('money: write unconfirmed', e);
      said.textContent = 'Couldn’t confirm the save. Check Money before trying again.';
    } finally {
      saving = false;
    }
  };
  const send = (op) => write([{ op }]);
  const mine = state.balances[me] ?? 0;
  const owing = transfers(state.balances, state.names);
  // A payment says whom it pays by name, for an older Money, and by key.
  const paying = (t) => ({
    kind: SETTLE,
    to: nameOf(t.to),
    ...(t.to !== nameOf(t.to) && { to_key: t.to }),
    amount_cents: t.cents,
  });
  const pays = owing.map((t) => {
    const li = el(
      'li',
      `${t.from === me ? 'You pay' : `${name(t.from)} pays`} ${t.to === me ? 'you' : name(t.to)} ${money(t.cents)}. `,
    );
    if (t.from === me)
      li.append(
        button(`Say you paid ${name(t.to)} ${money(t.cents)}`, null, () => send(paying(t))),
      );
    return li;
  });
  // A person's name, and whose computer wrote their part when it was someone else's.
  const through = (name, via) =>
    via ? `${name}, through ${via === you ? 'your' : `${via}’s`} computer` : name;
  const expenses = Object.entries(state.expenses).reverse();
  const spent = expenses.map(([id, e]) => {
    const payer = through(e.payer === me ? 'You' : name(e.payer), e.vias[e.payer]);
    const split = e.participants.map((p) =>
      p === e.payer ? name(p) : through(name(p), e.vias[p]),
    );
    const waits = Object.keys(e.waiting);
    const declines = Object.keys(e.not);
    const li = el(
      'li',
      `${payer}${e.vias[e.payer] ? ',' : ''} paid ${money(e.amount_cents)} for ${e.description}, split between ${split.join(split.some((p) => p.includes(',')) ? '; ' : ', ')}. `,
    );
    if (waits.length) li.append(el('p', `Waiting for ${waits.join(', ')}.`));
    if (declines.length) li.append(el('p', `${declines.join(', ')}: not in the split.`));
    // Its button names what it is for, so it is read for what it does
    // before the line beside it (the fifth set, `ana`: 60-80 words read
    // before Ana tapped "Say you were in on it", her budget 20).
    if (!e.participants.includes(me))
      li.append(
        button(`Say you were in on ${e.description}`, null, () =>
          send({ kind: SHARE, expense: id }),
        ),
      );
    return li;
  });
  // Who was in on it: each other person in the group, unticked. A name ticked
  // is asked, and counts only once they say so themselves (expenses.js).
  const ticks = (spans?.filter((s) => s.left == null).map((s) => s.person) ?? people)
    .filter((p) => p !== you)
    .map((p) =>
      el(
        'label',
        '',
        Object.assign(el('input'), {
          type: 'checkbox',
          name: 'named',
          value: p,
          checked: draft.getAll('named').includes(p),
        }),
        ` ${p}`,
      ),
    );
  const who = ticks.length
    ? [
        el(
          'fieldset',
          '',
          el('legend', 'Who was in on it?'),
          ...ticks.map((tick) => el('p', '', tick)),
        ),
      ]
    : [];
  const add = el(
    'form',
    '',
    el('p', '', field('What it was for: ', 'what', draft.get('what') ?? '', 'text')),
    el('p', '', field('How much: ', 'amount', draft.get('amount') ?? '', 'decimal')),
    ...who,
    Object.assign(el('button', 'Add it, paid by you'), { id: 'add' }),
  );
  add.id = 'expense-form';
  add.onsubmit = (e) => {
    e.preventDefault();
    const fields = new FormData(add);
    const cents = parseCents(fields.get('amount'));
    if (cents === null)
      return said.replaceChildren('Say how much, in dollars and cents, such as 12.50.');
    const named = fields.getAll('named');
    const op = {
      kind: EXPENSE,
      amount_cents: cents,
      description: fields.get('what'),
      ...(named.length && { named }),
    };
    return write([{ op }], () => add.reset());
  };
  // What someone named you in, asked of you, with what your share would be;
  // its yes says what it says yes to, read before the words beside it.
  const asked = expenses
    .filter(([, e]) => Object.hasOwn(e.waiting ?? {}, you))
    .map(([id, e]) => {
      const yours = splitShares(e.amount_cents, [...e.participants, me], state.names).find(
        ([p]) => p === me,
      )[1];
      const otherWaits = Object.keys(e.waiting).filter((person) => person !== you);
      const estimate = splitShares(
        e.amount_cents,
        [...new Set([...e.participants, me, ...otherWaits])],
        state.names,
      ).find(([p]) => p === me)[1];
      return el(
        'p',
        `${name(e.payer)} says you were in on ${e.description}. Confirming puts ${money(yours)} on your balance now. ${otherWaits.length ? `Estimated share if everyone confirms: ${money(estimate)}. ` : ''}`,
        button(`Yes, I was in on ${e.description}`, null, () => send({ kind: SHARE, expense: id })),
        ' ',
        button('Not me', null, () => send({ kind: NOT_IN, expense: id })),
      );
    });
  const waiting = [...new Set(expenses.flatMap(([, e]) => Object.keys(e.waiting)))];
  const paid = Object.values(state.settled)
    .reverse()
    .map((payment) => {
      const { from, to, cents, ids, at, via } = payment;
      const when = new Date(at * 1000).toLocaleDateString(undefined, {
        month: 'short',
        day: 'numeric',
      });
      const row = el(
        'li',
        `${through(from === me ? 'You' : name(from), via)} paid ${to === me ? 'you' : name(to)} ${money(cents)} · ${when} `,
      );
      if (from === me)
        row.append(
          button('Undo payment record', null, () =>
            write(ids.map((id) => ({ corrects: id, op: null }))),
          ),
        );
      return row;
    });
  app.replaceChildren(
    el('h1', 'Money'),
    reading,
    said,
    ...(asked.length ? [el('h2', 'Needs your answer'), ...asked] : []),
    el('h2', 'Confirmed balance'),
    el(
      'p',
      '',
      el(
        'strong',
        mine > 0
          ? `You’re owed ${money(mine)}.`
          : mine < 0
            ? `You owe ${money(-mine)}.`
            : 'You’re square with everyone.',
      ),
    ),
    ...(waiting.length
      ? [el('p', `Waiting for ${waiting.join(', ')}. Only confirmed shares count above.`)]
      : []),
    ...(pays.length ? [el('h2', 'Who pays whom'), el('ul', '', ...pays)] : []),
    el('h2', 'Add what you paid'),
    add,
    el('h2', 'What people paid for'),
    spent.length ? el('ul', '', ...spent) : el('p', 'Nobody has added anything yet.'),
    ...(paid.length ? [el('h2', 'Payments recorded'), el('ul', '', ...paid.slice(0, 5))] : []),
    ...(paid.length > 5
      ? [el('details', '', el('summary', 'Older payments'), el('ul', '', ...paid.slice(5)))]
      : []),
  );
  // Each entry not counted, and why: one this version can't read, or
  // someone's change to an entry that only its author can change.
  if (state.gaps.length)
    app.append(
      el(
        'p',
        `${state.gaps.length} ${state.gaps.length === 1 ? 'entry' : 'entries'} can’t be counted: ${state.gaps.map((g) => g.message).join('; ')}.`,
      ),
    );
}

show();
// Every 5 s, as Money's page holds no socket: soon enough that a share asked
// of you shows while you look, and a phone reading through the group's
// computers asks at a fifth of the rate a group's screen reads (home.js
// `screen`, once a second).
setInterval(() => {
  if (!document.hidden) void show(true);
}, 5000);

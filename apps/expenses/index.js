// SPDX-License-Identifier: AGPL-3.0-or-later
// Money's page, carried in a group (v1ui-shelf (b); svrngs DESIGN §3, "Or a
// folder the group carries"): what you owe or are owed, who pays whom to
// settle, each expense with its date, a form to add one, and one to change or
// delete each of your own (a correction of it). It reads the group at its own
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
// (svrn-docs rings/demo/xenia/findings/index.md, the fifth set: Ana never asked, 0 of 6).
import {
  EXACT,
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
import { button, el, field, form, poll, reader, writer } from './kit.js';

const app = document.getElementById('app');
// Someone filling in a form, whose words a redraw would lose: a new expense typed, or a change open.
const filling = () => {
  const old = app.querySelector('#expense-form');
  const typed = old && [...new FormData(old).values()].some(Boolean);
  return (
    typed ||
    document.activeElement?.matches('#app form input') ||
    app.querySelector('details[data-edit][open]') !== null
  );
};
const read = reader({ name: 'Money', words: 'Money', filling, onRead: draw });
const { said, write: save } = writer({ name: 'Money', onSaved: () => read() });
const HOW_MUCH = 'Say how much, in dollars and cents, such as 12.50.';
// "Oct 3", in this computer's time and words.
const date = (ts) =>
  new Date(ts * 1000).toLocaleDateString(undefined, { month: 'short', day: 'numeric' });

/**
 * An expense's fields: what, how much, and who of `others` was in on it, ticked or each with a part, filled from
 * `was`: what is typed, or the expense being changed, whose fields take no id, so the page's own stay one each.
 */
function fields(others, was, edit) {
  const own = edit ? { id: '' } : {};
  // A name ticked is asked, and counts only once they say so themselves (expenses.js).
  const ticks = others.map((p) =>
    el(
      'p',
      '',
      el(
        'label',
        '',
        Object.assign(el('input'), {
          type: 'checkbox',
          name: 'named',
          value: p,
          checked: was.named.includes(p),
        }),
        ` ${p}`,
      ),
    ),
  );
  const words = [
    field('What it was for: ', { name: 'what', ...own, value: was.what, inputMode: 'text' }),
    field('How much: ', { name: 'amount', ...own, value: was.amount, inputMode: 'decimal' }),
  ];
  if (!others.length) return words;
  const exact = Object.assign(el('input'), { type: 'checkbox', name: 'exact', checked: was.exact });
  const parts = others.map((p) =>
    el(
      'p',
      '',
      field(`${p}: `, { name: `part:${p}`, id: '', value: was.part(p), inputMode: 'decimal' }),
    ),
  );
  const equally = el('fieldset', '', el('legend', 'Who was in on it?'), ...ticks);
  const exactly = el(
    'fieldset',
    '',
    el('legend', 'Who owes what?'),
    ...parts,
    el('p', 'What’s left is your part.'),
  );
  // One way to split it shows at a time; what is typed in the other stays.
  exact.onchange = () => {
    equally.hidden = exact.checked;
    exactly.hidden = !exact.checked;
  };
  exact.onchange();
  return [...words, el('label', '', exact, ' Split by exact amounts'), equally, exactly];
}

/** The expense a form's `data` says, split between `others` ticked or by their parts; null where an amount is not one. */
function expense(data, others) {
  const amount_cents = parseCents(data.get('amount'));
  const exact = data.has('exact');
  const named = data.getAll('named');
  const given = others.filter((p) => data.get(`part:${p}`)?.trim());
  const parts = Object.fromEntries(given.map((p) => [p, parseCents(data.get(`part:${p}`))]));
  if (amount_cents === null || (exact && Object.values(parts).includes(null))) return null;
  const op = { amount_cents, description: data.get('what') };
  return exact
    ? { kind: EXACT, ...op, parts }
    : { kind: EXPENSE, ...op, ...(named.length && { named }) };
}

function draw(read) {
  const old = app.querySelector('#expense-form');
  const draft = old ? new FormData(old) : new FormData();
  const { you, you_key, people, spans } = read;
  document.title = `Money · ${you}`;
  const me = you_key ?? you;
  const state = actsOf(read).reduce(reduce, init());
  const nameOf = (p) => (Object.hasOwn(state.names, p) ? state.names[p] : p);
  const name = (p) => called(spans, p, nameOf(p));
  // An entry checked as expenses.js would read it, then saved.
  const write = (bodies, reset) => {
    for (const { op } of bodies) {
      if (!op) continue; // A deletion names a live entry of ours from the fold below.
      const gaps = validate(state, { id: 'new', ts: 0, by: you, key: you_key ?? null, op });
      if (gaps.length)
        return said.replaceChildren(`That isn’t saved: ${gaps.map((g) => g.message).join('; ')}.`);
    }
    return save(bodies, reset);
  };
  const send = (op) => write([{ op }]);
  // A form's expense saved, as the change of `corrects` where it names one; an amount that is not one is said.
  const submit = (corrects, reset) => (data) => {
    const op = expense(data, others);
    if (op === null) return said.replaceChildren(HOW_MUCH);
    return write([corrects ? { corrects, op } : { op }], reset);
  };
  const others = (spans?.filter((s) => s.left == null).map((s) => s.person) ?? people).filter(
    (p) => p !== you,
  );
  const mine = state.balances[me] ?? 0;
  const standing =
    mine > 0
      ? `You’re owed ${money(mine)}.`
      : mine < 0
        ? `You owe ${money(-mine)}.`
        : 'You’re square with everyone.';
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
      li.append(button(`Say you paid ${name(t.to)} ${money(t.cents)}`, () => send(paying(t))));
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
    // An exact split says each part asked, then the payer's, what the parts leave.
    const parts = Object.entries(e.parts ?? {});
    const rest = e.amount_cents - parts.reduce((sum, [, c]) => sum + c, 0);
    if (e.parts && rest) parts.push([e.payer === me ? 'you' : name(e.payer), rest]);
    const among = e.parts
      ? `: ${parts.map(([p, c]) => `${p} ${money(c)}`).join(', ')}`
      : `, split between ${split.join(split.some((p) => p.includes(',')) ? '; ' : ', ')}`;
    const waits = Object.keys(e.waiting);
    const declines = Object.keys(e.not);
    const li = el(
      'li',
      `${date(e.at)} · ${payer}${e.vias[e.payer] ? ',' : ''} paid ${money(e.amount_cents)} for ${e.description}${among}. `,
    );
    if (waits.length) li.append(el('p', `Waiting for ${waits.join(', ')}.`));
    if (declines.length) li.append(el('p', `${declines.join(', ')}: not in the split.`));
    // Its button names what it is for, so it is read for what it does
    // before the line beside it (the fifth set, `ana`: 60-80 words read
    // before Ana tapped "Say you were in on it", her budget 20).
    if (!e.participants.includes(me) && !e.parts)
      li.append(
        button(`Say you were in on ${e.description}`, () => send({ kind: SHARE, expense: id })),
      );
    if (e.payer === me) {
      // Whoever said yes or had yet to answer is asked again: they said yes to another amount.
      const again = [...e.participants.map(nameOf), ...Object.keys(e.waiting)];
      const part = (p) =>
        again.includes(p) && Object.hasOwn(e.parts ?? {}, p) ? money(e.parts[p]) : '';
      const was = {
        what: e.description,
        amount: money(e.amount_cents),
        named: again,
        exact: !!e.parts,
        part,
      };
      const panel = el(
        'details',
        '',
        el('summary', `Change or delete ${e.description}`),
        form(fields(others, was, true), 'Save the change', submit(id)),
        button(`Delete ${e.description}`, () => write([{ corrects: id, op: null }])),
      );
      panel.dataset.edit = '';
      li.append(panel);
    }
    return li;
  });
  const add = form(
    fields(others, {
      what: draft.get('what') ?? '',
      amount: draft.get('amount') ?? '',
      named: draft.getAll('named'),
      exact: draft.has('exact'),
      part: (p) => draft.get(`part:${p}`) ?? '',
    }),
    'Add it, paid by you',
    submit(null, () => add.reset()),
  );
  add.id = 'expense-form';
  add.querySelector('button').id = 'add';
  // What someone named you in, asked of you, with what your share would be;
  // its yes says what it says yes to, read before the words beside it.
  const asked = expenses
    .filter(([, e]) => Object.hasOwn(e.waiting ?? {}, you))
    .map(([id, e]) => {
      // Your share were `among` in on it.
      const share = (among) =>
        splitShares(e.amount_cents, among, state.names).find(([p]) => p === me)[1];
      const otherWaits = Object.keys(e.waiting).filter((person) => person !== you);
      const yours = e.parts ? e.parts[you] : share([...e.participants, me]);
      const estimate = share([...new Set([...e.participants, me, ...otherWaits])]);
      return el(
        'p',
        `${name(e.payer)} says you were in on ${e.description}. Confirming puts ${money(yours)} on your balance now. ${otherWaits.length && !e.parts ? `Estimated share if everyone confirms: ${money(estimate)}. ` : ''}`,
        button(`Yes, I was in on ${e.description}`, () => send({ kind: SHARE, expense: id })),
        ' ',
        button('Not me', () => send({ kind: NOT_IN, expense: id })),
      );
    });
  const waiting = [...new Set(expenses.flatMap(([, e]) => Object.keys(e.waiting)))];
  const paid = Object.values(state.settled)
    .reverse()
    .map(({ from, to, cents, ids, at, via }) => {
      const row = el(
        'li',
        `${through(from === me ? 'You' : name(from), via)} paid ${to === me ? 'you' : name(to)} ${money(cents)} · ${date(at)} `,
      );
      if (from === me)
        row.append(
          button('Undo payment record', () => write(ids.map((id) => ({ corrects: id, op: null })))),
        );
      return row;
    });
  app.replaceChildren(
    el('h1', 'Money'),
    said,
    ...(asked.length ? [el('h2', 'Needs your answer'), ...asked] : []),
    el('h2', 'Confirmed balance'),
    el('p', '', el('strong', standing)),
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

read();
// Every 5 s, as Money's page holds no socket: soon enough that a share asked
// of you shows while you look, and a phone reading through the group's
// computers asks at a fifth of the rate a group's screen reads (home.js
// `screen`, once a second).
poll(() => read(true), 5000);

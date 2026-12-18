// SPDX-License-Identifier: AGPL-3.0-or-later
// House rules' page, carried in a group (canon-house (c); svrn-docs
// rings/current/CANON_IN_SVRNGS.md §3): how your house decides, its rules,
// what's proposed with Agree and Object, and a way to propose one. It reads
// the group at its own origin, `svrngs/acts`, and writes there; svrngs writes
// each entry as you. Nothing here decides: house.js hands what it read to
// canon, the vendored build, and this page says canon's answers in the
// house's words, never canon's own (scope, ratification, commitment, act).
// An entry another person's computer wrote says so: "dee, through cy’s
// computer" (gv-via; Money's words, apps/expenses/index.js).
import { bind } from './vendor/call.mjs';
import * as build from './vendor/canon.js';
import { CHOICES, agree, decide, fold, object, payload, propose } from './house.js';
import { approval, approves, parsed, place, withdraw } from './house.js';
import { button, el, poll, reader, writer } from './kit.js';

const call = bind(build);
// A request pasted from a lend's page, shown in words until proposed: a draft, never anyone's decision.
let shown = null;
// Each decision the page and house.js make, at debug in the console, never
// on the page (AGENTS.md 1; #210), as web/app.js traces the phone's page.
const trace = (what, fields = {}) => console.debug('House rules:', what, JSON.stringify(fields));
const app = document.getElementById('app');
// Someone choosing a way, writing a rule or an objection, whose words a redraw would lose.
const filling = () =>
  document.activeElement?.matches('#app input') ||
  [...app.querySelectorAll('input')].some((i) => (i.type === 'radio' ? i.checked : i.value));
const read = reader({ name: 'House rules', words: 'Your house’s rules', filling, onRead: draw });
const { said, write } = writer({ name: 'House rules', onSaved: () => read() });
const day = (t) =>
  new Date(t * 1000).toLocaleDateString('en-GB', { day: 'numeric', month: 'short' });
const cap = (s) => `${s[0].toUpperCase()}${s.slice(1)}`;
const down = (words) => app.replaceChildren(el('h1', 'House rules'), el('p', words));
const list = (names) =>
  names.length < 2 ? names.join('') : `${names.slice(0, -1).join(', ')} and ${names.at(-1)}`;

// How a way of deciding reads, from the rule canon says is in force.
function how(rule) {
  if (rule.rule === 'consent')
    return `Anyone proposes a rule, and it holds after ${rule.days === 1 ? 'a day' : `${rule.days} days`} unless someone objects.`;
  if (rule.rule === 'majority')
    return 'A rule holds once more than half of the people in your house when it was proposed agree, whoever proposed it among them.';
  if (rule.rule === 'unanimous')
    return 'A rule holds once everyone in your house when it was proposed agrees, and one objection stops it.';
  if (rule.rule === 'share')
    return `A rule holds once ${rule.more_than ? 'more than' : 'at least'} ${rule.numerator} in ${rule.denominator} of the people in your house when it was proposed agree, whoever proposed it among them.`;
  if (rule.rule === 'threshold')
    return `A rule holds once ${rule.approve} of you agree, whoever proposed it among them, and ${rule.block === 1 ? 'one objection stops it' : `${rule.block} objections stop it`}.`;
  if (rule.rule === 'standing') return 'Anyone in your house makes a rule at once.';
  return 'Your house decides in a way this page can’t say yet.';
}

// The ways to decide, each with what it means, to tick.
function ways(name) {
  return Object.keys(CHOICES).map((choice) => {
    const more = choice === 'consent' ? '' : ` ${how(decide(choice).rule)}`;
    return el(
      'p',
      '',
      el(
        'label',
        '',
        Object.assign(el('input'), { type: 'radio', name, value: choice }),
        ` ${CHOICES[choice].words}.${more}`,
      ),
    );
  });
}

function draw(read) {
  let view;
  try {
    view = fold(call, read, Math.floor(Date.now() / 1000), trace);
  } catch (e) {
    trace('not read', { error: e.message });
    return down(`This version of House rules can’t read your house’s rules: ${e.message}.`);
  }
  if (view.unsettled)
    return down(
      'This computer can’t yet say who is in your house, so it can’t say what your house agreed. Open this page again in a minute.',
    );
  const { you } = read;
  const who = (by, via) => {
    const name = by === you ? 'you' : by;
    return via ? `${name}, through ${via === you ? 'your' : `${via}’s`} computer` : name;
  };
  // An entry checked by house.js, then saved.
  const send = (act) => {
    let op;
    try {
      op = payload(act);
    } catch (e) {
      trace('not sent', { op: act?.op, error: e.message });
      return said.replaceChildren(`That isn’t saved: ${e.message}.`);
    }
    trace('sent', { op: act.op });
    return write([{ op }]);
  };
  const ticked = (name) => app.querySelector(`input[name=${name}]:checked`)?.value;
  // The way ticked under `name`, sent as how the house decides; or asked for first.
  const choose = (name) => () =>
    ticked(name)
      ? send((name === 'room' ? approves : decide)(ticked(name)))
      : said.replaceChildren('Choose one first.');
  const all = `Everyone in your house has a say: ${list(view.deciding.map((p) => (p === you ? 'you' : p)))}.`;
  const yours = `Your ID ends ${read.you_key?.slice(-6)}, in full ${read.you_key}: tell it to whoever checks a proposal naming you.`;
  const people = el('section', '', el('h2', 'Who has a say'), el('p', all), el('p', yours));
  for (const s of view.spans.filter((s) => s.joined != null || s.left != null)) {
    const [name, from] = [
      s.person === you ? 'You' : s.person,
      s.joined == null ? '' : ` from ${day(s.joined)}`,
    ];
    const until = `${name} had a say${from} until ${day(s.left)}, when they left.`;
    people.append(el('p', s.left == null ? `${name} joined on ${day(s.joined)}.` : until));
  }
  const notes = el('section');
  const [n, dropped] = [
    view.dropped.length,
    (d) => `${cap(who(d.by ?? 'someone', d.via))}: ${d.why}.`,
  ];
  const uncounted = `${n === 1 ? 'One entry isn’t' : `${n} entries aren’t`} counted:`;
  if (n)
    notes.append(
      el('p', uncounted),
      el('ul', '', ...view.dropped.map((d) => el('li', dropped(d)))),
    );
  if (view.ungoverned.length)
    notes.append(
      el(
        'p',
        `${view.ungoverned.length === 1 ? 'One entry' : `${view.ungoverned.length} entries`} took no effect: whoever wrote it had no say over it then.`,
      ),
    );
  if (view.bootstrap.length || view.unattended.length)
    notes.append(el('p', 'Some entries took effect before anyone in your house had a say.'));

  if (!view.rule) {
    trace('asking how the house decides');
    return app.replaceChildren(
      el('h1', 'House rules'),
      el('h2', 'How does your house decide its rules?'),
      el(
        'p',
        'Choose how a proposal becomes your house’s rule. Everyone in your house sees what you chose, and your house can change it later the way it decides anything.',
      ),
      ...ways('way'),
      el('p', '', button('Make this how your house decides', choose('way'))),
      said,
      people,
      notes,
    );
  }

  // What people said of something proposed, and the buttons for it.
  const voices = (p) => {
    const agreed = p.said.filter((s) => s.agrees).map((s) => who(s.by, s.via));
    const against = p.said
      .filter((s) => !s.agrees)
      .map((s) =>
        el('p', `${cap(who(s.by, s.via))} ${s.by === you ? 'object' : 'objects'}: “${s.why}”`),
      );
    const out = [
      el(
        'p',
        `${cap(who(p.by, p.via))} proposed it on ${day(p.at)}.${agreed.length ? ` Agreed: ${agreed.join('; ')}.` : ''}`,
      ),
      ...against,
    ];
    if (p.by === you || p.said.some((s) => s.by === you)) return out;
    const why = el('p');
    const asking = () =>
      why.replaceChildren(
        el('label', 'Why do you object? ', Object.assign(el('input'), { className: 'why' })),
        ' ',
        button('Send your objection', () => {
          try {
            return send(object(p.id, why.querySelector('input').value));
          } catch (e) {
            trace('not sent', { op: 'position', error: e.message });
            return said.replaceChildren(`${cap(e.message)} first.`);
          }
        }),
      );
    return [
      ...out,
      el(
        'p',
        '',
        button('Agree', () => send(agree(p.id))),
        ' ',
        button('Object', asking),
      ),
      why,
    ];
  };
  // An approval in words: a member by their name in this house's record; anyone else by the name its lender gave and
  // their ID's end, whole under Full IDs, since two can share an end (house-review at 98edb48b1).
  const named = (k) =>
    k === read.you_key ? 'you' : (read.spans ?? []).find((s) => s.person_key === k)?.person;
  const does = ({ command: c }) => {
    const key = c.key ? ` (${c.key.min} to ${c.key.max} ${c.key.unit})` : '';
    const who = c.people.map(
      (k, i) => named(k) ?? `${c.names?.[i] ?? 'someone'} (…${k.slice(-6)})`,
    );
    const by = named(c.lender) ?? `someone (…${c.lender.slice(-6)})`;
    return `${by === 'you' ? 'You ask' : `${by} asks`} that ${list(who)} may ${c.verb.replaceAll('_', ' ')}${key} on ${by === 'you' ? 'your' : `${by}’s`} ${c.resource}.`;
  };
  const full = ({ command: c }) =>
    el(
      'details',
      '',
      el('summary', '', 'Full IDs'),
      `Let in ${c.people.join(', ')}; lent by ${c.lender}.`,
    );
  const r = view.room;
  const show = () => {
    shown = parsed(document.getElementById('request').value);
    return shown ? draw(read) : said.replaceChildren('That isn’t a request this page can read.');
  };
  const other =
    shown?.group !== read.group && `This request is for ${shown?.group}, not this house.`;
  const no =
    shown &&
    (other || (shown.lender !== read.you_key && 'Only the one who lends it can propose this.'));
  // Who and which commands, each ticked by the lender: none to begin, so only what they choose is proposed.
  const tickbox = (name, value, words) =>
    el('label', '', Object.assign(el('input'), { type: 'checkbox', name, value }), ` ${words} `);
  const whom = (shown?.people ?? []).map((p) =>
    tickbox('who', p.key, `${p.name} (…${p.key.slice(-6)})`),
  );
  const range = (k) => (k ? ` ${k.min} to ${k.max} ${k.unit}` : '');
  const which = (shown?.commands ?? []).map((c, i) =>
    tickbox('cmd', String(i), `${c.verb.replaceAll('_', ' ')}${range(c.key)}`),
  );
  const chosen = (boxes) =>
    boxes
      .map((b) => b.querySelector('input'))
      .filter((i) => i.checked)
      .map((i) => i.value);
  const propose1 = () => {
    const [people, cmds] = [chosen(whom), chosen(which)];
    if (!people.length || !cmds.length)
      return said.replaceChildren('Choose who and which commands first.');
    const names = people.map((k) => shown.people.find((p) => p.key === k).name);
    const acts = cmds.map((i) => ({
      op: payload(approval({ ...shown, people, names }, shown.commands[i])),
    }));
    document.getElementById('request').value = '';
    return ((shown = null), write(acts));
  };
  const draft = !shown
    ? []
    : no
      ? [el('p', no)]
      : [
          el('p', 'Who: ', ...whom),
          el('p', 'May: ', ...which),
          button('Propose this to your house', propose1),
        ];
  const box = el(
    'label',
    'A request from something you lend: ',
    Object.assign(el('input'), { id: 'request' }),
  );
  const NOT_YET = ' It isn’t before your house yet: press Put it before your house. ';
  // Each approval proposed and not yet before the house, put there by its own press, never by the page itself.
  const unplaced = (u) =>
    el(
      'p',
      '',
      el('strong', does(u)),
      full(u),
      NOT_YET,
      button('Put it before your house', () => send(place(u.id))),
    );
  const held = r.approvals.filter((a) => a.status === 'approved');
  const asking = !r.unread && !r.adopted && !r.proposed.length;
  const rules = view.rules.filter((c) => c.status.status === 'active');
  const change = (c) => `Change how your house decides: ${how(c.rule)}`;
  const proposed = [
    ...view.rules.filter((c) => c.status.status === 'proposed').map((c) => [c.text, c]),
    ...view.changes.filter((c) => c.verdict.verdict === 'proposed').map((c) => [change(c), c]),
    ...r.proposed.map((c) => [`Approve commands on shared things this way: ${how(c.rule)}`, c]),
    ...r.approvals
      .filter((a) => a.status === 'waiting')
      .map((a) => [`Approve: ${does(a)}`, a, full(a)]),
    ...held.flatMap((a) => a.out.map((o) => [`Withdraw: ${does(a)}`, o, full(a)])),
  ].map(([text, c, f]) => el('li', '', el('p', '', el('strong', text)), f ?? '', ...voices(c)));
  // One person's objection stops it, or, under a share of the house, too
  // many objected or left for it to be agreed; canon says which by `by`.
  const stopped = (p, s) => {
    if (s.by) return `${cap(who(s.by.replace(/^human:/, ''), null))} objected: “${s.why}”`;
    const against = p.said
      .filter((x) => !x.agrees)
      .map((x) => `${cap(who(x.by, x.via))}: “${x.why}”`);
    return `Too many of you objected or left for it to be agreed.${against.length ? ` ${against.join(' ')}` : ''}`;
  };
  const refused = [
    ...view.rules.filter((c) => c.status.status === 'refused').map((c) => [c.text, c, c.status]),
    ...view.changes
      .filter((c) => c.verdict.verdict === 'refused')
      .map((c) => [change(c), c, c.verdict]),
  ].map(([text, p, s]) => el('li', `${text} ${stopped(p, s)}`));
  app.replaceChildren(
    el('h1', 'House rules'),
    el('h2', 'How your house decides'),
    el('p', how(view.rule)),
    el('h2', 'Your house’s rules'),
    rules.length
      ? Object.assign(
          el(
            'ul',
            '',
            ...rules.map((c) =>
              el('li', `${c.text} (${who(c.by, c.via)} proposed it on ${day(c.at)})`),
            ),
          ),
          { className: 'rules' },
        )
      : el('p', 'Your house has no rules yet.'),
    el('h2', 'What’s proposed'),
    proposed.length
      ? Object.assign(el('ul', '', ...proposed), { className: 'proposed' })
      : el('p', 'Nothing is waiting on anyone.'),
    ...(refused.length ? [el('h2', 'Not adopted'), el('ul', '', ...refused)] : []),
    el('h2', 'Propose a rule'),
    el(
      'p',
      '',
      el('label', 'Your rule: ', Object.assign(el('input'), { id: 'rule' })),
      ' ',
      button('Propose this rule to everyone in your house', () => {
        const text = document.getElementById('rule').value.trim();
        return text ? send(propose(text)) : said.replaceChildren('Write the rule first.');
      }),
    ),
    said,
    el('h2', 'What your house lets people do with shared things'),
    el('p', r.unread ? 'Nothing is approved: an entry can’t be read or tied to one person.' : ''),
    el('p', r.adopted ? `Each command is approved on its own. ${how(r.rule ?? {})}` : ''),
    ...(asking
      ? [el('p', `How does your house approve a command on a shared thing?`), ...ways('room')]
      : []),
    ...(asking
      ? [el('p', '', button('Make this how your house approves commands', choose('room')))]
      : []),
    el('p', '', box, ' ', button('Show this request', show)),
    ...draft,
    ...r.unplaced.map(unplaced),
    ...held.map((a) => {
      const out = button('Propose withdrawing it', () => send(withdraw(a.id)));
      return el(
        'p',
        '',
        el('strong', `Approved: ${does(a)}`),
        full(a),
        ' ',
        a.out.length ? '' : out,
      );
    }),
    el(
      'details',
      '',
      el('summary', 'Change how your house decides'),
      el('p', 'Your house agrees to a change the way it agrees to a rule now.'),
      ...ways('change'),
      el('p', '', button('Propose this change to everyone in your house', choose('change'))),
    ),
    people,
    notes,
  );
}

read();
// Every 5 s while in view, as Money's page: a proposal shows while you look, and a page that couldn't read tries again.
poll(() => read(true), 5000);

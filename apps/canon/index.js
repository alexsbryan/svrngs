// SPDX-License-Identifier: AGPL-3.0-or-later
// Group rules' page, carried in a group (svrn-docs rings/current/CONCENTRIC_ACCESS.md): what waits for your answer,
// each thing shared with your group in one line, your group's own rules, and, closed, how your group works. Each
// shared thing has its page (`#name`): what applies and why, by layer, what waits, and its jobs. It reads the group at
// its own origin, `svrngs/acts`, once per look, and writes there one entry per intention; svrngs writes each as you.
// Nothing here decides: house.js hands the record to eudoxia's engine, the door's own, and this page says its answers.
// Reading writes nothing, and nothing is written after agreement: once the last yes is recorded, the outcome follows
// from the record and the time alone. A press whose answer was lost is read again before it is written again.
import {
  CHOICES,
  ROOT,
  SETTING,
  accept,
  agree,
  allows,
  day,
  decide,
  how,
  jobOf,
  jobWays,
  limitOf,
  line,
  list,
  object,
  payload,
  person,
  propose,
  proposeSetting,
  reasons,
  sayJob,
  sayNeeds,
  sayRule,
  sayWhat,
  seatOf,
  settingText,
  upper as cap,
  view as fold,
  withdraw,
} from './house.js';
import { button, el, poll, reader, writer } from './kit.js';

// Each decision the page and house.js make, at debug in the console, never on the page (AGENTS.md 1).
const trace = (what, fields = {}) => console.debug('Group rules:', what, JSON.stringify(fields));
const app = document.getElementById('app');
// Someone choosing, writing or ticking, whose words a redraw would lose; what the page filled in is no one's.
const filling = () =>
  document.activeElement?.matches('#app input, #app select') ||
  [...app.querySelectorAll('input')].some((i) =>
    /^(radio|checkbox)$/.test(i.type) ? i.checked !== i.defaultChecked : i.value !== i.defaultValue,
  ) ||
  [...app.querySelectorAll('select.picked')].some((s) => s.value);
const read = reader({ name: 'Group rules', words: 'Your group’s rules', filling, onRead: draw });
const { said, write } = writer({ name: 'Group rules', onSaved: () => read() });
const down = (words) => app.replaceChildren(el('h1', 'Group rules'), el('p', words));
// A clock this far behind the newest entry is said: 5 minutes, as svrngs-core command.rs `AHEAD_SECS`.
const SLOW = 300;
const CLOCK =
  'This computer’s clock is wrong, so your answers here may not count. Set the time and reload.';
// The last record read, as the page said it: what a press is checked against before anything is written.
let latest = null;
// The shared thing whose page is open: the address's `#name` (or its id), or none for the list.
const at = () => decodeURIComponent(globalThis.location?.hash.slice(1) ?? '');
globalThis.addEventListener?.('hashchange', () => latest && draw(latest.answered));
// The owner's home page at thing `name`, on this computer: where they change their own settings.
const homeAt = (name) =>
  `http://svrngs.localhost:${globalThis.location?.port ?? ''}/?view=computer&lend=${encodeURIComponent(name)}`;

const radio = (name, value, checked = false) =>
  Object.assign(el('input'), { type: 'radio', name, value, checked, defaultChecked: checked });
const choice = (input, words) => el('p', '', el('label', '', input, ` ${words}`));
const ways = (name) =>
  Object.keys(CHOICES).map((c) =>
    choice(
      radio(name, c),
      `${CHOICES[c].words}.${c === 'consent' ? '' : ` ${how(decide(c).rule)}`}`,
    ),
  );
const ticked = (name) => app.querySelector(`input[name=${name}]:checked`)?.value;
// A closed section; opened, it stays open when the page is drawn again, as a browser keeps it.
const open = new Set();
function closed(summary, kids, key = summary) {
  const d = el('details', '', el('summary', summary), ...kids);
  d.open = open.has(key);
  d.ontoggle = () => (d.open ? open.add(key) : open.delete(key));
  return d;
}
const lines = (ls) => ls.map((l, i) => (i ? el('p', l) : el('p', '', el('strong', l))));
const menu = (id, options, className = '') =>
  Object.assign(
    el(
      'select',
      '',
      ...options.map(([value, words = value]) => Object.assign(el('option', words), { value })),
    ),
    { id, className },
  );
const count = (props) => Object.assign(el('input'), { type: 'number', min: 1, step: 1, ...props });
const box = (props, on) => {
  const i = Object.assign(el('input'), { type: 'checkbox', ...props });
  i.checked = i.defaultChecked = on;
  return i;
};
const item = (words, ...rest) => el('li', '', el('p', '', el('strong', words)), ...rest);
const list_ = (className, items) => Object.assign(el('ul', '', ...items), { className });
const some = (className, items) => (items.length ? [list_(className, items)] : []);
const listOr = (className, items, none) => (items.length ? list_(className, items) : el('p', none));
const number = (input) => (input.value.trim() === '' ? null : Number(input.value));
// A mistake in what was chosen is said, and nothing is written.
const not = (e) => (
  trace('not proposed', { error: e.message }),
  said.replaceChildren(`Not proposed: ${e.message}. Fix it and press again.`)
);

/** Whether `act` is already on the record as yours and still open (or answered): a press whose answer was lost. */
function already(v, act, you) {
  const mine = (p) => p.by === you && p.state === 'proposed';
  const same = (a, b) => JSON.stringify([...a].sort()) === JSON.stringify([...b].sort());
  if (act.op === 'assert' || act.op === 'supersede')
    return v.proposals.some(
      (p) => mine(p) && p.text === act.text && same(p.replaces ?? [], act.old ?? []),
    );
  if (act.op === 'ratification')
    return v.proposals.some(
      (p) =>
        mine(p) &&
        p.kind === 'procedure' &&
        (p.scope ?? null) === (act.scope ?? null) &&
        JSON.stringify(p.rule) === JSON.stringify(act.rule),
    );
  if (act.op === 'retract')
    return v.proposals.some((p) => p.removes === act.target && p.state === 'proposed');
  if (act.op === 'position')
    return !!v.proposals.find((p) => p.id === act.about)?.answers.some((s) => s.by === you);
  return !!v.held.get(act.appointment)?.accepted;
}

// One entry per intention: the record read first, so one already there (its answer lost) is shown, never written twice.
async function send(act) {
  let op;
  try {
    op = payload(act);
  } catch (e) {
    trace('not sent', { op: act?.op, error: e.message });
    return said.replaceChildren(`That isn’t saved: ${e.message}. Reload the page and try again.`);
  }
  await read();
  if (latest?.view && already(latest.view, act, latest.answered.you_key)) {
    trace('already on the record', { op: act.op });
    return said.replaceChildren('Saved.');
  }
  trace('sent', { op: act.op });
  return write([{ op }]);
}

function draw(answered) {
  const now = Math.floor(Date.now() / 1000);
  let view;
  try {
    view = fold(answered, now, trace);
  } catch (e) {
    trace('not read', { error: e.message });
    return down(`This version of Group rules can’t read your group’s rules: ${e.message}.`);
  }
  if (view.unsettled)
    return down(
      'This computer can’t yet say who is in your group, so it can’t say what your group agreed. Open this page again in a minute.',
    );
  latest = { answered, view };
  // The next moment the same record reads otherwise (a wait ending, an answer dated ahead): look again then.
  const next = view.state.recheck;
  if (next != null && next - now < 3600)
    setTimeout(() => filling() || read(), (next - now + 1) * 1000)?.unref?.();
  // Who is you is told by first key, never by a name a leaver may have freed for a newcomer.
  const you = answered.you_key;
  const names = Object.fromEntries(view.spans.map((s) => [s.person_key, s.person]));
  const jobs = new Map(
    [...view.held.values()].filter((h) => h.value?.job).map((h) => [h.act, h.value.job]),
  );
  const things = new Map(view.things.map((t) => [t.id, t]));
  const ctx = { names, you, things, jobs, held: view.held };
  const standing = view.spans.filter((s) => s.left == null);
  const keys = standing.map((s) => s.person_key);
  const nameOf = (key) => person(key, names, you);
  /** Who wrote a proposal or an answer, and through whose computer when that was someone else's. */
  const who = ({ by, via }) =>
    via
      ? `${nameOf(by)}, through ${via === you ? 'your' : `${nameOf(via)}’s`} computer`
      : nameOf(by);
  const people = el(
    'section',
    '',
    el('h2', 'Who has a say'),
    el(
      'p',
      `Everyone in your group has a say: ${list(standing.map((s) => nameOf(s.person_key)))}.`,
    ),
    ...view.spans
      .filter((s) => s.joined != null || s.left != null)
      .map((s) =>
        el(
          'p',
          `${cap(nameOf(s.person_key))} ${s.left == null ? `joined on ${day(s.joined)}` : `had a say${s.joined == null ? '' : ` from ${day(s.joined)}`} until ${day(s.left)}, when they left`}.`,
        ),
      ),
  );
  const main = view.procedures[''];
  if (!main) {
    trace('asking how the group decides');
    return app.replaceChildren(
      el('h1', 'Group rules'),
      el('h2', 'How does your group decide its rules?'),
      el(
        'p',
        'Choose how a proposal becomes your group’s rule. Everyone in your group sees what you chose, and your group can change it later the way it decides anything.',
      ),
      ...ways('way'),
      el(
        'p',
        '',
        button('Make this how your group decides', () =>
          ticked('way') ? send(decide(ticked('way'))) : said.replaceChildren('Choose one first.'),
        ),
      ),
      said,
      people,
    );
  }
  trace('how the group decides', { rule: main, shared: view.procedures[ROOT] ?? null });

  // Whether `p` waits for your answer, by the engine's own list.
  const asks = (p) => p.state === 'proposed' && p.unanswered.includes(you);
  // What people said of something proposed, how many more yeses it needs, and Agree and Object while it waits for you.
  const voices = (p) => {
    const agreed = p.answers.filter((s) => s.agrees).map(who);
    const out = [
      el(
        'p',
        `${cap(who(p))} proposed it on ${day(p.at)}.${agreed.length ? ` Agreed: ${agreed.join('; ')}.` : ''}${p.unanswered.length && !p.needs ? ` Not answered yet: ${list(p.unanswered.map(nameOf))}.` : ''}`,
      ),
      ...p.answers
        .filter((s) => !s.agrees)
        .map((s) =>
          el('p', `${cap(who(s))} ${s.by === you ? 'object' : 'objects'}: “${s.because}”`),
        ),
      ...[
        ...sayNeeds(p.needs, ctx),
        ...(p.deadline ? [`It holds on ${day(p.deadline)} unless someone objects first.`] : []),
      ].map((l) => el('p', l)),
    ];
    if (!asks(p)) return out;
    const why = el('p');
    const asking = () =>
      why.replaceChildren(
        el('label', 'Why do you object? ', Object.assign(el('input'), { className: 'why' })),
        ' ',
        button('Send your objection', () => {
          try {
            return send(object(p.id, why.querySelector('input').value));
          } catch (e) {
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
  // The thing a proposal is about: its own, its job's, or what a removal takes back.
  const thingOf = (p) => {
    const v = p.setting?.value ?? view.held.get(p.removes)?.value;
    return v?.seat ? (jobs.get(v.seat.job)?.thing ?? null) : (p.thing ?? null);
  };
  const live = view.proposals.filter(
    (p) => !['superseded', 'withdrawn'].includes(p.why) && p.state !== 'agreed',
  );
  const ruleItem = (p) =>
    el('li', '', ...lines(sayRule(p, ctx)), ...(p.state === 'proposed' ? voices(p) : []));
  const nameIn = (p) =>
    p.kind === 'setting' || p.kind === 'removal' ? things.get(thingOf(p))?.name : null;
  const waiting = [
    ...live.filter(asks).map((p) => {
      const what = sayWhat(p, ctx);
      const name = nameIn(p);
      return item(
        p.kind === 'removal' ? cap(what) : what,
        ...voices(p),
        ...(name ? [link(name, `See ${cap(name)}`)] : []),
      );
    }),
    ...view.jobs.flatMap((j) =>
      j.awaiting
        .filter((h) => h.key === you)
        .map((h) =>
          item(
            `${things.get(j.thing)?.name ? cap(things.get(j.thing).name) : 'A shared thing'}: your group chose you as ${j.name}.`,
            acceptButton(j, h),
          ),
        ),
    ),
  ];
  const rules = view.proposals.filter((p) => p.kind === 'prose' && p.state === 'agreed');
  const yours = live.filter(
    (p) => !asks(p) && p.state === 'proposed' && (p.kind === 'prose' || p.kind === 'procedure'),
  );
  const refused = view.proposals
    .filter((p) => (p.kind === 'prose' || p.kind === 'procedure') && p.state === 'not in effect')
    .map((p) => el('li', sayRule(p, ctx).join(' ')));
  const page = view.things.filter((t) => t.name === at() || t.id === at());
  trace('drawn', { thing: at() || null, found: page.length });
  app.replaceChildren(
    el('h1', 'Group rules'),
    ...(view.behind > SLOW ? [el('p', CLOCK)] : []),
    ...(page.length
      ? [link('', '‹ All of Group rules'), ...page.flatMap(shown), said]
      : [
          el('h2', 'Waiting for your answer'),
          listOr('waiting', waiting, 'Nothing is waiting for your answer.'),
          el('h2', 'Shared with your group'),
          listOr(
            'things',
            view.things.map((t) =>
              el('li', '', link(t.name ?? t.id, whose(t)), el('p', line(t, ctx))),
            ),
            'Nothing is shared with your group yet.',
          ),
          ...unlisted(),
          el('h2', 'Your group’s rules'),
          listOr(
            'rules',
            rules.map((p) => el('li', `${p.text} (${who(p)} proposed it on ${day(p.at)})`)),
            'Your group has no rules yet.',
          ),
          ...some(
            'proposed',
            yours.map((p) => item(sayRule(p, ctx)[0], ...voices(p))),
          ),
          ...(refused.length ? [el('h3', 'Not adopted'), el('ul', '', ...refused)] : []),
          el(
            'p',
            '',
            el('label', 'Propose a rule: ', Object.assign(el('input'), { id: 'rule' })),
            ' ',
            button('Propose this rule to everyone in your group', () => {
              const text = document.getElementById('rule').value.trim();
              if (!text) return said.replaceChildren('Write the rule first.');
              if (text.startsWith(SETTING))
                return not(new Error('a rule is written in your own words'));
              return send(propose(text));
            }),
          ),
          said,
        ]),
    works(),
    people,
  );

  function acceptButton(j, seat) {
    return el(
      'p',
      '',
      button(`Accept being ${j.name}`, () => send(accept(seat.seat))),
    );
  }
  // "Films · Ada’s", the thing's name and its owner.
  function whose(t) {
    const name = t.name ? cap(t.name) : 'Something shared with your group';
    return `${name}${t.lender ? ` · ${t.lender_key === you ? 'yours' : `${t.lender}’s`}` : ''}`;
  }
  // Whose shares the list leaves out, as one line: their computer didn't say (`shared.unlisted`).
  function unlisted() {
    const them = (answered.shared?.unlisted ?? []).map((u) => nameOf(u.person_key));
    const one = them.length === 1 && them[0] === 'you';
    return them.length
      ? [
          el(
            'p',
            `What ${list(them)} ${one ? 'share' : 'shares'} isn’t listed: ${one ? 'this computer' : 'their computer'} didn’t say just now.`,
          ),
        ]
      : [];
  }
  // One setting proposed, under the scope whose procedure decides it, replacing `old`.
  function file(value, old = []) {
    const text = settingText(value, view.scope);
    trace('proposing a setting', { kind: Object.keys(value)[0], replaces: old.length });
    return send(proposeSetting(text, old));
  }

  // Shared thing `t`'s page: what applies and why, by layer; what waits; a limit to propose; and its jobs.
  function shown(t) {
    const ready = !view.unsure && !t.shut.length;
    const here = (p) => thingOf(p) === t.id;
    const pending = live.filter((p) => here(p) && p.why !== 'superseded');
    const limits = pending.filter((p) => p.setting?.value.limit);
    const kept = pending.filter((p) => !p.setting?.value.limit && p.kind !== 'removal');
    // The group's limit on `t` alone, as the settings in force hold it: what a change replaces whole.
    const own = [...view.held.values()].filter(
      (h) => h.standing === 'in' && h.value?.limit && h.value.limit.thing === t.id,
    );
    const now = { thing: t.id, at_once: null, no_guests: false, members: null, most: {} };
    for (const {
      value: { limit: l },
    } of own)
      Object.assign(now, {
        at_once: l.at_once != null ? Math.min(l.at_once, now.at_once ?? l.at_once) : now.at_once,
        no_guests: now.no_guests || !!l.no_guests,
        members: l.members
          ? (now.members ?? l.members).filter((k) => l.members.includes(k))
          : now.members,
        most: { ...now.most, ...l.most },
      });
    const change = (part) => {
      try {
        return file(
          limitOf({ ...now, ...part }, keys),
          own.map((h) => h.act),
        );
      } catch (e) {
        return not(e);
      }
    };
    return [
      el('h2', whose(t)),
      el('p', '', el('strong', `${line(t, ctx)}.`)),
      ...reasons(t, ctx).map((r) => el('p', r)),
      ...(t.lender_key === you && t.name
        ? [el('p', '', Object.assign(el('a', 'Change'), { href: homeAt(t.name) }))]
        : []),
      ...some('limits', limits.map(ruleItem)),
      ...(view.unsure ? [el('p', 'Can’t tell yet what your group agreed about it.')] : []),
      ...(ready ? [limitForm(t, now, change)] : []),
      el('h3', 'Jobs'),
      ...some(
        'jobs',
        t.jobs.map((j, n) => el('li', '', ...job(j, n))),
      ),
      ...some('kept', kept.map(ruleItem)),
      ...(t.jobs.length || kept.length
        ? []
        : [el('p', `Nobody has a job for ${t.name ?? 'it'} yet.`)]),
      ...(ready && t.verbs.length ? [jobForm(t)] : []),
      ...(ready && t.jobs.length > 1 ? [together(t)] : []),
    ];

    // Job `j`: who holds it and what it may do, what waits, Accept; and, closed, taking someone off and choosing someone.
    function job(j, n) {
      const out = lines(sayJob(j, ctx));
      const seats = [...j.holders, ...j.awaiting];
      const changes = [];
      for (const seat of seats) {
        const asked = view.proposals.filter((p) => p.removes === seat.seat && p.state !== 'agreed');
        for (const p of asked)
          out.push(
            ...lines(sayRule(p, ctx)).slice(0, 1),
            ...(p.state === 'proposed' ? voices(p) : []),
          );
        if (seat.key === you && j.awaiting.includes(seat)) out.push(acceptButton(j, seat));
        if (ready && !asked.some((p) => p.state === 'proposed'))
          changes.push(
            el(
              'p',
              '',
              button(`Propose taking ${nameOf(seat.key)} off this job`, () =>
                send(withdraw(seat.seat)),
              ),
            ),
          );
      }
      if (!ready) return out;
      const sat = new Set(seats.map((h) => h.key));
      const pick = menu(
        `give-${n}`,
        [
          ['', 'Choose someone'],
          ...standing
            .filter((s) => !sat.has(s.person_key))
            .map((s) => [s.person_key, cap(nameOf(s.person_key))]),
        ],
        'picked',
      );
      changes.push(
        el(
          'p',
          '',
          el('label', `Give the ${j.name} job to: `, pick),
          ' ',
          button('Propose giving them this job', () => {
            try {
              return file(seatOf({ job: j.id, member: pick.value }, keys));
            } catch (e) {
              return not(e);
            }
          }),
        ),
      );
      return [...out, closed('Change…', changes, j.id)];
    }
  }

  // A limit on `t` to propose, filled with what your group holds now: how many of your group at once, at home or away,
  // a count apart from its owner's; no guests where its owner welcomes them; who may use it; then each change's most.
  function limitForm(t, now, change) {
    const many = count({ id: 'at_once', name: 'at_once' });
    many.value = many.defaultValue = now.at_once ? String(now.at_once) : '';
    const guests = box({ name: 'guests' }, now.no_guests);
    const was = now.members == null ? 'all' : now.members.length ? 'some' : 'none';
    const whoMay = ['all', 'some', 'none'].map((v) => radio('who', v, v === was));
    const members = standing.map((s) =>
      box({ name: 'member', value: s.person_key }, !!now.members?.includes(s.person_key)),
    );
    const twice = (s) => standing.filter((x) => x.person === s.person).length > 1;
    const asked = () => {
      const w = whoMay.find((r) => r.checked)?.value;
      const ticks = members.filter((m) => m.checked).map((m) => m.value);
      if (w === 'some' && !ticks.length)
        throw new Error('tick at least one person, or choose another answer');
      return {
        at_once: number(many),
        no_guests: guests.checked,
        members: { all: null, some: ticks, none: [] }[w],
      };
    };
    // Each change the owner's app declares with an amount: in the owner's unit, never more than the owner allows.
    const mosts = Object.entries(t.layers.owner.ops ?? {})
      .filter(([, d]) => d.amount)
      .map(([op, d]) => {
        const most = count({ id: `most-${op}` });
        const unit = menu(`unit-${op}`, [[d.amount.unit]]);
        const top = d.amount.most;
        if (top != null) most.max = top;
        const hint = el('span', '', top == null ? '' : ` ${cap(allows(t, you))} up to ${top}.`);
        return el(
          'p',
          '',
          el('label', `The most anyone may ${op} it: `, most),
          ' ',
          unit,
          hint,
          ' ',
          button(`Propose this most for ${op}`, () => {
            const v = number(most);
            if (top != null && v > top)
              return hint.replaceChildren(
                ` Not proposed: ${allows(t, you)} up to ${top}. Fix it and press again.`,
              );
            return change({ most: { ...now.most, [op]: { value: v, unit: d.amount.unit } } });
          }),
        );
      });
    return closed('Propose a limit', [
      el('p', '', el('label', 'How many of your group at once, at home or away, at most: ', many)),
      ...(t.lent?.guests === false ? [] : [el('p', '', el('label', '', guests, ' No guests'))]),
      el('p', 'Who may use it?'),
      choice(whoMay[0], 'Everyone in your group'),
      el(
        'p',
        '',
        el('label', '', whoMay[1], ' Only these people: '),
        ...standing.flatMap((s, i) => [
          el(
            'label',
            '',
            members[i],
            ` ${nameOf(s.person_key)}${twice(s) ? ` (${s.person_key.slice(0, 8)})` : ''}`,
          ),
          ' ',
        ]),
      ),
      choice(whoMay[2], 'No one in your group'),
      el(
        'p',
        '',
        button('Propose this limit', () => {
          try {
            return change(asked());
          } catch (e) {
            return not(e);
          }
        }),
      ),
      ...mosts,
    ]);
  }

  // A new job on `t`: its name and what it may do, from what its owner's app declares. When someone chosen starts, and
  // whether holding it is enough, are how your group works.
  function jobForm(t) {
    const name = Object.assign(el('input'), { id: 'job-name', name: 'job-name' });
    const op = menu('job-op', [['', 'Choose one'], ...t.verbs.map((v) => [v])], 'picked');
    return closed('Add a job', [
      el('p', '', el('label', 'The job’s name: ', name)),
      el('p', '', el('label', 'It may: ', op)),
      el(
        'p',
        '',
        button('Propose this job', () => {
          try {
            const may = op.value ? [op.value] : [];
            return file(
              jobOf({
                thing: t.id,
                name: name.value,
                may,
                starts: ticked('takes'),
                takes: ticked('takes-up'),
              }),
            );
          } catch (e) {
            return not(e);
          }
        }),
      ),
    ]);
  }

  // Two or more of `t`'s jobs that may make a change only together, each taken up by the one asking.
  function together(t) {
    const op = menu('together-op', [['', 'Choose one'], ...t.verbs.map((v) => [v])], 'picked');
    const names = [...new Set(t.jobs.map((j) => j.name))];
    const picks = names.map((n) => box({ name: 'together', value: n }, false));
    return closed('Jobs that act together', [
      el('p', '', el('label', 'The change: ', op)),
      el(
        'p',
        'Only together: ',
        ...names.flatMap((n, i) => [el('label', '', picks[i], ` ${n}`), ' ']),
      ),
      el(
        'p',
        '',
        button('Propose these jobs act together', () => {
          const jobs = picks.filter((p) => p.checked).map((p) => p.value);
          if (!op.value || jobs.length < 2)
            return not(new Error('choose a change and at least two jobs'));
          return file({ together: { thing: t.id, op: op.value, jobs } });
        }),
      ),
    ]);
  }

  // How your group works, closed: how it decides and a way to change that; whether it agrees its shared things a way
  // of their own; each job that differs from a new job's default, and what a new job asks of whoever it goes to.
  function works() {
    const apart = view.procedures[ROOT];
    return closed('How your group works', [
      el('h3', 'How your group decides'),
      el('p', how(main)),
      el('p', 'To change how it decides, your group agrees the way it agrees anything now:'),
      ...ways('change'),
      el(
        'p',
        '',
        button('Propose this change to everyone in your group', () =>
          ticked('change')
            ? send(decide(ticked('change')))
            : said.replaceChildren('Choose one first.'),
        ),
      ),
      el('h3', 'Shared things'),
      el(
        'p',
        apart
          ? `Your group agrees limits and jobs on shared things a way of their own: ${how(apart)}`
          : 'Your group agrees limits and jobs on shared things the way it agrees anything.',
      ),
      el('p', 'To agree them a way of their own:'),
      ...ways('apart'),
      el(
        'p',
        '',
        button('Propose this way for shared things', () =>
          ticked('apart')
            ? send(decide(ticked('apart'), ROOT))
            : said.replaceChildren('Choose one first.'),
        ),
      ),
      el('h3', 'Jobs'),
      ...view.jobs
        .map((j) => jobWays(j, ctx))
        .filter(Boolean)
        .map((w) => el('p', w)),
      el('p', 'Someone your group gives a new job to starts:'),
      choice(radio('takes', 'on_decision', true), 'as soon as your group agrees'),
      choice(radio('takes', 'on_acceptance'), 'once they accept'),
      el('p', 'To make the job’s changes:'),
      choice(radio('takes-up', 'named', true), 'each change says it’s made in the job'),
      choice(radio('takes-up', 'held'), 'holding the job is enough'),
    ]);
  }
}

// An `a` to thing `name`'s page in this one, or to the list for none.
function link(name, words) {
  return el('p', '', Object.assign(el('a', words), { href: `#${encodeURIComponent(name)}` }));
}

void read();
// Every 5 s while in view, as Money's page: a proposal shows while you look, and a page that couldn't read tries again.
poll(() => read(true), 5000);

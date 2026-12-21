// SPDX-License-Identifier: AGPL-3.0-or-later
// Events' page, carried in a group (v1ui-shelf (b); svrngs DESIGN §3, "Or a
// folder the group carries"): each event posted in the group, who is coming
// and who came, your own answer to say or take back, and a form to post one.
// It reads the group at its own origin, `svrngs/acts` — you, the people in
// the group, and Events' own entries in the shape the group's record gives
// them, changes of mind included, which events.js folds unchanged (`actsOf`,
// `reduce`, `answers`) — and writes there; svrngs writes each entry as you.
// A post or an answer another person's computer wrote in someone's name says
// so: "bo, through cy’s computer" (gv-via; the phone's own words, web/app.js).
// Each entry is checked by events.js's one validator before it is sent. An
// event's id is made here, as the host's computer made one (server.mjs).
// Each person is kept by their first key, you by `you_key`, and said by
// name, two of one name told apart by when each joined (`called`;
// keys-names). Times are said in this computer's time zone: upcoming events
// soonest first, past ones folded away, and events with words for a time
// (from an older version) after them.
import {
  CAME,
  COMING,
  EVENT,
  MAX_DETAILS,
  MAX_WORDS,
  PLAN,
  actsOf,
  answers,
  calendar,
  called,
  guestName,
  init,
  ownActs,
  reduce,
  validate,
} from './events.js';
import { button, el, field, form, poll, reader, writer } from './kit.js';

const app = document.getElementById('app');
const focused = new URLSearchParams(location.search).get('event');
// A refresh must not discard a draft, including one whose last save failed.
const filling = () =>
  document.activeElement?.matches('#app input, #app textarea') ||
  [...app.querySelectorAll('input'), ...app.querySelectorAll('textarea')].some(
    (i) => i.value !== i.defaultValue,
  );
const read = reader({ name: 'Events', words: 'Events', filling, onRead: draw });
const { said, write: save } = writer({ name: 'Events', onSaved: () => read() });
/** The computers an answer came through, when they were someone else's: ", through cy’s computer". */
const through = (vias, you) =>
  vias?.length
    ? `, through ${vias.map((v) => (v === you ? 'your' : `${v}’s`)).join(' and ')} computer${vias.length > 1 ? 's' : ''}`
    : '';

// A datetime-local field's words, read and written in this computer's time zone.
const seconds = (local) => (local ? Math.floor(new Date(local).getTime() / 1000) : undefined);
const local = (t, d = new Date(t * 1000)) =>
  t == null ? '' : new Date(d - d.getTimezoneOffset() * 60_000).toISOString().slice(0, 16);
/** The midnight `days` after the one that starts `t`'s day, in this computer's time. */
const midnight = (t, days = 0) => new Date(t * 1000).setHours(24 * days, 0, 0, 0) / 1000;
/** A start, and an end if there is one, "Fri, Dec 26, 7:00 – 10:00 PM"; `zone` names the time zone. */
function span(start, end, zone) {
  const at = {
    weekday: 'short',
    month: 'short',
    day: 'numeric',
    hour: 'numeric',
    minute: '2-digit',
  };
  const f = new Intl.DateTimeFormat(undefined, { ...at, ...(zone && { timeZoneName: 'short' }) });
  return end == null || end < start
    ? f.format(start * 1000)
    : f.formatRange(start * 1000, end * 1000);
}
/** How near a start is, within a week: "(tonight)", "(tomorrow)", "(in 3 days)", "(2 days ago)". */
function soon(start) {
  const days = Math.round((midnight(start) - midnight(Date.now() / 1000)) / 86_400);
  if (Math.abs(days) >= 7) return '';
  if (days === 0 && new Date(start * 1000).getHours() >= 17) return ' (tonight)';
  return ` (${new Intl.RelativeTimeFormat('en', { numeric: 'auto' }).format(days, 'day')})`;
}
/** What a plan's op says, and nothing it doesn't, so two that say the same compare the same. */
const planned = ({ start, end, details, cancelled }) => ({
  ...(start != null && { start }),
  ...(end != null && { end }),
  ...(details && { details }),
  ...(cancelled && { cancelled }),
});
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
/** A post's `when` said called off, or back on: what an older version shows of a cancel. */
function offWhen(when, off) {
  const on = when.replace(/^Cancelled: /, '');
  return off ? `Cancelled: ${on}`.slice(0, MAX_WORDS) : on;
}

/** An event's fields, filled from `e` when its host edits it; a new post's alone have ids. */
function fields(e) {
  const p = e?.plan ?? {};
  const id = e ? { id: '' } : {};
  const details = Object.assign(el('textarea'), {
    name: 'details',
    id: e ? '' : 'details',
    rows: 3,
    maxLength: MAX_DETAILS,
    defaultValue: p.details ?? '',
  });
  return [
    field('What ', { name: 'what', defaultValue: e?.what ?? '', ...id }),
    field('Starts ', {
      name: 'start',
      type: 'datetime-local',
      defaultValue: local(p.start),
      ...id,
    }),
    field('Ends ', { name: 'end', type: 'datetime-local', defaultValue: local(p.end), ...id }),
    field('Where ', { name: 'where', defaultValue: e?.where ?? '', ...id }),
    el('label', 'Details ', details),
  ];
}

/**
 * What a filled form says, against `e` when it edits one: the post an older version reads, its
 * `when` the start in words with their time zone, and the host's plan beside it.
 */
function filled(data, e) {
  const [start, end] = [seconds(data.get('start')), seconds(data.get('end'))];
  // With no start, an older post's words for a time stay; the words a start wrote go with it.
  const words = e?.plan?.start == null ? (e?.when ?? '') : '';
  const post = {
    what: data.get('what').trim(),
    when: offWhen(start === undefined ? words : span(start, end, true), e?.plan?.cancelled),
    where: data.get('where').trim(),
  };
  return { post, plan: planned({ ...e?.plan, start, end, details: data.get('details').trim() }) };
}

function details(label, ...children) {
  return el('details', '', el('summary', label), ...children);
}

function eventLink(link, event) {
  if (typeof link !== 'string') return null;
  const to = URL.parse(link);
  if (!to || !['https:', 'http:'].includes(to.protocol)) return null;
  const place = new URLSearchParams({ event });
  const fragment = new URLSearchParams(to.hash.slice(1));
  if (fragment.has('open')) {
    fragment.set('at', `/?${place}`);
    to.hash = fragment;
  } else {
    to.searchParams.set('event', event);
  }
  return to.href;
}

async function share(link) {
  if (typeof navigator.share === 'function' && matchMedia('(pointer: coarse)').matches) {
    try {
      await navigator.share({ url: link });
      return;
    } catch (e) {
      console.debug('events: share sheet closed', e);
      if (e.name === 'AbortError') return;
    }
  }
  try {
    await navigator.clipboard.writeText(link);
    said.textContent = 'Event link copied.';
  } catch (e) {
    console.debug('events: clipboard unavailable', e);
    said.replaceChildren('Copy this address: ', Object.assign(el('a', link), { href: link }));
  }
}

function draw(read) {
  const { you, you_key, spans } = read;
  document.title = `Events · ${you}`;
  const me = you_key ?? you;
  const state = actsOf(read).reduce(reduce, init());
  const { events, gaps, names } = answers(state);
  const named = (p) =>
    p === me ? 'you' : called(spans, p, Object.hasOwn(names, p) ? names[p] : p);
  // Each entry checked as events.js would read it, then saved.
  const write = (bodies, reset) => {
    for (const body of bodies) {
      const wrong = validate({ id: 'new', ts: 0, by: you, ...body });
      if (wrong.length)
        return said.replaceChildren(`That isn’t saved: ${wrong.map((g) => g.message).join('; ')}.`);
    }
    return save(bodies, reset);
  };
  const send = (body, reset) => write([body], reset);
  // A change of the host's plan corrects the one that stands, so it is never two.
  const plan = (e, event, p) => ({
    ...(e.plan && { corrects: e.plan.id }),
    op: { kind: PLAN, event, ...planned(p) },
  });
  const card = ([event, e]) => {
    const { start, end, details: notes, cancelled: off = false } = e.plan ?? {};
    const coming = Object.entries(e.coming).map(
      ([p, guests]) => [named(p), ...guests].join(' + ') + through(e.via.coming[p], you),
    );
    const guestsCame = Object.entries(e.guests_came).flatMap(([p, gs]) =>
      gs.map((g) => `${g}, ${named(p)}’s guest${through(e.via.guests_came[p]?.[g], you)}`),
    );
    // Who came in the order of their names: the fold keeps them by key.
    const came = [
      ...e.came
        .map((p) => [named(p), p])
        .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
        .map(([n, p]) => n + through(e.via.came[p], you)),
      ...guestsCame,
    ];
    const host = e.via.host
      ? `${e.host === me ? 'You' : named(e.host)}${through([e.via.host], you)}, hosts it.`
      : e.host === me
        ? 'You host it.'
        : `${named(e.host)} hosts it.`;
    const when = start == null ? e.when || 'Time to be decided' : span(start, end) + soon(start);
    // A link out to a map: the page's policy loads no map from elsewhere.
    const place = e.where
      ? Object.assign(el('a', e.where), {
          href: `https://www.openstreetmap.org/search?${new URLSearchParams({ query: e.where })}`,
          target: '_blank',
        })
      : 'Place to be decided';
    const s = el(
      'section',
      '',
      el('h2', e.what),
      ...(off ? [el('p', '', el('strong', 'Cancelled.'))] : []),
      el('p', '', el('strong', when, ' · ', place)),
      ...(notes ? [Object.assign(el('p', notes), { style: 'white-space: pre-line' })] : []),
      el('p', host),
      el(
        'p',
        coming.length ? `Coming: ${coming.join(', ')}.` : 'Nobody has said they’re coming yet.',
      ),
      el('p', came.length ? `Came: ${came.join(', ')}.` : 'Nobody has said they came yet.'),
    );
    const yours = ownActs(state, me, event, COMING);
    if (off) {
      // Called off: its answers stay as they were, and no one answers it now.
    } else if (yours.length) {
      s.append(
        el('p', 'You’re coming.'),
        button('Take back my RSVP', () => write(yours.map((id) => ({ corrects: id, op: null })))),
      );
    } else {
      const guest = Object.assign(el('input'), { placeholder: 'Their name' });
      const rsvp = el(
        'form',
        '',
        el('button', 'I’m coming'),
        details('Bringing someone?', el('label', 'Guest name ', guest)),
      );
      rsvp.onsubmit = (submit) => {
        submit.preventDefault();
        const name = guestName(guest.value);
        if (guest.value.trim() && !name)
          return said.replaceChildren('That isn’t saved: enter a shorter guest name.');
        return send({ op: { kind: COMING, event, ...(name && { guests: [name] }) } }, () =>
          rsvp.reset(),
        );
      };
      s.append(rsvp);
    }
    // The calendar file is in the link: the page's policy lets it ask nothing but its own origin.
    if (start != null && !off)
      s.append(
        el(
          'p',
          '',
          Object.assign(el('a', 'Add to calendar'), {
            href: `data:text/calendar;charset=utf-8,${encodeURIComponent(calendar(event, e, Date.now() / 1000))}`,
            download: `${e.what}.ics`,
          }),
        ),
      );
    const link = eventLink(read.link, event);
    if (link) s.append(button('Share event', () => share(link)));
    if (e.host === me) {
      const edit = form(fields(e), 'Save changes', (data, f) => {
        const { post: words, plan: next } = filled(data, e);
        const was = { what: e.what, when: e.when, where: e.where };
        write(
          [
            ...(same(words, was)
              ? []
              : [{ corrects: e.post, op: { kind: EVENT, event, ...words } }]),
            ...(same(next, planned(e.plan ?? {})) ? [] : [plan(e, event, next)]),
          ],
          () => {
            f.reset();
            f.closest('details').open = false;
          },
        );
      });
      const panel = details('Edit event', edit);
      panel.dataset.edit = '';
      s.append(
        panel,
        // The post says it too, as the plan's `cancelled` is a kind an older version can't read.
        button(off ? 'Undo cancel' : 'Cancel event', () =>
          write([
            {
              corrects: e.post,
              op: { kind: EVENT, event, what: e.what, where: e.where, when: offWhen(e.when, !off) },
            },
            plan(e, event, { ...e.plan, cancelled: !off }),
          ]),
        ),
      );
    }
    if (!off && !e.came.includes(me))
      s.append(
        details(
          'After the event',
          button('Say you came', () => send({ op: { kind: CAME, event } })),
        ),
      );
    return s;
  };
  const id = () =>
    [...crypto.getRandomValues(new Uint8Array(8))]
      .map((b) => b.toString(16).padStart(2, '0'))
      .join('');
  const post = form(fields(), 'Post it to your group', (data, f) => {
    const event = id();
    const { post: words, plan: p } = filled(data);
    const planning = Object.keys(p).length ? [{ op: { kind: PLAN, event, ...p } }] : [];
    write([{ op: { kind: EVENT, event, ...words } }, ...planning], () => f.reset());
  });
  post.querySelector('button').id = 'post';
  const all = Object.entries(events);
  const now = Date.now() / 1000;
  const timed = all.filter(([, e]) => e.plan?.start != null);
  // Over once its end has passed, or, with none, its day has.
  const over = ([, { plan: p }]) => (p.end ?? midnight(p.start, 1)) < now;
  const startOf = ([, e]) => e.plan.start;
  const past = timed.filter(over).sort((a, b) => startOf(b) - startOf(a));
  const shown = focused
    ? all.filter(([event]) => event === focused)
    : [
        ...timed.filter((x) => !over(x)).sort((a, b) => startOf(a) - startOf(b)),
        ...all.filter(([, e]) => e.plan?.start == null).sort((a, b) => b[1].at - a[1].at),
      ];
  const none = focused ? !shown.length : !all.length;
  app.replaceChildren(
    el('h1', 'Events'),
    said,
    ...shown.map(card),
    ...(focused || !past.length ? [] : [details('Past events', ...past.map(card))]),
    ...(none
      ? [el('p', focused ? 'This event isn’t here.' : 'Nobody has posted an event yet.')]
      : []),
    ...(focused
      ? [Object.assign(el('a', 'All events'), { href: './' })]
      : all.length
        ? [details('Post an event', post)]
        : [el('h2', 'Post an event'), post]),
  );
  if (gaps.length)
    app.append(
      el(
        'p',
        `${gaps.length} ${gaps.length === 1 ? 'entry' : 'entries'} can’t be counted: ${gaps.map((g) => g.message).join('; ')}.`,
      ),
    );
}

read();
poll(() => read(true), 5000);

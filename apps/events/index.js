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
// keys-names).
import {
  CAME,
  COMING,
  EVENT,
  actsOf,
  answers,
  called,
  guestName,
  init,
  ownActs,
  reduce,
  validate,
} from './events.js';

const ACTS = 'svrngs/acts';
const app = document.getElementById('app');
const el = (tag, text, ...kids) => {
  const e = document.createElement(tag);
  e.append(text ?? '', ...kids);
  return e;
};
const button = (text, act) => Object.assign(el('button', text), { type: 'button', onclick: act });
const field = (words, name, initial = '', id = name) =>
  el('label', words, Object.assign(el('input'), { name, id, defaultValue: initial }));
const said = Object.assign(el('p'), { id: 'said', role: 'status' });
const reading = Object.assign(el('p'), { role: 'status' });
const focused = new URLSearchParams(location.search).get('event');
let saved;
let saving = false;
let readNumber = 0;
/** The computers an answer came through, when they were someone else's: ", through cy’s computer". */
const through = (vias, you) =>
  vias?.length
    ? `, through ${vias.map((v) => (v === you ? 'your' : `${v}’s`)).join(' and ')} computer${vias.length > 1 ? 's' : ''}`
    : '';

function form(fields, label, submit) {
  const f = el('form', '', ...fields.map((f) => el('p', '', f)), el('button', label));
  f.onsubmit = (e) => {
    e.preventDefault();
    submit(Object.fromEntries(new FormData(f).entries()), f);
  };
  return f;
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
    console.debug('events: could not read', e);
    if (!app.contains(reading)) app.replaceChildren(el('h1', 'Events'), reading);
    reading.textContent =
      saved === undefined
        ? 'Events can’t be read just now. Trying again…'
        : 'Can’t check for changes. Showing the last events we saw.';
    return;
  }
  if (n !== readNumber || (again && saving)) return;
  reading.textContent = '';
  // A refresh must not discard a draft, including one whose last save failed.
  if (
    again &&
    (text === saved ||
      document.activeElement?.matches('#app input') ||
      [...app.querySelectorAll('input')].some((i) => i.value !== i.defaultValue))
  )
    return;
  saved = text;
  const { you, you_key, spans } = read;
  document.title = `Events · ${you}`;
  const me = you_key ?? you;
  const state = actsOf(read).reduce(reduce, init());
  const { events, gaps, names } = answers(state);
  const named = (p) =>
    p === me ? 'you' : called(spans, p, Object.hasOwn(names, p) ? names[p] : p);
  // Each entry checked as events.js would read it, then sent in turn; the
  // page drawn again once they are saved, or why not said.
  const write = async (bodies, reset) => {
    if (saving) return;
    for (const body of bodies) {
      const wrong = validate({
        id: 'new',
        ts: 0,
        by: you,
        key: you_key ?? null,
        op: body.op,
        corrects: body.corrects ?? null,
      });
      if (wrong.length)
        return said.replaceChildren(`That isn’t saved: ${wrong.map((g) => g.message).join('; ')}.`);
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
      console.debug('events: write unconfirmed', e);
      said.textContent = 'Couldn’t confirm the save. Check Events before trying again.';
    } finally {
      saving = false;
    }
  };
  const send = (body, reset) => write([body], reset);
  const all = Object.entries(events).sort((a, b) => b[1].at - a[1].at);
  const list = focused ? all.filter(([event]) => event === focused) : all;
  const listed = list.map(([event, e]) => {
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
    const s = el(
      'section',
      '',
      el('h2', e.what),
      el(
        'p',
        '',
        el('strong', `${e.when || 'Time to be decided'} · ${e.where || 'Place to be decided'}`),
      ),
      el('p', host),
    );
    s.append(
      el(
        'p',
        coming.length ? `Coming: ${coming.join(', ')}.` : 'Nobody has said they’re coming yet.',
      ),
      el('p', came.length ? `Came: ${came.join(', ')}.` : 'Nobody has said they came yet.'),
    );
    const yours = ownActs(state, me, event, COMING);
    if (yours.length) {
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
    const link = eventLink(read.link, event);
    if (link) s.append(button('Share event', () => share(link)));
    if (e.host === me) {
      const edit = form(
        [field('When ', 'when', e.when, ''), field('Where ', 'where', e.where, '')],
        'Save changes',
        ({ when, where }, f) =>
          send(
            {
              corrects: e.post,
              op: { kind: EVENT, event, what: e.what, when: when.trim(), where: where.trim() },
            },
            () => {
              f.reset();
              f.closest('details').open = false;
            },
          ),
      );
      const panel = details('Edit time or place', edit);
      panel.dataset.edit = '';
      s.append(panel);
    }
    if (!e.came.includes(me))
      s.append(
        details(
          'After the event',
          button('Say you came', () => send({ op: { kind: CAME, event } })),
        ),
      );
    return s;
  });
  const id = () =>
    [...crypto.getRandomValues(new Uint8Array(8))]
      .map((b) => b.toString(16).padStart(2, '0'))
      .join('');
  const post = form(
    [field('What ', 'what'), field('When ', 'when'), field('Where ', 'where')],
    'Post it to your group',
    ({ what, when, where }, f) =>
      send(
        {
          op: {
            kind: EVENT,
            event: id(),
            what: what.trim(),
            when: when.trim(),
            where: where.trim(),
          },
        },
        () => f.reset(),
      ),
  );
  post.querySelector('button').id = 'post';
  app.replaceChildren(
    el('h1', 'Events'),
    reading,
    said,
    ...(listed.length
      ? listed
      : [el('p', focused ? 'This event isn’t here.' : 'Nobody has posted an event yet.')]),
    ...(focused
      ? [Object.assign(el('a', 'All events'), { href: './' })]
      : listed.length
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

show();
setInterval(() => {
  if (!document.hidden) void show(true);
}, 5000);

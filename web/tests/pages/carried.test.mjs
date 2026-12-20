// Carried apps' own pages, with no browser: each app's index.js run in
// Node over its index.html's body, read as served, in a document of plain
// objects, its requests at its own origin answered as a computer's door
// answers a carried app's page: `svrngs/acts` as carried.rs `acts` writes
// it (`you`, `you_key`, `people`, `spans` as svrngs-core membership.rs
// `Span`, `ops` as admit.rs `AdmittedOp`, its kind's prefix taken off), and
// `svrngs-reads` as surface.rs `reads` tells a carried label (each lend at
// `<origin>svrngs-lend/<label>/`, opened by `<origin>svrngs-to?…`), the
// lends' own answers as the stand-ins of browser/sends.rs gave them. A law
// reads what the page drew and what it asked. Each holds a claim the
// browser step held in Chromium and WebKit, named beside it; that a
// carried page loads its own files under the carried policy stays there
// (browser/carried.rs `a_font_in_the_folder_loads`,
// `a_carried_page_reaches_no_other_host`).
//
// Plants, each watched failing in an app's own module, then put back:
// named in the commit that brought these laws.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { register } from 'node:module';
import { after, test } from 'node:test';
import { given, ledger, read } from './owed.mjs';

const APPS = new URL('../../../apps/', import.meta.url);
// Each app's ./kit.js, beside it as the shelf brings it.
register(new URL('kit/beside.mjs', APPS));

// A document of plain objects, as much of one as the apps' pages touch:
// elements and words, attributes, `dataset`, `hidden`, properties set by
// `Object.assign`, listeners a law fires (`press`, `change`), and a form's
// fields: what each holds, read by `FormData`, and put back by `reset`.
class Words {
  constructor(data) {
    Object.assign(this, { nodeType: 3, data, parentNode: null });
  }
  get textContent() {
    return this.data;
  }
}
class Element {
  constructor(name) {
    Object.assign(this, {
      nodeType: 1,
      localName: name,
      tagName: name.toUpperCase(),
      parentNode: null,
      childNodes: [],
      attributes: {},
      dataset: {},
      listeners: {},
    });
  }
  get id() {
    return this.attributes.id ?? '';
  }
  set id(id) {
    this.attributes.id = String(id);
  }
  get className() {
    return this.attributes.class ?? '';
  }
  set className(name) {
    this.attributes.class = name;
  }
  get hidden() {
    return 'hidden' in this.attributes;
  }
  set hidden(on) {
    if (on) this.attributes.hidden = '';
    else delete this.attributes.hidden;
  }
  // What a field holds: what was last put in it, or else what it began with.
  get value() {
    return this.held ?? this.defaultValue ?? this.attributes.value ?? '';
  }
  set value(value) {
    this.held = String(value);
  }
  get textContent() {
    return this.childNodes.map((child) => child.textContent).join('');
  }
  set textContent(words) {
    this.replaceChildren(...(words ? [words] : []));
  }
  setAttribute(name, value) {
    this.attributes[name] = String(value);
  }
  getAttribute(name) {
    return this.attributes[name] ?? null;
  }
  addEventListener(type, listener) {
    (this.listeners[type] ??= []).push(listener);
  }
  append(...kids) {
    for (const kid of kids) {
      const node = typeof kid === 'string' ? new Words(kid) : kid;
      node.parentNode?.childNodes.splice(node.parentNode.childNodes.indexOf(node), 1);
      node.parentNode = this;
      this.childNodes.push(node);
    }
  }
  replaceChildren(...kids) {
    for (const child of this.childNodes) child.parentNode = null;
    this.childNodes = [];
    this.append(...kids);
  }
  // Each element a selector of compounds names, each a descendant of the
  // one before it.
  querySelectorAll(selector) {
    let found = [this];
    for (const part of selector.trim().split(/\s+/))
      found = [...new Set(found.flatMap((at) => under(at).filter(matches(part))))];
    return found;
  }
  querySelector(selector) {
    return this.querySelectorAll(selector)[0] ?? null;
  }
  contains(other) {
    return other === this || under(this).includes(other);
  }
  // Itself or the nearest element above it that one compound names.
  closest(selector) {
    let at = this;
    while (at && !matches(selector)(at)) at = at.parentNode?.nodeType === 1 ? at.parentNode : null;
    return at;
  }
  // A form's fields as they began: a tick keeps its value and loses its
  // tick, any other field holds what it began with.
  reset() {
    for (const field of fields(this)) {
      if (ticked(field)) field.checked = field.defaultChecked ?? false;
      else delete field.held;
    }
  }
}

// Every element under `root`, in the order a reader meets them.
const under = (root) =>
  root.childNodes.flatMap((child) => (child.nodeType === 1 ? [child, ...under(child)] : []));

// One compound, `tag#id.class[attr="value"]`.
const matches = (selector) => {
  const tag = selector.match(/^[a-z][a-z0-9]*/)?.[0];
  const id = selector.match(/#([\w-]+)/)?.[1];
  const classes = [...selector.matchAll(/\.([\w-]+)/g)].map(([, name]) => name);
  const attrs = [...selector.matchAll(/\[([\w-]+)(?:="([^"]*)")?\]/g)];
  const value = (el, name) =>
    name.startsWith('data-')
      ? el.dataset[name.slice(5).replace(/-(\w)/g, (_, c) => c.toUpperCase())]
      : el.attributes[name];
  return (el) =>
    (!tag || el.localName === tag) &&
    (!id || el.id === id) &&
    classes.every((name) => el.className.split(' ').includes(name)) &&
    attrs.every(([, name, want]) =>
      want === undefined ? value(el, name) !== undefined : value(el, name) === want,
    );
};

// A form's fields, in the order a reader meets them.
const fields = (form) =>
  under(form).filter((el) => ['input', 'select', 'textarea'].includes(el.localName));
// What a page set on an element, as a property or in its markup.
const set = (el, name) => el[name] ?? el.getAttribute(name);
const ticked = (field) => ['checkbox', 'radio'].includes(set(field, 'type'));

// `FormData` over a stand-in form: each named field's value, a tick's only
// while it is ticked, as a browser gathers them. Node's own takes no form,
// and is put back once this file's laws have run.
const NodeFormData = globalThis.FormData;
class FormFields extends NodeFormData {
  constructor(form) {
    super();
    for (const field of form ? fields(form) : []) {
      const name = set(field, 'name');
      if (name && (!ticked(field) || field.checked)) this.append(name, field.value);
    }
  }
}
after(() => {
  globalThis.FormData = NodeFormData;
});

const VOID = new Set(['input', 'meta', 'link', 'br', 'img']);

// `index.html`'s body as its elements, as a browser builds them.
function body(html) {
  const root = new Element('body');
  const inner = /<body>([^]*)<\/body>/.exec(html)?.[1];
  assert.ok(inner !== undefined, 'the page has a body');
  let at = root;
  for (const [, close, name, attrs, text] of inner.matchAll(
    /<(\/?)([a-z][\w-]*)([^>]*)>|([^<]+)/g,
  )) {
    if (text !== undefined) {
      if (text.trim()) at.append(text);
    } else if (close) at = at.parentNode;
    else {
      const el = new Element(name);
      for (const [, key, quoted, bare] of attrs.matchAll(
        /([\w-]+)(?:=(?:"([^"]*)"|([^\s"]+)))?/g,
      )) {
        const value = quoted ?? bare ?? '';
        if (key.startsWith('data-')) el.dataset[key.slice(5)] = value;
        else el.attributes[key] = value;
      }
      at.append(el);
      if (!VOID.has(name)) at = el;
    }
  }
  return root;
}

// What a person reads of an element: its words, each run of space one.
const words = (el) => el.textContent.replace(/\s+/g, ' ').trim();

let loads = 0;

/**
 * The carried app in `apps/<dir>/` opened at `origin`: its index.html's
 * body, its index.js run as its page runs it, each request answered by
 * `answer(method, url, body)`, a Response; `kept`, its localStorage, kept
 * across opens as a browser keeps it. Answers once it has come to rest.
 */
async function open(dir, origin, answer, kept = new Map()) {
  const page = { asked: [] };
  // What the page waits on that this stand-in owes it, each by name
  // (owed.mjs): an answer not yet given, a body or a file not yet read.
  // The apps' pages set no timer but Money's look again, stood in for below.
  const { owe, settle } = ledger();
  const document = { body: body(readFileSync(new URL(`${dir}/index.html`, APPS), 'utf8')) };
  document.getElementById = (id) => document.body.querySelector(`#${id}`);
  document.createElement = (name) => new Element(name);
  const window = { addEventListener: () => {} };
  const interval = globalThis.setInterval;
  const location = Object.getOwnPropertyDescriptor(globalThis, 'location');
  Object.assign(globalThis, {
    document,
    window,
    // Where the page was opened, read as it loads (apps/events/index.js,
    // `focused`).
    location: new URL(origin),
    FormData: FormFields,
    localStorage: {
      getItem: (key) => kept.get(key) ?? null,
      setItem: (key, value) => kept.set(key, String(value)),
      removeItem: (key) => kept.delete(key),
    },
    fetch: async (path, init = {}) => {
      const url = new URL(path, origin);
      const method = init.method ?? 'GET';
      const sent = init.body === undefined ? undefined : JSON.parse(init.body);
      page.asked.push(sent === undefined ? [method, url.href] : [method, url.href, sent]);
      const key = `${method} ${url.href}`;
      const res = await given(owe, `an answer to ${key}`, () => answer(method, url, sent));
      for (const body of ['json', 'text']) {
        const whole = res[body].bind(res);
        res[body] = () => read(owe, `the body of ${key}`, whole);
      }
      return res;
    },
    // Money looks again every 5 s (apps/expenses/index.js, its last line),
    // which a law does by opening the page again, so none is kept running.
    setInterval: () => 0,
  });
  try {
    await import(new URL(`${dir}/index.js?page=${++loads}`, APPS).href);
  } finally {
    globalThis.setInterval = interval;
    if (location) Object.defineProperty(globalThis, 'location', location);
    else delete globalThis.location;
  }
  Object.assign(page, {
    document,
    all: (selector) => document.body.querySelectorAll(selector),
    text: (selector) => page.all(selector).map(words),
    said: () => words(document.body),
    // The page come to rest: after a hop, this stand-in owes it nothing;
    // what the page does with each answer runs in microtasks, all run
    // before a hop ends.
    settle: async () => (await settle(), page),
    // A field filled, as Playwright's `fill` fills it.
    fill: (selector, value) => {
      const [el] = page.all(selector);
      assert.ok(el, `nothing to fill: ${selector}`);
      el.value = value;
    },
    // A button or link pressed, by its selector and the words it holds. A
    // button in a form submits it, as a browser does, unless it is a
    // `type=button` or its click was prevented.
    press: (selector, holding = '') => {
      const el = page.all(selector).find((at) => words(at).includes(holding));
      assert.ok(el, `nothing to press: ${selector} holding ${holding}`);
      const fire = (target, type) => {
        const event = {
          type,
          target,
          defaultPrevented: false,
          preventDefault() {
            event.defaultPrevented = true;
          },
        };
        target[`on${type}`]?.(event);
        for (const listener of target.listeners[type] ?? []) listener(event);
        return event;
      };
      const clicked = fire(el, 'click');
      let form = el.parentNode;
      while (form && form.localName !== 'form') form = form.parentNode;
      const submits = el.localName === 'button' && (set(el, 'type') ?? 'submit') === 'submit';
      if (form && submits && !clicked.defaultPrevented) fire(form, 'submit');
      return page.settle();
    },
    // A file chosen in an `<input type=file>`.
    choose: (selector, text) => {
      const [el] = page.all(selector);
      el.files = [{ text: () => read(owe, `the file chosen in ${selector}`, () => text) }];
      for (const listener of el.listeners.change ?? []) listener({ type: 'change', target: el });
      return page.settle();
    },
  });
  return page.settle();
}

// Ada's computer, in house, which she started, alone unless `others` joined,
// holding `ops` already:
// the app's route, `svrngs/acts`, as carried.rs `acts` answers it, each
// write, a correction too, recorded as her own computer's act and read back
// with its kind's prefix taken off.
const ADA = 'a1'.repeat(32);
function acts(others = [], ops = []) {
  return async (method, url, sent) => {
    assert.equal(url.pathname, '/svrngs/acts', `a carried page asks its own route: ${url}`);
    if (method === 'POST') {
      const seq = ops.length;
      const id = `op-${seq}`;
      const payload = sent.op ?? undefined;
      ops.push({
        id,
        actor: ADA,
        person: 'ada',
        person_key: ADA,
        seq,
        ts_unix: 1_792_000_000 + seq,
        voided: false,
        payload,
        ...(sent.corrects && { corrects: sent.corrects }),
      });
      return Response.json({ id, counted: true });
    }
    const spans = [{ person: 'ada', joined: null, left: null, person_key: ADA }, ...others];
    return Response.json({
      you: 'ada',
      you_key: ADA,
      group: 'house',
      page: null,
      people: spans.map((s) => s.person),
      spans,
      ops,
    });
  };
}

// browser::carried::money_and_events_open_and_write_at_their_origin, Money:
// carried from apps/expenses, ada adds the gas bill, 42, and it is listed as
// hers. That a carried app's file is served at its origin and its act
// written and read back as its person's is tests/carried.rs
// an_app_one_computer_carried_opens_and_writes_on_another_with_it_stopped.
test('Money, carried, adds what ada paid and lists it as hers', async () => {
  const page = await open('expenses', 'http://money0lbl.localhost:4000/', acts());
  assert.ok(page.said().includes('Nobody has added anything yet.'), page.said());
  page.fill('#what', 'the gas bill');
  page.fill('#amount', '42');
  await page.press('#add');
  assert.ok(
    page.said().includes('You paid $42.00 for the gas bill, split between ada.'),
    page.said(),
  );
  assert.deepEqual(
    page.asked.filter(([method]) => method === 'POST'),
    [
      [
        'POST',
        'http://money0lbl.localhost:4000/svrngs/acts',
        { op: { kind: 'expense', amount_cents: 4200, description: 'the gas bill' } },
      ],
    ],
  );
});

// Money's edit and delete (svrn-docs rings/current/lean-core-2026-12-20): ada
// changes the gas bill she added, as a correction of it, then deletes it.
test('Money, carried: ada changes the gas bill she added, then deletes it', async () => {
  const page = await open('expenses', 'http://money0lbl.localhost:4000/', acts());
  page.fill('#what', 'the gas bill');
  page.fill('#amount', '42');
  await page.press('#add');
  assert.deepEqual(page.text('details[data-edit] summary'), ['Change or delete the gas bill']);
  const [what, amount] = page.all('details[data-edit] input');
  assert.deepEqual([what.value, amount.value], ['the gas bill', '$42.00']);
  amount.value = '40';
  await page.press('details[data-edit] button', 'Save the change');
  assert.ok(page.said().includes('You paid $40.00 for the gas bill'), page.said());
  assert.ok(!page.said().includes('$42.00'), page.said());
  await page.press('details[data-edit] button', 'Delete the gas bill');
  assert.ok(page.said().includes('Nobody has added anything yet.'), page.said());
  assert.ok(!page.said().includes('can’t be counted'), page.said());
  assert.deepEqual(
    page.asked.filter(([method]) => method === 'POST').map(([, , body]) => body),
    [
      { op: { kind: 'expense', amount_cents: 4200, description: 'the gas bill' } },
      {
        corrects: 'op-0',
        op: { kind: 'expense', amount_cents: 4000, description: 'the gas bill' },
      },
      { corrects: 'op-1', op: null },
    ],
  );
});

// Money's exact split: ada pays for dinner and gives bo his part; only the
// split shown is filled in, and bo is asked for his part, never signed for.
test('Money, carried: ada splits dinner by exact amounts, and bo is asked for his part', async () => {
  const bo = { person: 'bo', joined: 1_792_000_000, left: null, person_key: 'b2'.repeat(32) };
  const page = await open('expenses', 'http://money0lbl.localhost:4000/', acts([bo]));
  const input = (name) => page.all('#expense-form input').find((i) => i.name === name);
  const [equally, exactly] = page.all('#expense-form fieldset');
  assert.deepEqual([equally.hidden, exactly.hidden], [false, true]);
  input('exact').checked = true;
  input('exact').onchange();
  assert.deepEqual([equally.hidden, exactly.hidden], [true, false]);
  input('named').checked = true;
  page.fill('#what', 'dinner');
  page.fill('#amount', '60');
  input('part:bo').value = '25';
  await page.press('#add');
  assert.ok(
    page.said().includes('You paid $60.00 for dinner: bo $25.00, you $35.00.'),
    page.said(),
  );
  assert.ok(page.said().includes('Waiting for bo.'), page.said());
  assert.ok(page.said().includes('You’re square with everyone.'), page.said());
  assert.deepEqual(
    page.asked.filter(([method]) => method === 'POST').map(([, , body]) => body),
    [{ op: { kind: 'exact', amount_cents: 6000, description: 'dinner', parts: { bo: 2500 } } }],
  );
});

test('Money, carried: bo gives ada a part of the tickets, and her yes puts just that on her balance', async () => {
  const B = 'b2'.repeat(32);
  const bo = { person: 'bo', joined: 1_792_000_000, left: null, person_key: B };
  const tickets = {
    kind: 'exact',
    amount_cents: 3000,
    description: 'tickets',
    parts: { ada: 1200 },
  };
  const op = { id: 'op-0', actor: B, person: 'bo', person_key: B, seq: 0, ts_unix: 1_792_000_000 };
  const page = await open(
    'expenses',
    'http://money0lbl.localhost:4000/',
    acts([bo], [{ ...op, voided: false, payload: tickets }]),
  );
  assert.ok(
    page
      .said()
      .includes('bo says you were in on tickets. Confirming puts $12.00 on your balance now. Yes'),
    page.said(),
  );
  assert.equal(page.all('button').filter((b) => words(b).startsWith('Say you were in')).length, 0);
  await page.press('button', 'Yes, I was in on tickets');
  assert.ok(page.said().includes('You owe $12.00.'), page.said());
});

// Give's standard, the kit's (apps/kit/kit.js; give-page-down): with svrngs
// not answering, a press says nothing reached the group and keeps what was
// typed, and a page opened says it can't read, offering nothing from before.
test('Money, with svrngs not answering, says so: a press keeps its words, and a page offers nothing stale', async () => {
  const record = acts();
  let down = false;
  const answer = (method, url, sent) => {
    if (down) throw new TypeError('Failed to fetch');
    return record(method, url, sent);
  };
  const origin = 'http://money0lbl.localhost:4000/';
  const page = await open('expenses', origin, answer);
  page.fill('#what', 'the gas bill');
  page.fill('#amount', '42');
  down = true;
  await page.press('#add');
  assert.equal(
    page.text('#said')[0],
    'That isn’t saved: svrngs on this computer isn’t answering, so nothing reached your group. Press again in a moment.',
  );
  assert.deepEqual(
    page.all('#expense-form input').map((i) => i.value),
    ['the gas bill', '42'],
  );
  const again = await open('expenses', origin, answer);
  assert.deepEqual(
    [...again.text('h1'), ...again.text('p')],
    [
      'Money',
      'Money can’t be read just now: svrngs on this computer isn’t answering. This page will try again by itself.',
    ],
  );
  assert.equal(again.all('button').length, 0, 'no press acts on what the page last read');
});

// browser::carried::money_and_events_open_and_write_at_their_origin, Events:
// carried from apps/events, ada posts a party three days on at 7 pm, at Elm
// Street, hosts it, and says she's coming.
test('Events, carried, posts ada’s party as hers and says she’s coming', async () => {
  const page = await open('events', 'http://events0lbl.localhost:4000/', acts());
  const at = new Date();
  at.setDate(at.getDate() + 3);
  at.setHours(19, 0, 0, 0);
  page.fill('#what', 'a party');
  // A datetime-local field's words, in this computer's time zone, as the browser gives them.
  page.fill('#start', new Date(at - at.getTimezoneOffset() * 60_000).toISOString().slice(0, 16));
  page.fill('#where', 'Elm Street');
  page.fill('#details', 'Bring a dish.\nNo dogs.');
  await page.press('#post');
  assert.deepEqual(page.text('section h2'), ['a party']);
  const [when, ...rest] = page.text('section p');
  assert.match(when, / \(in 3 days\) · Elm Street$/);
  assert.deepEqual(rest.slice(0, 3), [
    'Bring a dish. No dogs.',
    'You host it.',
    'Nobody has said they’re coming yet.',
  ]);
  const link = (holding) => page.all('section a').find((a) => words(a) === holding);
  assert.equal(link('Elm Street').href, 'https://www.openstreetmap.org/search?query=Elm+Street');
  const ics = link('Add to calendar');
  assert.equal(ics.download, 'a party.ics');
  const file = decodeURIComponent(ics.href.replace('data:text/calendar;charset=utf-8,', ''));
  const utc = at.toISOString().replace(/[-:]|\.\d+/g, '');
  assert.ok(file.includes(`\r\nDTSTART:${utc}\r\nSUMMARY:a party\r\n`), file);
  await page.press('section button', 'I’m coming');
  assert.ok(page.said().includes('Coming: you.'), page.said());
  assert.ok(page.said().includes('You’re coming.'), page.said());
  const sent = () => page.asked.filter(([method]) => method === 'POST').map(([, , body]) => body);
  const [post, plan, coming] = sent().map((body) => body.op);
  assert.deepEqual(
    [post.kind, post.what, post.where, plan, coming.kind],
    [
      'event',
      'a party',
      'Elm Street',
      { kind: 'plan', event: post.event, start: at / 1000, details: 'Bring a dish.\nNo dogs.' },
      'coming',
    ],
  );
  assert.match(post.when, /\S/, 'the start in words, for a copy of an older version');
  assert.equal(coming.event, post.event, 'coming to the party posted');

  // The host edits it: a new name and place correct the post, and the plan, unchanged, is not
  // written again.
  const [what, , , where] = page.all('details[data-edit] input');
  what.value = 'a bigger party';
  where.value = 'Oak Street';
  await page.press('details[data-edit] button', 'Save changes');
  assert.deepEqual(page.text('section h2'), ['a bigger party']);
  assert.deepEqual(sent().slice(3), [
    { corrects: 'op-0', op: { ...post, what: 'a bigger party', where: 'Oak Street' } },
  ]);

  // Called off, its answers stay and no one answers it; then the host takes that back.
  // The post says so too, for a copy of an older version, which cannot read the plan.
  const edited = { ...post, what: 'a bigger party', where: 'Oak Street' };
  await page.press('section button', 'Cancel event');
  assert.deepEqual(sent().slice(4), [
    { corrects: 'op-3', op: { ...edited, when: `Cancelled: ${post.when}` } },
    { corrects: 'op-1', op: { ...plan, cancelled: true } },
  ]);
  assert.ok(page.said().includes('Cancelled.') && page.said().includes('Coming: you.'));
  for (const gone of ['Take back my RSVP', 'Say you came', 'Add to calendar'])
    assert.ok(!page.said().includes(gone), page.said());
  await page.press('section button', 'Undo cancel');
  assert.deepEqual(sent().slice(6), [
    { corrects: 'op-4', op: edited },
    { corrects: 'op-5', op: plan },
  ]);
  assert.ok(!page.said().includes('Cancelled.') && page.said().includes('Take back my RSVP'));
});

// Events lists what is coming soonest first, then events with only words for a time, as an
// older version posted them, and folds the past away.
test('Events, carried, lists upcoming soonest first and folds the past away', async () => {
  const page = await open('events', 'http://events0lbl.localhost:4000/', acts());
  const day = (n, hour = 12) => {
    const at = new Date();
    at.setDate(at.getDate() + n);
    at.setHours(hour, 0, 0, 0);
    return new Date(at - at.getTimezoneOffset() * 60_000).toISOString().slice(0, 16);
  };
  for (const [what, start] of [
    ['soup', day(5)],
    ['words', ''],
    ['trip', day(30)],
    ['picnic', day(-2)],
    ['dinner', day(0, 20)],
    ['games', day(1)],
    ['tea', day(0)],
  ]) {
    page.fill('#what', what);
    page.fill('#start', start);
    await page.press('#post');
  }
  assert.deepEqual(page.text('section h2'), [
    'tea',
    'dinner',
    'games',
    'soup',
    'trip',
    'words',
    'picnic',
  ]);
  assert.deepEqual(page.text('details section h2'), ['picnic']);
  const when = page.text('section p').filter((p) => p.endsWith(' · Place to be decided'));
  assert.deepEqual(
    when.map((p) => /\((.*)\)/.exec(p)?.[1] ?? p),
    [
      'today',
      'tonight',
      'tomorrow',
      'in 5 days',
      when[4],
      'Time to be decided · Place to be decided',
      '2 days ago',
    ],
  );
  assert.doesNotMatch(when[4], /\(/, 'a start over a week away is said by its date alone');
});

// Taste's origin on ada's computer, and Sam's two lends as surface.rs
// `reads` tells a carried page them: each at an address under its own
// origin, and `to`, svrngs's opener of the lender's own page.
const TASTE = 'http://taste0lbl.localhost:4000/';
const SAM = 'b2'.repeat(32);
const lent = (kind, name) => ({
  kind,
  name,
  lender: 'Sam',
  address: `${TASTE}svrngs-lend/${name}0lbl/`,
  to: `${TASTE}svrngs-to?lender=${SAM}&lend=${name}`,
});
// Three films, as Jellyfin's `/Items` lists a library's (browser/sends.rs
// `FILMS`): two science fiction, one not.
const FILMS = {
  Items: [
    {
      Id: '1',
      Name: 'Alien',
      ProductionYear: 1979,
      Genres: ['Science Fiction', 'Horror'],
      Overview: 'A crew answers a distress call.',
    },
    {
      Id: '2',
      Name: 'Aliens',
      ProductionYear: 1986,
      Genres: ['Science Fiction', 'Action'],
      Overview: 'Ripley goes back.',
    },
    {
      Id: '3',
      Name: 'Amélie',
      ProductionYear: 2001,
      Genres: ['Comedy', 'Romance'],
      Overview: 'A waitress helps the people around her.',
    },
  ],
};
// Taste's door: what it reads and sends to, Sam's Jellyfin, and a
// llama-server's `/v1/embeddings` giving each text its fixed numbers in
// order, science fiction one way and anything else the other
// (browser/sends.rs `embeddings`). What each lend was asked, by its name.
function tasting() {
  const asked = { jellyfin: [], 'llama-server': [] };
  const answer = async (method, url, sent) => {
    if (url.pathname === '/svrngs-reads')
      return Response.json({
        lends: [lent('jellyfin', 'jellyfin'), lent('llama-server', 'llama-server')],
        unanswered: [],
      });
    const [, name, path] = /^\/svrngs-lend\/(.+?)0lbl(\/.*)$/.exec(url.pathname) ?? [];
    assert.ok(name in asked, `Taste asks only what it was told: ${url}`);
    asked[name].push([method, `${path}${url.search}`, sent]);
    if (name === 'jellyfin') return Response.json(FILMS);
    const data = sent.input.map((text, index) => ({
      index,
      embedding: text.includes('Science Fiction') ? [1, 0] : [0, 1],
    }));
    return Response.json({ data });
  };
  return { answer, asked };
}

// browser::sends::a_carried_taste_sends_and_draws_what_comes_back, its
// page: Taste reads Sam's films at its own origin, sends them, described,
// in one POST to his llama-server's `/v1/embeddings`, and lists them; a
// Letterboxd file that loves Alien and rates Heat keeps two ratings; one
// rated of three guesses nothing yet; Amélie rated "Not for me", it guesses
// Aliens because ada loved Alien, to watch by svrngs's `to`; back from
// watching, it asks how Aliens was and keeps the answer. One POST each
// time it opens, its `input` the three films in Jellyfin's order; Jellyfin
// only read.
test('Taste sends its films once each time it opens and draws its guesses from what comes back', async () => {
  const { answer, asked } = tasting();
  const kept = new Map();
  const page = await open('taste', TASTE, answer, kept);
  assert.equal(page.document.body.dataset.ready, 'yes');
  assert.equal(
    page.text('#said')[0],
    'Sam’s llama-server described 3 films. Rate a few you’ve seen.',
  );
  const titles = (selector) => page.all(selector).map((li) => li.dataset.title);
  assert.deepEqual(titles('li[data-title]'), ['Alien', 'Aliens', 'Amélie']);
  const csv =
    'Date,Name,Year,Letterboxd URI,Rating\n' +
    '2026-11-01,Alien,1979,https://boxd.it/a,5\n' +
    '2026-11-02,Heat,1995,https://boxd.it/h,4\n' +
    '2026-11-03,Brazil,1985,https://boxd.it/b,\n';
  await page.choose('#file', csv);
  assert.equal(page.text('#brought')[0], 'Kept 2 ratings from Letterboxd.');
  assert.equal(page.text('#unguessed h2')[0], 'First, rate 2 films you’ve seen (1 of 2 so far)');
  await page.press('li[data-title="Amélie"] button', 'Not for me');
  assert.deepEqual(titles('#likely li'), ['Aliens']);
  assert.deepEqual(page.text('#likely .because'), ['Because you loved Alien']);
  const watch = page.all('#likely a.watch')[0];
  assert.ok(
    watch.href.includes('/svrngs-to?') && watch.href.endsWith('#/details?id=2'),
    watch.href,
  );
  assert.equal(
    page.text('#guessed')[0],
    'Guesses use Sam’s llama-server. It gets the list of films in your friends’ libraries, never what you rated. You also rated 1 film no library here has.',
  );
  await page.press('#likely a.watch');

  const again = await open('taste', TASTE, answer, kept);
  assert.equal(again.text('#after h2')[0], 'How was Aliens?');
  await again.press('#after button', 'Liked it');
  assert.deepEqual(
    again.all('#rated li').map((li) => li.dataset.title),
    ['Alien', 'Aliens', 'Amélie'],
  );
  const sends = asked['llama-server'];
  assert.deepEqual(
    sends.map(([method, path]) => [method, path]),
    [
      ['POST', '/v1/embeddings'],
      ['POST', '/v1/embeddings'],
    ],
    'one send each time it opens, to the path its sends: row names',
  );
  const input = sends[0][2].input;
  assert.equal(input.length, 3);
  for (const [i, film] of ['Alien (1979).', 'Aliens (1986).', 'Amélie (2001).'].entries())
    assert.ok(input[i].startsWith(film), `${film}: ${input[i]}`);
  assert.ok(
    asked.jellyfin.every(([method, path]) => method === 'GET' && path.startsWith('/Items?')),
    JSON.stringify(asked.jellyfin),
  );
});

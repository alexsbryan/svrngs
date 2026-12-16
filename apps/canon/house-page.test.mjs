// House rules' page (canon-house (c); svrn-docs CONCENTRIC_ACCESS.md), with no browser: the page's own
// index.js run in Node as a browser runs it, drawing into a document of
// plain objects as much as index.js asks of one (createElement, append,
// replaceChildren, getElementById, a checked input, the address's `#`), its `svrngs/acts`
// answered as svrngs's door answers it (crates/svrngs-node/src/carried.rs
// `acts`): the asker, the group, its people and their time in it, and the
// app's entries, each new one written as the asker, through the computer
// the test names. A reload is index.js evaluated anew, at a shared thing's
// page when the test names one. Each story is one law: a house's own rule,
// the Library's first limit in one step, a job with and without accepting,
// the owner's own view, and what a house narrowed and why. No page says
// canon's own words or the system's. What a browser itself does with the
// page, its policy, its module and layout, in each engine, is page.test.mjs's.

import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { register } from 'node:module';
import { test } from 'node:test';

import { group, payload, settingText } from './house.js';

import { ledger, read } from '../../web/tests/pages/owed.mjs';

// index.js's ./kit.js, beside it as the shelf brings it.
register('../kit/beside.mjs', import.meta.url);

/** What people never read (svrn-docs HOUSE_ACCESS_WORK, "The interface people use": no system nouns). */
const BANNED =
  /\b(pin|placements?|placed|values?|scopes?|rooms?|entr(?:y|ies)|readers?|canon|eudoxia|signatures?|evidence|digest|fold|acts?|enforced?)\b/i;
/** canon's words and svrngs's own, which the page never says (fence 6). */
const NOT_SAID = /\b(scope|ratif\w*|commitments?|acts?|actors?|canon|member|key|record)\b/i;
const BLOCK = new Set([
  'option',
  'main',
  'h1',
  'h2',
  'h3',
  'p',
  'ul',
  'li',
  'section',
  'details',
  'summary',
]);

/** An element as index.js uses one. */
class Element {
  constructor(tag) {
    Object.assign(this, { tag, children: [], id: '', className: '', value: '', checked: false });
  }
  append(...kids) {
    this.children.push(...kids);
  }
  replaceChildren(...kids) {
    this.children = [];
    this.append(...kids);
  }
  *all() {
    for (const k of this.children)
      if (typeof k !== 'string') {
        yield k;
        yield* k.all();
      }
  }
  querySelectorAll(tag) {
    return [...this.all()].filter((e) => e.tag === tag);
  }
  /** `input`, or `input[name=…]:checked`: the two index.js asks. */
  querySelector(selector) {
    const [, tag, name, checked] = selector.match(/^(\w+)(?:\[name=([\w-]+)\])?(:checked)?$/);
    return (
      [...this.all()].find(
        (e) => e.tag === tag && (!name || e.name === name) && (!checked || e.checked),
      ) ?? null
    );
  }
  click() {
    return this.onclick?.();
  }
}

/** What a reader reads of `e`, a line per block; a closed details shows its summary alone, an opened one all of it. */
function text(e) {
  const out = [];
  const walk = (x) => {
    if (typeof x === 'string') return out.push(x);
    const kids =
      x.tag === 'details' && !x.open ? x.children.filter((k) => k.tag === 'summary') : x.children;
    if (BLOCK.has(x.tag)) out.push('\n');
    kids.forEach(walk);
    if (BLOCK.has(x.tag)) out.push('\n');
  };
  walk(e);
  return out
    .join('')
    .split('\n')
    .map((l) => l.replace(/[ \t]+/g, ' ').trim())
    .filter(Boolean)
    .join('\n');
}

/**
 * The house's record at its own origin, `svrngs/acts` as svrngs's door
 * answers it, each answer and its body owed the page until given and read;
 * `settle` waits until nothing is.
 */
function house(spans, shared) {
  const ops = [];
  let n = 0;
  // Entries dated before this computer's clock, as svrngs's are when nobody writes twice a second.
  let last = Math.floor(Date.now() / 1000) - 10_000;
  const at = { person: null, computer: null };
  const { owe, settle } = ledger();
  // An answer as index.js reads one: ok, its status, its body as JSON.
  const answer = (body) => ({
    ok: true,
    status: 200,
    json: () => read(owe, 'the body of svrngs/acts', () => body),
  });
  const fetch = (url, init = {}) => read(owe, 'svrngs/acts', () => answered(url, init));
  const answered = (url, init) => {
    assert.equal(url, 'svrngs/acts');
    if ((init.method ?? 'GET') === 'GET') {
      const people = spans.filter((s) => s.left == null).map((s) => s.person);
      // A copy: a body is the record as it stood when answered.
      const you_key = spans.find((s) => s.person === at.person && s.left == null)?.person_key;
      return answer(
        structuredClone({ you: at.person, you_key, group: 'house1', people, spans, shared, ops }),
      );
    }
    const { op } = JSON.parse(init.body);
    // After every entry held, those a law wrote ahead included.
    last = Math.max(last, ...ops.map((o) => o.ts_unix));
    ops.push({
      id: `op${++n}`,
      // Each after every entry held, as svrngs times them (svrngs-core command.rs `sign_lines`).
      ts_unix: ++last,
      person: at.computer ?? at.person,
      person_key: `${at.computer ?? at.person}-key`,
      on_behalf_of: at.person,
      voided: false,
      payload: op,
    });
    // A reply lost after the entry was written: the page never hears it was.
    if (at.lose) {
      at.lose = false;
      throw new Error('the reply was lost');
    }
    return answer({});
  };
  return { at, fetch, settle, ops };
}

/** How many times a page has loaded: each load's module URL is new, so index.js runs anew. */
const loaded = { n: 0 };

/** `spans`' house, opened as each person in turn on their own computer (or one they name), each page's words kept in
 * `said`; a computer's own storage kept as its browser keeps it, across loads. */
function opened(t, spans, shared) {
  const record = house(spans, shared);
  const traced = [];
  const was = {
    fetch: globalThis.fetch,
    document: globalThis.document,
    debug: console.debug,
    setInterval: globalThis.setInterval,
    location: globalThis.location,
  };
  globalThis.fetch = record.fetch;
  // The page looks again every 5 s (index.js `poll`); a law opens it again instead, so none is kept running.
  globalThis.setInterval = () => 0;
  console.debug = (...words) => traced.push(words.join(' '));
  t.after(() => {
    globalThis.fetch = was.fetch;
    globalThis.document = was.document;
    console.debug = was.debug;
    globalThis.setInterval = was.setInterval;
    globalThis.location = was.location;
  });
  let app;
  const said = [];
  const main = () => text(app);
  // `person` opens it on `computer`, at shared thing `at`'s page, or the list for none.
  const as = async (person, computer = person, at = '') => {
    Object.assign(record.at, { person, computer });
    globalThis.location = { hash: at && `#${encodeURIComponent(at)}`, port: '7000' };
    // The page keeps nothing in the browser: what it shows is the record's alone.
    globalThis.localStorage = undefined;
    // A page loaded: index.html's main, then its module.
    app = new Element('main');
    app.id = 'app';
    const reading = new Element('p');
    reading.id = 'said';
    reading.append('Reading your group’s rules…');
    const h1 = new Element('h1');
    h1.append('Group rules');
    app.append(h1, reading);
    globalThis.document = {
      createElement: (tag) => new Element(tag),
      getElementById: (id) =>
        app.id === id ? app : ([...app.all()].find((e) => e.id === id) ?? null),
    };
    loaded.n += 1;
    const before = record.ops.length;
    await import(`./index.js?load=${loaded.n}`);
    await record.settle();
    assert.equal(record.ops.length, before, `${person}'s page wrote on being read`);
    assert.doesNotMatch(main(), /Reading your group/, `${person}'s page never read the house`);
    said.push(main());
  };
  const press = async (name) => {
    const before = main();
    const button = [...app.all()].find((e) => e.tag === 'button' && text(e) === name);
    assert.ok(button, `no ${name} on the page`);
    await button.click();
    await record.settle();
    assert.notEqual(main(), before, `${name} changed nothing`);
    said.push(main());
  };
  const list = (className) => {
    const ul = [...app.all()].find((e) => e.tag === 'ul' && e.className === className);
    assert.ok(ul, `no ul.${className}`);
    return ul;
  };

  return {
    record,
    traced,
    said,
    as,
    press,
    list,
    main,
    app: () => app,
  };
}

/** Radio `name` ticked at `value`, as a browser ticks one: the rest of its name unticked. */
const tick = (app, name, value) => {
  for (const e of app().all()) if (e.name === name) e.checked = e.value === value;
};
/** What closed section `summary` holds, once opened: its words, a line per block. */
const inside = (app, summary) =>
  [...app().all()]
    .filter((e) => e.tag === 'details' && text(e) === summary)
    .flatMap((d) => d.children.map(text))
    .join('\n');
/** Closed section `summary` opened, as a person opens it. */
const unfold = (app, summary) => {
  for (const d of app().all())
    if (d.tag === 'details' && text(d).startsWith(summary)) d.open = true;
};
const buttons = (app) => [...app().all()].filter((e) => e.tag === 'button').map(text);
const options = (e) =>
  e.children.filter((o) => typeof o !== 'string').map((o) => [o.value, text(o)]);
const people = (...names) =>
  names.map((person) => ({ person, joined: null, left: null, person_key: `${person}-key` }));
/** Every page said: no system noun, nor canon's or svrngs's words. */
const plain = (said) => {
  for (const page of said) {
    assert.doesNotMatch(page, BANNED, page);
    assert.doesNotMatch(page, NOT_SAID, page);
    assert.doesNotMatch(
      page,
      /\b(office|appointment|lend|ceiling|take up|taken up|role)s?\b/i,
      page,
    );
  }
};

test('a group answers the question, proposes a rule, and two others agree to it', async (t) => {
  const { traced, said, as, press, list, main, app } = opened(t, people('ana', 'bo', 'cy', 'dee'));
  await as('ana');
  assert.match(main(), /How does your group decide its rules\?/);
  assert.match(
    main(),
    /Most of you agree\. A rule holds once more than half of the people in your group when it was proposed agree, whoever proposed it among them\./,
  );
  tick(app, 'way', 'most');
  await press('Make this how your group decides');
  // How it decides is in "How your group works", closed: its summary alone shows.
  assert.match(main(), /How your group works/);
  assert.doesNotMatch(main(), /A rule holds once more than half/);
  document.getElementById('rule').value = 'Quiet hours are 10pm to 7am';
  await press('Propose this rule to everyone in your group');
  assert.match(text(list('proposed')), /Waiting: Quiet hours are 10pm to 7am\nYou proposed it on/);
  assert.match(main(), /Nothing is waiting for your answer\./, 'never asked about her own');

  await as('bo', 'dee');
  assert.match(text(list('waiting')), /^Quiet hours are 10pm to 7am\nana proposed it on/i);
  await press('Agree');
  await as('ana');
  assert.match(text(list('proposed')), /Agreed: bo, through dee’s computer\./);
  assert.equal(
    [...list('proposed').all()].filter((e) => e.tag === 'button').length,
    0,
    'Ana is not asked about her own proposal',
  );

  await as('cy');
  await press('Agree');
  assert.match(text(list('rules')), /^Quiet hours are 10pm to 7am \(ana proposed it on /);
  assert.match(main(), /Nothing is waiting for your answer\./);
  assert.match(main(), /Everyone in your group has a say: ana, bo, you and dee\./);
  assert.match(main(), /Nothing is shared with your group yet\./);
  plain(said);
  // Each decision traced at debug, house.js's included.
  for (const what of [
    'svrngs/acts answered',
    'asking how the group decides',
    'sent',
    'folded',
    'how the group decides',
  ])
    assert.ok(
      traced.some((l) => l.startsWith(`Group rules: ${what} `)),
      `traced: ${what}`,
    );
});

/** Ada's films, six at once, guests welcome, featuring kept for a group for at most 3 days; Bo's printer, which keeps
 * nothing and takes no guests; Cy's computer didn't say. */
const SHARED = {
  lends: [
    {
      name: 'films',
      thing: 'films-id',
      label: 'filmslabel',
      lender: 'ada',
      lender_key: 'ada-key',
      at_once: 6,
      guests: true,
      governed: [{ verb: 'feature', unit: 'days', most: 3 }, { verb: 'list' }],
    },
    {
      name: 'printer',
      thing: 'printer-id',
      label: 'printerlabel',
      lender: 'bo',
      lender_key: 'bo-key',
      at_once: null,
      guests: false,
      governed: [],
    },
  ],
  unlisted: [{ person: 'cy', person_key: 'cy-key' }],
};
/** The entries written since `n`, as their acts. */
const since = (record, n) => record.ops.slice(n).map((o) => o.payload.act);

test('the Library story: the first limit is one proposal, and one yes from each answers it', async (t) => {
  // svrn-docs HOUSE_ACCESS_RIGOR §1, Library: Ada shares her films; Sam proposes two at once; Bo and Kim agree; Nia
  // joins later. Each page's words go to the transcript (LIBRARY_TRANSCRIPT names where), to be judged by people.
  const now = Math.floor(Date.now() / 1000);
  const spans = people('ada', 'sam', 'bo', 'kim');
  spans.push({ person: 'nia', joined: now - 60, left: null, person_key: 'nia-key' });
  const { record, as, press, main, list, app, said } = opened(t, spans, SHARED);
  const lines = [];
  const step = (who, what) => lines.push(`### ${who}: ${what}`, '', '```', main(), '```', '');

  await as('ada');
  step('Ada', 'opens Group rules for the first time');
  tick(app, 'way', 'most');
  await press('Make this how your group decides');
  assert.match(
    text(list('things')),
    /^Films · yours\nUp to 6 at once from away · guests welcome · feature up to 3 days at a time\nPrinter · bo’s\nAny number at once · no guests$/,
  );
  step('Ada', 'chooses “Most of you agree”');

  await as('sam', 'sam', 'films');
  step('Sam', 'opens Films');
  assert.match(
    main(),
    /Films · ada’s\nUp to 6 at once from away · guests welcome · feature up to 3 days at a time\.\nAs ada set it: your group hasn’t set any limits on films\.\nFeature up to 3 days at a time, as ada set it\.\nPropose a limit\n/,
  );
  assert.doesNotMatch(main(), /Change/, 'only the owner changes her settings');
  // Only what the door keeps: no hours per use, no guests at once.
  assert.doesNotMatch(main(), /hour|guests at once/i);
  const before = record.ops.length;
  // The group's own count, of its people at home or away, is never bounded by hers of those away: nothing beside it.
  assert.match(
    inside(app, 'Propose a limit'),
    /How many of your group at once, at home or away, at most:\nNo guests\n/,
  );
  assert.doesNotMatch(inside(app, 'Propose a limit').split('The most')[0], /allows/);
  unfold(app, 'Propose a limit');
  document.getElementById('at_once').value = '2';
  await press('Propose this limit');
  assert.deepEqual(
    since(record, before),
    [
      {
        op: 'assert',
        text: 'eudoxia.group-setting/1 {"value":{"limit":{"thing":"films-id","at_once":2}}}',
      },
    ],
    'one proposal, its exact terms the value it carries',
  );
  assert.match(text(list('limits')), /^Waiting: Films: up to 2 at once\.\nYou proposed it on /);
  step('Sam', 'proposes two at once');
  for (const who of ['bo', 'kim']) {
    await as(who);
    if (who === 'bo') step('Bo', 'opens it');
    assert.match(
      text(list('waiting')),
      /^Films: up to 2 at once\.\nsam proposed it on [^\n]*\.\nNeeds/i,
    );
    await press('Agree');
  }
  step('Kim', 'agrees');
  const agreed = record.ops.length;
  for (const who of ['sam', 'bo', 'kim']) {
    await as(who);
    assert.match(main(), /Nothing is waiting for your answer\./, `${who} is asked once`);
  }
  assert.equal(record.ops.length, agreed, 'nothing is written after agreement');
  await as('ada', 'ada', 'films');
  step('Ada', 'opens Films, which she shares');
  assert.match(
    main(),
    /Up to 6 at once from away · up to 2 of your group at once, at home or away · guests welcome · feature up to 3 days at a time\.\nUp to 6 at once from away: you allow 6; anyone at your home isn’t counted\.\nUp to 2 of your group at once, at home or away: your group agreed 2\.\nFeature up to 3 days at a time, as you set it\.\nChange\nPropose a limit\n/,
  );
  assert.doesNotMatch(main(), /Films: up to 2 at once\./, 'what applies is said once');
  const change = [...app().all()].find((e) => e.tag === 'a' && text(e) === 'Change');
  assert.equal(change?.href, 'http://svrngs.localhost:7000/?view=computer&lend=films');
  await as('nia');
  step('Nia', 'joined a minute ago, opens it');
  assert.match(
    text(list('things')),
    /^Films · ada’s\nUp to 6 at once from away · up to 2 of your group at once, at home or away · guests welcome · feature up to 3 days at a time\n/,
  );
  // Two changes proposed later are each asked afresh, each replacing the two in force.
  await as('sam', 'sam', 'films');
  for (const n of ['3', '1']) {
    document.getElementById('at_once').value = n;
    await press('Propose this limit');
  }
  assert.deepEqual(
    record.ops.slice(-2).map((o) => [o.payload.act.op, o.payload.act.old?.length]),
    [
      ['supersede', 1],
      ['supersede', 1],
    ],
  );
  await as('bo');
  assert.match(text(list('waiting')), /^Films: up to 3 at once\.\n[^]*\nFilms: up to 1 at once\./);

  const all = lines.join('\n');
  assert.doesNotMatch(
    all,
    /ask whoever|keeps to it|this page|lender|confirmed/i,
    'no page talks about itself',
  );
  plain(said);
  if (process.env.LIBRARY_TRANSCRIPT)
    writeFileSync(
      process.env.LIBRARY_TRANSCRIPT,
      `# Library story: what each person reads\n\nWritten by apps/canon/house-page.test.mjs (LIBRARY_TRANSCRIPT). Each block is the page's text after the step, a line per block; buttons and inputs show as their labels, and a closed section its summary alone.\n\n${all}`,
    );
});

test('a group narrows guests and who may use it, and each part says both settings', async (t) => {
  const { record, as, press, main, app, said } = opened(t, people('ada', 'bo', 'cy'), SHARED);
  await as('ada');
  tick(app, 'way', 'most');
  await press('Make this how your group decides');
  await as('bo', 'bo', 'films');
  const guests = [...app().all()].find((e) => e.name === 'guests');
  guests.checked = true;
  tick(app, 'who', 'some');
  const before = record.ops.length;
  await press('Propose this limit');
  assert.match(
    main(),
    /Not proposed: tick at least one person, or choose another answer\. Fix it and press again\./,
  );
  assert.equal(record.ops.length, before, 'nothing that fails is written');
  [...app().all()].find((e) => e.name === 'member' && e.value === 'bo-key').checked = true;
  [...app().all()].find((e) => e.name === 'member' && e.value === 'cy-key').checked = true;
  await press('Propose this limit');
  await as('cy');
  assert.match(
    text([...app().all()].find((e) => e.className === 'waiting')),
    /^Films: no guests, only bo and cy\./,
  );
  await press('Agree');
  await as('ada', 'ada', 'films');
  assert.match(
    main(),
    /Up to 6 at once from away · no guests · only bo and cy · feature up to 3 days at a time\.\nNo guests: you welcome guests, your group agreed none\.\nOnly bo and cy: you allow everyone in your group, your group agreed only bo and cy\./,
  );
  // A printer that takes no guests offers no "No guests" to propose.
  await as('ada', 'ada', 'printer');
  assert.ok(![...app().all()].some((e) => e.name === 'guests'));
  plain(said);
});

/** A group of ada, bo, cy and kim that decides by most, Ada's films shared with it, opened as ada at films. */
async function housed(t) {
  const page = opened(t, people('ada', 'bo', 'cy', 'kim'), SHARED);
  await page.as('ada');
  tick(page.app, 'way', 'most');
  await page.press('Make this how your group decides');
  await page.as('ada', 'ada', 'films');
  return { ...page, input: (id) => document.getElementById(id) };
}
/** `who` each open films and agree what waits for them. */
async function agreeing({ as, press, app }, ...who) {
  for (const w of who) {
    await as(w, w, 'films');
    while (buttons(app).includes('Agree')) await press('Agree');
  }
}

test('group B gives a job that starts once accepted, sets its most, and takes it back', async (t) => {
  const page = await housed(t);
  const { record, as, press, main, list, app, input, said } = page;
  assert.match(main(), /Nobody has a job for films yet\./);
  assert.deepEqual(options(input('job-op')), [
    ['', 'Choose one'],
    ['feature', 'feature'],
    ['list', 'list'],
  ]);
  const before = record.ops.length;
  await press('Propose this job');
  assert.match(main(), /Not proposed: choose what the job may do\. Fix it and press again\./);
  input('job-op').value = 'feature';
  await press('Propose this job');
  assert.match(main(), /Not proposed: name the job\./);
  assert.equal(record.ops.length, before, 'nothing that fails is written');
  input('job-name').value = 'curator';
  // How your group works: whether a new job needs accepting, and whether holding it is enough.
  assert.equal([...app().all()].find((e) => e.name === 'takes-up' && e.checked)?.value, 'named');
  tick(app, 'takes', 'on_acceptance');
  await press('Propose this job');
  assert.deepEqual(since(record, before), [
    {
      op: 'assert',
      text: 'eudoxia.group-setting/1 {"value":{"job":{"thing":"films-id","name":"curator","may":["feature"],"starts":"on_acceptance","takes":"named"}}}',
    },
  ]);
  // Said before anyone agrees, from those terms: when the job starts and how its changes are made.
  await as('bo', 'bo', 'films');
  assert.match(
    text(list('kept')),
    /^Waiting: Films: a job, curator, who may feature it; whoever your group chooses starts once they accept, and each change says it’s made as curator\.\n/,
  );
  await agreeing(page, 'bo', 'cy');
  await as('ada', 'ada', 'films');
  assert.match(
    text(list('jobs')),
    /^Nobody is curator now: the curator may feature it\.\nChange…$/,
  );
  // How it differs from a new job's default is how your group works, never beside the job.
  assert.match(
    inside(app, 'How your group works'),
    /Films: whoever your group chooses as curator starts once they accept\./,
  );
  assert.match(
    main(),
    /Up to 6 at once from away · guests welcome · feature up to 3 days at a time · nobody is curator now\./,
  );

  // The group's most: two days, under Ada's three. A limit on films, binding anyone who features it, whatever their
  // job: proposed with films' other limits, never in a job's Change….
  assert.doesNotMatch(inside(app, 'Change…'), /most/i);
  input('most-feature').value = '2';
  assert.deepEqual(options(input('unit-feature')), [['days', 'days']]);
  assert.equal(input('most-feature').max, 3);
  assert.match(
    inside(app, 'Propose a limit'),
    /The most anyone may feature it:\ndays\nYou allow up to 3\./,
  );
  await press('Propose this most for feature');
  input('give-0').value = 'kim-key';
  await press('Propose giving them this job');
  assert.match(
    text(list('kept')),
    /Waiting: Films: Kim as curator\.\nYou proposed it on .*\nNeeds 2 more yeses, from 2 of bo, cy and kim\./,
  );
  await as('kim');
  assert.match(text(list('waiting')), /Films: you as curator\./i);
  assert.ok(
    !buttons(app).includes('Accept being curator'),
    'Accept offered before the group agreed',
  );
  await agreeing(page, 'bo', 'cy');
  await as('ada', 'ada', 'films');
  assert.match(
    text(list('jobs')),
    /^Nobody is curator now: the curator may feature it\.\nYour group chose kim as curator, and is waiting for kim to accept\.\n/,
  );
  assert.match(main(), /\nFeature up to 2 days at a time: you allow 3, your group agreed 2\.\n/);
  assert.ok(!buttons(app).includes('Accept being curator'), 'Accept offered to someone not chosen');
  await as('kim');
  assert.match(text(list('waiting')), /^Films: your group chose you as curator\./);
  const accepting = record.ops.length;
  await press('Accept being curator');
  const chosen = page.record.ops.find((o) => o.payload.act.text?.includes('"seat"'));
  const seat = [...app().all()].length && since(record, accepting)[0].appointment;
  assert.deepEqual(
    since(record, accepting),
    [{ op: 'svrngs.accepts/1', appointment: seat }],
    'she accepts that exact choice',
  );
  assert.ok(chosen && seat.startsWith('can-'));
  await as('kim', 'kim', 'films');
  assert.match(text(list('jobs')), /^You are curator: may feature it\.\n/);
  assert.match(main(), /· feature up to 2 days at a time · you are curator\./);
  assert.ok(!buttons(app).includes('Accept being curator'));

  // The group raises its most to three, Ada's own: never past it, and the two-day most is replaced.
  await as('ada', 'ada', 'films');
  unfold(app, 'Propose a limit');
  input('most-feature').value = '4';
  const raising = record.ops.length;
  await press('Propose this most for feature');
  assert.match(
    main(),
    /days\nNot proposed: you allow up to 3\. Fix it and press again\. Propose this most for feature/,
    'said beside its field',
  );
  assert.equal(record.ops.length, raising, 'nothing past her three is written');
  input('most-feature').value = '3';
  await press('Propose this most for feature');
  assert.equal(record.ops.at(-1).payload.act.op, 'supersede');
  await agreeing(page, 'bo', 'cy');
  assert.match(text(list('jobs')), /^Kim is curator: may feature it\.\n/);
  assert.match(main(), /· feature up to 3 days at a time · kim is curator\./);
  assert.match(main(), /\nFeature up to 3 days at a time: ada allows 3, your group agreed 3\.\n/);
  assert.doesNotMatch(main(), /2 days/, 'a replaced most is never left beside it');

  // Cy proposes taking Kim off; the group agrees it like any rule.
  await press('Propose taking kim off this job');
  assert.equal(record.ops.at(-1).payload.act.op, 'retract');
  assert.match(
    text(list('jobs')),
    /Waiting: take kim off the curator job\.\nYou proposed it on .*\nNeeds 2 more yeses, from 2 of ada, bo and kim\.\n/,
  );
  assert.ok(!buttons(app).includes('Propose taking kim off this job'), 'taken off twice');
  await agreeing(page, 'ada', 'bo');
  await as('kim', 'kim', 'films');
  assert.match(text(list('jobs')), /^Nobody is curator now: /);
  assert.doesNotMatch(
    main(),
    /You as curator|you are curator/,
    'what your group took back is gone, not listed',
  );
  assert.ok(
    buttons(app).includes('Propose giving them this job'),
    'she can ask her group to reconsider',
  );
  plain(said);
});

test('group A’s job starts as soon as the group agrees, and nobody is asked to accept', async (t) => {
  const page = await housed(t);
  const { as, press, list, app, input } = page;
  input('job-op').value = 'feature';
  input('job-name').value = 'curator';
  await press('Propose this job');
  await agreeing(page, 'bo', 'cy');
  await as('ada', 'ada', 'films');
  input('give-0').value = 'kim-key';
  await press('Propose giving them this job');
  await agreeing(page, 'bo', 'cy');
  await as('kim', 'kim', 'films');
  assert.match(text(list('jobs')), /^You are curator: may feature it\.\nChange…$/);
  assert.doesNotMatch(
    inside(app, 'How your group works'),
    /Films:/,
    'a job as a new one starts says nothing',
  );
  assert.doesNotMatch(text(list('jobs')), /accept/);
  assert.ok(!buttons(app).includes('Accept being curator'));
  await as('bo');
  assert.match(
    text(list('things')),
    /^Films · ada’s\nUp to 6 at once from away · guests welcome · feature up to 3 days at a time · kim is curator\n/,
  );
});

test('what’s shared is listed by what svrngs says, each with its owner, and only the owner is offered Change', async (t) => {
  const { as, press, main, list, app, said } = opened(t, people('ada', 'bo', 'cy'), SHARED);
  await as('bo');
  tick(app, 'way', 'most');
  await press('Make this how your group decides');
  assert.match(
    text(list('things')),
    /^Films · ada’s\nUp to 6 at once from away · guests welcome · feature up to 3 days at a time\nPrinter · yours\nAny number at once · no guests$/,
  );
  assert.match(main(), /What cy shares isn’t listed: their computer didn’t say just now\./);
  await as('bo', 'bo', 'printer');
  assert.match(
    main(),
    /Any number at once · no guests\.\nAs you set it: your group hasn’t set any limits on printer\.\nChange\n/,
  );
  assert.doesNotMatch(
    inside(app, 'Propose a limit'),
    /allow up to/,
    'any number, so no most beside the field',
  );
  assert.match(main(), /Nobody has a job for printer yet\./);
  assert.ok(
    ![...app().all()].some((e) => e.id === 'job-op'),
    'nothing a job could do, so no job is offered',
  );
  plain(said);
});

test('from an svrngs that doesn’t say what’s shared, each thing a setting names is still listed, its owner unknown', async (t) => {
  const { record, as, press, main, list, app } = opened(t, people('ana', 'bo', 'cy'));
  await as('ana');
  tick(app, 'way', 'most');
  await press('Make this how your group decides');
  const ts = record.ops.at(-1).ts_unix;
  const by = (person, at, act) => ({
    id: `old${record.ops.length}`,
    ts_unix: at,
    person,
    person_key: `${person}-key`,
    on_behalf_of: person,
    voided: false,
    payload: payload(act),
  });
  const text_ = settingText({ limit: { thing: 'films-id', at_once: 2 } });
  record.ops.push(by('ana', ts + 1, { op: 'assert', text: text_ }));
  await as('bo');
  await press('Agree');
  await as('ana');
  assert.match(
    text(list('things')),
    /^Something shared with your group\nUp to 2 of your group at once, at home or away · guests welcome$/,
  );
  await as('ana', 'ana', 'films-id');
  assert.match(
    main(),
    /Up to 2 of your group at once, at home or away · guests welcome\.\nWhat its owner allows hasn’t reached this computer yet\.\nUp to 2 of your group at once, at home or away: your group agreed 2\.\n/,
  );
});

// An away cap of one and a group cap of two constrain different populations.
test('one away place allows a group proposal of two places including home', async (t) => {
  const shared = structuredClone(SHARED);
  shared.lends[0].at_once = 1;
  const { record, as, press, app, main } = opened(t, people('ada', 'sam', 'bo', 'kim'), shared);
  await as('ada');
  tick(app, 'way', 'most');
  await press('Make this how your group decides');
  await as('sam', 'sam', 'films');
  unfold(app, 'Propose a limit');
  document.getElementById('at_once').value = '2';
  const before = record.ops.length;
  await press('Propose this limit');
  assert.equal(record.ops.length, before + 1, main());
  assert.match(record.ops.at(-1).payload.act.text, /"at_once":2/);
  for (const member of ['bo', 'kim']) {
    await as(member);
    await press('Agree');
  }
  await as('ada', 'ada', 'films');
  assert.match(
    main(),
    /Up to 1 at once from away · up to 2 of your group at once, at home or away/,
  );
  assert.match(
    main(),
    /Up to 1 at once from away: you allow 1; anyone at your home isn’t counted\./,
  );
});

/** Sam's page of Ada's films once Ada lets `away` in at once from away and the group has agreed `house` (none for null). */
async function counted(t, away, house) {
  const shared = structuredClone(SHARED);
  shared.lends[0].at_once = away;
  const page = opened(t, people('ada', 'sam', 'bo', 'kim'), shared);
  const { record, as, press, app } = page;
  await as('ada');
  tick(app, 'way', 'most');
  await press('Make this how your group decides');
  if (house != null) {
    await as('sam', 'sam', 'films');
    unfold(app, 'Propose a limit');
    document.getElementById('at_once').value = String(house);
    const before = record.ops.length;
    await press('Propose this limit');
    assert.equal(
      record.ops.length,
      before + 1,
      `a group's ${house} is proposed beside Ada's ${away}`,
    );
    for (const who of ['bo', 'kim']) {
      await as(who);
      await press('Agree');
    }
  }
  await as('sam');
  const listed = text(page.list('things')).split('\n')[1];
  await as('sam', 'sam', 'films');
  return { ...page, listed };
}

// Ada's count is of those away from her home; the group's of its own people, at home or away. Two counts, each said
// apart and never the less of the two, whichever is larger (door/house.rs `through`).
test('how many at once says Ada’s count from away and the group’s own apart, in all four cases', async (t) => {
  const upper = (s) => s[0].toUpperCase() + s.slice(1);
  const tail = ' · guests welcome · feature up to 3 days at a time';
  const away = (n) => `up to ${n} at once from away`;
  const ours = (n) => `up to ${n} of your group at once, at home or away`;
  const why = (n, h) => [
    `Up to ${n} at once from away: ada allows ${n}; anyone at ada’s home isn’t counted.`,
    `Up to ${h} of your group at once, at home or away: your group agreed ${h}.`,
  ];
  const cases = [
    ['the group set none', 2, null, `Up to 2 at once from away${tail}`, []],
    ['the group agreed Ada’s own', 2, 2, `${upper(away(2))} · ${ours(2)}${tail}`, why(2, 2)],
    ['the group’s is larger', 1, 2, `${upper(away(1))} · ${ours(2)}${tail}`, why(1, 2)],
    ['the group’s is smaller', 6, 2, `${upper(away(6))} · ${ours(2)}${tail}`, why(6, 2)],
  ];
  for (const [named, lent, house, said, reasons] of cases) {
    const { main, listed } = await counted(t, lent, house);
    assert.equal(listed, said, `${named}: the list`);
    const page = main().split('\n');
    const at = page.indexOf(`${said}.`);
    assert.ok(at > 0, `${named}: the page says ${said}\n${main()}`);
    const counts = page.slice(at + 1).filter((l) => /at once/.test(l));
    assert.deepEqual(counts.slice(0, reasons.length), reasons, `${named}: why`);
    assert.doesNotMatch(main(), /applies|so ada’s/, `${named}: no count bounds the other`);
    if (house == null) assert.doesNotMatch(main(), /of your group at once/, named);
  }
});

// ── prospective (lean-plan §1.1): close all browsers ──

/** What Ada's door answers a third viewer of films from the record as it stands at `at`, two already in through the
 * group: the engine's check, the group's count beside it (door/limit.rs). */
const door = (record, at) => {
  const entries = record.ops.map((o) => ({ ...o, actor: '', seq: 0, corrects: null }));
  const rec = {
    group: 'house1',
    app: 'canon',
    entries,
    spans: people('ada', 'sam', 'bo', 'dee'),
    gaps: [],
  };
  const { state } = group({ fold: { record: rec, at } });
  const offer = { thing: 'films-id', at_once: 6, guests: true, ops: {} };
  const d = group({
    check: { state, offer, use: { who: { member: 'dee-key' }, thing: 'films-id' } },
  });
  const cap = d.layers?.group.at_once ?? null;
  return cap != null && 2 >= cap ? 'full' : d.decision;
};

test('close-tabs: the limit applies at Dee’s yes, with every browser closed after it and nothing written later', async (t) => {
  const { record, as, press, app } = opened(t, people('ada', 'sam', 'bo', 'dee'), SHARED);
  await as('ada');
  tick(app, 'way', 'most');
  await press('Make this how your group decides');
  await as('ada', 'ada', 'films');
  unfold(app, 'Propose a limit');
  document.getElementById('at_once').value = '2';
  await press('Propose this limit');
  await as('bo');
  await press('Agree');
  const now = () => Math.floor(Date.now() / 1000) + 1;
  // Two of four: not yet most of them, and the third gets in.
  assert.equal(door(record, now()), 'permit');
  await as('dee');
  assert.ok(buttons(app).includes('Agree'));
  await press('Agree');
  // Every browser closed: no page opens again. The record and the clock alone shut the third out.
  const last = record.ops.at(-1);
  assert.deepEqual([last.on_behalf_of, last.payload.act.op], ['dee', 'position']);
  assert.equal(door(record, last.ts_unix), 'full', 'at Dee’s yes, to the second');
  assert.equal(door(record, last.ts_unix - 1), 'permit', 'a second before it');
});

test('reading the page writes nothing, in every state it shows', async (t) => {
  // `as` asserts no entry is written on any load; here every page of a group with things, jobs, waits and refusals.
  const page = await housed(t);
  const { as, press, input, record } = page;
  input('job-op').value = 'feature';
  input('job-name').value = 'curator';
  await press('Propose this job');
  await agreeing(page, 'bo', 'cy');
  await as('ada', 'ada', 'films');
  input('give-0').value = 'kim-key';
  await press('Propose giving them this job');
  const n = record.ops.length;
  for (const who of ['ada', 'bo', 'cy', 'kim'])
    for (const at of ['', 'films', 'printer', 'nothing']) await as(who, who, at);
  assert.equal(record.ops.length, n);
});

test('a reply lost after the entry was written: pressed again later, the record holds one proposal, and yeses to it count', async (t) => {
  const page = await housed(t);
  const { as, press, record, app, list, main } = page;
  unfold(app, 'Propose a limit');
  document.getElementById('at_once').value = '2';
  record.at.lose = true;
  await press('Propose this limit');
  assert.match(
    document.getElementById('said').textContent,
    /That isn’t saved: svrngs on this computer isn’t answering/,
  );
  const once = record.ops.length;
  // Reloaded a moment later: the page reads first, finds hers open, and writes nothing.
  await as('ada', 'ada', 'films');
  document.getElementById('at_once').value = '2';
  await press('Propose this limit');
  assert.equal(record.ops.length, once, 'never written twice');
  assert.match(text(list('limits')), /^Waiting: Films: up to 2 at once\.\n/);
  // A copy written anyway, as a race would, a second later: the engine counts one submission.
  record.ops.push({ ...record.ops.at(-1), id: 'raced', ts_unix: record.ops.at(-1).ts_unix + 1 });
  await agreeing(page, 'bo', 'cy');
  await as('ada', 'ada', 'films');
  assert.match(main(), /Up to 2 of your group at once, at home or away: your group agreed 2\./);
  assert.equal(
    record.ops.filter((o) => o.payload.act.op === 'position').length,
    2,
    'one yes each, to the one proposal',
  );
});

test('the same limit proposed again once the first was turned down counts afresh', async (t) => {
  const page = await housed(t);
  const { as, press, record, app, main, list } = page;
  unfold(app, 'Propose a limit');
  document.getElementById('at_once').value = '2';
  await press('Propose this limit');
  for (const who of ['bo', 'cy']) {
    await as(who, who, 'films');
    await press('Object');
    [...app().all()].find((e) => e.className === 'why').value = 'not yet';
    await press('Send your objection');
  }
  await as('ada', 'ada', 'films');
  assert.match(
    text(list('limits')),
    /^Turned down: Films: up to 2 at once\. Too many said no \(bo and cy\)\./,
  );
  const before = record.ops.length;
  document.getElementById('at_once').value = '2';
  await press('Propose this limit');
  assert.equal(record.ops.length, before + 1);
  const limits = record.ops.filter((o) => o.payload.act.text?.includes('"limit"'));
  assert.deepEqual([limits.length, limits[0].payload.act.text], [2, limits[1].payload.act.text]);
  await agreeing(page, 'bo', 'cy');
  await as('ada', 'ada', 'films');
  assert.match(main(), /your group agreed 2\./);
});

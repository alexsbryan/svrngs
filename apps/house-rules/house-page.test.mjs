// House rules' page (canon-house (c)), with no browser: the page's own
// index.js run in Node as a browser runs it, drawing into a document of
// plain objects as much as index.js asks of one (createElement, append,
// replaceChildren, getElementById, a checked input), its `svrngs/acts`
// answered as svrngs's door answers it (crates/svrngs-node/src/carried.rs
// `acts`): the asker, the group, its people and their time in it, and the
// app's entries, each new one written as the asker, through the computer
// the test names. A reload is index.js evaluated anew. Four people founded
// the house. Ana brings it, answers the question, "Most of you agree", and
// proposes "Quiet hours are 10pm to 7am"; Bo agrees through Dee's computer,
// and Ana's page says so; Cy agrees, and it reads as a rule. No page says
// canon's own words. What a browser itself does with the page, its policy,
// its module and layout, in each engine, is page.test.mjs's.

import assert from 'node:assert/strict';
import { register } from 'node:module';
import { test } from 'node:test';

import { ledger, read } from '../../web/tests/pages/owed.mjs';

// index.js's ./kit.js, beside it as the shelf brings it.
register('../kit/beside.mjs', import.meta.url);

/** canon's words and svrngs's own, which the page never says (fence 6). */
const NOT_SAID = /\b(scope|ratif\w*|commitments?|acts?|actors?|canon|member|key|record)\b/i;
const BLOCK = new Set(['main', 'h1', 'h2', 'h3', 'p', 'ul', 'li', 'section', 'details', 'summary']);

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

/** What a reader reads of `e`, a line per block; a closed details shows its summary alone. */
function text(e) {
  const out = [];
  const walk = (x) => {
    if (typeof x === 'string') return out.push(x);
    const kids = x.tag === 'details' ? x.children.filter((k) => k.tag === 'summary') : x.children;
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
/** Each span with its person's key, as svrngs gives it (carried.rs): `<person>-id`. */
const keyed = (spans) => spans.map((s) => ({ ...s, person_key: `${s.person}-id` }));

function house(spans) {
  const ops = [];
  let n = 0;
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
      const you_key = `${at.person}-id`;
      return answer(
        structuredClone({
          you: at.person,
          you_key,
          group: 'house1',
          people,
          spans: keyed(spans),
          ops,
        }),
      );
    }
    const { op } = JSON.parse(init.body);
    ops.push({
      id: `op${++n}`,
      // As svrngs times a new entry, after every one it holds (crates/svrngs-core/src/command.rs:243-250).
      ts_unix: Math.max(Math.floor(Date.now() / 1000), (ops.at(-1)?.ts_unix ?? 0) + 1),
      person: at.computer ?? at.person,
      person_key: `${at.computer ?? at.person}-id`,
      on_behalf_of: at.person,
      voided: false,
      payload: op,
    });
    return answer({});
  };
  return { at, fetch, settle, ops };
}

/** How many times a page has loaded: each load's module URL is new, so index.js runs anew. */
const loaded = { n: 0 };

test('a house answers the question, proposes a rule, and two others agree to it', async (t) => {
  const founders = ['ana', 'bo', 'cy', 'dee'].map((person) => ({
    person,
    joined: null,
    left: null,
  }));
  const record = house(founders);
  const traced = [];
  const was = {
    fetch: globalThis.fetch,
    document: globalThis.document,
    debug: console.debug,
    setInterval: globalThis.setInterval,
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
  });
  let app;
  const said = [];
  const main = () => text(app);
  // The page's clock and svrngs's: each load 10 s after the last, so an entry is ahead of its reader only when dated so.
  const clock = { now: Math.floor(Date.now() / 1000) };
  const realNow = Date.now;
  Date.now = () => clock.now * 1000;
  t.after(() => (Date.now = realNow));
  const as = async (person, computer = person) => {
    clock.now += 10;
    Object.assign(record.at, { person, computer });
    // A page loaded: index.html's main, then its module.
    app = new Element('main');
    app.id = 'app';
    const reading = new Element('p');
    reading.id = 'said';
    reading.append('Reading your house’s rules…');
    const h1 = new Element('h1');
    h1.append('House rules');
    app.append(h1, reading);
    globalThis.document = {
      createElement: (tag) => new Element(tag),
      getElementById: (id) =>
        app.id === id ? app : ([...app.all()].find((e) => e.id === id) ?? null),
    };
    loaded.n += 1;
    await import(`./index.js?load=${loaded.n}`);
    await record.settle();
    assert.doesNotMatch(main(), /Reading your house/, `${person}'s page never read the house`);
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

  await as('ana');
  assert.match(main(), /How does your house decide its rules\?/);
  assert.match(
    main(),
    /Most of you agree\. A rule holds once more than half of the people in your house when it was proposed agree, whoever proposed it among them\./,
  );
  [...app.all()].find((e) => e.tag === 'input' && e.name === 'way' && e.value === 'most').checked =
    true;
  await press('Make this how your house decides');
  assert.match(
    main(),
    /How your house decides\n+A rule holds once more than half of the people in your house when it was proposed agree, whoever proposed it among them\./,
  );
  document.getElementById('rule').value = 'Quiet hours are 10pm to 7am';
  await press('Propose this rule to everyone in your house');
  assert.match(text(list('proposed')), /Quiet hours are 10pm to 7am\n+You proposed it on/);

  await as('bo');
  await press('Agree');
  await as('ana');
  assert.match(text(list('proposed')), /Agreed: bo\./);
  assert.equal(
    [...list('proposed').all()].filter((e) => e.tag === 'button').length,
    0,
    'Ana is not asked about her own proposal',
  );

  await as('cy');
  await press('Agree');
  assert.match(text(list('rules')), /^Quiet hours are 10pm to 7am \(ana proposed it on /);
  assert.match(main(), /Nothing is waiting on anyone\./);
  assert.match(main(), /Everyone in your house has a say: ana, bo, you and dee\./);

  // The house chooses how it approves a command on a shared thing, and agrees to it as it agrees to a rule.
  await as('ana');
  [...app.all()].find(
    (e) => e.tag === 'input' && e.name === 'room' && e.value === 'everyone',
  ).checked = true;
  await press('Make this how your house approves commands');
  assert.match(
    text(list('proposed')),
    /Approve commands on shared things this way: A rule holds once everyone/,
  );
  await as('bo');
  await press('Agree');
  await as('cy');
  await press('Agree');
  assert.match(main(), /Each command is approved on its own\. A rule holds once everyone/);
  // Ana asks her house to approve one command for Bo: she pastes the request her lend's page gives her (door.rs
  // `request`), checks it in words, proposes it, then puts it before the house; no entry is written for her.
  const { bind } = await import('./vendor/call.mjs');
  const call = bind(await import('./vendor/canon.js'));
  const text1 = JSON.stringify({
    'svrngs.command': {
      key: { max: 260, min: 0, name: 'temperature', unit: 'celsius' },
      lender: 'ana-id',
      names: ['Bo'],
      people: ['bo-id'],
      resource: 'printer',
      v: 1,
      verb: 'set_temperature',
    },
  });
  const command = {
    verb: 'set_temperature',
    key: { name: 'temperature', unit: 'celsius', min: 0, max: 260, step: 1, may_lower: true },
  };
  const request = (group, lender) =>
    JSON.stringify({
      v: 1,
      group,
      lender,
      resource: 'printer',
      commands: [command, { verb: 'list_files' }],
      people: [
        { key: 'bo-id', name: 'Bo' },
        { key: 'cy-id', name: 'Cy' },
      ],
    });
  // The boxes the lender ticks: who, by key, and which command, by its place in the request.
  const tick = (name, value) =>
    ([...app.all()].find((e) => e.tag === 'input' && e.name === name && e.value === value).checked =
      true);
  const asserts = () => record.ops.filter((o) => o.payload.act.op === 'assert').length;
  const paste = async (who, words, said) => {
    await as(who);
    const before = record.ops.length;
    document.getElementById('request').value = words;
    await press('Show this request');
    assert.match(main(), said);
    return before;
  };
  // A request for another house, or one only its lender may propose: said, and nothing written.
  let before = await paste(
    'ana',
    request('yard', 'ana-id'),
    /This request is for yard, not this house\./,
  );
  assert.equal(record.ops.length, before, 'a request for another house writes nothing');
  before = await paste(
    'bo',
    request('house1', 'ana-id'),
    /Only the one who lends it can propose this\./,
  );
  assert.equal(record.ops.length, before, 'a request not yours writes nothing');
  // house-review at aa7954544: only who and what the lender ticks; Bo is chosen for one command, Cy for none.
  await paste(
    'ana',
    request('house1', 'ana-id'),
    /Bo \(…bo-id\)[\s\S]*set temperature 0 to 260 celsius/,
  );
  const none = asserts();
  await press('Propose this to your house');
  assert.match(main(), /Choose who and which commands first\./);
  assert.equal(asserts(), none, 'nothing ticked, nothing written');
  tick('who', 'bo-id');
  tick('cmd', '0');
  await press('Propose this to your house');
  assert.equal(asserts(), none + 1, 'one approval: Bo, set temperature');
  const asked1 = record.ops.find(
    (o) => o.payload.act.op === 'assert' && o.payload.act.text === text1,
  );
  assert.ok(asked1, 'the exact approval, in its one form, written as Ana');
  const id = JSON.parse(
    call({ call: 'act', kind: asked1.payload.act, ts_unix: asked1.ts_unix, actor: 'human:ana' }),
  ).id;
  // Interrupted after the first write: nothing is before the house, and its lender sees how to go on.
  await as('ana');
  assert.match(main(), /It isn’t before your house yet: press Put it before your house\./);
  await as('dee');
  assert.doesNotMatch(main(), /Approve: /, 'nothing to vote on, so nothing the door would hold');
  // A fresh draft B after the interrupted A: each is put before the house by its own press, never both by one.
  await paste('ana', request('house1', 'ana-id'), /list files/);
  tick('who', 'bo-id');
  tick('cmd', '1');
  await press('Propose this to your house');
  await as('ana');
  assert.equal(
    main().match(/isn’t before your house yet/g)?.length,
    2,
    'A and B both waiting on Ana',
  );
  await press('Put it before your house');
  await as('ana');
  assert.equal(main().match(/isn’t before your house yet/g)?.length, 1, 'one press put one');
  assert.match(
    main(),
    /may list files[^\n]*\nFull IDs\nIt isn’t before your house yet/,
    'B still Ana’s to put',
  );
  const words = /ana asks that you may set temperature \(0 to 260 celsius\) on ana’s printer\./;
  for (const person of ['bo', 'cy']) {
    await as(person);
    assert.match(text(list('proposed')), /Approve: ana asks that (you|bo) may/);
    await press('Agree');
    assert.doesNotMatch(main(), /Propose withdrawing it/, `${person}: not everyone agreed yet`);
  }
  await as('bo');
  assert.match(text(list('proposed')), words, 'Bo is told the grant is his');
  // house-review: a yes dated ahead of the clock is not yet a yes, on the page as at the door (which asks at its now).
  record.ops.push({
    id: 'ahead',
    ts_unix: clock.now + 3600,
    person: 'dee',
    person_key: 'dee-id',
    voided: false,
    payload: {
      kind: 'act',
      app: 'canon',
      act: { op: 'position', about: id, pull: 'toward', because: '' },
    },
  });
  await as('ana');
  assert.doesNotMatch(main(), /Propose withdrawing it/, 'a yes dated an hour ahead: still waiting');
  record.ops.pop();
  await as('dee');
  await press('Agree');
  assert.match(
    main(),
    /What your house lets people do with shared things\n[\s\S]*Approved: ana asks that bo may [^\n]*on ana’s printer\.[\s\S]*Propose withdrawing it/,
  );
  await as('ana');
  assert.match(
    main(),
    /Approved: You ask that bo may [^\n]*on your printer\.[\s\S]*Propose withdrawing it/,
  );
  await press('Propose withdrawing it');
  assert.match(text(list('proposed')), /Withdraw: You ask that bo may set temperature/);
  assert.doesNotMatch(text(list('rules')), /svrngs/, 'an approval is never listed as a house rule');
  // house-review's reproduction at 98edb48b1: grants differing only in who is let in, or whose thing it is, read alike.
  const place = (lender, person, at) => {
    const kind = {
      op: 'assert',
      text: text1.replace('"ana-id"', `"${lender}"`).replace('"bo-id"', `"${person}"`),
    };
    const id = JSON.parse(call({ call: 'act', kind, ts_unix: at, actor: 'human:ana' })).id;
    for (const [n, act] of [
      kind,
      { op: 'scoped', commitment: id, scope: 'house.commands' },
    ].entries())
      record.ops.push({
        id: `${id}${n}`,
        ts_unix: at + n,
        person: 'ana',
        person_key: 'ana-id',
        voided: false,
        payload: { kind: 'act', app: 'canon', act },
      });
  };
  place('ana-id', 'cy-id', record.ops.at(-1).ts_unix + 1);
  place('cy-id', 'bo-id', record.ops.at(-1).ts_unix + 1);
  await as('dee');
  const asked = [...list('proposed').all()]
    .filter((e) => e.tag === 'strong')
    .map((e) => text(e).replace(/^\w+: /, ''));
  assert.equal(
    new Set(asked).size,
    2,
    `Dee can tell the grants apart before she agrees, and sees none Ana put forward for Cy's: ${asked.join(' | ')}`,
  );
  assert.ok(!asked.some((a) => /cy’s printer/.test(a)), 'only its lender puts one forward');
  assert.match(main(), /Your ID ends dee-id, in full dee-id/);
  // house-review at f62511f12: two keys can share an ending, so each is also given whole before Agree.
  const whole = [...list('proposed').all()].filter((e) => e.tag === 'details');
  assert.ok(
    whole.some((d) => d.children.includes('Let in cy-id; lent by ana-id.')),
    'each ID also given whole, under Full IDs',
  );
  // One entry written through someone else's computer is tied to no one person's key: an ordinary rule still reads,
  // and says so, but the house's commands are withheld whole, as at the door (reader/cases.json).
  await as('bo', 'dee');
  document.getElementById('rule').value = 'Bins go out on Thursdays';
  await press('Propose this rule to everyone in your house');
  await as('ana');
  assert.match(text(list('proposed')), /Bo, through dee’s computer proposed it on/);
  assert.match(
    main(),
    /Your house can’t approve commands right now: bo’s entry was written on dee’s computer, not their own\./,
  );
  assert.doesNotMatch(main(), /Approved: |Approve: /, 'nothing the door would not keep');
  for (const words of said) assert.doesNotMatch(words, NOT_SAID);
  // Each decision traced at debug, house.js's included (#210).
  for (const what of [
    'svrngs/acts answered',
    'asking how the house decides',
    'sent',
    'canon asked',
    'how the house decides',
    'commands room',
  ]) {
    assert.ok(
      traced.some((l) => l.startsWith(`House rules: ${what} `)),
      `traced: ${what}`,
    );
  }
});

// Joining by a link on the group's page (web/page/join.js, name-form.js,
// dial.js `posted`), with no browser: PAGE composed from its flows, each
// step read as data, the name form drawn by its own view, and the edge's
// `ask` and `admit` run against the runtime stood in for (phone-core.mjs),
// the link's computer answering `/ask` and `/redeem` as a fetch would, or
// never. What the person reads is read as they read it: the heading, the
// form's words, its box and its button. That the redeem writes one Admit
// and the key is kept sealed stays in crates/svrngs/tests/join_page.rs,
// in a real browser.

import assert from 'node:assert/strict';
import { register } from 'node:module';
import { test } from 'node:test';
import { ledger } from './owed.mjs';

register('./layout.mjs', import.meta.url);
register('./phone-core.mjs', import.meta.url);
const { compose } = await import('../../page/page.js?v=__VERSION__');
const join = await import('../../page/join.js?v=__VERSION__');
const FLOWS = [
  'enter',
  'computer',
  'join',
  'ask',
  'index',
  'door',
  'shelf',
  'visit',
  'among',
  'acts',
  'uses',
];
const parts = compose(
  Object.fromEntries(
    await Promise.all(
      FLOWS.map(async (f) => [f, await import(`../../page/${f}.js?v=__VERSION__`)]),
    ),
  ),
);

const HOUSE = { id: 'g1', name: 'house', maker: 'sam' };
const held = { id: 'g1', name: 'house', person: 'ana', token: 'OLD' };

// `s` stepped through each message in turn, each step taken.
const through = (s, ...ms) =>
  ms.reduce((at, m) => {
    const r = parts.step(at, m);
    assert.equal(r.refused, undefined, `${m.type}: ${r.refused}`);
    return r.state;
  }, s);

// A phone's page, `standalone` as iPhone Safari says it, at a new link
// whose issuer said it lets into house.
const naming = (fields = {}) =>
  through(
    parts.first({ fine: false, ...fields }),
    { type: 'join', token: 'NEW', kept: [], wants: null },
    { type: 'asked', group: HOUSE, told: 'TOLD' },
  );

// A drawing as a reader meets it: each element `{ tag, props, kids }`.
const tree = (v) => {
  if (v == null || typeof v === 'boolean') return [];
  if (Array.isArray(v)) return v.flatMap(tree);
  if (typeof v !== 'object') return [String(v)];
  if (typeof v.type === 'function') return tree(v.type(v.props));
  return [{ tag: v.type, props: v.props, kids: tree(v.props.children) }];
};
const text = (nodes) => nodes.map((n) => (typeof n === 'string' ? n : text(n.kids))).join('');
const all = (nodes, holds) =>
  nodes.flatMap((n) =>
    typeof n === 'string' ? [] : [...(holds(n) ? [n] : []), ...all(n.kids, holds)],
  );
const byId = (nodes, id) => all(nodes, (n) => n.props.id === id)[0];
const form = (state) => tree(join.view.join({ s: state, send: () => {} }));

test('a new link is asked of, then the name, under Join and the group, saying who sees it', () => {
  const asking = parts.step(parts.first({ fine: false }), {
    type: 'join',
    token: 'NEW',
    kept: [],
    wants: null,
  });
  assert.deepEqual(asking.effects, [
    { run: 'ask', token: 'NEW', native: undefined, failed: 'unjoined' },
  ]);
  assert.deepEqual(parts.heading(asking.state), ['Opening your link…']);
  assert.equal(byId(form(asking.state), 'join').props.hidden, true, 'no name asked yet');

  const state = naming();
  assert.deepEqual(parts.heading(state), ['Join house']);
  const drawn = form(state);
  assert.equal(byId(drawn, 'join').props.hidden, false);
  const label = all(drawn, (n) => n.tag === 'label')[0];
  assert.equal(label.props.for, 'name', 'the label names its box');
  assert.equal(text([label]), 'What’s your name? Everyone in house sees it.');
  const box = byId(drawn, 'name');
  assert.equal(box.tag, 'input');
  assert.equal(box.props.required, true, 'an empty name is not sent');
  assert.equal(box.props.maxlength, 64);
  assert.equal(box.props.autocomplete, 'name');
  const [button] = all(drawn, (n) => n.tag === 'button');
  assert.equal(text([button]), 'Join');
  assert.equal(
    byId(drawn, 'keep').props.hidden,
    true,
    'outside iPhone Safari, no Home Screen line',
  );

  const typed = through(state, { type: 'typed', field: 'name', value: 'Ana' });
  const sent = parts.step(typed, { type: 'named' });
  assert.deepEqual(sent.effects, [
    { run: 'admit', token: 'NEW', told: 'TOLD', group: HOUSE, name: 'Ana', failed: 'unjoined' },
  ]);
  assert.deepEqual(parts.heading(sent.state), ['Joining house…']);
  // Joined, the group is held as any is, and the heading stands until it is read.
  const joined = parts.step(sent.state, { type: 'admitted', group: { ...held, token: 'NEW' } });
  assert.deepEqual(
    joined.effects.map((f) => [f.run, f.m?.type, f.m?.joined]),
    [['send', 'hold', true]],
  );
  assert.deepEqual(parts.heading(joined.state), ['Joining house…']);
});

test('in iPhone Safari outside the Home Screen, the form says to join from the Home Screen first', () => {
  const safari = byId(form(naming({ standalone: false })), 'keep');
  assert.equal(safari.props.hidden, false);
  assert.equal(
    text([safari]),
    'To keep house on this phone, add this page to your Home Screen first, and join from there.',
  );
  assert.equal(
    byId(form(naming({ standalone: true })), 'keep').props.hidden,
    true,
    'from the Home Screen',
  );
});

test('a name refused is asked again, the form saying why, and sent again', () => {
  const sent = through(naming(), { type: 'typed', field: 'name', value: 'Sam' }, { type: 'named' });
  const why = 'Someone in house already goes by Sam.';
  const again = through(sent, { type: 'taken', why });
  assert.equal(again.at.join, 'taken');
  assert.deepEqual(parts.heading(again), ['Join house']);
  const drawn = form(again);
  assert.equal(byId(drawn, 'join').props.hidden, false, 'the name is asked again');
  assert.equal(text([byId(drawn, 'why')]), why);
  const resent = parts.step(through(again, { type: 'typed', field: 'name', value: 'Pia' }), {
    type: 'named',
  });
  assert.equal(resent.effects[0]?.name, 'Pia');
});

test('a link into a group this phone holds already holds it, asking no name', () => {
  const asked = through(parts.first({ fine: false }), {
    type: 'join',
    token: 'NEW',
    kept: [held],
    wants: null,
  });
  const r = parts.step(asked, { type: 'asked', group: HOUSE, told: 'TOLD' });
  assert.equal(r.state.at.join, 'joined');
  assert.deepEqual(
    r.effects.map((f) => [f.run, f.m?.type, f.m?.group?.token, f.m?.joined]),
    [['send', 'hold', 'OLD', true]],
  );
});

test('a join that fails says why where every failure is said, and asks nothing', () => {
  const asking = through(parts.first({ fine: false }), {
    type: 'join',
    token: 'NEW',
    kept: [],
    wants: null,
  });
  const said = 'This link lets nobody in. Ask for a new one.';
  const r = parts.step(asking, { type: 'unjoined', said, why: 'x' });
  assert.equal(r.state.at.join, 'unasked');
  const failed = through(r.state, ...r.effects.map((f) => f.m));
  assert.deepEqual(parts.heading(failed), [said, 'bad']);
  assert.equal(byId(form(failed), 'join').props.hidden, true);
});

// The runtime as web/src/lib.rs answers a join: the link names a relay
// unless `relayless`; its computer answers each path with `answers[path]`,
// `[status, body]`, or never when `silent`. Answers the ledger that owes
// the page its dial until the page makes it (owed.mjs).
function core({ answers = {}, silent = false, relayless = false, refuses } = {}) {
  const owing = ledger();
  const dialled = owing.owe('the dial to the link’s computer, set to wait out PATIENCE');
  globalThis.__core = {
    relay_of: () => (relayless ? undefined : 'https://relay.example/'),
    ask: () => '{"ask":1}',
    believe: () => ({ ...HOUSE }),
    redemption: (key, token, told, name) => {
      if (refuses) throw new Error(refuses);
      return JSON.stringify({ person: name });
    },
    // dial.js `posted` sets its PATIENCE timer as this answers.
    connect_to_join: () => {
      dialled();
      return silent
        ? new Promise(() => {})
        : Promise.resolve({
            fetch: async (method, path) => {
              const [status, body] = answers[path.split('?')[0]] ?? [404, ''];
              return new Response(body, { status });
            },
            close: async () => {},
          });
    },
  };
  return owing;
}

test('a link its computer refuses, or no longer lets anyone in by, is said in a person’s words', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  core({ answers: { '/ask': [403, ''] } });
  assert.deepEqual(await join.io.ask({ token: 'NEW' }), {
    type: 'unjoined',
    said: 'This link lets nobody in. Ask for a new one.',
    why: 'Error: This link lets nobody in. Ask for a new one.',
  });
  core({ answers: { '/ask': [503, ''] } });
  assert.equal(
    (await join.io.ask({ token: 'NEW' })).said,
    'The computer that sent this link cannot let anyone in just now. Try again later.',
  );
  core({ relayless: true });
  assert.equal(
    (await join.io.ask({ token: 'NEW' })).said,
    'This link was made by an older svrngs. Ask whoever sent it for a new one.',
  );
  core({ answers: { '/ask': [200, 'TOLD'] } });
  assert.deepEqual(await join.io.ask({ token: 'NEW' }), {
    type: 'asked',
    told: 'TOLD',
    group: { id: 'g1', name: 'house', person: undefined, maker: 'sam', inviter: undefined },
    why: 'the link lets into g1',
  });
});

test('a link whose computer never answers is said as off, once the page’s patience is spent', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const owing = core({ silent: true });
  const asked = join.io.ask({ token: 'NEW' });
  // The dial is asked in a later turn (dial.js `wasm`, an import), its
  // patience set once it is.
  await owing.settle();
  t.mock.timers.tick(60_000);
  assert.equal(
    (await asked).said,
    'The computer that sent this link did not answer, so it may be off. Try again later.',
  );
});

test('a name svrngs-core or the group refuses is asked again, saying why and what to do', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const effect = { run: 'admit', token: 'NEW', told: 'TOLD', group: HOUSE, name: 'x' };
  core({ refuses: 'a name is at most 64 characters' });
  assert.deepEqual(await join.io.admit(effect), {
    type: 'taken',
    why: 'A name is at most 64 characters.',
  });
  core({ answers: { '/redeem': [409, JSON.stringify({ error: 'Sam' })] } });
  assert.deepEqual(await join.io.admit({ ...effect, name: 'Sam' }), {
    type: 'taken',
    why: 'Someone in house already goes by Sam. If that’s you, open your home page on your computer, press “Add your phone or another computer”, and open that link here. Else join under another name.',
  });
});

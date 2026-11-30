// A refusal on the group's page is heard, with no browser: the heading
// where every refusal is said (web/index.html's #status, then parts.js
// `Heading`) is a live region, so a screen reader reads it out as it
// changes, and the name form's box is described by #why, so the reason a
// name was refused is read with the box when it takes the focus again
// (name-form.js). Each element is read as join.test.mjs reads it.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { register } from 'node:module';
import { test } from 'node:test';

register('./layout.mjs', import.meta.url);
register('./phone-core.mjs', import.meta.url);
const { compose } = await import('../../page/page.js?v=__VERSION__');
const join = await import('../../page/join.js?v=__VERSION__');
const { Heading } = await import('../../../crates/svrngs-node/src/home/ui/parts.js?v=__VERSION__');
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

// `s` stepped through each message in turn, each step taken.
const through = (s, ...ms) =>
  ms.reduce((at, m) => {
    const r = parts.step(at, m);
    assert.equal(r.refused, undefined, `${m.type}: ${r.refused}`);
    return r.state;
  }, s);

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

const opening = () =>
  through(parts.first({ fine: false }), { type: 'join', token: 'NEW', kept: [], wants: null });

test('a refused link is said in the heading, a live region from the page’s first draw', () => {
  const said = 'This link lets nobody in. Ask for a new one.';
  const r = parts.step(opening(), { type: 'unjoined', said, why: 'x' });
  const [words, tone] = parts.heading(through(r.state, ...r.effects.map((f) => f.m)));
  const heading = byId(tree(Heading({ words, tone })), 'status');
  assert.deepEqual([heading.tag, text([heading])], ['h1', said]);
  assert.equal(heading.props['aria-live'], 'polite', 'the refusal is read out');
  const first = readFileSync(new URL('../../index.html', import.meta.url), 'utf8');
  assert.match(first, /<h1 id="status" aria-live="polite">/, 'before the script draws it');
});

test('a refused name is read with the box it was typed in', () => {
  const group = { id: 'g1', name: 'house', maker: 'sam' };
  const why = 'Someone in house already goes by Sam.';
  const taken = through(
    opening(),
    { type: 'asked', group, told: 'TOLD' },
    { type: 'typed', field: 'name', value: 'Sam' },
    { type: 'named' },
    { type: 'taken', why },
  );
  const drawn = tree(join.view.join({ s: taken, send: () => {} }));
  const box = byId(drawn, 'name');
  assert.equal(box.tag, 'input');
  assert.equal(box.props['aria-describedby'], 'why', 'the box is described by #why');
  assert.equal(text([byId(drawn, 'why')]), why);
});

// The shelf, both pages' (page-shelf (a); crates/svrngs-node/src/home/ui/
// shelf.js), with no browser: its drawing written out as parts.test.mjs
// writes one, byte for byte; and SHELF's steps, each effect read as data,
// the io run against a stand-in for the page's `bring`. It was held to
// question.js `table`, which it moved; since it says how to add an app and
// what is here already in one line, its words are its own, written here.

import assert from 'node:assert/strict';
import { register } from 'node:module';
import { test } from 'node:test';

register('./layout.mjs', import.meta.url);
const { SHELF, drawn } =
  await import('../../../crates/svrngs-node/src/home/ui/shelf.js?v=__VERSION__');

// A document of plain objects, enough for v1's `el` (parts.test.mjs).
class Node {
  constructor(tag) {
    Object.defineProperty(this, 'tag', { value: tag });
    Object.defineProperty(this, 'kids', { value: [] });
  }
  append(...kids) {
    this.kids.push(...kids);
  }
  replaceChildren(...kids) {
    this.kids.splice(0, this.kids.length, ...kids);
  }
}
globalThis.document = { createElement: (tag) => new Node(tag) };
const attrs = (o) =>
  Object.entries(o)
    .filter(
      ([k, v]) =>
        !['children', 'key', 'ref'].includes(k) && !/^on/i.test(k) && v != null && v !== false,
    )
    .map(([k, v]) => [k.toLowerCase(), v])
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([k, v]) => (v === true ? ` ${k}` : ` ${k}="${v}"`))
    .join('');
const out = (v) => {
  if (v == null || typeof v === 'boolean') return '';
  if (Array.isArray(v)) return v.map(out).join('');
  if (typeof v !== 'object') return String(v);
  if (v instanceof Node) return `<${v.tag}${attrs({ ...v })}>${out(v.kids)}</${v.tag}>`;
  if (typeof v.type === 'function') return out(v.type(v.props));
  return `<${v.type}${attrs(v.props)}>${out(v.props.children)}</${v.type}>`;
};

const SHELVED = [
  { name: 'Money', words: 'who owes whom, and for what.' },
  { name: 'Events', words: 'the get-togethers people post.' },
  { name: 'House-rules', words: 'the rules your house agrees.' },
];
const house = { id: 'g1', name: 'house' };
const money = { group: 'g1', kind: 'Money' };
const FIRST = { at: { bring: 'idle' }, ticked: [], brought: [], open: false, said: '' };
const sent = [];
const send = (m) => sent.push(m);
const step = SHELF(async () => []).step;

// What it says, in order: what is in the group already, in one line
// however many, by name; then, when something is left to add, how, and what
// comes of it, as the legend of the boxes it is about, each box labelled
// with its app's name and what it is for; then the button, naming the
// group, in a line a screen reader is told of. The legend says first that
// these are svrngs's examples, to use or to change: the list is never what
// a group may have. After the boxes, a link to how they are made and changed
// (docs/guide/examples.md), never in the legend read with each box. Planted,
// watched failing: shelf.js `already` saying a line an app; its legend not
// saying they are examples; and no link after the boxes.
const box = (words) => `<p><label><input type="checkbox"></input> ${words}</label></p>`;
const BOXES = {
  Money: box('Money: who owes whom, and for what.'),
  Events: box('Events: the get-togethers people post.'),
  'House-rules': box('House rules: the rules your house agrees.'),
};
const lead = (name) =>
  `<legend>These are svrngs’s examples, to use or to change. Tick what you want and press the button: it goes in ${name}’s folder, and everyone in ${name} can open it in a few seconds.</legend>`;
const HOW =
  '<p><a href="https://github.com/alexsbryan/svrngs/blob/main/docs/guide/examples.md">See how they’re made</a>, and how to change one.</p>';
const button = (name) =>
  `<p aria-live="polite"><button>Bring the ticked ones to ${name}</button></p>`;
const HEAD = '<section><h3>Bring things to the table</h3>';

test('it says how to add an app before the boxes, and what is here already in one line', () => {
  const all = Object.values(BOXES).join('');
  const cases = [
    [house, [], `<fieldset>${lead('house')}${all}</fieldset>${HOW}${button('house')}`],
    [
      house,
      [money],
      `<p>Money is already in house.</p><fieldset>${lead('house')}${BOXES.Events}${BOXES['House-rules']}</fieldset>${HOW}${button('house')}`,
    ],
    [
      house,
      SHELVED.map((a) => ({ group: 'g1', kind: a.name })),
      '<p>Money, Events and House rules are already in house.</p>',
    ],
    [
      { id: 'g2' },
      [money],
      `<fieldset>${lead('your group')}${all}</fieldset>${HOW}${button('your group')}`,
    ],
  ];
  for (const [g, lent, inside] of cases)
    assert.equal(
      out(drawn(FIRST, send, { g, lent, shelf: SHELVED })),
      `${HEAD}${inside}</section>`,
      JSON.stringify([g, lent]),
    );
});

// What the person's other groups carry (`copies`), under the examples: each
// box says the group it is from, and is ticked, posted and drawn no more by
// that group's id and the app's name, as /shelf reads them (carried.rs
// `Ticks`). With no example to offer, they still are. Planted, each watched
// failing: the boxes drawn only beside the shelf's; the tick posted as the
// bare name; and the tick kept once its app is brought.
test('an app another group carries is offered by its group’s name, and posted as that group’s', () => {
  const recipes = {
    name: 'Recipes',
    words: 'what we cook.',
    called: 'Recipes, from book club',
    tick: 'g2/Recipes',
  };
  const copies = [recipes, { name: 'Chores', called: 'Chores, from book club', tick: 'g2/Chores' }];
  const copied = `<fieldset><legend>These are from your other groups. Tick what you want and press the button: a copy of the app goes in house’s folder. What people put in it stays in the group it came from.</legend>${box('Recipes, from book club: what we cook.')}${box('Chores, from book club')}</fieldset>`;
  const all = Object.values(BOXES).join('');
  const props = { g: house, lent: [], shelf: SHELVED, copies };
  assert.equal(
    out(drawn(FIRST, send, props)),
    `${HEAD}<fieldset>${lead('house')}${all}</fieldset>${HOW}${copied}${button('house')}</section>`,
  );
  const unpacked = 'svrngs can’t reach the page it came from for its examples.';
  assert.equal(
    out(drawn(FIRST, send, { ...props, shelf: [], unpacked })),
    `${HEAD}<p>${unpacked}</p>${copied}${button('house')}</section>`,
    'offered with no example here',
  );
  const ticked = step(FIRST, { type: 'tick', app: 'g2/Recipes', on: true }).state;
  sent.length = 0;
  const line = drawn(ticked, send, props).props.children.find((kid) => kid?.props?.['aria-live']);
  const act = line.props.children[0];
  act.type(act.props)[0].props.onClick();
  assert.deepEqual(sent, [{ type: 'bring', g: house, name: 'house', apps: ['g2/Recipes'] }]);
  const brought = step(step(ticked, sent[0]).state, {
    type: 'brought',
    answers: [{ app: 'Recipes' }],
  }).state;
  assert.deepEqual([brought.brought, brought.ticked], [['Recipes'], []]);
  const after = out(drawn(brought, send, props));
  assert.ok(!after.includes('Recipes, from') && after.includes('Chores, from'), after);
  const here = [{ group: 'g1', kind: 'Recipes' }];
  const listed = out(drawn(FIRST, send, { ...props, lent: here }));
  assert.ok(!listed.includes('Recipes, from'), 'one the group has is not offered: ' + listed);
});

// What a page adds under the button, the home page's other ways to add
// something, is drawn last, and nothing when a page gives none (the
// phone's).
test('what a page adds is drawn under the button, and nothing where it adds none', () => {
  const more = { type: 'p', props: { children: 'more' } };
  const drawing = out(drawn(FIRST, send, { g: house, lent: [], shelf: SHELVED, more }));
  assert.ok(drawing.endsWith(`${button('house')}<p>more</p></section>`), drawing);
});

test('folded as "Bring more to <group>" for someone who just joined', () => {
  const v2 = out(drawn(FIRST, send, { g: house, lent: [], shelf: SHELVED, joined: true }));
  assert.ok(v2.startsWith(`<details><summary>Bring more to house</summary>${HEAD}`), v2);
  assert.ok(v2.endsWith('</section></details>'), v2);
});

test('a tick is kept, and the button brings the ticked ones still offered', () => {
  const ticked = [
    ['Money', true],
    ['House-rules', true],
    ['Money', false],
  ].reduce((s, [app, on]) => step(s, { type: 'tick', app, on }).state, FIRST);
  assert.deepEqual(ticked.ticked, ['House-rules']);
  const drawing = out(drawn(ticked, send, { g: house, lent: [], shelf: SHELVED }));
  assert.ok(
    drawing.includes(
      '<label><input checked type="checkbox"></input> House rules: the rules your house agrees.</label>',
    ),
    drawing,
  );
  sent.length = 0;
  const act = drawn(ticked, send, { g: house, lent: [], shelf: SHELVED }).props.children.find(
    (kid) => kid?.props?.['aria-live'],
  ).props.children[0];
  act.type(act.props)[0].props.onClick();
  assert.deepEqual(sent, [{ type: 'bring', g: house, name: 'house', apps: ['House-rules'] }]);
});

test('each answer said beside the button, the words above the boxes kept', () => {
  const bringing = step(FIRST, {
    type: 'bring',
    g: house,
    name: 'house',
    apps: ['Money', 'Events'],
  });
  assert.deepEqual(bringing.effects, [
    { run: 'bring', g: house, apps: ['Money', 'Events'], failed: 'unbrought' },
  ]);
  assert.equal(bringing.state.at.bring, 'bringing');
  const brought = step(bringing.state, {
    type: 'brought',
    answers: [{ app: 'Money' }, { app: 'Events', already: true }],
  }).state;
  assert.equal(
    brought.said,
    'You brought Money to house: everyone in it can open it in a few seconds. Events is already in house.',
  );
  const drawing = out(drawn(brought, send, { g: house, lent: [], shelf: SHELVED }));
  assert.ok(
    drawing.endsWith(
      `<p aria-live="polite"><button>Bring the ticked ones to house</button> ${brought.said}</p></section>`,
    ),
    drawing,
  );
  assert.ok(drawing.includes(lead('house')), drawing);
  assert.equal(
    step(bringing.state, { type: 'brought', answers: [] }).state.said,
    'Tick something to bring first.',
  );
  const refused = step(bringing.state, {
    type: 'unbrought',
    why: 'the group is not held here',
  }).state;
  assert.deepEqual(
    [refused.at.bring, refused.said],
    ['refused', 'Nothing was brought: the group is not held here'],
  );
  assert.equal(step(FIRST, { type: 'yes' }).refused, 'the shelf takes no yes');
});

test('while it brings, a second bring and a tick are refused, the button and the boxes held', () => {
  const bringing = step(FIRST, { type: 'bring', g: house, name: 'house', apps: ['Money'] }).state;
  assert.equal(
    step(bringing, { type: 'bring', g: house, name: 'house', apps: ['Money'] }).refused,
    'a bring is under way, and is answered first',
  );
  assert.equal(
    step(bringing, { type: 'tick', app: 'Events', on: true }).refused,
    'a bring is under way, and is answered first',
  );
  const drawing = out(drawn(bringing, send, { g: house, lent: [], shelf: SHELVED }));
  assert.equal(drawing.match(/<input disabled type="checkbox">/g)?.length, 3, drawing);
  assert.ok(
    drawing.endsWith(
      '<p aria-live="polite"><button disabled>Bring the ticked ones to house</button> Bringing…</p></section>',
    ),
    drawing,
  );
  const brought = step(bringing, { type: 'brought', answers: [{ app: 'Money' }] }).state;
  assert.equal(
    step(brought, { type: 'bring', g: house, name: 'house', apps: [] }).effects.length,
    1,
    'answered, it brings again',
  );
});

test('what it brought is offered no more, its tick gone; all brought, the answer stays by its button', () => {
  const ticked = ['Money', 'Events'].reduce(
    (s, app) => step(s, { type: 'tick', app, on: true }).state,
    FIRST,
  );
  const bringing = step(ticked, { type: 'bring', g: house, name: 'house', apps: ['Money'] }).state;
  const brought = step(bringing, { type: 'brought', answers: [{ app: 'Money' }] }).state;
  assert.deepEqual([brought.brought, brought.ticked], [['Money'], ['Events']]);
  const drawing = out(drawn(brought, send, { g: house, lent: [], shelf: SHELVED }));
  assert.ok(
    !drawing.includes('Money: who owes') && !drawing.includes('Money is already in'),
    drawing,
  );
  const all = step(
    step(brought, { type: 'bring', g: house, name: 'house', apps: ['Events', 'House-rules'] })
      .state,
    { type: 'brought', answers: [{ app: 'Events' }, { app: 'House-rules', already: true }] },
  ).state;
  const alone = out(drawn(all, send, { g: house, lent: [], shelf: SHELVED }));
  assert.ok(
    alone.endsWith(
      '<p aria-live="polite"><button>Bring the ticked ones to house</button> You brought Events to house: everyone in it can open it in a few seconds. House rules is already in house.</p></section>',
    ),
    alone,
  );
});

test('brought, the page reads its group again, by the `after` it gives', async () => {
  const bringing = step(FIRST, { type: 'bring', g: house, name: 'house', apps: ['Money'] }).state;
  const brought = step(bringing, { type: 'brought', answers: [{ app: 'Money' }] });
  assert.deepEqual(brought.effects, [{ run: 'after', ms: 0, failed: 'told' }]);
  assert.deepEqual(
    step(bringing, { type: 'unbrought', why: 'no' }).effects,
    [],
    'refused, nothing was written to read',
  );
  let asked = 0;
  assert.deepEqual(await SHELF(null, () => asked++).io.after({ run: 'after', ms: 0 }), {
    type: 'told',
    why: 'the group is read again, 0 ms on',
  });
  assert.equal(asked, 1);
  assert.equal(step(brought.state, { type: 'told' }).state.at.bring, 'brought');
  // Each read not listing Money yet asks another, a second on, then two, four, eight; then no more, said why.
  let s = brought.state;
  const waits = [];
  for (let i = 0; i < 4; i++) {
    const r = step(s, { type: 'listed', missing: ['Money'], why: 'Money' });
    waits.push(r.effects[0].ms);
    s = r.state;
  }
  assert.deepEqual(waits, [1000, 2000, 4000, 8000]);
  assert.equal(
    step(s, { type: 'listed', missing: ['Money'], why: 'Money' }).refused,
    'Money not listed after 4 reads again; the next read says it',
  );
  assert.deepEqual(
    step(brought.state, { type: 'listed', missing: [], why: 'all listed' }).effects,
    [],
    'listed: nothing more asked',
  );
});

test('the io answers brought, with what it brought as why', async () => {
  const asked = [];
  const io = SHELF(
    async (g, apps) => (
      asked.push([g.id, apps]),
      [{ app: 'Money' }, { app: 'Events', already: true }]
    ),
  ).io;
  assert.deepEqual(await io.bring({ g: house, apps: ['Money', 'Events'] }), {
    type: 'brought',
    answers: [{ app: 'Money' }, { app: 'Events', already: true }],
    why: 'Money, Events already',
  });
  assert.deepEqual(asked, [['g1', ['Money', 'Events']]]);
});

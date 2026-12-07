// The home's JOIN (page-join (c); crates/svrngs-node/src/home/page/join.js),
// with no browser: each link typed is asked of the computer that sent it,
// counted, and an older answer refused by name (`late`), where home.js@19b63b2b:411
// compared the typed value; a second press refused while it joins. Each
// step's effects are read as data; joined, the form is empty again and HOME
// says so (its `again`, with `?joined=`). Plant, watched failing: `late`
// taken out of JOIN's step (`old = false`), so the older answer is drawn.

import assert from 'node:assert/strict';
import { register } from 'node:module';
import { test } from 'node:test';

register('./layout.mjs', import.meta.url);
const { JOIN: made } =
  await import('../../../crates/svrngs-node/src/home/page/join.js?v=__VERSION__');
const { HOME } =
  await import('../../../crates/svrngs-node/src/home/page/home-reading.js?v=__VERSION__');

const JOIN = made(() => {}),
  FIRST = { at: { join: 'typing' }, link: '', person: '', why: '' };
// Each message in turn from `s`: the state, and every effect and refusal.
const run = (s, ...ms) =>
  ms.reduce(
    ([s, out], m) => ((r) => [r.state, [...out, r.refused ?? r.effects]])(JOIN.step(s, m)),
    [s, []],
  );

test('an older answer to what a link is for is refused by name', () => {
  const [s, out] = run(
    FIRST,
    { type: 'typed', field: 'link', value: 'svrngs://join/a' },
    { type: 'typed', field: 'link', value: 'svrngs://join/ab' },
    { type: 'checked', n: 2, for: ['Trip', null, 'svrngs://join/ab'] },
    { type: 'checked', n: 1, for: ['Lab', null, 'svrngs://join/a'] },
    { type: 'refused', n: 1, why: 'not a whole link' },
  );
  assert.deepEqual(out[0], [{ run: 'check', link: 'svrngs://join/a', n: 1, failed: 'refused' }]);
  assert.deepEqual(out[1], [{ run: 'check', link: 'svrngs://join/ab', n: 2, failed: 'refused' }]);
  assert.equal(out[3], 'link 1 answered after link 2 was asked');
  assert.equal(out[4], 'link 1 answered after link 2 was asked');
  assert.deepEqual([s.at.join, s.for, s.why], ['checked', ['Trip', null, 'svrngs://join/ab'], '']);
});

test('the name the link joins as is the one asked, and a second press is refused', () => {
  const [s, out] = run(
    FIRST,
    { type: 'typed', field: 'link', value: 'l' },
    { type: 'typed', field: 'person', value: ' Dee ' },
    { type: 'join' },
    { type: 'checked', n: 1, for: ['Trip', null, 'l'] },
    { type: 'join' },
    { type: 'join' },
  );
  assert.equal(out[2], 'no link is asked of yet');
  assert.deepEqual(out[4], [{ run: 'join', link: 'l', person: 'Dee', failed: 'unjoined' }]);
  assert.equal(out[5], 'a join is under way, and is answered first');
  assert.equal(s.at.join, 'joining');
  const [device] = run(
    FIRST,
    { type: 'typed', field: 'link', value: 'l' },
    { type: 'checked', n: 1, for: ['Trip', 'Sam', 'l'] },
  );
  assert.deepEqual(JOIN.step(device, { type: 'join' }).effects, [
    { run: 'join', link: 'l', person: 'Sam', failed: 'unjoined' },
  ]);
});

test('Join submits the resolved invitation that the form reviewed', async (t) => {
  const full = 'https://group.svrnme.sh/#TOKEN';
  const short = 'https://join.svrnme.sh/acorn-basil-robin-0042';
  t.mock.method(globalThis, 'fetch', async () => Response.json(['Trip', 'Sam', full]));
  const reviewed = await JOIN.io.check({ link: short, n: 1 });
  const [state, effects] = run(FIRST, { type: 'typed', field: 'link', value: short }, reviewed, {
    type: 'join',
  });
  assert.deepEqual(effects[2], [{ run: 'join', link: full, person: 'Sam', failed: 'unjoined' }]);
  const [next, newer] = run(
    state,
    { type: 'typed', field: 'link', value: 'another' },
    { type: 'join' },
  );
  assert.equal(next.for, undefined);
  assert.equal(newer[1], 'no link is asked of yet');
});

test('a refusal is said in place of the last, the link checked kept to press again', () => {
  const [s] = run(
    FIRST,
    { type: 'typed', field: 'link', value: 'l' },
    { type: 'checked', n: 1, for: ['Trip', null, 'l'] },
    { type: 'join' },
    { type: 'unjoined', why: 'Sam’s computer did not answer' },
  );
  assert.deepEqual(
    [s.at.join, s.why, s.for],
    ['refused', 'Sam’s computer did not answer', ['Trip', null, 'l']],
  );
  assert.equal(JOIN.step(s, { type: 'join' }).state.at.join, 'joining');
  assert.equal(JOIN.step(s, { type: 'opened' }).refused, 'joining takes no opened');
});

test('joined, the form is empty again, and HOME says so from what was joined', async (t) => {
  const [s] = run(
    FIRST,
    { type: 'typed', field: 'link', value: 'l' },
    { type: 'checked', n: 1, for: ['Trip', null, 'l'] },
    { type: 'join' },
    { type: 'joined' },
  );
  assert.deepEqual([s.at.join, s.link, s.for, s.asked], ['typing', '', undefined, { link: 1 }]);
  // The join's answer (home.rs `join`), and what HOME is told of it.
  t.mock.method(globalThis, 'fetch', async () => Response.json(['Trip', 'Dee', null]));
  const told = [];
  await made((m) => told.push(m)).io.join({ link: 'l', person: 'Dee' });
  const q = { joined: 'Trip', person: 'Dee', unplaced: null };
  assert.deepEqual(told, [{ type: 'again', q }]);
  const home = { at: { groups: 'read', said: 'made' }, q: { made: 'Lab' } };
  const { state } = HOME({}).step(home, told[0]);
  assert.deepEqual([state.at, state.q], [{ groups: 'rereading', said: 'joined' }, q]);
});

test('a join held as an ask says its code, waits, and joins by itself once let in', async (t) => {
  const [s, out] = run(
    FIRST,
    { type: 'typed', field: 'link', value: 'l' },
    { type: 'checked', n: 1, for: ['Trip', null, 'l'] },
    { type: 'join' },
    { type: 'waiting', link: 'l', person: 'Dee', why: 'Send them this code: 482 913.' },
    { type: 'join' },
  );
  assert.deepEqual(out[3], [{ run: 'wait', link: 'l', person: 'Dee', failed: 'unjoined' }]);
  assert.equal(out[4], 'a join is under way, and is answered first');
  assert.deepEqual([s.at.join, s.why], ['waiting', 'Send them this code: 482 913.']);
  const typed = JOIN.step(s, { type: 'typed', field: 'link', value: 'm' }).state;
  const late = JOIN.step(typed, { type: 'waiting', link: 'l', person: 'Dee', why: '' });
  assert.equal(late.refused, 'a held join answered after its link was typed over');
  // 423 is held (home.rs `not_joined`); posted again after ASK_AGAIN, it is in.
  const told = [];
  const io = made((m) => told.push(m)).io;
  const held = Response.json({ error: 'Send them this code: 482 913.' }, { status: 423 });
  t.mock.method(globalThis, 'fetch', async () => held);
  const waiting = await io.join({ link: 'l', person: 'Dee' });
  assert.deepEqual(waiting, {
    type: 'waiting',
    link: 'l',
    person: 'Dee',
    why: 'Send them this code: 482 913. Keep this page open.',
  });
  t.mock.method(globalThis, 'fetch', async () => Response.json(['Trip', 'Dee', null]));
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const again = io.wait({ link: 'l', person: 'Dee' });
  t.mock.timers.tick(5000);
  assert.equal((await again).type, 'joined');
  assert.deepEqual(told, [{ type: 'again', q: { joined: 'Trip', person: 'Dee', unplaced: null } }]);
});

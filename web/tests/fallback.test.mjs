// The home page says when this computer meets a group at its fallback
// (relay fallbacks; svrn-docs rings/current/GROUP_RELAYS.md §7) or at
// n0's, the emergency behind it (n0-emergency; RELAY_COMMONS 1): a group
// section, called as a function with no DOM, says it under the group's
// name when /v1/groups says `fallback` (surface.rs `Held::fallback`), in
// a person's words, why — its own relays unanswered, another group with
// none, or ours not answering — and says nothing of it otherwise. Planted:
// the line drawn whatever `fallback` says, and the last assertion failed.

import assert from 'node:assert/strict';
import { register } from 'node:module';
import { test } from 'node:test';

register('./pages/layout.mjs', import.meta.url);
const { Group } = await import('../../crates/svrngs-node/src/home/page/group.js?v=__VERSION__');

// The words a vnode tree draws, in order.
const words = (v) =>
  v == null || typeof v === 'boolean'
    ? ''
    : typeof v !== 'object'
      ? String(v)
      : Array.isArray(v)
        ? v.map(words).join('')
        : words(v.props?.children);

test('a group met at its fallback or at n0’s says why in a person’s words, and one met at its own says nothing', () => {
  const section = (fallback) =>
    words(Group({ g: { id: 'ab12', name: 'House', removed: null, fallback } }));
  const said = {
    unanswered: 'Reaching House another way for now. Nothing to do: it switches back by itself.',
    fallback: 'Phones reach House another way for now. Nothing to do.',
    emergency:
      'Reaching House through the backup for now. Nothing to do: it switches back by itself.',
  };
  for (const [why, line] of Object.entries(said)) {
    assert.ok(section(why).includes(line), section(why));
    assert.ok(!/relay|node|key/i.test(section(why)), 'none of the words §1 keeps from people');
    // Folded under a summary that says what it holds. Planted, watched
    // failing: group.js's summary "Details".
    assert.ok(section(why).includes(`Connection details${line}`), section(why));
  }
  assert.ok(!section(null).includes('backup'), section(null));
});

// The button "Check the connection" (KEEP_GOING_AT_HOME 7): a plain form to
// home.rs `connection`, which sends the page back with what happened in
// its address; each said as a state, once, with no word §1 keeps from
// people, "Backup" for a move to n0's while none of ours answers
// (n0-emergency; the audit, RELAY_COMMONS 2). Planted: `SAID` without
// `moved`, which throws; then home-reading.js `CHECKED` without it. Where it is said, beside the button, is
// home.test.mjs's ("the connection is a section of its own").
test('the page says in a person’s words what pressing the button did', async () => {
  const { first } =
    await import('../../crates/svrngs-node/src/home/page/home-reading.js?v=__VERSION__');
  const { placed } =
    await import('../../crates/svrngs-node/src/home/page/home-page.js?v=__VERSION__');
  const at = (search) => {
    const [top, checked] = placed(
      first({ pathname: '/', search, origin: 'http://here', hash: '' }),
    );
    assert.equal(top, '', `${search} is never said at the page's top`);
    return checked;
  };
  // Which way it reached is the trace's, never the person's (#25).
  assert.equal(at('?stayed'), 'Connected');
  assert.equal(at('?stayed-own'), 'Connected');
  assert.equal(at('?moved'), 'Reconnected');
  assert.equal(at('?moved-public'), 'Reconnected');
  assert.equal(at('?backup'), 'Backup');
  assert.equal(at('?nowhere'), 'Not connected');
  for (const search of ['?stayed', '?stayed-own', '?moved', '?moved-public', '?backup', '?nowhere'])
    assert.ok(!/relay|node|key/i.test(at(search)), at(search));
});

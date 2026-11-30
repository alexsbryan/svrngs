// The page a one-use open lands on (session.rs's "Open svrngs from your
// computer", its script crates/svrngs-node/src/home/session.js): an open
// whose code was spent or expired says so and what to do, in the page's
// own line, never a blank page. Run in Node with the browser's parts that
// script touches given as plain objects, its module imported anew.
//
// Plant, watched failing in session.js, then put back: named in the
// commit that brought this law.

import assert from 'node:assert/strict';
import { test } from 'node:test';

test('an open whose code was spent says so and to open svrngs from the computer again', async () => {
  const said = { textContent: '' };
  const asked = [];
  Object.assign(globalThis, {
    document: { getElementById: (id) => (id === 'svrngs-session-state' ? said : null) },
    location: {
      pathname: '/svrngs-open',
      search: '?code=spent',
      hash: '',
      href: 'http://svrngs.localhost:4000/svrngs-open?code=spent',
    },
    // The node refuses a spent code (session.rs `open`, a 403).
    fetch: async (to, init) => (asked.push([String(to), init?.method]), { ok: false, status: 403 }),
  });
  try {
    await import('../../crates/svrngs-node/src/home/session.js?spent');
    for (let turn = 0; turn < 100 && !said.textContent; turn++)
      await new Promise((resolve) => setImmediate(resolve));
    assert.deepEqual(asked, [['http://svrngs.localhost:4000/svrngs-open?code=spent', 'POST']]);
    assert.equal(
      said.textContent,
      'This open was spent or expired. Open svrngs from your computer again.',
    );
  } finally {
    delete globalThis.document;
    delete globalThis.location;
  }
});

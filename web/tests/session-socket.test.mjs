// The socket a lend's page gets on a computer (session-client.js) reads as a
// browser's: Action Cable finds a socket's state with `for (state in
// adapters.WebSocket)`, so constants a `for in` cannot see leave it never
// open: it opens socket after socket and subscribes on none. Planted, watched
// failing: `Object.defineProperty` with no `enumerable`. web/shim.js, the
// phone's, reaches them by `Object.assign`.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const SOURCE = readFileSync(
  new URL('../../crates/svrngs-node/src/home/session-client.js', import.meta.url),
  'utf8',
);

test('a `for in` over the socket finds its states, on the class and on a socket', () => {
  const window = { WebSocket: class {} };
  new Function('window', 'navigator', 'location', 'setInterval', SOURCE)(
    window,
    {},
    { href: 'http://a.localhost/' },
    () => {},
  );
  const states = (of) => {
    const found = [];
    for (const name in of) found.push(name);
    return found.filter((name) => name === name.toUpperCase()).sort();
  };
  const want = ['CLOSED', 'CLOSING', 'CONNECTING', 'OPEN'];
  assert.deepEqual(states(window.WebSocket), want);
  assert.deepEqual(states(window.WebSocket.prototype), want);
  assert.equal(window.WebSocket.OPEN, 1);
});

// Firefox stops a service worker about 30 s after the last request it saw, an answer still arriving through
// it cut ("Error in input stream", a lent page's stream silent past 30 s, 2026-12-07). Planted, watched
// failing: the interval taken out; its period made 40 s.
test('the page asks the session worker something more often than Firefox lets it sit', async () => {
  const [asked, timers] = [[], []];
  const fetch = async (at) => void asked.push(at);
  new Function('window', 'navigator', 'location', 'setInterval', 'fetch', SOURCE)(
    { WebSocket: class {} },
    {},
    { href: 'http://a.localhost/' },
    (run, every) => timers.push({ run, every }),
    fetch,
  );
  assert.equal(timers.length, 1);
  assert.ok(timers[0].every < 30_000);
  timers[0].run();
  assert.deepEqual(asked, ['/svrngs-session-epoch']);
});

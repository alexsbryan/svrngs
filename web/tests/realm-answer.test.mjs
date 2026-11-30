// An app's own service worker, run in its realm (session.js `prelude`),
// answers a fetch svrngs's worker hands it: the answer goes back as it is
// sent, a piece at a time, as a chat app's worker that passes its
// requests on does with a model's words.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { runInNewContext } from 'node:vm';

const SESSION = readFileSync(
  new URL('../../crates/svrngs-node/src/home/session.js', import.meta.url),
  'utf8',
);
const at = SESSION.search(/^function prelude\(/m);
assert.notEqual(at, -1, 'session.js declares prelude');
const PRELUDE = SESSION.slice(at, SESSION.indexOf('\n}\n', at) + 2);
const settled = () => new Promise((done) => setTimeout(done, 100));
const text = (bytes) => new TextDecoder().decode(bytes);
const bytes = (words) => new TextEncoder().encode(words);

// The realm, its app's worker answering every fetch with `answer()`, and
// `asked(reply)`: one fetch handed to it as svrngs's worker hands one, to
// be answered on the port `reply`.
function realm(answer) {
  const scope = new EventTarget();
  const self = Object.assign(scope, {
    addEventListener: scope.addEventListener.bind(scope),
    dispatchEvent: scope.dispatchEvent.bind(scope),
  });
  runInNewContext(`(${PRELUDE})()`, {
    self,
    addEventListener: self.addEventListener,
    dispatchEvent: self.dispatchEvent,
    location: { href: 'https://app.example/sw.js' },
    URL,
    Request,
    Response,
    CustomEvent,
  });
  scope.addEventListener('fetch', (event) => void event.respondWith(answer()));
  // The port svrngs's worker hands fetches over, as the realm takes it.
  const hand = { postMessage() {} };
  scope.dispatchEvent(Object.assign(new Event('message'), { data: 'svrngs-realm', ports: [hand] }));
  const data = { url: 'https://app.example/v1/chat', method: 'GET', headers: [], body: null };
  return (reply) =>
    hand.onmessage({ data: { ...data, mode: 'cors', destination: '' }, ports: [reply] });
}

test('an answer an app’s own worker sends a piece at a time is passed on a piece at a time', async (t) => {
  let sends;
  let pulls = 0;
  // Let go of across the ports in its own time: awaited, never a timer
  // guessed long enough (run.mjs's test timeout ends a hang).
  let letGo;
  const goes = new Promise((done) => (letGo = done));
  const words = new ReadableStream(
    {
      start: (c) => void (sends = c),
      pull: () => void (pulls += 1),
      cancel: (why) => letGo(why),
    },
    { highWaterMark: 0 },
  );
  const asked = realm(() => new Response(words, { status: 201, headers: { 'x-app': 'its own' } }));
  const { port1, port2 } = new MessageChannel();
  const came = new Promise((done) => (port1.onmessage = ({ data }) => done(data)));
  t.after(() => port1.close());
  asked(port2);
  const answer = await came;
  assert.equal(answer.status, 201);
  assert.deepEqual(
    answer.headers.filter(([name]) => name === 'x-app'),
    [['x-app', 'its own']],
  );
  await settled();
  assert.ok(pulls <= 1, `unread, the app is asked for no more than a piece: ${pulls}`);
  const reader = answer.body.getReader();
  for (const piece of ['data: one\n\n', 'data: two\n\n']) {
    sends.enqueue(bytes(piece));
    assert.equal(text((await reader.read()).value), piece, 'as it is sent, the answer still open');
  }
  // Let go of by whoever reads it: the app's worker's answer is let go of.
  await reader.cancel('the page went');
  assert.equal(await goes, 'the page went');
});

test('where the browser hands no stream across, the app’s answer is passed on whole', async () => {
  const asked = realm(() => new Response('all of it', { headers: { 'x-app': 'its own' } }));
  const tried = [];
  const whole = await new Promise((done) => {
    asked({
      postMessage(message, transfer = []) {
        tried.push(transfer.length);
        if (transfer.length) throw new DOMException('no stream is handed across', 'DataCloneError');
        done(message);
      },
    });
  });
  assert.deepEqual(tried, [1, 0], 'as a stream first, then whole');
  assert.equal(whole.status, 200);
  assert.equal(text(whole.body), 'all of it');
});

test('an app’s worker that answers nothing, or fails, hands back none', async () => {
  for (const answer of [
    () => undefined,
    () => Promise.reject(new Error('no')),
    () => Response.error(),
  ]) {
    const asked = realm(answer);
    assert.equal(await new Promise((done) => asked({ postMessage: done })), null);
  }
});

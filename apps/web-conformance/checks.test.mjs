// The canary's `documents` check (checks.js), run under node in a stand-in
// of the page: a page it opens, a frame and a worker, each of which says
// where it came from on the `realm` channel. A frame or worker that never
// will — the frame holding svrngs's refusal, the worker's script not run —
// is said at once, never waited out under the hang guard: the stand-in's
// clock never fires, so a check still waiting on it never settles here.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import vm from 'node:vm';

const CHECKS = readFileSync(new URL('./checks.js', import.meta.url), 'utf8');

// The page as `documents` uses it: each channel, frame and worker made is
// kept for the test to drive.
function page() {
  const made = { channels: [], frames: [], workers: [] };
  class BroadcastChannel {
    constructor() {
      made.channels.push(this);
    }
    close() {}
  }
  class Worker extends EventTarget {
    constructor() {
      super();
      made.workers.push(this);
    }
    terminate() {}
  }
  const document = {
    createElement() {
      const frame = Object.assign(new EventTarget(), { contentDocument: undefined, remove() {} });
      made.frames.push(frame);
      return frame;
    },
    body: { append() {} },
  };
  const scope = {
    BroadcastChannel,
    Worker,
    document,
    navigator: { serviceWorker: { register: async () => ({}) } },
    open: () => ({ close() {} }),
    // The clock never fires: only an event settles the check.
    setTimeout: () => 0,
    Promise,
    Error,
    JSON,
    Object,
    String,
  };
  scope.window = scope;
  scope.self = scope;
  vm.runInNewContext(CHECKS, scope);
  return { conformance: scope.conformance, made };
}

// Whether `promise` has settled once every task queued now has run.
async function settled(promise) {
  let done = false;
  promise.then(() => (done = true));
  for (let i = 0; i < 10; i++) await new Promise((r) => setImmediate(r));
  return done;
}

const said = (channel, which, from = 'lend') =>
  channel.onmessage({ data: { which, from, eval: 'EvalError' } });

test('a frame that loads svrngs’s refusal, unreadable, is said at once', async () => {
  const { conformance, made } = page();
  const ran = conformance.documents();
  await settled(Promise.resolve());
  said(made.channels[0], 'page');
  said(made.channels[0], 'worker');
  // A refusal under a sandbox: its document is not this page's to read.
  made.frames[0].contentDocument = null;
  made.frames[0].dispatchEvent(new Event('load'));
  assert.equal(await settled(ran), true, 'it waited on its clock for a frame that will never say');
  const { ok, saw } = await ran;
  assert.equal(ok, false);
  assert.match(saw, /the frame is not readable/);
});

test('a frame that loads a page with no probe in it is said at once, with its words', async () => {
  const { conformance, made } = page();
  const ran = conformance.documents();
  await settled(Promise.resolve());
  made.frames[0].contentDocument = {
    URL: 'http://x.localhost:1/realm-frame.html',
    querySelector: () => null,
    body: { innerText: '{"error":"open this lend from its own page"}' },
  };
  made.frames[0].dispatchEvent(new Event('load'));
  assert.equal(await settled(ran), true, 'it waited on its clock for a frame that will never say');
  assert.match((await ran).saw, /open this lend from its own page/);
});

test('a worker whose script never ran is said at once', async () => {
  const { conformance, made } = page();
  const ran = conformance.documents();
  await settled(Promise.resolve());
  made.workers[0].dispatchEvent(new Event('error'));
  assert.equal(await settled(ran), true, 'it waited on its clock for a worker that will never say');
  assert.match((await ran).saw, /its script did not run/);
});

test('the frame’s first, blank document is not its answer, and three reports pass', async () => {
  const { conformance, made } = page();
  const ran = conformance.documents();
  await settled(Promise.resolve());
  const blank = { URL: 'about:blank', querySelector: () => null, body: { innerText: '' } };
  made.frames[0].contentDocument = blank;
  made.frames[0].dispatchEvent(new Event('load'));
  assert.equal(await settled(ran), false, 'a blank first document was taken as the answer');
  for (const which of ['page', 'frame', 'worker']) said(made.channels[0], which);
  // Fields, not the object: it is made in the page's realm, not this one.
  const { ok, saw } = await ran;
  assert.equal(ok, true);
  assert.deepEqual(Object.keys(JSON.parse(saw)), ['page', 'frame', 'worker']);
});

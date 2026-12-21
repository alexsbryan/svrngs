// What a page's stand-in owes the page, each debt by name, and the one
// settle every stand-in here waits on: the home page's twin (twin.mjs),
// the phone's page (again.test.mjs `phone`), a carried app's page
// (carried.test.mjs `open`), a link's dial (join.test.mjs), the group's
// page on a phone (group-page.test.mjs), a one-use open's page
// (session-open.test.mjs) and House rules (apps/house-rules/house-page.test.mjs).
// Settled is one hop with nothing owed; what the page waits on the clock
// for is not owed, and a law waits for that itself.

import { readFileSync } from 'node:fs';

// One hop of the loop: every microtask queued before it has run. An
// immediate, never a timer, so a law holding the clock (again.test.mjs
// `clock`, node:test's mock timers) holds neither this nor the effects run
// on it.
export const hop = () => new Promise((resolve) => setImmediate(resolve));
// A hang guard, never the condition: a page still owed something this many
// hops on loops, and `settle` fails naming what it is owed. The most an
// honest settle took in `node web/tests/run.mjs unit` was 35 hops
// (2026-11-30). An import() a page asks through a loader hook (dial.js
// `wasm` through layout.mjs and phone-core.mjs) is owed nothing and costs
// no hop: on the Node .nvmrc names this thread blocks until the hook's
// thread answers (node:internal/modules/esm/loader
// `#resolveAndMaybeBlockOnLoaderThread`), so a hook made to take 25 ms
// answered before the next immediate on v24.22.3, where v20.20.2 and
// v23.11.1 hopped about 1,900 times, and a cold Linux run once 4,000 to
// 6,600 (af7bd697).
export const HOPS = 10_000;
// An older Node hops while an import is in flight, which nothing here owes,
// so a settle there could call a page at rest mid-import: refused, by name.
const NODE = readFileSync(new URL('../../../.nvmrc', import.meta.url), 'utf8').trim();
// The timer a stand-in wraps, kept on its wrapper.
const UNDER = Symbol('the timer under the twin');

/**
 * A ledger of what is owed a page: `owe(what)` adds a debt and answers the
 * way to pay it; `settle(between)` hops until, after a hop and `between`
 * run after it, nothing is owed, or fails at HOPS naming each debt.
 */
export function ledger() {
  if (Number(process.versions.node.split('.')[0]) < Number(NODE))
    throw new Error(
      `could-not-judge: Node ${process.version} hops while an import is in flight; settle needs Node ${NODE} (.nvmrc)`,
    );
  const owed = new Set();
  const owe = (what) => {
    const debt = { what };
    owed.add(debt);
    return () => owed.delete(debt);
  };
  const settle = async (between = () => {}) => {
    for (let hops = 0; hops < HOPS; hops++) {
      await hop();
      between();
      if (!owed.size) return;
    }
    const waits = [...owed].map((debt) => debt.what).join('; ');
    throw new Error(`the page never came to rest in ${HOPS} hops, still owed: ${waits}`);
  };
  return { owe, settle };
}

/**
 * What `answer()` answers, owed as `what` until given. An answer a law
 * holds (a promise it has not given) is the law's to give, so it is owed
 * again only once given; from there it is the page's, and what the page
 * does with it runs in the microtasks before the next hop.
 * @template T
 * @param {(what: string) => () => void} owe
 * @param {string} what
 * @param {() => T | Promise<T>} answer
 * @returns {Promise<T>}
 */
export async function given(owe, what, answer) {
  let paid = owe(what);
  try {
    let out = answer();
    if (typeof out?.then === 'function') {
      paid();
      try {
        out = await out;
      } finally {
        paid = owe(what);
      }
    }
    return out;
  } finally {
    paid();
  }
}

/**
 * A body the page reads, owed as `what` until read.
 * @template T
 * @param {(what: string) => () => void} owe
 * @param {string} what
 * @param {() => T | Promise<T>} body
 * @returns {Promise<T>}
 */
export async function read(owe, what, body) {
  const paid = owe(what);
  try {
    return await body();
  } finally {
    paid();
  }
}

/**
 * A timer due now is the page's next turn, owed until it runs or is
 * cleared: ui/shelf.js `after` at 0 ms reads the group again so, and
 * visit.js `wait` for a Stop answered with no `ts_unix`. Due now is a wait
 * that is no number, under 1 ms or past a 32-bit int, which Node runs at
 * 1 ms. One that waits on the clock is the law's to wait for. The timers
 * wrapped are the ones on the window as the page opens, a law's held clock
 * among them (again.test.mjs `clock`), never an earlier page's stand-in.
 * Answers the wrappers, set on the window, and `close`, which clears every
 * timer the page set and has not run, as a browser does when its tab
 * closes: a page's timer on the clock (group-reading.js `later`, 5 s) must
 * not run into the next page, whose fetch the window now holds.
 * @param {(what: string) => () => void} owe
 */
export function dueNow(owe) {
  const timers = {
    set: globalThis.setTimeout[UNDER] ?? globalThis.setTimeout,
    clear: globalThis.clearTimeout[UNDER] ?? globalThis.clearTimeout,
  };
  const due = new Map();
  const waiting = new Set();
  const setTimeout = (run, wait = 0, ...args) => {
    const ms = Number(wait);
    if (ms >= 1 && ms <= 2 ** 31 - 1) {
      const id = timers.set((...given) => (waiting.delete(id), run(...given)), wait, ...args);
      waiting.add(id);
      return id;
    }
    const ran = owe('a timer the page set for its next turn');
    const id = timers.set(() => (ran(), due.delete(id), run(...args)), 0);
    due.set(id, ran);
    return id;
  };
  const clearTimeout = (id) => {
    due.get(id)?.();
    due.delete(id);
    waiting.delete(id);
    return timers.clear(id);
  };
  const close = () => [...due.keys(), ...waiting].forEach(clearTimeout);
  Object.assign(globalThis, {
    setTimeout: Object.assign(setTimeout, { [UNDER]: timers.set }),
    clearTimeout: Object.assign(clearTimeout, { [UNDER]: timers.clear }),
  });
  return { setTimeout, clearTimeout, close };
}

/**
 * Preact runs a render's effects after the next frame (vendor/hooks.js,
 * its `options.requestAnimationFrame`, the hook preact/test-utils sets):
 * here on the next hop, owed until run. Set on the page's own Preact,
 * `options` of the module its pages import, before it renders.
 * @param {{ requestAnimationFrame?: (run: () => void) => void }} options
 * @param {(what: string) => () => void} owe
 */
export function afterFrame(options, owe) {
  options.requestAnimationFrame = (run) => {
    const ran = owe("the effects of Preact's last render");
    setImmediate(() => {
      ran();
      run();
    });
  };
}

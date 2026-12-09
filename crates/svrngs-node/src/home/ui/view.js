// SPDX-License-Identifier: AGPL-3.0-or-later
// The pages' one way to draw: Preact and htm, vendored
// (web/vendor/README.md), imported here and nowhere else, each at the one
// URL its version is stamped in (web/tests/specifiers.test.mjs), since two
// URLs load Preact twice and its hooks then fail. Served at /ui/ beside
// /vendor/ on each page.
import { h, render } from '../vendor/preact.js?v=__VERSION__';
import { useEffect, useLayoutEffect, useRef, useState } from '../vendor/hooks.js?v=__VERSION__';
import htm from '../vendor/htm.js?v=__VERSION__';
import { machine } from './machine.js?v=__VERSION__';
/** @import { Core, Effect, Machine, Store } from './machine.js?v=__VERSION__' */
/** @import { ComponentChildren, TargetedEvent } from '../vendor/preact.js?v=__VERSION__' */

/**
 * What a view draws, as Preact takes it: vnodes, words, or nothing.
 * @typedef {ComponentChildren} Drawn
 */

/**
 * What a handler a view sets is handed, as Preact types it: the DOM's
 * notice, its `currentTarget` the element the handler is on.
 * @template {EventTarget} Target
 * @typedef {TargetedEvent<Target>} Targeted
 */

export const html = htm.bind(h);
export { render, useEffect, useRef, useState };

// `run` each time the page is back in front of its person, once a time: a
// tab shown again (`visibilitychange`), or, on a computer, its window
// focused again, which says no `visibilitychange` when another app only
// covered it (the Terminal a group's line was pasted in;
// crates/svrngs/tests/upgrade/journey.rs, the page left open).
/** @param {() => void} run */
export function onBack(run) {
  let away = false;
  // Away once the window loses focus or the tab is hidden; back on either's return.
  const seen = (/** @type {Event} */ event) => {
    const back = away;
    away = event.type === 'blur' || document.visibilityState !== 'visible';
    if (back && !away) run();
  };
  document.addEventListener('visibilitychange', seen);
  for (const type of ['focus', 'blur']) window.addEventListener(type, seen);
}

// How often a page in view reads again (`whileShown`), so a door lit
// "answered just now" (group-screen.js) still is: each read gives every
// lender ANSWER_WITHIN, 3 s, to answer (node.rs), well inside this.
const AGAIN_EVERY = 10_000;

// `run` each AGAIN_EVERY while the tab is visible, as a page left open
// learns of a lender gone to sleep no other way. A hidden tab reads
// nothing: nobody sees it, and onBack reads as it is shown again.
/** @param {() => void} run */
export function whileShown(run) {
  setInterval(() => {
    if (document.visibilityState === 'visible') return run();
    globalThis.__trace?.('VIEW: the tab is hidden, so nothing is read again');
  }, AGAIN_EVERY);
}

// A machine's state (ui/machine.js), the view drawn again on each change.
// `useSyncExternalStore` is preact/compat's alone, so it is `useState` with
// the subscription in `useLayoutEffect`, read again as it subscribes, so a
// change between the draw and the subscription is not missed.
/**
 * @template State
 * @template Message
 * @param {Store<State, Message>} store
 * @returns {State}
 */
export function useStore(store) {
  const [state, set] = useState(store.get);
  useLayoutEffect(() => {
    set(store.get());
    return store.subscribe(() => set(store.get()));
  }, [store]);
  return state;
}

// A machine of a part's own, made once as the part is mounted, by
// ui/machine.js `machine` from the same four: its state and its
// `dispatch`. What a later draw hands it is not read.
/**
 * @template {Core} State
 * @template {{ type: string, why?: string }} Message
 * @template {Effect} E
 * @param {string} name
 * @param {Machine<State, Message, E>} made
 * @param {NoInfer<State>} state
 * @param {E[]} [first]
 * @returns {[State, Store<State, Message>['dispatch']]}
 */
export function useMachine(name, made, state, first) {
  const [store] = useState(() => machine(name, made, state, first));
  return [useStore(store), store.dispatch];
}

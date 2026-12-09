// SPDX-License-Identifier: AGPL-3.0-or-later
// The shelf apps' kit: the shelf brings it beside each app as kit.js, as it brings look.css (crates/svrngs-node/build.rs).
// Copy it beside your own index.js: `import { el, reader, writer } from './kit.js'`. Plain DOM, no framework.

const ACTS = 'svrngs/acts';
const UNANSWERED = 'svrngs on this computer isn’t answering';
// One page, one save at a time: while it is under way, a look for changes waits, so it never draws the page from before.
let saving = false;

/** Each step at debug in the console, never on the page (AGENTS.md 1). */
const trace = (name, what, fields = {}) => console.debug(`${name}:`, what, JSON.stringify(fields));
/** Words from svrngs, ended by one full stop. */
const sentence = (words) => `${String(words).replace(/\.$/, '')}.`;

/** An element `tag` holding `text`, then `kids`. */
export const el = (tag, text, ...kids) => {
  const e = document.createElement(tag);
  e.append(text ?? '', ...kids);
  return e;
};

/** A button saying `text` that does `act`; never a form's submit. */
export const button = (text, act) =>
  Object.assign(el('button', text), { type: 'button', onclick: act });

/** An input labelled by `words`, with the properties `input` gives it; its id is its name unless `input` gives one. */
export const field = (words, input) =>
  el('label', words, Object.assign(el('input'), { id: input.name, ...input }));

/** A form: each of `fields` on a line (a fieldset as it is), then a button saying `label`. */
export function form(fields, label, submit) {
  const line = (f) => (f.localName === 'fieldset' ? f : el('p', '', f));
  const f = el('form', '', ...fields.map(line), el('button', label));
  f.onsubmit = (e) => {
    e.preventDefault();
    submit(new FormData(f), f);
  };
  return f;
}

/**
 * The page's read of its app's entries, `read()`. `read(true)` looks for someone else's change: drawn only when they
 * changed, and never while `filling()` or a save is under way. A read that fails puts the page down to the app's
 * `name` and why `words` can't be read, so nothing from before is offered as current, and the next read draws anew.
 */
export function reader({ name, words, filling = () => false, onRead }) {
  let asked = 0;
  let drawn = null;
  const down = (why) => {
    drawn = null;
    const said = Object.assign(el('p', `${words} can’t be read just now: ${why}`), {
      role: 'status',
    });
    document.getElementById('app').replaceChildren(el('h1', name), said);
  };
  return async function read(again = false) {
    if (again && (saving || filling())) return;
    const n = ++asked;
    const r = await fetch(ACTS).catch(
      (e) => (trace(name, 'svrngs/acts not reached', { error: String(e) }), null),
    );
    if (n !== asked) return;
    if (r === null) return down(`${UNANSWERED}. This page will try again by itself.`);
    // A body that is not JSON is said as that, never read as nothing written.
    const got = await r
      .json()
      .catch(
        (e) => (
          trace(name, 'the answer is not JSON', { status: r.status, error: String(e) }),
          null
        ),
      );
    trace(name, 'svrngs/acts answered', { status: r.status, ops: got?.ops?.length ?? null });
    if (n !== asked) return;
    if (!r.ok)
      return down(sentence(got?.words ?? got?.error ?? `this computer answered ${r.status}`));
    if (!Array.isArray(got?.ops))
      return down(`this computer answered in a way ${name} can’t read.`);
    const text = JSON.stringify(got);
    if (again && (saving || filling() || text === drawn)) return;
    drawn = text;
    return onRead(got);
  };
}

/**
 * The page's writes, `write(bodies, reset)`: each body sent in turn, then `reset()` and `onSaved()`, or why not said
 * in `said`, a status line the page places.
 */
export function writer({ name, onSaved }) {
  const said = Object.assign(el('p'), { id: 'said', role: 'status' });
  const write = async (bodies, reset) => {
    if (saving) return;
    saving = true;
    said.textContent = 'Saving…';
    let written = 0;
    try {
      for (const body of bodies) {
        const w = await fetch(ACTS, {
          method: 'POST',
          headers: { 'content-type': 'application/json' },
          body: JSON.stringify(body),
        }).catch(
          (e) => (trace(name, 'not written: svrngs not reached', { error: String(e) }), null),
        );
        const first = written ? 'Only part was saved' : 'That isn’t saved';
        // A write that reaches nothing wrote nothing; what was filled in stays, to press again.
        if (w === null) {
          said.textContent = `${first}: ${UNANSWERED}, so nothing reached your group. Press again in a moment.`;
          return;
        }
        const answer = await w.json().catch(() => ({}));
        trace(name, 'written or refused', { status: w.status, error: answer.error ?? null });
        if (!w.ok) {
          said.textContent = `${first}: ${sentence(answer.words ?? answer.error ?? `this computer answered ${w.status}`)}`;
          if (written) await onSaved();
          return;
        }
        written++;
      }
      reset?.();
      said.textContent = 'Saved.';
      await onSaved();
    } finally {
      saving = false;
      // A read after the write that failed put the page down; what the write said stays, so "Saved." isn't lost.
      if (!said.isConnected) document.getElementById('app').append(said);
    }
  };
  return { said, write };
}

/** `look()` every `ms` while the tab is in view: a hidden tab asks nothing. */
export const poll = (look, ms) =>
  setInterval(() => {
    if (!document.hidden) void look();
  }, ms);

// SPDX-License-Identifier: AGPL-3.0-or-later
// What a library lends the group through a link (svrn-docs
// LENDING_CLUB_BORROW.md): the link pasted once on this phone, kept for
// the group in the page's own store, never its record (store.js
// `keepBorrow`), and each lend it names opened from #borrow. The open is
// a guest's in shape (visit.js `call`): signed with the link's key, to a
// holder whose bytes the lend's worker dials as, since the library's door
// takes no holder's link for a key it lists; it is let in as nobody.
import { useEffect, html } from '../ui/view.js?v=__VERSION__';
import { go, no } from '../ui/machine.js?v=__VERSION__';
import { Field } from '../ui/parts.js?v=__VERSION__';
import * as store from '../store.js?v=__VERSION__';
import { wasm } from './dial.js?v=__VERSION__';
import { PASS_LIFE, handing } from './hand.js?v=__VERSION__';
/** @import { Borrowed } from '../store.js?v=__VERSION__' */
/** @import { Io, Step, Takes } from '../ui/machine.js?v=__VERSION__' */
/** @import { Drawn } from '../ui/view.js?v=__VERSION__' */
/** @import { Lent } from './enter.js?v=__VERSION__' */
/** @import { Message as PageMessage, Props, State } from './page.js?v=__VERSION__' */

/**
 * The fields this flow owns (`owns`): the links kept for the group, the
 * link being typed, and why the last paste or open did not go.
 * @typedef {{ borrowed?: Borrowed[], borrowing?: string, unborrowed?: string }} Fields
 */

/**
 * The messages this flow takes.
 * @typedef {{ type: 'read borrows' }
 *   | { type: 'borrows', rows: Borrowed[], said?: string }
 *   | { type: 'typed', field: 'borrowing', value: string }
 *   | { type: 'borrow' }
 *   | { type: 'unborrow', label: string }
 *   | { type: 'open borrowed', label: string }} Message
 */

/**
 * The effects its steps answer, each for the group held.
 * @typedef {{ run: 'borrows', group: string, failed: string }
 *   | { run: 'keep borrow', group: string, link: string, failed: string }
 *   | { run: 'unborrow', group: string, label: string, failed: string }
 *   | { run: 'open borrowed', group: string, label: string, failed: string }} Effect
 */

export const owns = ['borrowed', 'borrowing', 'unborrowed'];

/**
 * Each take once a group is held, else refused.
 * @template M
 * @param {(s: State, m: M, group: string) => Step<State, Effect>} listener
 * @returns {(s: State, m: M) => Step<State, Effect>}
 */
const held = (listener) => (state, message) =>
  state.group ? listener(state, message, state.group.id) : no(state, 'no group is held');

/** @type {Takes<State, Message, Effect>} */
export const takes = {
  'read borrows': held((state, _, group) =>
    go(state, {}, {}, { run: 'borrows', group, failed: 'failed' }),
  ),
  borrows: (state, { rows, said = '' }) =>
    go(state, {}, { borrowed: rows, unborrowed: said, borrowing: said ? state.borrowing : '' }),
  'typed borrowing': (state, { value }) => go(state, {}, { borrowing: value }),
  borrow: held((state, _, group) =>
    go(state, {}, {}, { run: 'keep borrow', group, link: state.borrowing ?? '', failed: 'failed' }),
  ),
  unborrow: held((state, { label }, group) =>
    go(state, {}, {}, { run: 'unborrow', group, label, failed: 'failed' }),
  ),
  'open borrowed': held((state, { label }, group) =>
    go(state, {}, { unborrowed: '' }, { run: 'open borrowed', group, label, failed: 'failed' }),
  ),
};

// The page's edge: each link read, kept, taken off or opened here, never
// sent anywhere but to its library as the passes it signs.
/**
 * The rows kept for `group`, and `said` beside them.
 * @param {string} group
 * @param {string} [said]
 * @returns {Promise<PageMessage>}
 */
const reread = async (group, said) => ({
  type: 'borrows',
  rows: await store.borrowsOf(group),
  said,
});

/**
 * `link` kept for `group` when it is a library's; else why not.
 * @param {string} group
 * @param {string} link
 */
async function keeping(group, link) {
  const read = (await wasm()).borrow_of(link.trim());
  if (!read)
    return reread(group, 'That is not a library’s link. A library’s link starts svrngs://borrow/.');
  const { label, lend, issuer, from, to } = JSON.parse(read);
  await store.keepBorrow(group, { label, lend, issuer, from, to }, link.trim());
  return reread(group);
}

/**
 * The lend `label` names opened as its link's key signs, until a minute
 * short of the longest its library takes (borrow.rs `LINK_PASS_FOR`), for
 * a clock a minute ahead.
 * @param {string} group
 * @param {string} label
 * @returns {Promise<PageMessage>}
 */
async function opening(group, label) {
  const core = await wasm();
  const link = await store.borrowLink(group, label);
  const read = JSON.parse(/** @type {string} */ (core.borrow_of(link)));
  const lend = /** @type {Lent} */ (
    /** @type {unknown} */ ({
      label,
      key: read.issuer,
      relay: null,
      name: read.lend,
      kind: read.lend,
      person: read.from,
      version: null,
    })
  );
  const until = Math.floor(Date.now() / 1000) + PASS_LIFE - 60;
  const hand = { group: { token: read.token }, lent: [lend], unanswered: [], label };
  const message = await handing(hand, core.borrow_key(link), until);
  return message.type === 'handed'
    ? { type: 'borrows', rows: await store.borrowsOf(group) }
    : { type: 'borrows', rows: await store.borrowsOf(group), said: message.said };
}

/** @type {Io<Effect, PageMessage>} */
export const io = {
  borrows: ({ group }) => reread(group),
  'keep borrow': ({ group, link }) => keeping(group, link),
  unborrow: ({ group, label }) => store.unborrow(group, label).then(() => reread(group)),
  'open borrowed': ({ group, label }) => opening(group, label),
};

// #borrow: each lend a library's link kept here opens, described by what
// the link says, with Open and Remove; then the box a link is pasted in.
/** @param {Props} props */
function Borrows({ s: state, send }) {
  const id = state.group?.id;
  useEffect(() => {
    if (id) send({ type: 'read borrows' });
  }, [id]);
  if (!id) return null;
  const rows = (state.borrowed ?? []).map((row) => {
    const said = `${row.lend}, lent to “${row.to}” by “${row.from}”.`;
    const open = () => send({ type: 'open borrowed', label: row.label });
    const remove = () => send({ type: 'unborrow', label: row.label });
    return html`<li key=${row.label}>
      <span id=${`borrowed-${row.label}`}>${said}</span>
      <button type="button" aria-describedby=${`borrowed-${row.label}`} onClick=${open}>Open ${row.lend}</button>
      <button type="button" aria-label=${`Remove ${row.lend}, lent to ${row.to}`} onClick=${remove}>Remove</button>
    </li>`;
  });
  const submit = (/** @type {Event} */ event) => {
    event.preventDefault();
    send({ type: 'borrow' });
  };
  const words = 'A link a library sent your group:';
  const attrs = { autocomplete: 'off', required: true, 'aria-describedby': 'unborrowed' };
  const field = Field({ id: 'borrowing', words, value: state.borrowing, attrs, send });
  return html`
    <section id="borrow">
      ${rows.length > 0 && html`<h2>Lent to your group</h2><ul>${rows}</ul>`}
      <form onSubmit=${submit}>${field} <button>Add</button></form>
      <p id="unborrowed" class="bad">${state.unborrowed}</p>
    </section>
  `;
}

/** @type {Record<string, (props: Props) => Drawn>} */
export const view = { borrow: Borrows };

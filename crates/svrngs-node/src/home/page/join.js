// SPDX-License-Identifier: AGPL-3.0-or-later
// JOIN, the machine of "Join a group from a link" (join-form.js
// `JoinForm`): a group joined from a link someone sent, by the svrngs
// running here as `svrngs join` joins. Each link typed is asked of the
// computer that sent it, what it is for, each ask counted, so an older
// answer is refused by name (`late`) and a slow answer never names a link
// typed over. The answer is said on the button before it is pressed, and
// the name box hidden when the link names whom it joins as. Pressed, a
// second press is refused while it joins; joined, HOME says so and reads
// the groups again (its `again`, with `?joined=`), and the form is empty
// again; a refusal is said below, in place of the last. A library's link
// (borrow.rs `PREFIX`) is kept as it is pasted, nothing asked: what it opens
// is said below, and HOME reads again, so BORROWED lists it.
import { ask, assertNever, go, late, no, reads } from '../ui/machine.js?v=__VERSION__';
import { again, get, post, refusal, sent } from './routes.js?v=__VERSION__';
/** @import { Machine } from '../ui/machine.js?v=__VERSION__' */
/** @import * as HOME from './home-reading.js?v=__VERSION__' */

/**
 * What a link is for, as the computer that sent it says (home.rs
 * `asked`): the group's name, and whom it joins as, `null` when the
 * person names themselves, and the invitation that was checked.
 * @typedef {[group: string, person: string | null, invitation: string]} For
 */

/**
 * The form's state: where its join is, the link and name typed, what the
 * link is for once asked, and what is said below.
 * @typedef {object} State
 * @property {{ join: 'typing' | 'checking' | 'checked' | 'refused' | 'joining' | 'waiting' | 'keeping' }} at
 * @property {Record<string, number>} [asked]
 * @property {string} link
 * @property {string} person
 * @property {For} [for]
 * @property {string} why
 * @property {[id: string, name: string][]} [held] the groups held here a refusal names, to open (home.rs `opening`)
 */

/**
 * The messages the form takes: a link or a name typed; ask `n` of the
 * link answered, or refused, with why; Join pressed; the group joined, or
 * not, with why.
 * @typedef {{ type: 'typed', field: 'link' | 'person', value: string }
 *   | { type: 'checked', n: number, for: For, why: string }
 *   | { type: 'refused', n: number, why: string, groups?: [string, string][] }
 *   | { type: 'kept', row: Borrowed, why: string }
 *   | { type: 'join' }
 *   | { type: 'joined', why: string }
 *   | { type: 'waiting', link: string, person: string, why: string }
 *   | { type: 'unjoined', why: string }} Message
 */

/**
 * The effects its step answers: ask `n` of what `link` is for, and the
 * group joined from it.
 * @typedef {{ run: 'check', link: string, n: number, failed: 'refused' }
 *   | { run: 'join' | 'wait', link: string, person: string, failed: 'unjoined' }
 *   | { run: 'keep', link: string, failed: 'unjoined' }} Effect
 */

/**
 * A library's link kept here, as home.rs `row` says it: the lend's label,
 * its name, the library's and the group's, as the link names them, and
 * what is said in place of opening it once its library stopped it.
 * @typedef {[label: string, lend: string, from: string, to: string, stopped: string | null]} Borrowed
 */

// What a kept link opens, in its own names, said as the link's claim.
/** @param {Borrowed} row */
export const lent = ([, lend, from, to]) => `${lend}, lent to “${to}” by “${from}”.`;

// The form as the page draws it first, and again once a join is done.
/** @type {State} */
export const FIRST = {
  at: { join: 'typing' },
  link: '',
  person: '',
  for: undefined,
  why: '',
  held: [],
};

// Whom the join names: the link's own person, else the name typed.
/** @param {State} state */
export const who = (state) => state.for?.[1] ?? state.person.trim();

// How soon a join held as an ask (423, home.rs `not_joined`) is posted again: it joins a few seconds after its Let in.
const ASK_AGAIN = 5000;

// The join posted: joined, HOME told; held as an ask, said with its code, to post again; else refused.
/** @param {HOME.PlaceProps['home']} home @returns {(asked: { link: string, person: string }) => Promise<Message>} */
const joining =
  (home) =>
  ({ link, person }) =>
    sent('/join', { link, person }).then(({ response, answer }) => {
      if (response.status === 423) {
        return { type: 'waiting', link, person, why: `${answer.error} Keep this page open.` };
      }
      if (!response.ok) throw refusal(response, answer);
      // The group joined, as whom, `null` when it was in already, and why
      // its folder could not be made, `null` when it was (home.rs `join`).
      const [joined, joinedAs, unplaced] = /** @type {[string, string | null, string | null]} */ (
        answer
      );
      home({ type: 'again', q: { joined, person: joinedAs, unplaced } });
      return { type: 'joined', why: 'said, the groups read again' };
    });

// Whether Join was pressed and its join is not answered yet, or is held as an ask.
/** @param {State} state */
export const pressed = (state) => state.at.join === 'joining' || state.at.join === 'waiting';

// A join held as an ask, said, and posted again (`wait`); one answered after its link was typed over is refused.
/** @param {State} state @param {Extract<Message, { type: 'waiting' }>} message */
const held = (state, { link, person, why }) => {
  const wait = /** @satisfies {Effect} */ ({ run: 'wait', link, person, failed: 'unjoined' });
  if (!pressed(state)) return no(state, 'a held join answered after its link was typed over');
  return go(state, { join: 'waiting' }, { why }, wait);
};

/**
 * @param {HOME.PlaceProps['home']} home
 * @returns {Machine<State, Message, Effect>}
 */
export const JOIN = (home) => ({
  states: { join: ['typing', 'checking', 'checked', 'refused', 'joining', 'waiting', 'keeping'] },
  io: {
    // A refusal naming groups held here (already in, an ended address) keeps them, for the form to link.
    check: ({ link, n }) =>
      get(`/join?${new URLSearchParams({ link })}`).then(
        ([group, person, invitation = link]) => ({
          type: 'checked',
          n,
          for: [group, person, invitation],
          why: group,
        }),
        (error) => ({ type: 'refused', n, why: error.message, groups: error.groups }),
      ),
    join: joining(home),
    wait: (asked) =>
      new Promise((resolve) => setTimeout(resolve, ASK_AGAIN)).then(() => joining(home)(asked)),
    keep: ({ link }) =>
      post('/join', { link }).then(
        again(home, (row) => ({ type: 'kept', row, why: 'kept, the groups read again' })),
      ),
  },
  // An answer to an ask older than the last is refused by name, before any
  // case takes it.
  step: (state, message) => {
    const old =
      message.type === 'checked' || message.type === 'refused'
        ? late(state, 'link', message.n)
        : '';
    if (old) return no(state, old);
    switch (message.type) {
      case 'typed': {
        if (message.field === 'person') return go(state, {}, { person: message.value });
        const link = message.value.trim();
        const [asked, serial] = ask(state, 'link');
        if (link.startsWith('svrngs://borrow/'))
          return go(
            state,
            { join: 'keeping' },
            { link, asked, for: undefined, why: 'Keeping the link on this computer…' },
            { run: 'keep', link, failed: 'unjoined' },
          );
        return go(
          state,
          { join: 'checking' },
          {
            link: message.value,
            asked,
            for: undefined,
            held: [],
            why: 'Asking the computer that sent it what it is for…',
          },
          { run: 'check', link: message.value, n: serial, failed: 'refused' },
        );
      }
      case 'checked':
        return go(state, { join: 'checked' }, { for: message.for, why: '' });
      case 'refused':
        return go(
          state,
          { join: 'refused' },
          { for: undefined, why: message.why, held: message.groups },
        );
      case 'join':
        if (pressed(state)) return no(state, 'a join is under way, and is answered first');
        if (!state.for) return no(state, 'no link is asked of yet');
        return go(
          state,
          { join: 'joining' },
          {},
          { run: 'join', link: state.for[2], person: who(state), failed: 'unjoined' },
        );
      case 'joined':
        return go(state, FIRST.at, FIRST);
      case 'waiting':
        return held(state, message);
      case 'kept': {
        const [, lend, , to, stopped] = message.row;
        const why = `${lent(message.row)} Open it below. Anyone with the link can use ${lend} as “${to}”: pass it only to your group.`;
        return go(state, FIRST.at, { ...FIRST, why: stopped ?? why });
      }
      case 'unjoined':
        return go(state, { join: 'refused' }, { why: message.why });
      default:
        return assertNever(state, message, 'joining');
    }
  },
});

// The links kept here, as the answer to ask `serial` of the list.
/** @param {number} serial */
const answered = (serial) => (/** @type {Borrowed[]} */ rows) => ({
  type: /** @type {const} */ ('answered'),
  n: serial,
  rows,
  why: `${rows.length} kept`,
});

// The list read, or read again; its answer clears why a link was not removed.
const listed = reads({
  region: 'borrowed',
  start: 'read',
  reading: 'reading',
  done: 'answered',
  at: 'read',
  fields: ['rows', 'unremoved'],
  taker: 'what a library lent',
});

/**
 * The list's state: where its read is, the links kept here, why they
 * could not be read, and why one was not removed, until the list is read.
 * @typedef {{ at: { borrowed: 'reading' | 'read' | 'unread' }, asked?: Record<string, number>, rows?: Borrowed[], why?: string, unremoved?: string }} Kept
 */

/**
 * BORROWED, the machine of "Lent to your group" (join-form.js `Lent`): the
 * links kept here, read by `GET /join` with no link (home.rs `borrowed`),
 * each read counted, so an older answer is refused by name. Remove on a
 * row takes its link off this computer (`POST /join {remove}`), answered
 * as a read is, with the links left.
 * @type {Machine<Kept, { type: 'read' } | { type: 'remove', label: string } | { type: 'answered', n: number, rows: Borrowed[], why: string } | { type: 'unread' | 'unremoved', n: number, why: string }, { run: 'read', n: number, failed: 'unread' } | { run: 'remove', label: string, n: number, failed: 'unremoved' }>}
 */
export const BORROWED = {
  states: { borrowed: ['reading', 'read', 'unread'] },
  io: {
    read: ({ n }) => get('/join').then(answered(n)),
    remove: ({ label, n }) => post('/join', { remove: label }).then(answered(n)),
  },
  step: (state, message) => {
    if (message.type === 'unremoved') return go(state, {}, { unremoved: message.why });
    if (message.type !== 'remove') return listed(state, message);
    const [asked, serial] = ask(state, 'borrowed');
    const removing = { run: 'remove', label: message.label, n: serial, failed: 'unremoved' };
    return go(state, {}, { asked }, removing);
  },
};

// SPDX-License-Identifier: AGPL-3.0-or-later
// CHANGE, the machine of a lend's row in "What you lend" (lent-row.js
// `Lent`): how many it lets in at once, its person's choice, a number or
// everyone in their groups, set or cleared; signing people in with svrngs
// turned on; its audience, the groups that can open it, by their stable
// ids; or its lending stopped. The door takes a change at its next
// request. A second press while one change is under way is refused. A
// change is answered by HOME's `again`, the groups and the list read
// again, and the typed number and what was said are cleared with it; a stop
// by HOME opening This computer, as the lend's page has gone. Why a
// change or the number is refused is said once, beside the buttons, the
// last in place of the one before.
import { assertNever, go, no } from '../ui/machine.js?v=__VERSION__';
import { again, post } from './routes.js?v=__VERSION__';
import { chosen } from './group-choice.js?v=__VERSION__';
import { endAt, nextAt } from '../question.js?v=__VERSION__';

// Why a group's computers at once typed is refused.
const HOW_MANY = 'Say how many computers: 1 or more, or none for no limit.';
const ALLOWANCE = 'Say how much each person may use: more than 0. The limit stays as it was.';
/** @import { Machine, Step } from '../ui/machine.js?v=__VERSION__' */
/** @import * as HOME from './home-reading.js?v=__VERSION__' */

/**
 * The app form's fill, the one time signing people in is turned on
 * (home.rs `change`).
 * @typedef {{ issuer: string, client_id: string, client_secret: string | null, deviations: string }} Signed
 */

/**
 * What Keep sharing it approves: what its line showed answering, by the
 * token it was listed with, and the first process shown, if one.
 * @typedef {{ token: string, pid?: number, start?: number }} Shown
 */

/**
 * A change of a lend: how many it lets in at once, a number or everyone
 * (`null`); its audience, the group ids that can open it; or its lending
 * stopped; or the account apps read it through, its name and password
 * typed on this row and sent once, to this computer alone, or the key
 * pasted there, or a header svrngs adds to each request, an empty value
 * stopping it; or whether it is for programs; or its lender's yes to the
 * sends apps lack (`'sends'`); or a group's borrow link
 * made, stopped, or both, by the group's name, the library's for a link,
 * and whether the one before is stopped, and how many of the group's
 * computers at once (lent-borrow.js). An audience-only change preserves
 * every other setting (SCOPE_PARALLEL.md, `POST /lent`).
 * Or its lender using it until a Unix second, until done, or done (`null`).
 * Or the lend whose set it goes with, or alone (`null`).
 * Or its end, a Unix second or none (`null`), and whether each person's amounts start again with it.
 * @typedef {{ limit: number | null } | { groups: string[] } | 'stop' | 'sends' | { with: string | null }
 *   | { mine: { at: number } | 'done' | null }
 *   | { readers: { name: string, password: string } } | { key: string }
 *   | { display: string | null }
 *   | { header: { name: string, value: string } } | { 'for-programs': boolean }
 *   | { borrow: [string, string | null, boolean] } | { 'at-once': [string, number | null] }
 *   | { allowance: [import('../question.js?v=__VERSION__').Measure, number | null] }
 *   | { reset: import('../question.js?v=__VERSION__').Measure }
 *   | { ends: [number | null, boolean] }
 *   | { condition: [string, import('../question.js?v=__VERSION__').Bound | null] }} To
 */

/**
 * What a group's borrow link changed answers (home.rs `borrowing`): the
 * group, whether its link before was stopped, the answers that ended, when
 * counted, and the link made, if one was.
 * @typedef {{ to: string, stop: boolean, stopped: number | null, link: string | null }} Borrowed
 */

/**
 * A lend's row's state: its fields, and the computers at once typed on
 * each borrowing group's line, by the group's name.
 * @typedef {Fields & { [field: `limit ${string}`]: string | undefined;
 *   [field: `how ${string}` | `when ${string}` | `allowance ${string}`]: string | undefined }} State
 */

/**
 * A lend's row's fields: where its change is, the number typed, the group
 * ids chosen, what was last said, and the app form's fill, once.
 * @typedef {object} Fields
 * @property {{ change: 'idle' | 'changing' | 'refused' }} at
 * @property {Record<string, number>} [asked]
 * @property {string} said
 * @property {string} [many]
 * @property {string} [display]
 * @property {string} [displayError]
 * @property {string} [with] the lend chosen to bundle with, before Bundle is pressed
 * @property {string} [account]
 * @property {string} [password]
 * @property {string} [header]
 * @property {string} [secret]
 * @property {string[]} groups
 * @property {Signed} [shown]
 * @property {string} [group] the group's name typed for a borrow link
 * @property {string} [library] the library's, kept for each link after
 * @property {Partial<Borrowed>} [borrowed] what its last borrow change answered
 * @property {string} [until] the time typed for I'm using it, as `<input type=time>` gives it
 * @property {string} [ends] the end picked, before its button is pressed (question.js `endAt`)
 * @property {{ words: string, to: To }} [asking] a change the node asked about first
 */

/**
 * The messages a row takes: a number typed, in the Field, which names no
 * field here; a group ticked or unticked, by its stable id; a change
 * pressed; the audience saved; Sign people in pressed; Let in this many
 * pressed, with the number; the change made, signing on, or refused, with
 * why.
 * @typedef {{ type: 'typed', field?: string, value: string }
 *   | { type: 'choose', id: string, on: boolean }
 *   | { type: 'at-once', to: string, value: string }
 *   | { type: 'change', to: To }
 *   | { type: 'hour' }
 *   | { type: 'until' }
 *   | { type: 'ends', again: boolean }
 *   | { type: 'ask', words: string, to: To }
 *   | { type: 'pause', to: To }
 *   | { type: 'audience' }
 *   | { type: 'sign' }
 *   | { type: 'many', value: string }
 *   | { type: 'allowance', measure: import('../question.js?v=__VERSION__').Measure, value: string, per: number }
 *   | { type: 'approve', shown: Shown }
 *   | { type: 'changed', why: string, answer?: Partial<Borrowed> }
 *   | { type: 'signed', c: Signed, why: string }
 *   | { type: 'display-refused' | 'refused', why: string }} Message
 */

/**
 * The effects a row's step answers: the change posted, and signing on.
 * @typedef {{ run: 'change', to: To, yes?: boolean, failed: 'refused' | 'display-refused' }
 *   | { run: 'sign', failed: 'refused' }
 *   | { run: 'approve', shown: Shown, failed: 'refused' }} Effect
 */

// What a change made clears: the typed fields, the password among them, and
// what was said.
const CLEARED = {
  display: undefined,
  displayError: undefined,
  group: undefined,
  many: undefined,
  account: undefined,
  password: undefined,
  header: undefined,
  secret: undefined,
  until: undefined,
  ends: undefined,
  asking: undefined,
  said: '',
};

// The change asked, `effect` run, unless one is under way.
/**
 * @param {State} state
 * @param {Effect} effect
 * @returns {Step<State, Effect>}
 */
const changing = (state, effect) => {
  if (state.at.change === 'changing')
    return no(state, 'a change is under way, and is answered first');
  return go(state, { change: 'changing' }, {}, effect);
};

// The lend changed `to` what the person asked, unless one is under way.
/**
 * @param {State} state
 * @param {To} to
 */
const change = (state, to) => {
  const failed = typeof to === 'object' && 'display' in to ? 'display-refused' : 'refused';
  return changing(state, { run: 'change', to, failed });
};

// A change made, said with `why` it changed and its answer, once HOME is
// told to read again (routes.js `again`).
/**
 * @param {string} why
 * @returns {(answer: Partial<Borrowed>) => Message}
 */
const changed = (why) => (answer) => ({ type: 'changed', why, answer });

/**
 * @param {string} lend
 * @param {HOME.PlaceProps['home']} home
 * @returns {Machine<State, Message, Effect>}
 */
export const CHANGE = (lend, home) => ({
  states: { change: ['idle', 'changing', 'refused'] },
  io: {
    // A limit that would pause sharing while its lender uses it is asked
    // about first: the node's words, kept until Pause sharing (home.rs `change`).
    change: ({ to, yes }) =>
      post('/lent', { lend, to, yes }).then((answer) => {
        if (typeof answer?.confirm === 'string') return { type: 'ask', words: answer.confirm, to };
        if (to !== 'stop') return again(home, changed('the groups read again'))(answer);
        // Stopped, its page has nothing left to show: HOME opens This
        // computer, which says so once (home-page.js `SAID`, `?unlent=`;
        // `?stopped` is Remove access's answer, home.rs `reaching`).
        home({ type: 'again', q: { view: 'computer', unlent: lend } });
        return changed('stopped, This computer opened')(answer);
      }),
    // Keep sharing it: what answers now approved only as it was listed, by
    // its token, with the process shown and its start (SHARE_BINDING §5.4),
    // and nothing else of it changed. A pid and start left undefined are
    // left out of the JSON, so with no process shown the token goes alone.
    approve: ({ shown }) =>
      post(`/v1/lends/${lend}/approve`, shown).then(again(home, changed('what answers approved'))),
    sign: () =>
      post('/lent', { lend, to: 'sign-in' }).then((signIn) => ({
        type: 'signed',
        c: signIn,
        why: 'its secret shown here once',
      })),
  },
  step: (state, message) => {
    switch (message.type) {
      case 'typed':
        return go(state, {}, { [message.field ?? 'many']: message.value });
      case 'at-once':
        if (!/^([1-9][0-9]*)?$/.test(message.value))
          return go(state, { change: 'refused' }, { said: ` ${HOW_MANY}` });
        return change(state, { 'at-once': [message.to, Number(message.value) || null] });
      case 'choose':
        return go(state, {}, { groups: chosen(state.groups, message) });
      case 'audience':
        return change(state, { groups: state.groups });
      case 'change':
        return change(state, message.to);
      case 'hour':
        return change(state, { mine: { at: Math.floor(Date.now() / 1000) + 3600 } });
      case 'until':
        return change(state, { mine: { at: nextAt(state.until ?? '') } });
      case 'ends':
        return change(state, { ends: [endAt(state.ends), message.again] });
      case 'ask':
        return go(state, { change: 'idle' }, { asking: { words: message.words, to: message.to } });
      case 'pause':
        return changing(state, { run: 'change', to: message.to, yes: true, failed: 'refused' });
      case 'sign':
        return changing(state, { run: 'sign', failed: 'refused' });
      case 'approve':
        return changing(state, { run: 'approve', shown: message.shown, failed: 'refused' });
      // An allowance is more than nothing: 0, blank or not a number keeps the limit, and Remove limit is its own press.
      case 'allowance': {
        const amount = Math.round(Number(message.value) * message.per);
        if (!(amount > 0)) return go(state, { change: 'refused' }, { said: ` ${ALLOWANCE}` });
        return change(state, { allowance: [message.measure, amount] });
      }
      case 'many':
        if (!/^[1-9][0-9]*$/.test(message.value))
          return go(state, { change: 'refused' }, { said: ' Say how many: 1 or more.' });
        return change(state, { limit: Number(message.value) });
      case 'changed': {
        const borrowed = message.answer?.to ? message.answer : state.borrowed;
        return go(state, { change: 'idle' }, { ...CLEARED, borrowed });
      }
      case 'signed':
        return go(state, { change: 'idle' }, { shown: message.c });
      case 'display-refused':
        return go(state, { change: 'refused' }, { displayError: message.why });
      case 'refused':
        return go(state, { change: 'refused' }, { said: ` ${message.why}` });
      default:
        return assertNever(state, message, 'a lend here');
    }
  },
});

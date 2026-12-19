// SPDX-License-Identifier: AGPL-3.0-or-later
// LEND, the machine of a program found running here (running-here.js `Found`): a
// kind svrngs knows is lent as it is, any other only once the person names
// it and says what it is; a UDP port, or a TCP one they say is, as a port. It is made to an explicit set of groups, never
// to everyone by default (SCOPE_PARALLEL.md, "Shared API shape"): with no
// group chosen the lend is refused, so joining a group later never widens
// it. The first press reviews it and lends nothing: who can use it and
// when, a line when its terms (svrngs's, and its groups' programs/<word>.txt)
// let apps send to it, and for the row's Details the paths of each and its
// groups' own rows besides, by whom, so each row kept is shown. The next,
// Yes, lend it, posts back the terms text and the review's token, so the lend
// keeps what was drawn, not the file as it is then (home.rs `lend_one`;
// CONTRACTS §6.8). A tick or a word typed lets them go, to be read again. A
// second press while one lends is refused. Once lent, HOME reads the groups
// again, so the index lists it and "What you lend" with it. Each refusal is
// said beside the button, after the ones before it, and kept there while it
// lends again; a review says its own lines in their place. A program svrngs
// ships no terms for asks one question with its review, which paths friends
// can't reach, filled with what it offers; the paths typed and a tick to save
// them as the group's terms go with Yes (can-73253e18435e).
import { assertNever, go, no } from '../ui/machine.js?v=__VERSION__';
import { groupsAgain, post } from './routes.js?v=__VERSION__';
import { chosen } from './group-choice.js?v=__VERSION__';
import { endAt } from '../question.js?v=__VERSION__';
/** @import { Home } from './group.js?v=__VERSION__' */
/** @import { Machine, Step } from '../ui/machine.js?v=__VERSION__' */
/** @import { Shown } from './running-look.js?v=__VERSION__' */

/**
 * A program found's state: where its lend is, its port, its name and what
 * it is as typed, the stable ids of the groups chosen to open it, the
 * refusals said beside its button, and the lend made.
 * @typedef {object} Fields
 * @property {{ lend: 'unlent' | 'lending' | 'lent' }} at
 * @property {Record<string, number>} [asked]
 * @property {number} port
 * @property {string} raw '' a page, else lent as a port: 'udp', or 'tcp' as chosen
 * @property {string} name
 * @property {string} kind
 * @property {string} said
 * @property {string[]} groups
 * @property {number | null} [pid] the process the look showed on the port
 * @property {number | null} [start] its start, so one that changed since is refused
 * @property {string} [terms] the text of its groups' own terms, drawn
 * @property {{ token: string } & Paths} [review] its token, and what its Details say
 * @property {Ask} [ask] its one question, where svrngs ships no terms for it
 * @property {string} [keeps] the paths typed to keep back, offered filled
 * @property {boolean} [save] its lender's yes to saving them as the group's terms
 * @property {any} [says] what its service says of itself, posted back with the yes (home.rs `lend_one`)
 * @property {Measured} [measured] what can be counted of each person, and what its service reads (lend.rs `measured`)
 * @property {string[]} [requires] the groups whose agreement its commands need as well, by id
 * @property {string} [many] how many at a time, as typed, empty for any number
 * @property {string} [until] the end picked (question.js `UNTIL`)
 * @property {boolean} [edited] whether a change invalidated the latest review, even if its reply is still on the way
 * @property {number | null} [ends] that end as an instant, fixed at the press its review read back
 * @property {Shown} [l]
 */
/** @typedef {{ can: { measure: any, unit: string, per: number }[], readings?: { reading: string, says: string, unit: string, per: number }[], conditions?: { reading: string, bound: import('../question.js?v=__VERSION__').Bound }[] }} Measured */
/** @typedef {Fields & { [field: `allowance ${string}` | `how ${string}` | `when ${string}`]: string | undefined }} State */

/**
 * The one question a program svrngs ships no terms for asks (home.rs
 * `asked_paths`, can-73253e18435e): what a group's file dropped and who
 * wrote it, the question, and the paths offered.
 * @typedef {{ question: string, reopened: string | null, kept: string }} Ask
 */

/**
 * What a review's Details say: the paths svrngs keeps back and apps may send
 * to by its terms, and its terms' other rows, with who wrote them (`by`).
 * @typedef {{ keeps: string[], sends: string[], rows?: string[], by?: string }} Paths
 */

/**
 * The messages a program found takes: its name or what it is typed; a
 * group ticked or unticked, by its stable id; Lend pressed; it lent; HOME
 * told; or the lend refused, with why.
 * @typedef {{ type: 'typed', field: 'name' | 'kind' | 'raw' | 'keeps' | 'many' | 'until' | `allowance ${string}` | `how ${string}` | `when ${string}`, value: string }
 *   | { type: 'choose', id: string, on: boolean }
 *   | { type: 'save', on: boolean }
 *   | { type: 'lend', preview?: boolean }
 *   | { type: 'lent', l: Shown, why: string }
 *   | { type: 'drawn', drawn: { terms: string, said: string, review: State['review'], ask?: Ask, says?: any, measured?: State['measured'] } }
 *   | { type: 'require', id: string, on: boolean }
 *   | { type: 'told', why: string }
 *   | { type: 'refused', why: string }} Message
 */

/**
 * The effects its step answers: the port lent, by the name and kind
 * typed, `null` where none is, to the groups chosen, by their stable ids;
 * and HOME told to read the groups again.
 * @typedef {{ run: 'lend', port: number, raw: string | null, name: string | null, kind: string | null, groups: string[], terms: string | null, pid: number | null, start: number | null, token?: string, keeps: string | null, save: boolean, says: any, limit: number | null, ends: number | null, allowances: [any, number | null][], requires: string[], failed: 'refused' }
 *   | { run: 'again', failed: 'told' }} Effect
 */

// A lend's review, let go when a word is typed or a tick changes.
const REREAD = { said: '', review: undefined, edited: true };
const UNSAID = { ...REREAD, terms: undefined, ask: undefined, keeps: undefined };
// Said where an allowance typed with a review is not one.
const NO_AMOUNT = 'Say how much each person may use: more than 0, or empty for no limit.';
// Said where how many at a time typed is no count.
const HOW_MANY = 'Say how many at a time: 1 or more, or empty for any number.';
// Said under a review whose terms let apps send to it.
const SENDS = 'Apps your friends open can also send it requests, each after that friend says yes.';

// A word typed, `null` where none is.
/** @param {string} word */
const typed = (word) => word.trim() || null;

// What a press sends: the port, as a port or a page, what was typed, `null` where nothing is, the groups ticked,
// the terms drawn and the process shown, a review's token, and the paths to keep back and the tick to save them only
// where it was asked.
/** @param {State} state @returns {Effect} */
const lending = (state) => ({
  run: 'lend',
  port: state.port,
  raw: state.raw || null,
  name: typed(state.name),
  kind: typed(state.kind),
  groups: state.groups,
  terms: state.terms ?? null,
  pid: state.pid ?? null,
  start: state.start ?? null,
  ...(state.review && { token: state.review.token }),
  keeps: state.ask ? (state.keeps ?? '') : null,
  save: Boolean(state.ask && state.save),
  ...chosenTerms(state),
  failed: 'refused',
});

/** @param {string} how @param {string} value the condition typed, none when no number is @param {number} per */
export const boundOf = (how, value, per) => {
  if (value === '') return null;
  const amount = Math.round(Number(value) * per);
  return how === 'more_than' ? { more_than: amount } : { at_least: amount };
};

// Each allowance typed with the review, in its measure's own count: empty is none set, and one not more than 0 NaN.
/** @param {State} state @returns {[any, number | null][]} */
const allowed = (state) =>
  (state.measured?.can ?? []).map(({ measure, unit, per }) => {
    const given = state[`allowance ${unit}`] ?? '';
    const amount = Math.round(Number(given) * per);
    if (given.trim() === '') return [measure, null];
    return [measure, amount > 0 ? amount : Number.NaN];
  });

// What its service said, posted back, and its lender's terms chosen with the yes.
/** @param {State} state */
const chosenTerms = (state) => ({
  says: state.says ?? null,
  limit: Number(state.many ?? '') || null,
  ends: state.ends ?? null,
  allowances: allowed(state).filter(([, amount]) => amount !== null),
  requires: state.says?.governed != null ? (state.requires ?? []) : [],
  // Its conditions, as a live lend's are typed (lent-row.js `Conditions`): in force from its first request.
  conditions: (state.measured?.readings ?? []).flatMap(({ reading, per }) => {
    const bound = boundOf(
      state[`how ${reading}`] ?? 'at_least',
      state[`when ${reading}`] ?? '',
      per,
    );
    return bound ? [{ reading, bound }] : [];
  }),
});

// A press: refused while one is under way, with no group, or with a bound typed that is none; else posted. Its end is
// this clock's at the press a review reads back, and the yes posts that one (home.rs `lend_one`).
/** @param {State} state @param {boolean} [preview] @returns {Step<State,Effect>} */
function submit(state, preview) {
  if (preview && state.review) return no(state, 'a preview never confirms a review');
  if (state.at.lend === 'lending') return no(state, 'a lend is under way, and is answered first');
  if (state.groups.length === 0)
    return go(state, {}, { said: 'Choose which groups can open this first.' });
  if (allowed(state).some(([, amount]) => Number.isNaN(amount)))
    return go(state, {}, { said: NO_AMOUNT });
  if (!/^([1-9]\d*)?$/.test(state.many ?? '')) return go(state, {}, { said: HOW_MANY });
  const ends = state.review ? state.ends : endAt(state.until);
  return go(state, { lend: 'lending' }, { ends, edited: false }, lending({ ...state, ends }));
}

/**
 * @param {Home} home
 * @returns {Machine<State, Message, Effect>}
 */
export const LEND = (home) => ({
  states: { lend: ['unlent', 'lending', 'lent'] },
  io: {
    // The effect less its own fields is what the route reads.
    lend: ({ run, failed, ...body }) =>
      post(body.token ? '/running/confirm' : '/running', body).then((lend) =>
        lend.terms === undefined
          ? { type: 'lent', l: lend, why: lend.name }
          : {
              type: 'drawn',
              drawn: {
                terms: lend.terms,
                said: [lend.said, lend.review.promise, lend.details.sends.length > 0 && SENDS]
                  .filter(Boolean)
                  .join(' '),
                review: { token: lend.token, ...lend.details },
                says: lend.says,
                measured: lend.measured,
                ...(/** @type {Ask | undefined} */ (lend.ask) && { ask: lend.ask }),
              },
            },
      ),
    again: groupsAgain(home),
  },
  step: (state, message) => {
    switch (message.type) {
      case 'typed':
        // The paths typed are posted with the next press; its review stands.
        if (message.field === 'keeps' || /^(how|when) /.test(message.field))
          return go(state, {}, { [message.field]: message.value });
        // A bound typed lets the review alone go, to be read back: the paths typed and the terms drawn stay.
        if (/^(many|until|allowance )/.test(message.field))
          return go(state, {}, { [message.field]: message.value, ...REREAD });
        return go(state, {}, { [message.field]: message.value, ...UNSAID });
      case 'save':
        return go(state, {}, { save: message.on });
      case 'choose':
        return go(state, {}, { groups: chosen(state.groups, message), ...UNSAID });
      case 'require':
        return go(state, {}, { requires: chosen(state.requires ?? [], message) });
      case 'lend':
        return submit(state, message.preview);
      case 'lent':
        return go(state, { lend: 'lent' }, { l: message.l }, { run: 'again', failed: 'told' });
      case 'drawn':
        if (state.edited) return go(state, { lend: 'unlent' }, {});
        // What its lender typed outlasts a fresh review; else the paths offered.
        return go(
          state,
          { lend: 'unlent' },
          { ...message.drawn, keeps: state.keeps ?? message.drawn.ask?.kept },
        );
      case 'told':
        return go(state, {});
      case 'refused':
        return go(state, { lend: 'unlent' }, { said: `${state.said} ${message.why}` });
      default:
        return assertNever(state, message, 'a program found');
    }
  },
});

// SPDX-License-Identifier: AGPL-3.0-or-later
// One group's reads, kept in HOME (home-reading.js `reads`) for each group
// whose section the page draws (`awaited`), and drawn by that section
// (group.js `GroupRead`). It reads the group's people and what they lend,
// each a region of its own, counted, so an older answer is refused by
// name. Both are asked at once, and the people, answered first, are drawn
// without waiting for the lends, so a group shows before its slowest
// computer answers. Each of HOME's rounds reads both again, and the lends are read
// again by themselves (`later`) while a computer has not heard of this one.
import { ask, go, late, no } from '../ui/machine.js?v=__VERSION__';
import { get } from './routes.js?v=__VERSION__';
/** @import { Step } from '../ui/machine.js?v=__VERSION__' */
/** @import { Group, Lends, People } from './group.js?v=__VERSION__' */
/** @import { PeopleRow } from '../question.js?v=__VERSION__' */

/** @typedef {'people' | 'lends'} Kind */

/** @typedef {'reading' | 'read' | 'unread'} Reads */

/**
 * What a group last read once neither read was under way, which "What acts
 * as you" (acting.js) and the group's card (grouped.js `Live`) draw from,
 * and whether both were read in that round (`fresh`): a read that failed
 * keeps what the one before answered, which neither may count as now's.
 * @typedef {{ people: PeopleRow[] | undefined, lends: Lends | undefined, fresh: boolean }} Told
 */

/**
 * A group's reads: each read's region, the group's id, what each read
 * answered last, or why it could not, and what was read as of the last
 * time neither was under way (`told`).
 * @typedef {object} State
 * @property {{ people: Reads, lends: Reads }} at
 * @property {Record<string, number>} [asked]
 * @property {string} id
 * @property {People} [people]
 * @property {Lends} [lends]
 * @property {string} [why]
 * @property {Told} [told]
 */

/**
 * A read of the group `id` answered: the people, or what they lend; unread
 * with why; or the wait after lends read `n` over.
 * @typedef {{ type: 'answered', id: string, kind: 'people', n: number, body: People, why: string }
 *   | { type: 'answered', id: string, kind: 'lends', n: number, body: Lends, why: string }
 *   | { type: 'unanswered', id: string, kind: Kind, n: number, why: string }
 *   | { type: 'later', id: string, kind: 'lends', n: number }} Message
 */

/**
 * The effect its step answers: a read of `kind` for the group `id`, or the
 * wait after lends read `n` before the next.
 * @typedef {{ run: 'get', kind: Kind, n: number, id: string, failed: 'unanswered' }
 *   | { run: 'later', n: number, id: string }} Effect
 */

const ROUTES = { people: '/v1/rail/people', lends: '/v1/lends' };

// The groups whose section is drawn as read (group.js `below`), so whose
// reads HOME keeps: those this computer is in and was not removed from,
// nor cannot say whether it was. A group an older svrngs made is drawn as
// what is said of it alone, and nothing is read of it: waited for, it held
// "What acts as you" unread, and "What you lend" behind it, forever.
/** @param {Group[]} groups */
export const awaited = (groups) =>
  groups.filter((group) => !group.left && !group.older && group.removed === false);

// Whether its lends are read again by themselves (`later`): a computer
// that has not heard of this one hears once the record reaches it, which
// nothing here is told.
/** @param {State} state */
export const waits = (state) => state.at.lends === 'read' && (state.lends?.unheard.length ?? 0) > 0;

// A group's reads before its first round.
/** @param {string} id @returns {State} */
export const unasked = (id) => ({ at: { people: 'reading', lends: 'reading' }, id });

// A round: both read, each counted (ui/machine.js `ask`).
/**
 * @param {State} state
 * @returns {Step<State, Effect>}
 */
export function reading(state) {
  const [peopleAsked, people] = ask(state, 'people');
  const [asked, lends] = ask({ asked: peopleAsked }, 'lends');
  /** @type {[Kind, number][]} */
  const reads = [
    ['people', people],
    ['lends', lends],
  ];
  const effects = reads.map(
    ([kind, serial]) =>
      /** @type {Effect} */ ({ run: 'get', kind, n: serial, id: state.id, failed: 'unanswered' }),
  );
  return go(state, { people: 'reading', lends: 'reading' }, { asked }, ...effects);
}

// A read answered, or unread, or its wait over.
/**
 * @param {State} state
 * @param {Message} message
 * @returns {Step<State, Effect>}
 */
export function answered(state, message) {
  const old = late(state, message.kind, message.n);
  if (old) return no(state, old);
  // No read was asked since the wait began: a newer one has its own wait.
  if (message.type === 'later') return reading(state);
  const read = message.type === 'answered';
  const next = told(
    go(
      state,
      /** @type {Partial<State['at']>} */ ({ [message.kind]: read ? 'read' : 'unread' }),
      /** @type {Partial<State>} */ (
        read ? { [message.kind]: message.body } : { why: message.why }
      ),
    ).state,
  );
  /** @type {Effect[]} */
  const later = [{ run: 'later', n: message.n, id: state.id }];
  return go(next, {}, {}, ...(message.kind === 'lends' && waits(next) ? later : []));
}

// What was read told (`Told`) once neither read is under way.
/**
 * @param {State} state
 * @returns {State}
 */
function told(state) {
  const { at, people, lends } = state;
  if (at.people === 'reading' || at.lends === 'reading') return state;
  const fresh = at.people === 'read' && at.lends === 'read';
  return { ...state, told: { people: people?.people, lends, fresh } };
}

/** @type {{ [Run in Effect['run']]: (effect: Extract<Effect, { run: Run }>) => Promise<Message> }} */
export const io = {
  get: ({ kind, n: serial, id }) =>
    get(`${ROUTES[kind]}?namespace=${encodeURIComponent(id)}`).then(
      (body) => ({ type: 'answered', id, kind, n: serial, body, why: `${kind} ${serial}` }),
      (error) => ({ type: 'unanswered', id, kind, n: serial, why: error.message }),
    ),
  // 5 s after each of a page's first three reads, since the record most
  // often arrives within one round; a minute after, since each read asks
  // every computer in the group and the one carrying the record may be off.
  later: ({ n, id }) =>
    new Promise((resolve) =>
      setTimeout(resolve, n < 4 ? 5000 : 60000, { type: 'later', id, kind: 'lends', n }),
    ),
};

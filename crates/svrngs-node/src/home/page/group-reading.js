// SPDX-License-Identifier: AGPL-3.0-or-later
// One group's reads, kept in HOME (home-reading.js `reads`) for each group
// whose section the page draws (`awaited`), and drawn by that section
// (group.js `GroupRead`). It reads the group's people and what they lend,
// each a region of its own, counted, so an older answer is refused by
// name. Both are asked at once, and the people, answered first, are drawn
// without waiting for the lends, so a group shows before its slowest
// computer answers. The people are read group by group, and the lends of
// every group in HOME's round at once (`io.get`): one computer in many of
// the person's groups is asked once. Each of HOME's rounds reads both again,
// and the lends are read again by themselves (HOME's `later`) while a
// computer has not heard of this one.
import { ask, go } from '../ui/machine.js?v=__VERSION__';
import { get } from './routes.js?v=__VERSION__';
import { ROUTE } from '../contract.js?v=__VERSION__';
/** @import { Step } from '../ui/machine.js?v=__VERSION__' */
/** @import { Group, Lends, People } from './group.js?v=__VERSION__' */
/** @import { PeopleRow } from '../question.js?v=__VERSION__' */

/** @typedef {'people' | 'lends'} Kind */

/** @typedef {'reading' | 'read' | 'unread'} Reads */

/**
 * What a group last read once neither read was under way, which "What can act
 * for you" (acting.js) and the group's card (grouped.js `Live`) draw from,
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
 * What one read answered a group: the people, or what they lend; or why it
 * could not.
 * @typedef {{ type: 'answered', kind: 'people', body: People, why: string }
 *   | { type: 'answered', kind: 'lends', body: Lends, why: string }
 *   | { type: 'unanswered', kind: Kind, why: string }} One
 */

/**
 * A read of `kind` for the groups `ids` answered, read `n`: the people of
 * the one group, or what the people of each lend, by its id, as
 * /v1/lends?namespace= answers that group or refuses it (surface.rs
 * `lends_each`); unread, with why; or the wait after lends read `n` over.
 * @typedef {{ type: 'answered', ids: string[], kind: 'people', n: number, body: People, why: string }
 *   | { type: 'answered', ids: string[], kind: 'lends', n: number, body: Record<string, Lends | { error: string }>, why: string }
 *   | { type: 'unanswered', ids: string[], kind: Kind, n: number, why: string }
 *   | { type: 'later', n: number }} Message
 */

/**
 * The effect its step answers: a read of `kind` for the groups `ids`, the
 * people of one group or the lends of each of a round's (HOME's `begin`),
 * or the wait after lends read `n` before the next.
 * @typedef {{ run: 'get', kind: Kind, n: number, ids: string[] } | { run: 'later', n: number }} Effect
 */

const ROUTES = {
  people: `${ROUTE.RAIL_PEOPLE}?namespace=`,
  lends: `${ROUTE.LENDS_EACH}?namespaces=`,
};

// The groups whose section is drawn as read (group.js `below`), so whose
// reads HOME keeps: those this computer is in and was not removed from,
// nor cannot say whether it was. A group an older svrngs made is drawn as
// what is said of it alone, and nothing is read of it: waited for, it held
// "Security" unread, and the page's foot behind it, forever.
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

// A round: both read, each counted (ui/machine.js `ask`), the people here,
// the lends as HOME's read `lends` of every group in the round.
/**
 * @param {State} state
 * @param {number} lends
 * @returns {Step<State, Effect>}
 */
export function reading(state, lends) {
  const [asked, people] = ask(state, 'people');
  /** @type {Effect} */
  const effect = { run: 'get', kind: 'people', n: people, ids: [state.id] };
  return go(state, { people: 'reading', lends: 'reading' }, { asked: { ...asked, lends } }, effect);
}

// The group `id`'s own answer in `message`: the people it read, or, of a
// read of many groups' lends, what its people lend, or its refusal's words.
/**
 * @param {Exclude<Message, { type: 'later' }>} message
 * @param {string} id
 * @returns {One}
 */
export const one = (message, id) => {
  if (message.kind === 'people' || message.type === 'unanswered') return message;
  const body = message.body[id];
  if (body && !('error' in body)) return { ...message, body };
  return { type: 'unanswered', kind: 'lends', why: body?.error ?? message.why };
};

// A read answered, or unread, as HOME takes it for this group (HOME's
// `answering`, which refuses one older than the last asked).
/**
 * @param {State} state
 * @param {One} message
 * @returns {State}
 */
export function answered(state, message) {
  const read = message.type === 'answered';
  /** @type {Partial<State>} */
  const said = read ? { [message.kind]: message.body } : { why: message.why };
  return told({ ...state, ...said, at: { ...state.at, [message.kind]: read ? 'read' : 'unread' } });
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
  get: ({ kind, n, ids }) =>
    get(ROUTES[kind] + ids.map(encodeURIComponent).join(',')).then(
      (body) => ({ type: 'answered', ids, kind, n, body, why: `${kind} ${n}` }),
      (error) => ({ type: 'unanswered', ids, kind, n, why: error.message }),
    ),
  // 5 s after each of a page's first three reads, since the record most
  // often arrives within one round; a minute after, since each read asks
  // every computer in the group and the one carrying the record may be off.
  later: ({ n }) =>
    new Promise((resolve) => setTimeout(resolve, n < 4 ? 5000 : 60000, { type: 'later', n })),
};

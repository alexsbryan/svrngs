// SPDX-License-Identifier: AGPL-3.0-or-later
// GROUP, the machine of one group's section (group-read.js), one per group.
// It reads the group's people and what they lend, each a region of its
// own, counted, so an older answer is refused by name. Both are asked at
// once, and the people, answered first, are drawn without waiting for the
// lends, so a group shows before its slowest computer answers. It reads
// again on HOME's `again` and `visible`, each a new `round` from HOME, and
// by itself (`later`) while a computer has not heard of this one.
import { ask, assertNever, go, late, no } from '../ui/machine.js?v=__VERSION__';
import { get } from './routes.js?v=__VERSION__';
/** @import { Machine, Step } from '../ui/machine.js?v=__VERSION__' */
/** @import { Lends, People } from './group.js?v=__VERSION__' */

/** @typedef {'people' | 'lends'} Kind */

/** @typedef {'reading' | 'read' | 'unread'} Reads */

/**
 * GROUP's state: each read's region, the group's id, and what each read
 * answered last, or why it could not.
 * @typedef {object} State
 * @property {{ people: Reads, lends: Reads }} at
 * @property {Record<string, number>} [asked]
 * @property {string} id
 * @property {People} [people]
 * @property {Lends} [lends]
 * @property {string} [why]
 */

/**
 * A round of reading, by HOME's message that began it (home-reading.js `reading`).
 * @typedef {{ type: 'read' | 'again' | 'visible' }} Round
 */

/**
 * A read answered: the people, or what they lend.
 * @typedef {{ type: 'answered', kind: 'people', n: number, body: People, why: string }
 *   | { type: 'answered', kind: 'lends', n: number, body: Lends, why: string }} Answered
 */

/**
 * The messages GROUP takes: a round, each read answered, or unread with why.
 * @typedef {Round | Answered | { type: 'unread', kind: Kind, n: number, why: string }
 *   | { type: 'later', kind: 'lends', n: number }} Message
 */

/**
 * The effect its step answers: a read of `kind` for the group `id`, or the
 * wait after lends read `n` before the next.
 * @typedef {{ run: 'get', kind: Kind, n: number, id: string, failed: 'unread' }
 *   | { run: 'later', n: number }} Effect
 */

const ROUTES = { people: '/v1/rail/people', lends: '/v1/lends' };

// Both read, each counted (ui/machine.js `ask`), whichever round began it.
/**
 * @param {State} state
 * @returns {Step<State, Effect>}
 */
function reading(state) {
  const [peopleAsked, people] = ask(state, 'people');
  const [asked, lends] = ask({ asked: peopleAsked }, 'lends');
  /** @type {[Kind, number][]} */
  const reads = [
    ['people', people],
    ['lends', lends],
  ];
  const effects = reads.map(
    ([kind, serial]) =>
      /** @type {Effect} */ ({ run: 'get', kind, n: serial, id: state.id, failed: 'unread' }),
  );
  return go(state, { people: 'reading', lends: 'reading' }, { asked }, ...effects);
}

// GROUP takes its own messages alone: no feature's message is sent to it,
// and a message type GROUP declares and no case takes fails `types` at
// `assertNever`.
/** @type {Machine<State, Message, Effect>} */
export const GROUP = {
  states: { people: ['reading', 'read', 'unread'], lends: ['reading', 'read', 'unread'] },
  step: (state, message) => {
    switch (message.type) {
      case 'read':
      case 'again':
      case 'visible':
        return reading(state);
      case 'answered':
      case 'unread':
      case 'later': {
        const old = late(state, message.kind, message.n);
        if (old) return no(state, old);
        // No read was asked since the wait began: a newer one has its own wait.
        if (message.type === 'later') return reading(state);
        const read = message.type === 'answered';
        // A computer that has not heard of this one hears once the record
        // reaches it, which nothing here is told, so the lends are read again.
        const later = read && message.kind === 'lends' && message.body.unheard.length > 0;
        return go(
          state,
          /** @type {Partial<State['at']>} */ ({ [message.kind]: read ? 'read' : 'unread' }),
          /** @type {Partial<State>} */ (
            message.type === 'answered' ? { [message.kind]: message.body } : { why: message.why }
          ),
          .../** @type {Effect[]} */ (later ? [{ run: 'later', n: message.n }] : []),
        );
      }
      default:
        return assertNever(state, message, 'a group');
    }
  },
  io: {
    get: ({ kind, n: serial, id }) =>
      get(`${ROUTES[kind]}?namespace=${encodeURIComponent(id)}`).then(
        (body) => ({ type: 'answered', kind, n: serial, body, why: `${kind} ${serial}` }),
        (error) => ({ type: 'unread', kind, n: serial, why: error.message }),
      ),
    // 5 s after each of a page's first three reads, since the record most
    // often arrives within one round; a minute after, since each read asks
    // every computer in the group and the one carrying the record may be off.
    later: ({ n }) =>
      new Promise((resolve) =>
        setTimeout(resolve, n < 4 ? 5000 : 60000, { type: 'later', kind: 'lends', n }),
      ),
  },
};

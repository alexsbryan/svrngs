// SPDX-License-Identifier: AGPL-3.0-or-later
// LENDING, the machine of "What you lend" (what-you-lend.js `Lending`):
// what this computer lends, read by /lent. An app a group carries is the
// group's, not this computer's to change, so it is not listed. Each read
// is counted, so an older answer is refused by name, and the last read
// stays drawn while the next is asked.
import { reads } from '../ui/machine.js?v=__VERSION__';
import { get } from './routes.js?v=__VERSION__';
/** @import { Machine } from '../ui/machine.js?v=__VERSION__' */
/** @import { Lend } from '../question.js?v=__VERSION__' */

/**
 * What home.rs `lent` says of a lend apps can read through an account or
 * a key: whether one is kept, how its lender makes one, and whether it is
 * a key its lender pastes; who wrote how, when its groups' own file says
 * it, ", as Sam wrote in Lab's programs/tea.txt"; or why its groups' own
 * terms can't be read, alone.
 * @typedef {{ kept?: boolean, signs?: { accounts?: string }, key?: boolean, by?: string, why?: string }} AppsAccount
 */

/**
 * The list's state: where its read is, what this computer lends, which of
 * them sign people in with svrngs, by name, which take an account apps read
 * them through, each with whether one is kept and how to make it, by name,
 * which may have headers svrngs adds to each request, each with the names of
 * those kept, by name, and why it could not be read. A lend shared only
 * while its program runs carries its port as `sharing` (home.rs `lent`).
 * @typedef {object} State
 * @property {{ lent: 'reading' | 'read' | 'unread' }} at
 * @property {Record<string, number>} [asked]
 * @property {Lend[]} [lent]
 * @property {string[]} [signing]
 * @property {Record<string, AppsAccount>} [readers]
 * @property {Record<string, string[]>} [headers]
 * @property {string} [why]
 */

/**
 * The messages the list takes: read again; read `n` answered (home.rs
 * `lent`), or unread, with why.
 * @typedef {{ type: 'read' }
 *   | { type: 'answered', n: number, lent: Lend[], signing: string[], readers: Record<string, AppsAccount>, headers: Record<string, string[]>, why: string }
 *   | { type: 'unread', n: number, why: string }} Message
 */

/**
 * The effect its step answers: read `n` of what this computer lends.
 * @typedef {{ run: 'read', n: number, failed: 'unread' }} Effect
 */

// A lend's HTTP activity where nobody has asked it anything since `usage.since`.
const UNASKED = { requests: 0, errors: 0, in_bytes: 0, out_bytes: 0, last_at: 0 };

/** @type {Machine<State, Message, Effect>} */
export const LENDING = {
  states: { lent: ['reading', 'read', 'unread'] },
  io: {
    read: ({ n: serial }) =>
      get('/lent').then(
        /** @param {{ lent: Lend[], signing: string[], readers: Record<string, AppsAccount>, headers: Record<string, string[]>, sharing?: Record<string, number>, proposed?: Record<string, string>, devices?: Record<string, string>, borrowing?: Record<string, import('./lent-borrow.js?v=__VERSION__').Borrower[]>, houses?: Record<string, import('./lent-row.js?v=__VERSION__').House[]>, usage?: { since: number, lends: Record<string, { requests: number, errors: number, in_bytes: number, out_bytes: number, last_at: number }> } | null }} answer */
        ({
          lent,
          signing,
          readers,
          headers,
          sharing,
          proposed,
          devices,
          borrowing,
          houses,
          usage,
        }) => ({
          type: 'answered',
          n: serial,
          lent: lent
            .filter((lend) => !lend.group)
            .map((lend) => ({
              ...lend,
              sharing: sharing?.[lend.name],
              proposed: proposed?.[lend.name],
              device: devices?.[lend.name],
              borrowing: borrowing?.[lend.name],
              houses: houses?.[lend.name],
              activity: lend.raw
                ? undefined
                : usage && {
                    since: usage.since,
                    ...(usage.lends[lend.name] ?? UNASKED),
                  },
            })),
          signing,
          readers,
          headers,
          why: `${lent.length} lent`,
        }),
      ),
  },
  step: reads({
    region: 'lent',
    start: 'read',
    reading: 'reading',
    done: 'answered',
    at: 'read',
    fields: ['lent', 'signing', 'readers', 'headers'],
    taker: 'what you lend',
  }),
};

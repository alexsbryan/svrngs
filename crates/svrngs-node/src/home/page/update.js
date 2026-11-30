// SPDX-License-Identifier: AGPL-3.0-or-later
// UPDATE, the home page's own svrngs (update-line.js `Update`): on the
// page's first draw it asks /update whether the page this computer came
// from offers a svrngs it does not run, and when one is available its
// button posts /update. A new binary is in place only after the page's
// checksum matched it; the node then stops, and the one that starts in its
// place is the new binary. The page waits for it and reloads. A svrngs a
// package updates is `packaged`, and the page offers nothing. A release
// whose signature is refused is `held`: never offered, its why said.
import { assertNever, go, no } from '../ui/machine.js?v=__VERSION__';
import { back, epoch, get, post } from './routes.js?v=__VERSION__';
/** @import { Machine, Step } from '../ui/machine.js?v=__VERSION__' */

/**
 * UPDATE's state: where it is, and the last answer's why. `rechecking` is
 * the check a person's Try again asked for, said while it runs, as the
 * page's own first check (`checking`) is not.
 * @typedef {object} State
 * @property {{ update: 'checking' | 'rechecking' | 'current' | 'available' | 'packaged' | 'held' | 'updating' | 'updated' | 'stuck' | 'unread' | 'refused' | 'dismissed' }} at
 * @property {string} [why]
 */

/**
 * The messages UPDATE takes: the person's retry, update, or later; and each
 * answer. The page's first check is no message: it runs `START`.
 * @typedef {{ type: 'retry' | 'update' | 'later' }
 *   | { type: 'checked', state: string, why?: string }
 *   | { type: 'updated', was: string | null }
 *   | { type: 'current' }
 *   | { type: 'unread' | 'refused' | 'stuck', why: string }
 *   | { type: 'back' }} Message
 */

/**
 * The effect its step answers: the page's answer, the update's, the wait
 * for the restarted svrngs under an epoch other than `was`, or the reload.
 * @typedef {{ run: 'check' | 'update' | 'reload', failed: 'unread' | 'refused' | 'stuck' }
 *   | { run: 'wait', failed: 'stuck', was: string | null }} Effect
 */

/** The effect the page runs as it opens. */
/** @type {Effect[]} */
export const START = [{ run: 'check', failed: 'unread' }];

/** @type {Machine<State, Message, Effect>} */
export const UPDATE = {
  states: {
    update: [
      'checking',
      'rechecking',
      'current',
      'available',
      'packaged',
      'held',
      'updating',
      'updated',
      'stuck',
      'unread',
      'refused',
      'dismissed',
    ],
  },
  step: (state, message) => {
    switch (message.type) {
      case 'retry':
        if (state.at.update === 'rechecking') return no(state, 'a check is running already');
        return go(state, { update: 'rechecking' }, {}, { run: 'check', failed: 'unread' });
      case 'checked':
        if (message.state === 'current') return go(state, { update: 'current' });
        if (message.state === 'available') return go(state, { update: 'available' });
        if (message.state === 'packaged') return go(state, { update: 'packaged' });
        if (message.state === 'held') return go(state, { update: 'held' }, { why: message.why });
        return go(state, { update: 'unread' }, { why: message.why });
      case 'unread':
      case 'refused':
      case 'stuck':
        return go(state, { update: message.type }, { why: message.why });
      case 'update':
        return go(state, { update: 'updating' }, {}, { run: 'update', failed: 'refused' });
      case 'updated': {
        const { was } = message;
        return go(state, { update: 'updated' }, {}, { run: 'wait', failed: 'stuck', was });
      }
      case 'current':
        return go(state, { update: 'current' }, {}, { run: 'reload', failed: 'stuck' });
      case 'back':
        if (state.at.update === 'current') return go(state, {});
        return go(state, { update: 'current' }, {}, { run: 'reload', failed: 'stuck' });
      case 'later':
        return go(state, { update: 'dismissed' });
      default:
        return assertNever(state, message, 'an update');
    }
  },
  io: {
    check: () =>
      get('/update').then((/** @type {{ state: string, why?: string }} */ answer) => ({
        type: 'checked',
        state: answer.state,
        why: answer.why,
      })),
    // The epoch read before the post, as the svrngs that answers it stops.
    update: async () => {
      const was = await epoch();
      /** @type {{ state: string }} */
      const answer = await post('/update', {});
      return answer.state === 'current' ? { type: 'current' } : { type: 'updated', was };
    },
    wait: async ({ was }) => {
      await back(was);
      return { type: 'back' };
    },
    reload: () => {
      location.reload();
      return { type: 'back' };
    },
  },
};

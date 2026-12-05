// SPDX-License-Identifier: AGPL-3.0-or-later
// "What can act for you" on the home page (acting.js `Acting`), once the person
// is in a group; and HOME's part of it: the section read (`take`), and the
// page's foot held until it has (`holds`).
import { go } from '../ui/machine.js?v=__VERSION__';
import { Acting } from './acting.js?v=__VERSION__';
/** @import { Group } from './group.js?v=__VERSION__' */
/** @import { Step } from '../ui/machine.js?v=__VERSION__' */
/** @import { Drawn } from '../ui/view.js?v=__VERSION__' */
/** @import * as HOME from './home-reading.js?v=__VERSION__' */

/**
 * The field of HOME's that `take` sets: whether "What can act for you" is read.
 * @typedef {{ actsRead?: boolean }} Fields
 */

/**
 * HOME's message this file takes: "What can act for you" read.
 * @typedef {{ type: 'told', flow: 'acts', read: true, why: string }} Taken
 */

/**
 * @param {HOME.State} state
 * @returns {Step<HOME.State, HOME.Effect>}
 */
export const take = (state) => go(state, {}, { actsRead: true });

// The page's foot held until the section has read (home-page.js `Home`).
// HOME asks once the groups are read (home-page.js `Home`).
/** @param {HOME.State} state */
export const holds = (state) => /** @type {Group[]} */ (state.groups).length > 0 && !state.actsRead;

// Drawn once the person is in a group (home-page.js `MEMBERS`).
/** @type {{ acts: (props: HOME.PlaceProps) => Drawn }} */
export const view = { acts: Acting };

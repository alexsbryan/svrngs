// SPDX-License-Identifier: AGPL-3.0-or-later
// "Security" on This computer (acting.js `Acting`), once the person is in a
// group, what's going below it (going.js), and HOME's part of it: the section read (`take`), and the page's
// foot held until it has (`holds`); and "On your network" (`Network`).
import { html, useEffect, useRef } from '../ui/view.js?v=__VERSION__';
import { go } from '../ui/machine.js?v=__VERSION__';
import { Badge } from '../ui/badge.js?v=__VERSION__';
import { Acting } from './acting.js?v=__VERSION__';
import { CHECKED } from './home-reading.js?v=__VERSION__';
import { placed } from './home-page.js?v=__VERSION__';
import { Line as Direct } from './direct.js?v=__VERSION__';
import { Going } from './going.js?v=__VERSION__';
import * as wifi from './wifi.js?v=__VERSION__';
import * as play from './play.js?v=__VERSION__';
import { clock } from './group-folder.js?v=__VERSION__';
/** @import { Group } from './group.js?v=__VERSION__' */
/** @import { Step } from '../ui/machine.js?v=__VERSION__' */
/** @import { Drawn } from '../ui/view.js?v=__VERSION__' */
/** @import * as HOME from './home-reading.js?v=__VERSION__' */

/**
 * The field of HOME's that `take` sets: whether "Security" is read.
 * @typedef {{ actsRead?: boolean }} Fields
 */

/**
 * HOME's message this file takes: "Security" read.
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

// "On your network", once in a group: one list of what this computer
// opens to others nearby, each app exposed to this WiFi and each with Play
// on, with its Stop (wifi.js and play.js `part`, hooks of this section's,
// called on each draw); where to put one on a TV; direct connections for
// phones (direct.js); and, for someone who cannot wait for this computer to
// find out on its own (KEEP_GOING_AT_HOME 7), the connection's check,
// whose answer, a state in a badge, and for none what to do, is said beside
// its button (`CHECKED`) and takes the focus as the page opens again with
// it. Its button is not yellow (look.css): a check for when something is
// wrong. Above all, each group this computer has written a lot in this hour,
// and when its folders and apps write there again (DESIGN §3, item 7).
/** @param {HOME.PlaceProps} props */
function Network({ s: state }) {
  const answer = useRef(/** @type {HTMLSpanElement | null} */ (null));
  const [, said] = placed(state);
  useEffect(() => {
    if (said) answer.current?.focus();
  }, []);
  const paced = /** @type {Group[]} */ (state.groups ?? []).filter(
    (group) => typeof group.paced === 'number',
  );
  const slowed = paced.map(
    (group) =>
      html`<p key=${group.id}>This computer is writing a lot in ${group.name ?? 'a group'}, so its shared folders and apps there wait until ${clock(group.paced ?? 0)} to sync their changes.</p>`,
  );
  return html`
    <section id="network">
      <h2>On your network</h2>
      ${slowed}
      <ul id="room">${wifi.part()}${play.part()}</ul>
      <p>To put an app on your TV, open it in its group and press Address.</p>
      <${Direct} />
      <form method="post" action="/connection"><p><button>Check the connection</button> <span role="status" tabindex="-1" ref=${answer}>${said && html`<${Badge}>${said}<//>`}${said === CHECKED.nowhere && ' Check this computer is online.'}</span></p></form>
    </section>
  `;
}

// "Security", then what's going that something here still uses (going.js).
/** @param {HOME.PlaceProps} props */
const Security = (props) => html`<${Acting} ...${props} /><${Going} />`;

// Drawn once the person is in a group (home-page.js `MEMBERS`).
/** @type {{ acts: (props: HOME.PlaceProps) => Drawn, network: (props: HOME.PlaceProps) => Drawn }} */
export const view = { acts: Security, network: Network };

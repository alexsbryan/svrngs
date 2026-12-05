// SPDX-License-Identifier: AGPL-3.0-or-later
// Direct connections on this WiFi (webrtc-network; DESIGN §3): the lender
// turns them on or off for the network this computer is on now, from the
// home page's Connection (home-page.js `Foot`), as /v1/direct says it
// (webrtc/direct.rs). One line, read once as it is mounted and drawn once
// read: the setting named, its state and its turn, or, where no press can
// turn it (`turns`), why alone; each press answers with the setting as it
// stands then, so a refused press says why in its line.
import { html, useEffect, useState } from '../ui/view.js?v=__VERSION__';
import { Badge } from '../ui/badge.js?v=__VERSION__';
import { get, post } from './routes.js?v=__VERSION__';
/** @import { Drawn } from '../ui/view.js?v=__VERSION__' */

/**
 * What /v1/direct answers (webrtc/direct.rs `Setting`): whether direct
 * connections are on for this WiFi, whether a press can turn them, and
 * that said.
 * @typedef {{ on: boolean, turns: boolean, said: string }} Setting
 */

/** What the button says its press does. @param {boolean} on */
export const words = (on) => (on ? 'Turn off' : 'Turn on');

/** @returns {Drawn} */
export function Line() {
  const [setting, set] = useState(/** @type {Setting | null} */ (null));
  useEffect(() => {
    get('/v1/direct').then(set, () => {});
  }, []);
  if (!setting) return null;
  /** @param {Error} why */
  const refusal = (why) => set({ ...setting, said: why.message });
  const turn = () => post('/v1/direct', { on: !setting.on }).then(set, refusal);
  // "Turn on" alone is named for a screen reader with what it turns.
  const name = `${words(setting.on)} direct connections for phones on your WiFi`;
  const state = html`<${Badge}>${setting.on ? 'On' : 'Off'}<//>`;
  return html`<p>${`${setting.said} `}${setting.turns && html`${state} <button onClick=${turn} aria-label=${name}>${words(setting.on)}</button>`}</p>`;
}

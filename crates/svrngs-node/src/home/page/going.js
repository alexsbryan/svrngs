// SPDX-License-Identifier: AGPL-3.0-or-later
// What's going (svrn-docs INTERFACE §15.3) that something here still uses,
// below "Security" (acts.js): as GET /going says it (going.rs `shown`),
// read once as it is mounted, a line for each, who used it, how often and
// the last day, and how to move off it; nothing while nothing going is used.
import { html, useEffect, useState } from '../ui/view.js?v=__VERSION__';
import { day } from '../question.js?v=__VERSION__';
import { get } from './routes.js?v=__VERSION__';
/** @import { Drawn } from '../ui/view.js?v=__VERSION__' */

/**
 * A use of something going, by who (going.rs `shown`).
 * @typedef {{ piece: string, by: string, uses: number, last: number, migration: string | null }} Use
 */

/** @param {Use} used */
const line = (used) =>
  html`<li><code>${used.piece}</code> is going, and ${used.by} here used it ${used.uses === 1 ? 'once' : `${used.uses} times`}, last on ${day(used.last)}. ${used.migration}</li>`;

/** @returns {Drawn} */
export function Going() {
  const [uses, set] = useState(/** @type {Use[]} */ ([]));
  useEffect(() => {
    get('/going').then(set, () => {});
  }, []);
  if (uses.length === 0) return null;
  return html`<section id="going"><h3>What’s going</h3><ul>${uses.map(line)}</ul></section>`;
}

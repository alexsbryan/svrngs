// SPDX-License-Identifier: AGPL-3.0-or-later
// #lent: the index of what the group lends, a line each (lend-line.js),
// drawn from the page's `lent`, so each read of the group draws it again.
// A guest's lends are drawn first, in the same table (guest-lends.js), only
// while the visit is on, so the first state draws #lent empty as
// web/index.html has it (frame.test.mjs).
import { findApps } from '../ui/door.js?v=__VERSION__';
import { html } from '../ui/view.js?v=__VERSION__';
import { Row } from '../ui/parts.js?v=__VERSION__';
import { once } from '../question.js?v=__VERSION__';
import { GuestLends } from './guest-lends.js?v=__VERSION__';
import { LendLine } from './lend-line.js?v=__VERSION__';
/** @import { Props } from './page.js?v=__VERSION__' */

/** @param {Props} props */
export function LentIndex({ s: state, send }) {
  const visit = state.at.visit === 'on' ? state.stay.lent : [];
  const apps = once(state.lent ?? []);
  const set = (/** @type {import('../ui/door.js?v=__VERSION__').Query} */ query) =>
    send({ type: 'find-app', query });
  const { field, matches } = findApps([...visit, ...apps], [state.appQuery ?? '', set]);
  const lines = apps.filter(matches).map((lend) => {
    const line = html`<${LendLine} state=${state} lend=${lend} send=${send} />`;
    return html`<${Row} key=${lend.label} cells=${[line]} />`;
  });
  return html`
    ${field}
    <table class="index">
      <tbody id="lent">
        ${visit.length > 0 && html`<${GuestLends} lent=${visit.filter(matches)} send=${send} />`}
        ${lines}
      </tbody>
    </table>
  `;
}

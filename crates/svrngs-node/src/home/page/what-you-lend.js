// SPDX-License-Identifier: AGPL-3.0-or-later
// "What you lend": what this computer lends (lent-read.js LENDING), each a
// line of its own (lent-row.js), and the programs svrngs runs that are
// not lent (running-here.js `useRuns`), each a line too. Beside its
// heading, once in a group, Lend an app, the look for programs running
// here (running-look.js RUNNING), each found listed under it
// (running-here.js `Found`). It reads as it is drawn and again on each of
// HOME's rounds (`again`, `visible`), and tells HOME once it is first
// read, which holds the page's foot until then (lending.js `holds`).
import { html, useEffect, useMachine } from '../ui/view.js?v=__VERSION__';
import { machine } from '../ui/machine.js?v=__VERSION__';
import { Act } from '../ui/parts.js?v=__VERSION__';
import { LENDING } from './lent-read.js?v=__VERSION__';
import { Lent } from './lent-row.js?v=__VERSION__';
import { RUNNING } from './running-look.js?v=__VERSION__';
import { Found, Run, SAID, useRuns } from './running-here.js?v=__VERSION__';
/** @import { Choice } from './group-choice.js?v=__VERSION__' */
/** @import { Shown } from './running-look.js?v=__VERSION__' */
/** @import { State as Lends } from './lent-read.js?v=__VERSION__' */
/** @import * as HOME from './home-reading.js?v=__VERSION__' */

// Why the lends cannot be read, or, read, that there are none to list.
/** @param {Lends} state @param {number} listed */
const said = (state, listed) => {
  if (state.at.lent === 'unread')
    return html`<p>This computer cannot read what you lend: ${state.why}</p>`;
  return state.lent && listed === 0 && html`<p>Nothing yet.</p>`;
};

// Read again on each of HOME's rounds; HOME's groups to lend one to, and
// HOME told it was read, once.
/** @param {HOME.PlaceProps} props */
export function Lending({ s, home }) {
  const [round, groups] = [s.round, /** @type {Choice[]} */ (s.groups)];
  const [state, send] = useMachine(() => machine('LENDING', LENDING, { at: { lent: 'reading' } }));
  const [look, ask] = useMachine(() =>
    machine('RUNNING', RUNNING, { at: { running: 'unlooked' } }),
  );
  const runs = useRuns(round);
  useEffect(() => {
    send({ type: 'read' });
  }, [round]);
  useEffect(() => {
    if (s.lentRead || state.at.lent === 'reading') return;
    home({ type: 'told', flow: 'lending', why: `what you lend is ${state.at.lent}` });
  }, [state.at.lent]);
  // `signing` is set with `lent`, by `answered`, so it is there with it.
  const signing = /** @type {string[]} */ (state.signing);
  const [readers, headers] = [state.readers ?? {}, state.headers ?? {}];
  const lent = state.lent ?? [];
  // In no group, with nothing lent or run here, there is nothing to say.
  if (groups.length + lent.length + runs.rows.length === 0) return null;
  const rows = lent.map(
    (lend) => html`
      <${Lent}
        key=${lend.name}
        l=${lend}
        signs=${signing.includes(lend.name)}
        account=${readers[lend.name]}
        headers=${headers[lend.name]}
        groups=${groups}
        home=${home}
        run=${runs.rows.find((row) => row.name === lend.name)}
        runs=${runs}
      />
    `,
  );
  // A program svrngs runs that no lend names: its Lend looks for it, as
  // a program is lent from what the look finds.
  const looking = { state: look.at.running === 'looking' ? 'busy' : 'idle' };
  const idle = runs.rows
    .filter((row) => !lent.some((lend) => lend.name === row.name))
    .map((row) => {
      const lend =
        groups.length > 0 &&
        html`<${Act} words="Lend" aria=${{ 'aria-label': `Lend ${row.name}` }} doing=${looking} on=${{ type: 'look' }} send=${ask} />`;
      const how = row.action === 'stop' ? 'running' : 'stopped';
      return html`<li key=${row.name}><${Run} row=${row} runs=${runs} home=${home}>${row.name} · ${how}, not lent ${lend}<//></li>`;
    });
  const found = (look.at.running === 'looked' ? /** @type {Shown[]} */ (look.found) : []).map(
    (row) =>
      html`<${Found} key=${`${look.asked?.running}:${row.port}`} r=${row} groups=${groups} home=${home} />`,
  );
  // The programs svrngs runs are listed whether or not the lends are read;
  // a list is drawn only with something in it, as an empty one is announced.
  const button =
    groups.length > 0 &&
    html`<${Act} words="Lend an app" doing=${looking} on=${{ type: 'look' }} send=${ask} />`;
  return html`
    <section id="lent">
      <header><h2>What you lend</h2> ${button}</header>
      <div id="running">
        <p role="status">${SAID[look.at.running](look)}${runs.said}</p>
        ${found.length > 0 && html`<ul>${found}</ul>`}
      </div>
      ${said(state, rows.length + idle.length)}
      ${rows.length + idle.length > 0 && html`<ul>${rows}${idle}</ul>`}
    </section>
  `;
}

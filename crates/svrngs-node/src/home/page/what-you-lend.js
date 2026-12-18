// SPDX-License-Identifier: AGPL-3.0-or-later
// Share shows the same search and review on their own. A link only suggests who gets the app.
// "What you lend": what this computer lends (lent-read.js LENDING), each a
// line of its own (lent-row.js), and the programs svrngs runs that are
// not lent (running-here.js `useRuns`), each a line too. Beside its
// heading, once in a group, Lend apps, the look for programs running
// here (running-look.js RUNNING), the same look as a link in words under it
// until either is pressed, then each found listed there (running-here.js
// `SAID`, `Found`); last, apart from the apps lent, the box for lending
// from this computer (`LendHere`). It reads as it is drawn and again on each of
// HOME's rounds (`again`, `visible`), and tells HOME once it is first
// read, which holds the page's foot until then (lending.js `holds`).
// Where the address names a lend (grouped.js `lendShown`), it draws that
// lend's own page instead (lent-row.js `LendPage`), from the same read,
// or says it is not lent here.
import { html, useEffect, useMachine } from '../ui/view.js?v=__VERSION__';
import { Act } from '../ui/parts.js?v=__VERSION__';
import { LENDING } from './lent-read.js?v=__VERSION__';
import { LendPage, Lent } from './lent-row.js?v=__VERSION__';
import { called } from './group-choice.js?v=__VERSION__';
import { address, colour, lendShown } from './grouped.js?v=__VERSION__';
import { RUNNING } from './running-look.js?v=__VERSION__';
import { Found, LendHere, Run, SAID, useRuns } from './running-here.js?v=__VERSION__';
/** @import { Choice } from './group-choice.js?v=__VERSION__' */
/** @import { Shown } from './running-look.js?v=__VERSION__' */
/** @import { State as Lends } from './lent-read.js?v=__VERSION__' */
/** @import { Lend } from '../question.js?v=__VERSION__' */
/** @import * as HOME from './home-reading.js?v=__VERSION__' */

// Why the lends cannot be read, or, read, that there are none to list.
/** @param {Lends} state @param {number} listed */
const said = (state, listed) =>
  state.at.lent === 'unread'
    ? html`<p>This computer cannot read what you lend: ${state.why}</p>`
    : state.lent && listed === 0 && html`<p>You lend nothing yet.</p>`;

// The lend the address names, on its own page (grouped.js `lendShown`):
// drawn from this read with what `of` gives it; or, read, that this
// computer does not lend it, and the way back: an old bookmark's, as its
// own Stop lending opens This computer (lend-change.js).
/** @param {Lends} state @param {string} name @param {(lend: Lend) => object} of */
const own = (state, name, of) => {
  const lend = state.lent?.find((one) => one.name === name);
  if (lend) return html`<${LendPage} ...${of(lend)} />`;
  if (!state.lent) return said(state, 0);
  return html`<p class="bad">${name} is not lent from this computer. Open This computer to see what you lend.</p>`;
};

// A link suggests an audience, never a search or permission. Drop the draft if the group disappears.
/** @param {HOME.State} state */
const audience = (state) =>
  state.q.view !== 'share'
    ? undefined
    : state.groups?.find(
        (group) =>
          group.id === state.q.for && !group.left && group.removed === false && !group.older,
      );

/** @param {Choice[]} groups @param {Choice | undefined} to @param {string | null} [target] */
function destination(groups, to, target) {
  if (to)
    return html`<h1 data-colour=${colour(to.id)}>Share<small>← <a href=${address('groups', to.id)}>${called(to, groups)}</a></small></h1>`;
  return html`<h1>Share an app</h1>${target && html`<p class="bad">That group is unavailable. Choose who can open the app.</p>`}`;
}

// Read again on each of HOME's rounds; HOME's groups to lend one to, and
// HOME told it was read, once.
/** @param {HOME.PlaceProps} props */
export function Lending({ s, home }) {
  const [round, groups] = [s.round, /** @type {Choice[]} */ (s.groups)];
  const [state, send] = useMachine('LENDING', LENDING, { at: { lent: 'reading' } });
  const [look, ask] = useMachine('RUNNING', RUNNING, { at: { running: 'unlooked' } });
  const runs = useRuns(round);
  useEffect(() => send({ type: 'read' }), [round]);
  useEffect(() => {
    if (s.lentRead || state.at.lent === 'reading') return;
    home({ type: 'told', flow: 'lending', why: `what you lend is ${state.at.lent}` });
  }, [state.at.lent]);
  const lent = state.lent ?? [];
  // What a lend's line and its page are drawn from, this one read.
  // `signing` is set with `lent`, by `answered`, so it is there with it.
  const of = (/** @type {Lend} */ lend) => ({
    l: lend,
    signs: /** @type {string[]} */ (state.signing).includes(lend.name),
    account: state.readers?.[lend.name],
    headers: state.headers?.[lend.name],
    groups,
    home,
    run: runs.rows.find((row) => row.name === lend.name),
    runs,
    me: s.key,
    // What it may bundle with: lends alone, not itself, its own program's first; none for a bundle's lead (GIVE §6.1 #7).
    can: lent.some((one) => one.part_of === lend.name)
      ? []
      : lent
          .filter((one) => !one.part_of && one.name !== lend.name)
          .sort((one, next) => Number(next.kind === lend.kind) - Number(one.kind === lend.kind))
          .map((one) => one.name),
  });
  const shown = lendShown(s);
  if (shown) return html`<section id="lent" class="lend">${own(state, shown, of)}</section>`;
  // In no group, with nothing lent or run here and lending from this
  // computer off, there is nothing to say.
  if (groups.length + lent.length + runs.rows.length === 0 && !runs.lending) return null;
  // A set's companions under its main, a line each (GIVE §6.1); one whose main is gone stands alone, to unshare.
  const mains = lent.filter((lend) => !lent.some((main) => main.name === lend.part_of));
  const going = (/** @type {Lend} */ main) => lent.filter((lend) => lend.part_of === main.name);
  const rows = mains.map(
    (lend) => html`<${Lent} key=${lend.name} ...${of(lend)} going=${going(lend).map(of)} />`,
  );
  // A program svrngs runs that no lend names: its Lend looks at its port alone (#45), its find's form open.
  const looking = { state: look.at.running === 'looking' ? 'busy' : 'idle' };
  // The look's button, once in a group, by its words: each press of one looks.
  const way = (/** @type {string} */ words, attrs = {}, on = {}) =>
    groups.length > 0 &&
    html`<${Act} words=${words} aria=${attrs} doing=${looking} on=${{ type: 'look', ...on }} send=${ask} />`;
  const idle = runs.rows
    .filter((row) => !lent.some((lend) => lend.name === row.name))
    .map((row) => {
      const how = row.presses[0]?.[0] === 'stop' ? 'running' : 'stopped';
      return html`<li key=${row.name}><${Run} row=${row} runs=${runs} home=${home}>${row.name} · ${how}, not lent ${way('Lend', { 'aria-label': `Lend ${row.name}` }, (row.port ?? 0) > 0 ? { kept: { name: row.name, port: row.port } } : {})}<//></li>`;
    });
  const share = s.q.view === 'share';
  const to = audience(s);
  // What svrngs knows first, then other pages and ports, UDP last: the one a person lends is rarely a helper's.
  const rank = (/** @type {Shown} */ row) => (row.kind ? 0 : 1 + Number(Boolean(row.raw)));
  const looked = look.at.running === 'looked' ? /** @type {Shown[]} */ (look.found) : [];
  const found = looked
    .toSorted((one, two) => rank(one) - rank(two))
    .map(
      (row) =>
        html`<${Found} share=${share} to=${to?.id} key=${`${to?.id ?? ''}:${look.asked?.running}:${row.raw ?? ''}${row.port}`} r=${look.kept ? { ...row, name: look.kept.name } : row} groups=${groups} home=${home} open=${Boolean(look.kept)} />`,
    );
  const hint = () =>
    share
      ? 'Review before sharing.'
      : way('Click here to search your machine for apps you can share', { class: 'link' });
  const results = html`<div id="running">
    <p role="status">${SAID[look.at.running](look, hint())}${runs.said}</p>
    ${found.length > 0 && html`<ul>${found}</ul>`}
  </div>`;
  if (share)
    return html`${destination(groups, to, s.q.for)}<section id="lent"><header><h2>Running here</h2>${way('Find apps')}</header>${results}</section>`;
  return html`
    <section id="lent">
      <header><h2>What you lend</h2> ${way('Lend apps')}</header>
      ${results}${said(state, rows.length + idle.length)}
      ${rows.length + idle.length > 0 && html`<ul>${rows}${idle}</ul>`}
      <${LendHere} on=${runs.lending} home=${home} />
    </section>
  `;
}

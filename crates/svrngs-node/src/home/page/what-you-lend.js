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
import { html, useEffect, useMachine, useState, useRef } from '../ui/view.js?v=__VERSION__';
import { Act } from '../ui/parts.js?v=__VERSION__';
import { LENDING } from './lent-read.js?v=__VERSION__';
import { LendPage, Lent } from './lent-row.js?v=__VERSION__';
import { awaited } from './group-reading.js?v=__VERSION__';
import { called, chosen, GroupChoice } from './group-choice.js?v=__VERSION__';
import { address, colour, lendShown } from './grouped.js?v=__VERSION__';
import { RUNNING } from './running-look.js?v=__VERSION__';
import { Found, groupNames, LendHere, Run, SAID, useRuns } from './running-here.js?v=__VERSION__';
/** @import { Choice } from './group-choice.js?v=__VERSION__' */
/** @import { Shown, Device, Message } from './running-look.js?v=__VERSION__' */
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
const audience = ({ q, groups = [] }) =>
  q.view === 'share' ? awaited(groups).find((group) => group.id === q.for) : undefined;

/** @param {Choice[]} groups @param {Choice | undefined} to @param {string | null} [target] */
function destination(groups, to, target) {
  if (to)
    return html`<h1 data-colour=${colour(to.id)}>Share with <a href=${address('groups', to.id)}>${called(to, groups)}</a></h1>`;
  return html`<h1>Share an app</h1>${target && html`<p class="bad">That group is unavailable. Choose who can open the app.</p>`}`;
}

// Handle paste before the browser stores the text. Only the local device route sees the private line.
/** @param {{ask:(message:Message)=>void, busy:boolean, find:import('../ui/view.js?v=__VERSION__').Drawn}} props */
function Source({ ask, busy, find }) {
  const field = useRef(/** @type {HTMLInputElement|null} */ (null));
  const [device, toggle] = useState(false);
  /** @param {Event} event */
  const check = (event) => {
    event.preventDefault();
    if (busy || !field.current) return;
    const source =
      /** @type {ClipboardEvent} */ (event).clipboardData?.getData('text/plain') ??
      field.current.value;
    field.current.value = '';
    ask({ type: 'look', source });
  };
  const words = device ? 'Paste the device’s share line' : 'Paste a local URL';
  return html`<form class="source" onSubmit=${check}>
    <input type="text" ref=${field} id="share-source" placeholder=${words} aria-label=${words} onPaste=${check} autocomplete="off" autocapitalize="off" spellcheck="false" disabled=${busy}/>
    <button disabled=${busy}>Check</button>
  </form><header>${find}<button type="button" class="link" aria-expanded=${device} onClick=${() => {
    toggle(!device);
    field.current?.focus();
  }}>${device ? 'Back to URL' : 'Connect a device'}</button></header>
    ${device && html`<small>Copy the private share: line printed by your device. Keep it out of group chat.</small>`}`;
}

/** @param {{device:Device, groups:Choice[], to?:string, ask:(message:Message)=>void}} props */
function Board({ device, groups, to, ask }) {
  const [ids, set] = useState(to ? [to] : []);
  if (device.name)
    return html`<p class="lit" role="status">Shared with ${groupNames(groups, device.groups ?? []).join(' and ')}. ${device.said}</p><a href=${address('computer', '', device.name)}>Name it or manage access</a>`;
  const words = device.pair ? 'Pair & share' : 'Share device';
  return html`<h3>Device ${device.id}</h3><p>${device.alpn} · ${device.pair ? 'Pairs to this computer. Stopping sharing keeps it paired.' : 'This device must allow this computer’s key.'}</p>
    <${GroupChoice} groups=${groups} ticked=${ids} send=${(/** @type {{id:string,on:boolean}} */ tick) => set(chosen(ids, tick))} />
    <button disabled=${!ids.length} onClick=${() => ask({ type: 'look', source: device.line, groups: ids })}>${words}</button>`;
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
  const target = audience(s);
  const to = target?.id;
  const hint = () =>
    share ? '' : way('Click here to search your machine for apps you can share', { class: 'link' });
  const results = () => html`<div id="running">
    <p role="status">${SAID[look.at.running](look, hint())}${runs.said}</p>
    ${look.at.running === 'looked' && html`<${Results} key=${`${to}:${look.asked?.running}:${groups.map(({ id }) => id).join()}`} look=${look} ask=${ask} share=${share} groups=${groups} to=${to} home=${home} />`}
  </div>`;
  if (share)
    return html`${destination(groups, target, s.q.for)}<section id="lent" class="sharing"><${Source} ask=${ask} busy=${looking.state === 'busy'} find=${way('Find apps here')} />${results()}</section>`;
  return html`
    <section id="lent">
      <header><h2>What you lend</h2> ${way('Lend apps')}</header>
      ${results()}${said(state, rows.length + idle.length)}
      ${rows.length + idle.length > 0 && html`<ul>${rows}${idle}</ul>`}
      <${LendHere} on=${runs.lending} home=${home} />
    </section>
  `;
}

/** @param {Shown} row @param {import('./running-look.js?v=__VERSION__').Kept} [kept] */
function suggested(row, kept) {
  if (!kept) return row;
  if (kept.name) return { ...row, name: kept.name };
  const program = row.answer?.program;
  if (row.kind || row.program || !program || !/^[a-zA-Z0-9_-]+$/.test(program)) return row;
  return { ...row, program, name: `${program}-${row.port}` };
}

/** @param {Shown} one @param {Shown} two */
const where = (one, two) =>
  (one.answer?.folder ?? '').localeCompare(two.answer?.folder ?? '') ||
  (one.answer?.pid ?? 0) - (two.answer?.pid ?? 0);

/** @param {{look: import('./running-look.js?v=__VERSION__').State, ask:(message:Message)=>void, groups:Choice[], to?:string, home:HOME.PlaceProps['home'],share:boolean}} props */
function Results({ look, ask, groups, to, home, share }) {
  useEffect(() => {
    if (look.device?.name) home({ type: 'again' });
  }, []);
  if (look.device)
    return html`<${Board} ask=${ask} groups=${groups} to=${to} device=${look.device} />`;
  const rank = (/** @type {Shown} */ row) => (row.kind ? 0 : 1 + Number(Boolean(row.raw)));
  const available = (look.found ?? []).toSorted((one, two) => rank(one) - rank(two));
  if (!available.length) return null;
  /** @param {Shown} row */
  const draw = (row) =>
    html`<${Found} share=${share} page=${look.kept && !look.kept.name} to=${to} key=${`${row.raw ?? ''}${row.port}`} r=${suggested(row, look.kept)} groups=${groups} home=${home} open=${Boolean(look.kept)} />`;
  const found =
    share && available.length > 8
      ? Array.from(
          Map.groupBy(available, (row) => row.kind || row.answer?.program || 'Unidentified'),
          ([name, rows]) =>
            rows.length === 1
              ? draw(/** @type {Shown} */ (rows[0]))
              : html`<li><details><summary>${name} · ${rows.length} ports</summary><ul>${rows.sort(where).map(draw)}</ul></details></li>`,
        )
      : available.map(draw);
  return html`<ul>${found}</ul>`;
}

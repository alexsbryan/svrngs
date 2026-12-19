// SPDX-License-Identifier: AGPL-3.0-or-later
// One review per port. Share looks only on request. A managed program can ask for its own port from This computer.
import { html, useEffect, useMachine, useState, useRef } from '../ui/view.js?v=__VERSION__';
import { LENDING } from './lent-read.js?v=__VERSION__';
import { LendPage, Lent } from './lent-row.js?v=__VERSION__';
import { awaited } from './group-reading.js?v=__VERSION__';
import { called, chosen, GroupChoice } from './group-choice.js?v=__VERSION__';
import { address, colour, lendShown } from './grouped.js?v=__VERSION__';
import { RUNNING, answered } from './running-look.js?v=__VERSION__';
import { Found, groupNames, LendHere, Run, SAID, useRuns } from './running-here.js?v=__VERSION__';
/** @import { Choice } from './group-choice.js?v=__VERSION__' */
/** @import { Shown, Device, Message, State as Search } from './running-look.js?v=__VERSION__' */
/** @import { State as Lends } from './lent-read.js?v=__VERSION__' */
/** @import { Lend } from '../question.js?v=__VERSION__' */
/** @import * as HOME from './home-reading.js?v=__VERSION__' */

// Why the lends cannot be read, or, read, that there are none to list.
/** @param {Lends} state @param {number} listed */
const said = (state, listed) =>
  state.at.lent === 'unread'
    ? html`<p>This computer cannot read what you lend: ${state.why}</p>`
    : state.lent && listed === 0 && html`<p>You lend nothing yet.</p>`;

/** @param {Choice[]} groups @param {Choice | undefined} to @param {string | null} [target] */
function destination(groups, to, target) {
  if (to)
    return html`<h1 data-colour=${colour(to.id)}>Share with <a href=${address('groups', to.id)}>${called(to, groups)}</a></h1>`;
  return html`<h1>Share an app</h1>${target && html`<p class="bad">That group is unavailable. Choose who can open the app.</p>`}`;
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
  const { round, groups = [] } = s;
  const [state, send] = useMachine('LENDING', LENDING, { at: { lent: 'reading' } });
  const [look, ask] = useMachine('RUNNING', RUNNING, { at: { running: 'unlooked' } });
  const runs = useRuns(round);
  useEffect(() => send({ type: 'read' }), [round]);
  useEffect(() => {
    if (s.lentRead || state.at.lent === 'reading') return;
    home({ type: 'told', flow: 'lending', why: `what you lend is ${state.at.lent}` });
  }, [state.at.lent]);
  if (s.q.view === 'settings')
    return html`<section><h2>Running apps</h2><${LendHere} on=${runs.lending} home=${home} /></section>`;
  if (s.q.view === 'share' && groups.length) {
    const to = awaited(groups).find((group) => group.id === s.q.for);
    return html`${destination(groups, to, s.q.for)}<section id="lent" class="sharing"><${Picker} look=${look} ask=${ask} groups=${groups} to=${to?.id} home=${home} /></section>`;
  }

  const lent = state.lent ?? [];
  const byName = new Map(lent.map((lend) => [lend.name, lend]));
  const companions = Map.groupBy(lent, (lend) => lend.part_of);
  const running = new Map(runs.rows.map((row) => [row.name, row]));
  /** @param {Lend} lend */
  function of(lend) {
    const run = running.get(lend.name);
    const account = state.readers?.[lend.name];
    return { l: lend, groups, home, runs, run, account };
  }
  const shown = lendShown(s);
  if (shown) return html`<section id="lent" class="lend">${detail(shown)}</section>`;
  /** @param {string} name */
  function detail(name) {
    const lend = byName.get(name);
    if (!state.lent) return said(state, 0);
    if (!lend)
      return html`<p class="bad">${name} is not lent from this computer. Open This computer to see what you lend.</p>`;
    const can = companions.has(name)
      ? []
      : lent
          .filter((one) => !one.part_of && one !== lend)
          .sort((one, next) => Number(next.kind === lend.kind) - Number(one.kind === lend.kind))
          .map((one) => one.name);
    return html`<${LendPage} ...${of(lend)} me=${s.key} signs=${state.signing?.includes(name)} headers=${state.headers?.[name]} can=${can} />`;
  }
  return list();
  function list() {
    // In no group, with nothing lent or run here and lending from this
    // computer off, there is nothing to say.
    if (groups.length + lent.length + runs.rows.length === 0 && !runs.lending) return null;
    // A set's companions under its main, a line each (GIVE §6.1); one whose main is gone stands alone, to unshare.
    const mains = lent.filter((lend) => !lend.part_of || !byName.has(lend.part_of));
    const rows = mains.map(
      (lend) =>
        html`<${Lent} key=${lend.name} ...${of(lend)} going=${companions.get(lend.name)?.map(of)} />`,
    );
    // A program svrngs runs that no lend names: its Lend looks at its port alone (#45), its find's form open.
    const idle = runs.rows
      .filter((row) => !byName.has(row.name))
      .map((row) => {
        const how = row.presses[0]?.[0] === 'stop' ? 'running' : 'stopped';
        const kept = { name: row.name, port: row.port ?? 0 };
        return html`<li key=${row.name}><${Run} row=${row} runs=${runs} home=${home}>${row.name} · ${how}, not lent ${groups.length > 0 && kept.port > 0 && html`<button aria-label=${`Lend ${row.name}`} onClick=${() => ask({ type: 'look', kept })}>Lend</button>`}<//></li>`;
      });
    return html`<section id="lent">
    <header><h2>What you lend</h2>${groups.length > 0 && html`<a class="share" href=${address('share')}>Share an app</a>`}</header>
    <div id="running"><p role="status">${SAID[look.at.running](look)}${runs.said}</p>${look.at.running === 'looked' && html`<${Results} key=${look.asked?.running} look=${look} groups=${groups} home=${home} />`}</div>
    ${said(state, rows.length + idle.length)}
    ${rows.length + idle.length > 0 && html`<ul>${rows}${idle}</ul>`}
  </section>`;
  }
}

/** @param {Shown} row */
const socket = (row) => `${row.raw || 'tcp'}:${row.port}`;
/** @param {Shown} row */
const processKey = (row) => (row.answer?.pid == null ? socket(row) : JSON.stringify(row.answer));
/** @param {Shown} row */
const program = ({ kind, answer }) =>
  kind ?? answer?.program ?? (answer && answered(answer)) ?? 'Unidentified';
/** @param {Shown} row */
const project = ({ answer }) =>
  answer && html`<small>${answer.folder} ${answer.pid != null && `· PID ${answer.pid}`}</small>`;
/** @param {{look: Search, ask:(m:Message)=>void, groups:Choice[], to?:string, home:HOME.PlaceProps['home']}} props */
function Picker({ look, ask, groups, to, home }) {
  const [text, set] = useState('');
  const [device, toggle] = useState(false);
  const field = useRef(/** @type {HTMLInputElement|null} */ (null));
  const sole = useRef(/** @type {HTMLElement|null} */ (null));
  const prior = useRef(/** @type {Set<string>|undefined} */ (undefined));
  const busy = look.at.running === 'looking';
  const ready = look.at.running === 'looked';
  const list = ready && !(look.kept ?? look.device);
  useEffect(() => {
    toggle(Boolean(look.device));
    if (look.device?.name) home({ type: 'again' });
  }, [look.device]);
  const privateLine = /\/\/|[?#@]|^(?:https?:|localhost:|127\.|\[::1\]|share:|svrngs\s)/i;
  const filter = (/** @type {string} */ value) =>
    list && !device && !privateLine.test(value.trim());
  /** @param {ClipboardEvent | SubmitEvent} event */
  const check = (event) => {
    event.preventDefault();
    if (busy || !field.current) return;
    const pasted = /** @type {ClipboardEvent} */ (event).clipboardData;
    const source = pasted?.getData('text/plain') ?? field.current.value;
    if (filter(source)) return pasted ? set(source) : sole.current?.focus();
    set('');
    ask({ type: 'look', source });
  };
  const url = list ? 'Paste a local URL or search' : 'Paste a local URL';
  const words = device ? 'Paste the device’s share line' : url;
  const again = () => {
    prior.current = list ? new Set(look.found?.map(socket)) : undefined;
    set('');
    toggle(false);
    ask({ type: 'look' });
  };
  const key = [to, look.asked?.running, ...groups.map((group) => group.id)].join(':');
  const checking = () => Boolean(text) && !filter(text);
  const visible = () => ready && !checking() && device === Boolean(look.device);
  return html`<form class="source" onSubmit=${check}>
    <input type="search" ref=${field} id="share-source" placeholder=${words} aria-label=${words} onPaste=${check} autocomplete="off" autocapitalize="off" spellcheck="false" disabled=${busy} value=${text} onInput=${() => set(field.current?.value ?? '')} />
    <button hidden=${!checking()} disabled=${busy}>Check</button>
  </form><header><button disabled=${busy} onClick=${again}>${list ? 'Look again' : 'Find apps here'}</button><button aria-expanded=${device} onClick=${() => {
    toggle(!device);
    set('');
    field.current?.focus();
  }}>${device ? 'Back to URL' : 'Connect a device'}</button></header>
    ${device && html`<small>Copy the private share: line printed by your device. Keep it out of group chat.</small>`}
    <div id="running"><p role="status">${SAID[look.at.running](look)}</p>${visible() && html`<${Results} key=${key} look=${look} ask=${ask} groups=${groups} to=${to} home=${home} text=${text} sole=${sole} prior=${prior.current} />`}</div>`;
}

/** @param {{look: Search, ask?:(m:Message)=>void, groups:Choice[], to?:string, home:HOME.PlaceProps['home'], text?:string, sole?:{ current:HTMLElement|null }, prior?:Set<string>}} props */
function Results({ look, ask, groups, to, home, text = '', sole, prior }) {
  if (look.device && ask)
    return html`<${Board} ask=${ask} groups=${groups} to=${to} device=${look.device} />`;
  const all = look.found ?? [];
  const terms = text.trim().toLowerCase().split(/\s+/);
  const rows = all.filter((row) => {
    const { program: app, folder, pid } = row.answer ?? {};
    const words = [program(row), app, folder, pid, socket(row)].join(' ').toLowerCase();
    const port = `:${row.port}`;
    return terms.every((term) => (term.startsWith(':') ? term === port : words.includes(term)));
  });
  /** @param {Shown} row */
  const fresh = (row) => !look.kept && prior && !prior.has(socket(row));
  /** @param {Shown} row @param {boolean} [single] */
  function draw(row, single) {
    const at = row.raw ? `UDP port ${row.port}` : `localhost:${row.port}`;
    const label = [program(row), row.answer?.folder, row.answer?.pid, at].join(' ');
    const summary = single ? html`${program(row)}, at ${at}${project(row)}` : at;
    return html`<${Found} key=${socket(row)} r=${row} page=${look.kept && !look.kept.name} groups=${groups} to=${to} home=${home} open=${Boolean(look.kept)}>
      <summary aria-label=${single ? undefined : label} ref=${rows.length === 1 ? sole : undefined} class=${fresh(row) ? 'new' : ''}>${fresh(row) && 'New · '}${summary}</summary>
    <//>`;
  }
  const order = (/** @type {Shown} */ row) => `${fresh(row) ? 0 : 1}${program(row)}`;
  const sorted = rows.sort((one, next) => order(one).localeCompare(order(next)));
  const group = (/** @type {Shown} */ row) =>
    all.length > 8 && !fresh(row) ? program(row) : socket(row);
  const batches = Map.groupBy(sorted, group);
  const found = Array.from(batches, ([name, batch]) => {
    if (batch.length === 1) return draw(/** @type {Shown} */ (batch[0]), true);
    const folders = batch.map((row) => row.answer?.folder?.split('/').at(-1));
    const paths = new Set(folders.filter(Boolean));
    const parts = Array.from(
      Map.groupBy(batch, processKey),
      ([id, ports]) =>
        html`<li key=${id}>${project(/** @type {Shown} */ (ports[0]))}<ul>${ports.map((row) => draw(row))}</ul></li>`,
    );
    return html`<li key=${name}><details name="program"><summary>${name} · ${batch.length} ports<small>${[...paths].slice(0, 3).join(' · ')}</small></summary><ul class="processes">${parts}</ul></details></li>`;
  });
  return html`${!look.kept && html`<header><h2>${text ? 'Matches' : 'Running here'}</h2><output>${text ? `${rows.length} / ${all.length}` : `${all.length} ports`}</output></header>`}
    ${found.length ? html`<ul>${found}</ul>` : text && 'No matches'}`;
}

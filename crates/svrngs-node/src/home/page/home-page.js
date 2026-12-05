// SPDX-License-Identifier: AGPL-3.0-or-later
// The home page as HOME (home-reading.js) draws it into home/index.html's
// #home: while the groups are read, or why they cannot be; the ask or a
// group on a screen alone, when the address names one; else what was just
// done here, each group's section (group.js), each place after them
// (PLACES), and the page's address last.
import { html, useEffect, useStore } from '../ui/view.js?v=__VERSION__';
import { day } from '../question.js?v=__VERSION__';
import { Group } from './group.js?v=__VERSION__';
import { Folder } from './group-folder.js?v=__VERSION__';
import { ArrivalLinks, Choices, Later, Notice, exposes } from './grouped.js?v=__VERSION__';
import { CHECKED } from './home-reading.js?v=__VERSION__';
/** @import { Store } from '../ui/machine.js?v=__VERSION__' */
/** @import { Group as Held } from './group.js?v=__VERSION__' */
/** @import { Checked, Flows, Message, Places, Said, State } from './home-reading.js?v=__VERSION__' */

// The page's places after the groups, in the order they are drawn: This
// computer's What you lend, What you can use, On your network, Security.
const PLACES = ['left', 'open', 'join', 'make', 'lent', 'borrowed', 'network', 'acts'];
// The places drawn only once the person is in a group: in none, the page
// offers joining, then making, alone. `lent` is not a member place: the
// programs svrngs runs, Stop and Start, are there before a group
// (what-you-lend.js `Lending`; its group-free test in home.test.mjs).
const MEMBERS = ['acts', 'open', 'network'];

/** @type {Record<Exclude<State['at']['said'], Checked>, (q: Said, u: string) => string>} */
const SAID = {
  none: () => '',
  made: (query, invite) =>
    `You made ${query.made}. ${query.also ? `${query.also} ` : ''}${invite}Open its group to invite someone.`,
  joined: (query, invite) =>
    `You’re in ${query.joined}${query.person ? `, as ${query.person}.` : ' already.'} ${invite}`,
  left: (query) =>
    `You left ${query.left}. Rejoining needs a new invitation, and this computer can’t rejoin yet.`,
  stopped: (query) => `You stopped lending ${query.stopped}.`,
};

// What was done here, said once, and the folder that could not be made
// when one could not: at the page's top (`SAID`), or, the connection's
// check, beside its button (`CHECKED`, page/acts.js `Network`).
/** @param {State} state @returns {[top: string, checked: string]} */
export const placed = (state) => {
  const said = state.at.said;
  if (said in CHECKED) return ['', CHECKED[/** @type {Checked} */ (said)]];
  const unplaced = state.q.unplaced ? `Its folder could not be made: ${state.q.unplaced}. ` : '';
  return [SAID[/** @type {Exclude<typeof said, Checked>} */ (said)](state.q, unplaced), ''];
};

// What the lender is told while this computer's share of our relay is
// spent (share-refusal; RELAY_COMMONS design 3, "The words"), as its
// sharing limit (#25): that large things wait until it connects afresh,
// and the day its door last refused a large answer over it. Nothing while
// the share is not spent (surface.rs says `share` then alone).
/** @param {State} state */
export const shareSaid = (state) =>
  state.share == null
    ? ''
    : `Large things you lend wait until this computer reconnects (sharing limit reached on ${day(state.share)}).`;

/**
 * The page: HOME's store, each feature's module, and each place's view.
 * @typedef {object} HomeProps
 * @property {Store<State, Message>} store
 * @property {Flows} flows
 * @property {Places} places
 */

/** @param {Held} group */
function welcomeFolders(group) {
  if (group.folders === null)
    return html`<p>This computer cannot say where the shared folder is. Try refreshing this page.</p>`;
  if (group.folders.length === 0)
    return html`<p>This group has no shared folder on this computer yet. Ask the person who invited you for help.</p>`;
  return group.folders.map((dir) => html`<${Folder} key=${dir} g=${group} dir=${dir} />`);
}

/** @param {{ state: State }} props */
function Arrival({ state }) {
  const target = state.q.welcome;
  const welcome = state.groups?.find(
    (group) => group.id === target && !group.left && !group.removed,
  );
  useEffect(() => {
    if (target)
      globalThis.__trace?.(
        `HOME: welcome ${target}: ${state.at.groups}, ${welcome ? 'found' : 'unavailable'}`,
      );
  }, [target, state.at.groups, welcome]);
  const back = html`<${ArrivalLinks} g=${welcome} />`;
  if (state.at.groups === 'reading') return html`<p class="said">Reading your groups…</p>${back}`;
  if (state.at.groups === 'unread')
    return html`<p>This computer cannot read your groups: ${state.why}. Try refreshing this page.</p>${back}`;
  return html`
    <section id=${`group-${target}`}>
      <h2>${welcome ? `Welcome to ${welcome.name ?? 'your group'}` : 'This group is not available on this computer'}</h2>
      ${
        welcome
          ? html`
        <p>Start with your shared folder. What you put there reaches everyone in this group, and what they add reaches you.</p>
        ${welcomeFolders(welcome)}
        <p>Open the folder to get started. If there is a WELCOME.txt, read it for your host’s welcome. To say hello, drag a photo, or any file, into the folder.</p>
      `
          : html`<p>Try refreshing this page, or ask the person who invited you for help.</p>`
      }
      ${back}
    </section>
  `;
}

// The page's foot: its address, drawn last, once no feature's file `holds`
// it while it reads: a driver reads the whole page once it is there
// (web/tests/home.mjs `all`).
/** @param {{ s: State, held: boolean }} props */
function Foot({ s: state, held }) {
  return (
    !held &&
    html`<p class="address">Your home page, the same address each time svrngs starts: ${state.origin}/</p>`
  );
}

/** @param {HomeProps} props */
export function Home({ store, flows, places }) {
  const state = useStore(store);
  const query = state.q;
  const home = store.dispatch;
  /** @param {string} place */
  const Place = (place) => places[place] && html`<${places[place]} s=${state} home=${home} />`;
  if (query.welcome) return html`<${Arrival} state=${state} />`;
  if (state.at.groups === 'reading') return html`<p class="said">Reading your groups…</p>`;
  if (state.at.groups === 'unread')
    return html`<p>This computer cannot read your groups: ${state.why}</p>`;
  if (state.ask) return Place('ask');
  if (query.screen) return Place('screen');
  // The page's own svrngs, above the groups: it says nothing while it is
  // current or still asking, so the page's top stays what the person has.
  const update = Place('update');
  // What was done here drawn, or nothing, never '': Preact 11.1.1 draws ''
  // as words, and those words turned into a <p> mounted each group's
  // section again: its reads, then the section's own, began anew, and its
  // places were gone until read again (web/tests/pages/home.test.mjs,
  // house kept as a group is made).
  const [said] = placed(state);
  const share = shareSaid(state);
  const groups = /** @type {Held[]} */ (state.groups);
  const sections = groups
    .filter((group) => !group.left)
    .map(
      (group) => html`
        <${Group}
          key=${group.id}
          g=${group}
          joined=${query.joined}
          me=${state.key}
          s=${state.reads[group.id]}
          places=${places}
          home=${home}
          hidden=${query.group !== group.id}
          notice=${query.group === group.id && html`<${Notice} s=${state} g=${group} />`}
        />
      `,
    );
  const after = PLACES.map((place) => {
    const drawn = (groups.length > 0 || !MEMBERS.includes(place)) && Place(place);
    return html`<div data-home-place=${place} hidden=${!exposes(state, place)}>${drawn}</div>`;
  });
  const held = Object.values(flows).some((flow) => flow.holds?.(state));
  return html`
    ${update}
    ${said !== '' && html`<p>${said}</p>`}
    ${share !== '' && html`<p>${share}</p>`}
    ${state.at.groups === 'rereading' && html`<p class="said">Reading your groups…</p>`}
    <${Choices} s=${state} />
    ${sections}
    ${after}
    <${Later} s=${state} />
    ${exposes(state, 'connection') && html`<${Foot} s=${state} held=${held} />`}
  `;
}

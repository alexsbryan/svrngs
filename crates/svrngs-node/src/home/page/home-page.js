// SPDX-License-Identifier: AGPL-3.0-or-later
// The home page as HOME (home-reading.js) draws it into home/index.html's
// #home: while the groups are read, or why they cannot be; the ask or a
// group on a screen alone, when the address names one; else what was just
// done here, each group's section (group.js), each place after them
// (PLACES), and the page's address last.
import { html, useEffect, useRef, useStore } from '../ui/view.js?v=__VERSION__';
import { day } from '../question.js?v=__VERSION__';
import { Group } from './group.js?v=__VERSION__';
import { Folder } from './group-folder.js?v=__VERSION__';
import { ArrivalLinks, Choices, Later, Notice, exposes } from './grouped.js?v=__VERSION__';
import { CHECKED } from './home-reading.js?v=__VERSION__';
import { Line as Direct } from './direct.js?v=__VERSION__';
import { Badge } from '../ui/badge.js?v=__VERSION__';
/** @import { Store } from '../ui/machine.js?v=__VERSION__' */
/** @import { Group as Held } from './group.js?v=__VERSION__' */
/** @import { Checked, Flows, Message, Places, Said, State } from './home-reading.js?v=__VERSION__' */

// The page's places after the groups, in the order they are drawn.
const PLACES = ['acts', 'left', 'borrowed', 'open', 'join', 'make', 'running', 'lent'];
// The places drawn only once the person is in a group: in none, the page
// offers joining, then making, alone.
// `running` is not a member place: Stop and Start are there before a
// group (running-here.js `Running`; its group-free test in home.test.mjs).
const MEMBERS = ['acts', 'open', 'lent'];

/** @type {Record<Exclude<State['at']['said'], Checked>, (q: Said, u: string) => string>} */
const SAID = {
  none: () => '',
  made: (query, invite) =>
    `You made ${query.made}. ${query.also ? `${query.also} ` : ''}${invite}Open its group to invite someone.`,
  joined: (query, invite) =>
    `You’re in ${query.joined}${query.person ? `, as ${query.person}.` : ' already.'} ${invite}`,
  left: (query) =>
    `You left ${query.left}. Rejoining needs a new invitation, and this computer can’t rejoin yet.`,
};

// What was done here, said once, and the folder that could not be made
// when one could not: at the page's top (`SAID`), or, the connection's
// check, beside its button (`CHECKED`).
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

// The page's foot. The connection, a section of its own (#25), once in a
// group, as in none nothing is lent to reach: direct connections on this
// WiFi (direct.js), then, for someone who cannot wait for this computer to
// find out on its own (KEEP_GOING_AT_HOME 7), a form, as ./reach.js is,
// whose answer, `said` (`placed`), a state in a badge, and for none what
// to do, is said beside its button and takes the focus once nothing above
// it is still drawing (`held`), as the page opens again at its top. Its
// button is not yellow (look.css): not the page's thing to do, but a check
// for when something is wrong. Then the page's address, drawn last, once
// no feature's file `holds` it while it reads: a driver reads the whole
// page once it is there (web/tests/home.mjs `all`).
/** @param {{ s: State, held: boolean, said: string, member: boolean }} props */
function Foot({ s: state, held, said, member }) {
  const answer = useRef(/** @type {HTMLSpanElement | null} */ (null));
  useEffect(() => {
    if (said && !held) answer.current?.focus();
  }, [held]);
  return html`
    ${
      member &&
      html`<section id="connection">
      <h2>Connection</h2>
      <${Direct} />
      <form method="post" action="/connection"><p><button>Check the connection</button> <span role="status" tabindex="-1" ref=${answer}>${said && html`<${Badge}>${said}<//>`}${said === CHECKED.nowhere && ' Check this computer is online.'}</span></p></form>
    </section>`
    }
    ${!held && html`<p class="address">Your home page, the same address each time svrngs starts: ${state.origin}/</p>`}
  `;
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
  const [said, checked] = placed(state);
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
  const member = groups.length > 0;
  // "What you lend" waits until "What can act for you" is read, which draws
  // above it, so the two never trade places as they load.
  const after = PLACES.map((place) => {
    const waiting = place === 'lent' && flows.acts.holds(state);
    const drawn = !waiting && (member || !MEMBERS.includes(place)) && Place(place);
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
    ${exposes(state, 'connection') && html`<${Foot} s=${state} held=${held} said=${checked} member=${member} />`}
  `;
}

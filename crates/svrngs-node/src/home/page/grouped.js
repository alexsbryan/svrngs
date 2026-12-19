// SPDX-License-Identifier: AGPL-3.0-or-later
// The home page's one layout (the operator, 2026-12-04: the frozen `/?ui=a`
// went): a destination at a time. Hidden groups and home places stay
// mounted: their reads still supply the computer-wide access and lending
// controls.
import { html } from '../ui/view.js?v=__VERSION__';
import { once, whose } from '../question.js?v=__VERSION__';
import { counted } from '../ui/door.js?v=__VERSION__';
import { Badge } from '../ui/badge.js?v=__VERSION__';
import { CodeView } from './code-view.js?v=__VERSION__';
/** @import { Drawn } from '../ui/view.js?v=__VERSION__' */
/** @import { State } from './home-reading.js?v=__VERSION__' */
/** @import { Group, PlaceName } from './group.js?v=__VERSION__' */
/** @import { Told } from './group-reading.js?v=__VERSION__' */

// Each destination by the address's `view`: its name, as its link and
// the trail (`trail`) say it, and the places it shows (`exposes`).
/** @type {Record<string, { name: string, shows: readonly string[] }>} */
const VIEWS = {
  groups: { name: 'All your groups', shows: [] },
  computer: { name: 'This computer', shows: ['lent', 'borrowed', 'connection'] },
  share: { name: 'Share', shows: ['lent'] },
  settings: { name: 'Settings', shows: ['lent', 'network', 'acts', 'connection'] },
  open: { name: 'Open a link', shows: ['open'] },
  join: { name: 'Join a group', shows: ['join', 'borrowed'] },
  make: { name: 'Make a group', shows: ['make'] },
  left: { name: 'Groups you left', shows: ['left'] },
};
// The destinations every page links to; each other view is under the first.
const ROOTS = ['groups', 'share', 'computer', 'settings'];
// A view's name, '' for an address's `view` that names none.
/** @param {string} view */
const titled = (view) => (Object.hasOwn(VIEWS, view) && VIEWS[view]?.name) || '';

// A page's address: a group's, a lend's on This computer
// (`?view=computer&lend=`), or a view's.
/** @param {string | null} [view] @param {string | null} [group] @param {string | null} [lend] */
export function address(view = 'groups', group = '', lend = '') {
  if (group) return `/?${new URLSearchParams({ group })}`;
  if (lend) return `/?${new URLSearchParams({ view: 'computer', lend })}`;
  return view && view !== 'groups' ? `/?${new URLSearchParams({ view })}` : '/';
}

// The lend whose own page the address opens, drawn by what-you-lend.js
// `Lending` with only What you lend shown, and the page's foot; '' on
// any other page. Each lend has a page, as each group has, so This
// computer stays a short overview (the operator, 2026-12-05).
/** @param {State} state */
export const lendShown = (state) =>
  (!state.q.group && state.q.view === 'computer' && state.q.lend) || '';

// Whose `name` lent by `key` in group `namespace` is, as its group's lends
// were last read: "Dee’s plotter", or its name alone before.
/** @param {State} state @param {string} namespace @param {string} key @param {string} name */
const lentBy = (state, namespace, key, name) => {
  const lent = state.reads[namespace]?.told?.lends?.lent ?? [];
  const lend = lent.find((one) => one.key === key && one.name === name);
  return lend ? `${lend.person}’s ${name}` : name;
};

// The title of the lend's code the address opens (code-view.js), by its
// group, its lender's key and its name; '' on any other page.
/** @param {State} state @returns {string} */
export function codeShown(state) {
  const { group, view, namespace, key, name } = state.q;
  if (group || view !== 'code' || !namespace || !key || !name) return '';
  return `${lentBy(state, namespace, key, name)}: its code`;
}

// In no group yet, All your groups leads with joining, then making, what
// a newcomer came to do, then what they borrowed by a link, and the
// destinations follow them (home-page.js):
// June's first look starts at the box for the link someone sent her (the
// operator, 2026-10-26; browser::the_home_page_says_what_it_is_for). Once
// joined or made, the address says so (`?joined=`, `?made=`) and the
// groups read hold one, so the overview is as it always is.
/** @param {State} state */
export const newcomer = (state) =>
  !state.q.group && (state.q.view ?? 'groups') === 'groups' && state.groups?.length === 0;

/** @param {State} state @param {string} place */
export function exposes(state, place) {
  const view = state.q.view ?? 'groups';
  if (newcomer(state) && ['join', 'make', 'borrowed'].includes(place)) return true;
  if (lendShown(state)) return place === 'lent' || place === 'connection';
  if (codeShown(state)) return false;
  if (state.q.group || !Object.hasOwn(VIEWS, view)) return false;
  return VIEWS[view]?.shows.includes(place) === true;
}

// The colour a group is drawn in on every page, one of look.css's six
// `data-colour`s, derived from its id.
/** @param {string} id */
export const colour = (id) => {
  let hash = 0;
  for (const char of id) hash = (hash * 31 + char.charCodeAt(0)) % 6;
  return hash;
};
/** @param {Group} group */
const named = (group) => group.name ?? 'A group whose name cannot be read';

// Where the page the address opens sits: under which root, All your
// groups or This computer, and its own name; none for a root, nor for a
// page not available here, as one step is no path. No page here is
// deeper than one under a root.
/** @param {State} state @returns {[root: string, here: string] | null} */
export function trail(state) {
  const { group, view } = state.q;
  const lend = lendShown(state);
  if (lend) return ['computer', lend];
  const code = codeShown(state);
  if (code) return ['groups', code];
  if (group) {
    const found = state.groups?.find((one) => one.id === group && !one.left);
    return found ? ['groups', named(found)] : null;
  }
  const name = view && !ROOTS.includes(view) ? titled(view) : '';
  return name === '' ? null : ['groups', name];
}

// The trail as a breadcrumb under the navigation: its root a link back
// up, then the page it is on. Its separators are look.css's, never read.
/** @param {{ s: State }} props */
function Trail({ s: state }) {
  const [root, here] = trail(state) ?? [];
  if (!root) return null;
  return html`<nav class="trail" aria-label="Breadcrumb"><ol><li><a href=${address(root)}>${titled(root)}</a></li><li aria-current="page">${here}</li></ol></nav>`;
}

// A group's card says what a person opens its page to learn, from what its
// hidden section last read (group-reading.js `Told`): no read is added.
// Nothing is said until it has told; when either read failed, that is said, never the
// older answer as now's; and versions to review only when that was read.
/** @param {{ told?: Told }} props */
function Live({ told }) {
  if (!told) return null;
  const { people, lends } = told;
  if (!told.fresh || !people || !lends)
    return html`<small>This computer cannot read who is on now.</small>`;
  const [all, on] = counted(people, [], lends);
  const changed = lends.changed?.length ?? 0;
  const count = once(lends.lent).length;
  return html`<small>${on}/${all} online · ${count} ${count === 1 ? 'app' : 'apps'}${changed > 0 && ` · ${changed} to review`}</small>`;
}

// The overview's cards, each marked a group's by a badge beside its link,
// never in it, so a link is named by its group alone (#25, as #26 had it).
// Who the person is in a group is said once above the cards when it is the
// same in every one, as it mostly is, and on a card only when it differs
// or cannot be read there.
/** @param {{ s: State }} props */
function GroupLinks({ s: state }) {
  const groups = (state.groups ?? []).filter((group) => !group.left);
  const who = groups[0]?.person ?? null;
  // A group an older svrngs made has nobody in it (group.js `older`), so its
  // card says that, and it never splits who the person is elsewhere.
  const same = who !== null && groups.every((group) => 'older' in group || group.person === who);
  const cards = groups.map((group) => {
    const made = group.made && html`<span> (${whose(group.made)})</span>`;
    const here = group.person
      ? `You are ${group.person} here.`
      : (group.older ?? 'This computer cannot say who you are here.');
    return html`<li data-colour=${colour(group.id)}><${Badge}>Group<//> <a href=${address('groups', group.id)}>${named(group)}${made}</a>${(!same || 'older' in group) && html`<small>${here}</small>`}<${Live} told=${state.reads[group.id]?.told} /></li>`;
  });
  return html`${same && html`<p>You are ${who} here.</p>`}<ul class="group-list">${cards}</ul>`;
}

// What needs the person on a group's page, a new version to review, is
// said directly under its banner (home-page.js gives it to group.js
// `Group`), where they look first, never above the banner among the rules.
/** @param {{ s: State, g: Group }} props */
export function Notice({ s: state, g: group }) {
  const changes = state.reads[group.id]?.told?.lends?.changed;
  if (!changes || changes.length === 0) return null;
  return html`
    <p class="grouped-notice"><a href=${`${address('settings')}&review=${encodeURIComponent(group.id)}`}>${changes.length} ${changes.length === 1 ? 'app has a new version' : 'apps have new versions'} you can review.</a> Your current versions keep running.</p>
  `;
}

/** @param {{ s: State }} props */
function Context({ s: state }) {
  const groups = /** @type {Group[]} */ (state.groups);
  if (state.q.group) {
    const found = groups.some((group) => group.id === state.q.group && !group.left);
    return (
      !found &&
      html`<p class="bad">Group unavailable. <a href=${address('left')}>Groups you left</a>.</p>`
    );
  }
  const view = state.q.view ?? 'groups';
  if (codeShown(state)) return null;
  if (!Object.hasOwn(VIEWS, view))
    return html`<p class="bad">This page is not available. Choose a destination above.</p>`;
  // A lend's page is headed by its line, which `Lending` draws.
  if (['computer', 'settings'].includes(view))
    return !lendShown(state) && html`<h1>${titled(view)}</h1>`;
  if (view === 'left' && !groups.some((group) => group.left))
    return html`<p>You have no groups you left on this computer.</p>`;
  return null;
}

/** @param {{ s: State }} props */
export function Navigation({ s: state }) {
  // The page the address opens: a group's, a lend's, or a view's.
  const at =
    (state.q.group && 'group') || (lendShown(state) && 'lend') || (state.q.view ?? 'groups');
  /** @param {string} view */
  const link = (view) =>
    html`<a href=${address(view)} aria-current=${at === view ? 'page' : undefined}>${titled(view)}</a> `;
  return html`
    <nav class="grouped-nav" aria-label="Your groups" data-view=${at}>
      <p>${((state.groups?.length ?? 0) > 0 ? ROOTS : ['groups', 'computer', 'settings']).map(link)}</p>
      ${at === 'groups' && html`<${GroupLinks} s=${state} /><p>${['join', 'make', 'open', 'left'].map(link)}</p>`}
    </nav>
    <${Trail} s=${state} />
    <${Context} s=${state} />
  `;
}

// The destinations, but a newcomer's (`Later`), then, in no group, that
// it is so: where joining and making are, their own headings say. A lend's
// code, when the address opens it, under them.
/** @param {{ s: State }} props */
export function Choices({ s: state }) {
  const code = codeShown(state);
  const first = state.q.view === 'share' && state.groups?.length === 0;
  return html`
    ${!newcomer(state) && html`<${Navigation} s=${state} />`}
    ${code && html`<${CodeView} s=${state} title=${code} />`}
    ${state.groups?.length === 0 && html`<p class="none">You’re in no group yet.${first && html` <a href="/">Join or make a group</a>`}</p>`}
  `;
}

// A newcomer's destinations, after joining and making (`newcomer`).
/** @param {{ s: State }} props */
export const Later = ({ s: state }) => newcomer(state) && html`<${Navigation} s=${state} />`;

/** @param {{ g?: Group }} props */
export function ArrivalLinks({ g: group }) {
  return html`<p>${group && html`<a href=${address('groups', group.id)}>Continue to ${group.name ?? 'your group'}</a> `}<a href="/">All your groups</a></p>`;
}

// Keep the two sources of apps distinct. People is the focus target after removal and the shortcut past a long index.
/** @param {{ draw: (names: readonly PlaceName[]) => Drawn, s: Pick<import('./group-reading.js?v=__VERSION__').State, 'id'> }} props */
export function GroupPlaces({ draw, s: { id } }) {
  return html`
    <div class="commons">
      <div class="shared">
        <header><h2>Shared apps</h2><a href=${`#people-${id}`}>People</a><a class="share" href=${`${address('share')}&${new URLSearchParams({ for: id })}`}>Share from this computer</a></header>
        <details class="group-place"><summary>Add an app</summary><p>Everyone in this group can open these apps. Add your own under Shared files → apps, one folder per app with its index.html.</p>${draw(['shelf'])}</details>
        ${draw(['index'])}<h2>Shared files</h2>${draw(['folder'])}
      </div>
      <div class="members">
        <h2 id=${`people-${id}`} tabindex="-1">People</h2>
        ${draw(['people', 'removals', 'visits', 'links'])}
        <details class="group-place"><summary>Manage this group</summary>${draw(['show', 'leave'])}</details>
      </div>
    </div>
  `;
}

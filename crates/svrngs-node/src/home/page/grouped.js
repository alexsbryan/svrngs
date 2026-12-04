// SPDX-License-Identifier: AGPL-3.0-or-later
// B is the home page's layout. It changes presentation only. Hidden groups and
// home places stay mounted: their reads still supply the computer-wide access
// and lending controls.
import { html } from '../ui/view.js?v=__VERSION__';
import { once, whose } from '../question.js?v=__VERSION__';
import { counted } from '../ui/door.js?v=__VERSION__';
/** @import { Drawn } from '../ui/view.js?v=__VERSION__' */
/** @import { State } from './home-reading.js?v=__VERSION__' */
/** @import { Group, PlaceName } from './group.js?v=__VERSION__' */
/** @import { Told } from './group-reading.js?v=__VERSION__' */

/** @type {Record<string, readonly string[]>} */
const VIEWS = {
  groups: ['borrowed'],
  computer: ['acts', 'running', 'lent', 'connection'],
  open: ['open'],
  join: ['join', 'borrowed'],
  make: ['make'],
  left: ['left'],
};

/** @param {string | null} [view] @param {string | null} [group] */
export function address(view = 'groups', group = '') {
  if (group) return `/?${new URLSearchParams({ group })}`;
  return view && view !== 'groups' ? `/?${new URLSearchParams({ view })}` : '/';
}

/** @param {State} state @param {string} place */
export function exposes(state, place) {
  const view = state.q.view ?? 'groups';
  if (!state.grouped) return true;
  return !state.q.group && Object.hasOwn(VIEWS, view) && VIEWS[view]?.includes(place) === true;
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
  return html`<small>On now: ${on} of ${all}. Shared apps: ${once(lends.lent).length}.${changed > 0 && ` New versions to review: ${changed}.`}</small>`;
}

// Plain-English tooltips for connection jargon (issue #25): wraps matched
// phrases in focusable spans without altering the text content read by tests.
const TIP_RE =
  /the place [^.]+? usually meets|anywhere(?: else)? [^.]+? usually meets?|[Ww]here your group usually meets|[Tt]he public way|so nothing changed|the way they usually do|its backup|[Dd]irect connections/g;

/** @param {string} phrase */
function tipFor(phrase) {
  const low = phrase.toLowerCase();
  if (low === 'the public way')
    return 'The shared connection server svrngs uses to reach your groups across networks.';
  if (low === 'so nothing changed')
    return 'Your current connection path is already working, so svrngs stayed on it.';
  if (low === 'the way they usually do')
    return 'Over your group’s normal internet connection instead of a direct local WiFi link.';
  if (low === 'direct connections')
    return 'Let phones on the same local WiFi connect straight to this computer instead of going over the internet.';
  if (low === 'its backup')
    return 'An automatic fallback server used when neither the public server nor your group’s own server answers.';
  return 'The private meeting server configured for your group.';
}

/** @param {string} text @returns {Drawn} */
export function withTips(text) {
  /** @type {Drawn[]} */
  const out = [];
  let at = 0;
  for (const match of text.matchAll(TIP_RE)) {
    const start = match.index ?? 0;
    if (start > at) out.push(text.slice(at, start));
    const phrase = match[0];
    out.push(html`<span class="tip" tabindex="0" data-tip=${tipFor(phrase)}>${phrase}</span>`);
    at = start + phrase.length;
  }
  if (at === 0) return text;
  if (at < text.length) out.push(text.slice(at));
  return out;
}

// The overview's cards. Who the person is in a group is said once above
// the cards when it is the same in every one, as it mostly is, and on a
// card only when it differs or cannot be read there.
/** @param {{ s: State }} props */
function GroupLinks({ s: state }) {
  const groups = (state.groups ?? []).filter((group) => !group.left);
  const who = groups[0]?.person ?? null;
  const same = who !== null && groups.every((group) => group.person === who);
  const cards = groups.map((group) => {
    const made = group.made ? ` (${whose(group.made)})` : '';
    const here = group.person
      ? `You are ${group.person} here.`
      : 'This computer cannot say who you are here.';
    return html`<li><span class="kind">Group</span><a href=${address('groups', group.id)} aria-current=${group.id === state.q.group ? 'page' : undefined}>${group.name ?? 'A group whose name cannot be read'}${made}</a>${!same && html`<small>${here}</small>`}<${Live} told=${state.reads[group.id]?.told} /></li>`;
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
    <p class="grouped-notice"><a href=${`${address('computer')}&review=${encodeURIComponent(group.id)}`}>${changes.length} ${changes.length === 1 ? 'app has a new version' : 'apps have new versions'} you can review.</a> Your current versions keep running.</p>
  `;
}

/** @param {{ s: State }} props */
function Context({ s: state }) {
  const groups = /** @type {Group[]} */ (state.groups);
  if (state.q.group) {
    const found = groups.some((group) => group.id === state.q.group && !group.left);
    return (
      !found &&
      html`<p class="bad">This group is not available here. Open All your groups to choose another, or to see Groups you left.</p>`
    );
  }
  const view = state.q.view ?? 'groups';
  if (!Object.hasOwn(VIEWS, view))
    return html`<p class="bad">This page is not available. Choose a destination above.</p>`;
  if (view === 'computer')
    return html`<h1>This computer</h1><p>Permissions, apps you share, and network settings for this computer across your groups.</p>`;
  if (view === 'left' && !groups.some((group) => group.left))
    return html`<p>You have no groups you left on this computer.</p>`;
  return null;
}

/** @param {{ s: State }} props */
export function Navigation({ s: state }) {
  const view = state.q.view ?? 'groups';
  const overview = !state.q.group && view === 'groups';
  return html`
    <nav class="grouped-nav" aria-label="Your groups" data-view=${state.q.group ? 'group' : view}>
      <p><a href=${address()} aria-current=${overview ? 'page' : undefined}>All your groups</a> <a href=${address('computer')} aria-current=${!state.q.group && view === 'computer' ? 'page' : undefined}>This computer</a></p>
      ${
        overview &&
        html`
        <${GroupLinks} s=${state} />
        <p><a href=${address('join')}>Join a group</a> <a href=${address('make')}>Make a group</a> <a href=${address('open')}>Open a link</a> <a href=${address('left')}>Groups you left</a></p>
      `
      }
    </nav>
    <${Context} s=${state} />
  `;
}

/** @param {{ s: State }} props */
export function Choices({ s: state }) {
  const where = state.grouped ? 'above' : 'below';
  return html`
    ${state.grouped && html`<${Navigation} s=${state} />`}
    ${state.groups?.length === 0 && html`<p class="none">You’re in no group yet. Join one ${where} from the link someone sent you, or make your own.</p>`}
  `;
}

/** @param {{ s: State, g?: Group }} props */
export function ArrivalLinks({ s: state, g: group }) {
  return html`<p>${state.grouped && group && html`<a href=${address('groups', group.id)}>Continue to ${group.name ?? 'your group'}</a> `}<a href="/">All your groups</a></p>`;
}

// A group's page, what is before what is done: what they share, which is
// what a person opens the page for, then who is here, the door, always
// drawn whole, a doorbell lit for each person who is on, however many,
// then its files. After those, what a person does to the
// group now and then: who they have over, with who else is visiting, and
// the invitation buttons, never folded with leaving. Last the folds.
// "Add an app" opens on what an app here is, a folder anyone can put in
// the group's files, so the shelf's apps under it read as the examples
// they are, never as the list of what a group may have.
// An app's address and its WiFi line are in its own cell's popover
// (wifi.js `Address`), being about that app, not about managing the group.
// People's heading takes the focus when someone is removed (people.js).
/** @param {{ draw: (names: readonly PlaceName[]) => Drawn }} props */
export function GroupPlaces({ draw }) {
  return html`
    <h2>Shared apps</h2>
    ${draw(['index'])}
    <h2 tabindex="-1">People</h2>
    ${draw(['people', 'removals'])}
    <h2>Shared files</h2>
    ${draw(['folder'])}
    ${draw(['visits', 'links'])}
    <details class="group-place"><summary>Add an app</summary><p>An app here is a folder in this group’s shared files, under apps: a page, index.html, and whatever it needs. Put one there, and everyone in the group can open it under Shared apps. Shared files, on this page, opens the group’s folder.</p>${draw(['shelf'])}</details>
    <details class="group-place"><summary>Manage this group</summary>${draw(['show', 'leave'])}</details>
  `;
}

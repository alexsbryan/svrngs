// SPDX-License-Identifier: AGPL-3.0-or-later
// "Join a group from a link" on the home page: the link's box, the name
// box, and Join, which names the group once the link is asked of (join.js
// JOIN). The machine is the form's own (ui/view.js `useMachine`), so
// HOME's step never sees it. This file, not join.js, names the place: the
// form imports join.js, so join.js cannot import it back
// (`import/no-cycle`), and the law reads JOIN from join.js.
import { html, useEffect, useMachine } from '../ui/view.js?v=__VERSION__';
import { Act, Field } from '../ui/parts.js?v=__VERSION__';
import { BORROWED, FIRST, JOIN, lent, who } from './join.js?v=__VERSION__';
import { once } from '../question.js?v=__VERSION__';
import { Badge } from '../ui/badge.js?v=__VERSION__';
import { address } from './grouped.js?v=__VERSION__';
/** @import { Drawn } from '../ui/view.js?v=__VERSION__' */
/** @import { PlaceProps } from './home-reading.js?v=__VERSION__' */
/** @import { Group } from './group.js?v=__VERSION__' */
/** @import { Told } from './group-reading.js?v=__VERSION__' */
/** @import { Kept } from './join.js?v=__VERSION__' */

/** @param {PlaceProps} props */
function JoinForm({ home }) {
  const [state, send] = useMachine('JOIN', JOIN(home), FIRST);
  /** @param {{ currentTarget: HTMLInputElement }} typing */
  const typed = (typing) =>
    send({ type: 'typed', field: 'person', value: typing.currentTarget.value });
  const as = who(state) ? ` as ${who(state)}` : '';
  const busy = state.at.join === 'joining' || state.at.join === 'waiting';
  const doing = { state: busy ? 'busy' : 'idle' };
  const join =
    state.for &&
    html`
      <${Act}
        words=${`Join ${state.for[0]}${as}`}
        doing=${doing}
        on=${{ type: 'join' }}
        send=${send}
      />
    `;
  return html`
    <section id="join">
      <h2>Join a group from a link</h2>
      <p>
        <${Field}
          name="link"
          words="The link someone sent you: "
          value=${state.link}
          send=${send}
        />
        <label hidden=${Boolean(state.for?.[1])}>
          ${'Your name in it (can’t be changed later): '}
          <input name="person" value=${state.person} onInput=${typed} />
        </label>
        ${join}
      </p>
      <p role="status">${state.why}</p>
      ${(state.held ?? []).length > 0 && html`<ul>${(state.held ?? []).map(([id, name]) => html`<li><a href=${address('groups', id)}>Open ${name}</a></li>`)}</ul>`}
    </section>
  `;
}

// "Lent to your group": each lend a library's link kept here opens, its
// "What you can use" on This computer: each group a cell, its badge beside
// the link to its page, never in it, and how many apps it shares as its
// card says (grouped.js `Live`), the count and its word never broken
// apart, nothing before its read; then each lend a
// library's link lent you, Open described by what the link says it is,
// read again on each of HOME's rounds; one its library stopped says so in
// Open's place, and is not asked again. Each has Remove, named with what
// it removes, with no dialog: the link is still where it was sent. Nothing
// is drawn with no group and no link kept. Joining, its links alone.
/** @param {Group} group @param {Told | undefined} told */
const cell = (group, told) => {
  const apps = told?.fresh && told.lends ? once(told.lends.lent).length : null;
  return html`<li><${Badge}>Group<//> <a href=${address('groups', group.id)}>${group.name ?? 'A group whose name cannot be read'}</a>${apps !== null && ` · ${apps}\u00a0${apps === 1 ? 'app' : 'apps'}`}</li>`;
};

/** @param {PlaceProps} props */
function Using({ s: { round, groups, reads, q } }) {
  const [state, send] = useMachine('BORROWED', BORROWED, { at: { borrowed: 'reading' } });
  useEffect(() => send({ type: 'read' }), [round]);
  const rows = state.rows ?? [];
  // The groups on This computer alone: joining shows a library's links.
  const held = q.view === 'computer' ? (groups ?? []).filter((group) => !group.left) : [];
  if (state.at.borrowed !== 'unread' && !rows.length && !held.length) return null;
  const cells = held.map((group) => cell(group, reads[group.id]?.told));
  const each = rows.map((row) => {
    const [label, lend, , to, stopped] = row;
    const open = html` <a href=${`/to?${new URLSearchParams({ lend: label })}`} target="_blank" aria-describedby=${`lent-${label}`}>Open ${lend}</a>`;
    const remove = () => send({ type: 'remove', label });
    const named = `Remove ${lend}, lent to ${to}`;
    return html`<li key=${label}><span id=${`lent-${label}`}>${stopped ?? lent(row)}</span>${!stopped && open} <button type="button" aria-label=${named} onClick=${remove}>Remove</button></li>`;
  });
  // A list is drawn only with something in it: an empty one is still announced.
  return html`<section id="using"><h2>What you can use</h2>${cells.length > 0 && html`<ul class="cells">${cells}</ul>`}${links(state, each)}</section>`;
}

// The links a library lent you, or why they cannot be read; and why one
// could not be removed, below them.
/** @param {Kept} state @param {Drawn[]} each */
const links = (state, each) =>
  state.at.borrowed === 'unread'
    ? html`<p>This computer cannot read the links a library sent you: ${state.why}</p>`
    : html`${each.length > 0 && html`<ul id="borrowed">${each}</ul>`}${state.unremoved && html`<p>${state.unremoved}</p>`}`;

/** @type {{ join: (props: PlaceProps) => Drawn, borrowed: (props: PlaceProps) => Drawn }} */
export const view = { join: JoinForm, borrowed: Using };

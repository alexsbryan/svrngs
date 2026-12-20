// SPDX-License-Identifier: AGPL-3.0-or-later
// "Join a group from a link" on the home page: the link's box, the name
// box, and Join, which names the group once the link is asked of (join.js
// JOIN). The machine is the form's own (ui/view.js `useMachine`), so
// HOME's step never sees it. This file, not join.js, names the place: the
// form imports join.js, so join.js cannot import it back
// (`import/no-cycle`), and the law reads JOIN from join.js.
import { html, useEffect, useMachine } from '../ui/view.js?v=__VERSION__';
import { Act, Field } from '../ui/parts.js?v=__VERSION__';
import { BORROWED, FIRST, JOIN, lent, pressed, who } from './join.js?v=__VERSION__';
import { address } from './grouped.js?v=__VERSION__';
/** @import { Drawn } from '../ui/view.js?v=__VERSION__' */
/** @import { PlaceProps } from './home-reading.js?v=__VERSION__' */
/** @import { Kept } from './join.js?v=__VERSION__' */

/** @param {PlaceProps} props */
function JoinForm({ home }) {
  const [state, send] = useMachine('JOIN', JOIN(home), FIRST);
  /** @param {{ currentTarget: HTMLInputElement }} typing */
  const typed = (typing) =>
    send({ type: 'typed', field: 'person', value: typing.currentTarget.value });
  const as = who(state) ? ` as ${who(state)}` : '';
  const doing = { state: pressed(state) ? 'busy' : 'idle' };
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

// A link kept from a library stays available even with no groups. Group apps live on All your groups.
/** @param {PlaceProps} props */
function Using({ s: { round } }) {
  const [state, send] = useMachine('BORROWED', BORROWED, { at: { borrowed: 'reading' } });
  useEffect(() => send({ type: 'read' }), [round]);
  const rows = state.rows ?? [];
  if (state.at.borrowed !== 'unread' && !rows.length) return null;
  const each = rows.map((row) => {
    const [label, lend, , to, stopped] = row;
    const open = html` <a href=${`/to?${new URLSearchParams({ lend: label })}`} target="_blank" aria-describedby=${`lent-${label}`}>Open ${lend}</a>`;
    const remove = () => send({ type: 'remove', label });
    const named = `Remove ${lend}, lent to ${to}`;
    return html`<li key=${label}><span id=${`lent-${label}`}>${stopped ?? lent(row)}</span>${!stopped && open} <button type="button" aria-label=${named} onClick=${remove}>Remove</button></li>`;
  });
  // A list is drawn only with something in it: an empty one is still announced.
  return html`<section id="using"><h2>What you can use</h2>${links(state, each)}</section>`;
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

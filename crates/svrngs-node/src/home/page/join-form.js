// SPDX-License-Identifier: AGPL-3.0-or-later
// "Join a group from a link" on the home page: the link's box, the name
// box, and Join, which names the group once the link is asked of (join.js
// JOIN). The machine is the form's own (ui/view.js `useMachine`), so
// HOME's step never sees it. This file, not join.js, names the place: the
// form imports join.js, so join.js cannot import it back
// (`import/no-cycle`), and the law reads JOIN from join.js.
import { html, useEffect, useMachine } from '../ui/view.js?v=__VERSION__';
import { machine } from '../ui/machine.js?v=__VERSION__';
import { Act, Field } from '../ui/parts.js?v=__VERSION__';
import { BORROWED, FIRST, JOIN, lent, who } from './join.js?v=__VERSION__';
/** @import { Drawn } from '../ui/view.js?v=__VERSION__' */
/** @import { PlaceProps } from './home-reading.js?v=__VERSION__' */

/** @param {PlaceProps} props */
function JoinForm({ home }) {
  const [state, send] = useMachine(() => machine('JOIN', JOIN(home), FIRST));
  /** @param {{ currentTarget: HTMLInputElement }} typing */
  const typed = (typing) =>
    send({ type: 'typed', field: 'person', value: typing.currentTarget.value });
  const as = who(state) ? ` as ${who(state)}` : '';
  const doing = { state: state.at.join === 'joining' ? 'busy' : 'idle' };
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
      <p>${state.why}</p>
    </section>
  `;
}

// "Lent to your group": each lend a library's link kept here opens, its
// Open described by what the link says it is, read again on each of HOME's
// rounds; one its library stopped says so in Open's place, and is not asked
// again. Each has Remove, named with what it removes, with no dialog: the
// link is still where it was sent. Nothing is drawn while no link is kept.
/** @param {PlaceProps} props */
function Lent({ s: { round } }) {
  const [state, send] = useMachine(() =>
    machine('BORROWED', BORROWED, { at: { borrowed: 'reading' } }),
  );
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
  const list =
    state.at.borrowed === 'unread'
      ? html`<p>This computer cannot read the links a library sent you: ${state.why}</p>`
      : html`<ul>${each}</ul><p>${state.unremoved}</p>`;
  return html`<section id="borrowed"><h2>Lent to your group</h2>${list}</section>`;
}

/** @type {{ join: (props: PlaceProps) => Drawn, borrowed: (props: PlaceProps) => Drawn }} */
export const view = { join: JoinForm, borrowed: Lent };

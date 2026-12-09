// SPDX-License-Identifier: AGPL-3.0-or-later
// "This computer’s svrngs": what UPDATE (update.js) says, its one button
// when the page offers a new one, and the page’s word for each answer. It
// is drawn above the groups, so a new svrngs is seen as the page opens, and
// says nothing while it is current or before it has asked. A check that
// could not be judged is said, with Try again, which stays in place, said
// busy, while the check it asked for runs, so the focus stays on it.
// Below it, when svrngs is not at its chosen port this run, home.rs `elsewhere`'s line.
import { html, useEffect, useMachine, useState } from '../ui/view.js?v=__VERSION__';
import { Copy } from '../ui/copy.js?v=__VERSION__';
import { get } from './routes.js?v=__VERSION__';
import { START, UPDATE } from './update.js?v=__VERSION__';
/** @import { State } from './update.js?v=__VERSION__' */
/** @import { Drawn } from '../ui/view.js?v=__VERSION__' */

const QUIET = new Set(['checking', 'current', 'packaged', 'dismissed']);

/** @param {State} state */
const said = (state) => {
  switch (state.at.update) {
    case 'available':
      return 'A new svrngs is ready. It comes from the page this computer was installed from, and is checked against the svrngs release key’s signature before it replaces this one.';
    case 'held':
      return state.why ?? '';
    case 'updating':
      return 'Updating svrngs. This page restarts it when the new one is in place.';
    case 'updated':
      return 'Updated. Restarting svrngs…';
    case 'stuck':
      return 'Updated. If this page does not come back, open svrngs from Start, Applications, or your applications menu.';
    case 'refused':
      return `The update did not finish: ${(state.why ?? 'the page’s answer could not be used').replace(/\.$/, '')}.`;
    case 'unread':
      return `Couldn’t check for updates: ${state.why ?? 'the page did not answer'}.`;
    case 'rechecking':
      return 'Checking for updates…';
    case 'checking':
    case 'current':
    case 'packaged':
    case 'dismissed':
      return '';
  }
};

// Where svrngs is, said once as the page opens: GET /port's line, or none at
// the shared port. Unread, the line is not drawn; svrngs's other reads say so.
const usePort = () => {
  const [port, setPort] = useState(/** @type {{ said: string, run: string } | null} */ (null));
  useEffect(() => void get('/port').then(setPort, () => setPort(null)), []);
  return port;
};

/** @param {{ port: { said: string, run: string } | null }} props */
const Port = ({ port }) =>
  port &&
  html`<p id="port">${port.said} <code>${port.run}</code> <${Copy} text=${port.run} words=${{ copy: 'Copy the command', copied: 'Copied.' }} /></p>`;

export function Update() {
  const [state, send] = useMachine('UPDATE', UPDATE, { at: { update: 'checking' } }, START);
  const port = usePort();
  const at = state.at.update;
  if (QUIET.has(at) && !port) return false;
  return html`
    <section id="update">
      <h2>This computer’s svrngs</h2>
      <${Port} port=${port} />
      ${!QUIET.has(at) && html`<p aria-live="polite">${said(state)}</p>`}
      ${
        (at === 'available' || at === 'refused') &&
        html`
        <p>
          <button onClick=${() => send({ type: 'update' })}>${at === 'refused' ? 'Try again' : 'Update and restart'}</button>
          <button onClick=${() => send({ type: 'later' })}>Later</button>
        </p>
      `
      }
      ${
        (at === 'unread' || at === 'rechecking') &&
        html`<p><button aria-disabled=${at === 'rechecking' ? 'true' : 'false'} onClick=${() => send({ type: 'retry' })}>Try again</button></p>`
      }
    </section>
  `;
}

/** @type {{ update: () => Drawn }} */
export const view = { update: Update };

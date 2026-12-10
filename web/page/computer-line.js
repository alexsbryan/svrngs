// SPDX-License-Identifier: AGPL-3.0-or-later
// #computer: the line computer.js offers, in a terminal's words, with Copy
// (ui/copy.js). Only the current line's instructions are drawn.
import { html } from '../ui/view.js?v=__VERSION__';
import { Copy } from '../ui/copy.js?v=__VERSION__';
/** @import { Props, State } from './page.js?v=__VERSION__' */

const SAYS = {
  installs:
    'Paste this line into Terminal and press Return. It installs svrngs, or updates it, and in about a minute a page opens with the group’s shared folder on this computer. From then on svrngs starts whenever you log in. If it can’t join, wait a minute and paste the same line again; your other groups keep working.',
  joins:
    'On this computer, paste this line in a terminal: it gets svrngs, joins you, and opens your home page, with the group’s folder on your disk. If svrngs is on this computer already, paste the link you opened on your home page instead, under “Join a group from a link”.',
  founds:
    'To make your group, paste this line in a terminal on your computer: it gets svrngs and opens your home page, where you make your group and invite people to it.',
  opens:
    'Copy this link, open your svrngs home page, and paste it under “Open a link from your group”: it opens there. If svrngs is not on this computer, open the link on your phone.',
  windows: 'Open PowerShell from Start, paste and press Enter. Windows may block this preview.',
};

const WORDS = { copy: 'Copy', copied: 'Copied', unwritten: 'Select the line and copy it' };
// A founder's line, on either system: it carries no link (`#`).
export const founds = (/** @type {State['line']} */ line) =>
  Boolean(line && ['founds', 'windows'].includes(line[0]) && !line[1].includes('#'));

/** @param {State} state @param {string} address */
function forWindows(state, address) {
  const name = state.joining?.group?.person ?? state.typed?.trim();
  const naming = ['naming', 'taken'].includes(state.at.join);
  if (!state.windowsRelease || (address.includes('#') && (!naming || !name))) return '';
  // PowerShell receives one ASCII argument; names and links are UTF-8 data.
  const bytes = new TextEncoder().encode(JSON.stringify({ address, name }));
  return `${state.windowsRelease} '${btoa(String.fromCharCode(...bytes))}'`;
}

/** @param {Props} props */
export function ComputerLine({ s: state }) {
  const [says, offered = ''] = state.line ?? [];
  const text = says === 'windows' ? forWindows(state, offered) : offered;
  const words = says === 'windows' ? { ...WORDS, copy: 'Copy Windows setup command' } : WORDS;
  // A Windows founder's command is a screenful, so it scrolls on one line (look.css `pre.code`).
  const one = says === 'windows' && founds(state.line) ? 'code' : undefined;
  return html`
    <section id="computer" hidden=${!text}>
      ${text && says && html`<p id=${says}>${SAYS[says]}</p><pre id="line" class=${one}>${text}</pre><${Copy} id="copy" text=${text} words=${words} />`}
    </section>
  `;
}

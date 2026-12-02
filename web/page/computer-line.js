// SPDX-License-Identifier: AGPL-3.0-or-later
// #computer: the line computer.js offers, in a terminal's words, with Copy
// (ui/copy.js). Only the current line's instructions are drawn.
import { html } from '../ui/view.js?v=__VERSION__';
import { Copy } from '../ui/copy.js?v=__VERSION__';
/** @import { Props } from './page.js?v=__VERSION__' */

const SAYS = {
  installs:
    'Paste this line into Terminal and press Return. It installs svrngs, or updates it, and in about a minute a page opens with the group’s shared folder on this computer. From then on svrngs starts whenever you log in. If it can’t join, wait a minute and paste the same line again; your other groups keep working.',
  joins:
    'On this computer, paste this line in a terminal: it gets svrngs, joins you, and opens your home page, with the group’s folder on your disk. If svrngs is on this computer already, paste the link you opened on your home page instead, under “Join a group from a link”.',
  founds:
    'To make your group, paste this line in a terminal on your computer: it gets svrngs and opens your home page, where you make your group and invite people to it.',
  opens:
    'Copy this link, open your svrngs home page, and paste it under “Open a link from your group”: it opens there. If svrngs is not on this computer, open the link on your phone.',
  windows: 'Try svrngs for Windows x64.',
};

const WORDS = { copy: 'Copy', copied: 'Copied', unwritten: 'Select the line and copy it' };

/** @param {Props} props */
export function ComputerLine({ s: state }) {
  // No line offered draws nothing: no words, and an empty line.
  const [says, text = ''] = state.line ?? [];
  return html`
    <section id="computer" hidden=${!says}>
      ${says && html`<p id=${says}>${SAYS[says]}</p>`}
      ${says === 'windows' && html`<a href="https://github.com/alexsbryan/svrngs/blob/main/docs/guide/start.md#try-svrngs-on-windows-x64">Windows setup</a>${text && html`<p>Already set up? Copy this link and paste it under “Join a group” on your svrngs home page. You can also join in this browser below.</p>`}`}
      ${text && html`<pre id="line">${text}</pre><${Copy} id="copy" text=${text} words=${WORDS} />`}
    </section>
  `;
}

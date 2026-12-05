// SPDX-License-Identifier: AGPL-3.0-or-later
// "What can act for you", both pages' (svrn-docs WHAT_CAN_ACT_AS_YOU §9):
// one section, folded under its heading, a list to look at when you want
// to check or stop something, never in the way. A part for each thing an
// app or a device can do for you, in PARTS' order, each an empty `div`
// until it has a row, then headed, then its rows: names, states and
// buttons, not sentences (#25; the operator, canon can-ee0b60ac0f13). Each
// page gives `parts`, part -> its rows, derived from its own state; the
// fold's open is the page's, `fold acts` (ui/parts.js `Fold`).
import { html } from './view.js?v=__VERSION__';
import { Fold } from './parts.js?v=__VERSION__';
/** @import { Drawn } from './view.js?v=__VERSION__' */

const PARTS = {
  reads: 'Saves things for you',
  opens: 'Apps using your access',
  knows: 'Sees your name',
  wifi: 'Apps exposed to devices on your WiFi',
  play: 'Apps exposed to programs on this computer',
  // Only your own devices hold your key, added by a device link (svrn-docs
  // WHAT_CAN_ACT_AS_YOU §9; question.js `deciders`), each row by group.
  decides: 'Your devices',
};

/** @typedef {keyof typeof PARTS} Part a part of the section, by its name */

/**
 * The section's props: each part's rows, by its name, a page giving the
 * parts it has; whether the fold is open; and where its fold's opening is
 * sent.
 * @typedef {object} ActsProps
 * @property {Partial<Record<Part, Drawn[]>>} parts
 * @property {boolean} [open]
 * @property {(message: { type: 'fold', fold: string, open: boolean }) => void} send
 */

/** @param {ActsProps} props */
export function Acts({ parts, open, send }) {
  const named = /** @type {[Part, string][]} */ (Object.entries(PARTS));
  const drawn = named.map(([part, head]) => {
    const lines = parts[part] ?? [];
    const shown = lines.length > 0 && [html`<h3>${head}</h3>`, lines];
    return html`<div>${shown}</div>`;
  });
  return html`
    <section id="acts">
      <${Fold} summary="What can act for you" heading=${true} fold="acts" open=${open} send=${send}>
        ${drawn}
      <//>
    </section>
  `;
}

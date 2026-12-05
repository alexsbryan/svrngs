// SPDX-License-Identifier: AGPL-3.0-or-later
// "Security", both pages' (svrn-docs WHAT_CAN_ACT_AS_YOU §9): one section,
// folded under its heading, last, a list to look at when you want to check
// or stop something, never in the way. A part for each thing an app or a
// device can do as you, in PARTS' order, each an empty `div` until it has
// a row, then headed, then its rows: names, states and buttons, not
// sentences (#25; the operator, canon can-ee0b60ac0f13). Each page gives
// `parts`, part -> its rows, derived from its own state; the fold's open
// is the page's, `fold acts` (ui/parts.js `Fold`). That every app you open
// sees your name is the guide's to say once (docs/guide/apps.md).
import { html } from './view.js?v=__VERSION__';
import { Fold } from './parts.js?v=__VERSION__';
/** @import { Drawn } from './view.js?v=__VERSION__' */

const PARTS = {
  opens: 'Apps using your access',
  // Only your own devices hold your key, added by a device link (svrn-docs
  // WHAT_CAN_ACT_AS_YOU §9; question.js `deciders`), each row by group.
  decides: 'Your devices',
  // New versions of the apps a group carries, each run as you once you say
  // yes (ui/changes.js).
  changes: 'New versions to review',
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
      <${Fold} summary="Security" heading=${true} fold="acts" open=${open} send=${send}>
        ${drawn}
      <//>
    </section>
  `;
}

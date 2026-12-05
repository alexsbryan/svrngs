// SPDX-License-Identifier: AGPL-3.0-or-later
// A badge: a word or two in a thin box, where a sentence said less at more
// length (#25; the operator, canon can-ee0b60ac0f13): a group's name
// marked as a group's, a setting's state, a check's answer. Written as a
// word and uppercased by look.css `.badge`, so a screen reader reads the
// word, never its letters one by one.
import { html } from './view.js?v=__VERSION__';
/** @import { Drawn } from './view.js?v=__VERSION__' */

/** @param {{ children: Drawn }} props */
export const Badge = ({ children }) => html`<span class="badge">${children}</span>`;

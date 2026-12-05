// SPDX-License-Identifier: AGPL-3.0-or-later
// A lend's line, both pages' (door/tile.rs): words its lender or its
// program chose, quoted, so they read as theirs and never svrngs's, in a
// block of their own under its name (look.css), so they never run into
// what svrngs says of it. No `aria-describedby` names it (the tile looks
// security read, L2): a screen reader reads it with the cell, never as
// svrngs's account of what opening it does. `dir="auto"`, so a line
// written right to left reads so.
import { html } from './view.js?v=__VERSION__';
import { isolated, named, possessive, tileTitle } from '../question.js?v=__VERSION__';
/** @import { Lend } from '../question.js?v=__VERSION__' */

/** @param {{ lend: { tile?: { line?: string } } }} props */
export const TileLine = ({ lend }) => lend.tile?.line && html`<q dir="auto">${lend.tile.line}</q>`;

// A lend's name in its cell, as question.js `cellNamed` says it: its
// tile's title in a span of its own, which look.css breaks anywhere and
// clips at its edges as it does the line (SN1 of the tile looks small
// security read); with no title, as `named` says it, the markup as before.
/** @param {{ lend: Lend }} props */
export const CellName = ({ lend }) => {
  const title = tileTitle(lend);
  return title
    ? html`${possessive(lend)} <span class="title">${isolated(title)}</span>`
    : named(lend);
};

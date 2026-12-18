// SPDX-License-Identifier: AGPL-3.0-or-later
// The group's index on the home page: what is in the group, on any port,
// drawn from the group's last read of its people and what they lend, so each
// read draws it again. What is shared grows without bound, so it is drawn
// as grids of cells, one grid under each sentence true of everything in it:
// where it runs and what opening one lets it do (question.js `may`, said
// short for many), and what Play does for a port another computer lends.
// The sentence names nothing, so the words
// outside the cells are the same for eight things and for eighty; a cell is
// a thing's name as its way in (lend-name.js), and a remark only where it
// differs. Then, in one line, the computers whose lends are not listed,
// said by why, so what a computer lends is never stale and never nobody's.
import { findApps } from '../ui/door.js?v=__VERSION__';
import { html } from '../ui/view.js?v=__VERSION__';
import { called, computers, lentBy, main, named, once } from '../question.js?v=__VERSION__';
import { LendName } from './lend-name.js?v=__VERSION__';
import { PLAYS } from './play.js?v=__VERSION__';
/** @import { Lends, Lent, PlaceProps } from './group.js?v=__VERSION__' */
/** @import { PeopleRow } from '../question.js?v=__VERSION__' */
/** @import { Drawn } from '../ui/view.js?v=__VERSION__' */

// Why a computer's lends are not listed, by how its read names it; `a|b`
// is the word for one computer, then for several.
const UNLISTED = {
  unanswered: 'did not answer, so what they lend is not listed',
  unheard: 'has|have not heard of yours yet, so what they lend is not listed yet',
  refused: 'answered without saying what they lend, so it is not listed',
  older: 'runs|run an older svrngs, so what they lend is not listed',
};

// The computers whose lends are not listed, in one line for them all: a
// sentence for each why, naming whose, every one (question.js `computers`),
// so a group with many asleep is not a line a computer.
/** @param {Lends} lends @param {PeopleRow[]} people */
const unsaid = (lends, people) =>
  Object.entries(UNLISTED)
    .flatMap(([how, why]) => {
      // Object.entries names each key a string; each is UNLISTED's, a list
      // of the lends' read.
      const whose = lends[/** @type {keyof typeof UNLISTED} */ (how)].map(
        (person) => called(people, person.person_key) ?? person.person,
      );
      const said = why.replace(/(\w+)\|(\w+)/, whose.length > 1 ? '$2' : '$1');
      return whose.length ? [`${computers(whose)} ${said}.`] : [];
    })
    .join(' ');

// Where a lend's grid comes: the group's own apps, then what people's
// computers lend that opens in a tab, the one that asks a yes last, since
// its cell takes a row of its own and a cell is read and tabbed in the
// order it is drawn; then their ports and what their lenders say is for
// programs, which lead with Play, this computer's own last, which has none.
/** @param {Lent} lend @param {string} me */
const place = (lend, me) => {
  if (lend.raw || lend.for_programs) return lend.key === me ? 3 : 2;
  if (lend.group) return 0;
  return (lend.reads ?? []).length > 0 ? 1.5 : 1;
};

// Location and consent belong to a whole list. Each opener references that list's caption by id.
/** @param {Lent} lend @param {string} me */
const says = (lend, me) => {
  if (lend.raw || lend.for_programs) return lend.key === me ? '' : PLAYS;
  if (!lend.group) return 'While the lender’s computer is on · Can write its own entries as you.';
  const rights = (lend.reads?.length ?? 0) > 0 ? 'Reads only' : 'Reads and writes its own entries';
  return `On every group computer · ${rights} as you.`;
};

/**
 * A grid's caption, its lends, the caption's id, and what a cell is drawn with.
 * @typedef {Pick<PlaceProps, 'g' | 's' | 'me'> & { caption: string, lent: Lent[], by: string, matches: (app: Lent) => boolean }} GridProps
 */

// A grid under its caption, a list named by it. `role="list"`: a list
// drawn with no markers is no list to VoiceOver without it. A lend's
// origin is its own, so it keys its cell.
/** @param {GridProps} props */
function Grid({ caption, lent, by, matches, ...props }) {
  const hidden = !lent.some(matches);
  const id = caption ? by : undefined;
  const cells = lent.map(
    (lend) =>
      html`<li key=${lend.origin} hidden=${!matches(lend)}><${LendName} l=${lend} by=${id} ...${props} /></li>`,
  );
  return html`${caption && html`<p hidden=${hidden} id=${by}>${caption}</p>`}<ul hidden=${hidden} role="list" aria-labelledby=${id}>${cells}</ul>`;
}

/** @param {PlaceProps} props */
function Index({ g: group, s: state, me, find }) {
  const { lends } = state;
  if (!lends)
    return html`<div class="index"><p>Asking each computer in the group what it lends…</p></div>`;
  const people = state.people?.people ?? [];
  // One person's things sit together: a name says whose, "Kim’s navidrome". A set is its main's cell (lend-name.js).
  const listed = lends.lent.filter((lend) => !main(lends.lent, lend));
  const lent = once(listed.map((lend) => lentBy(lend, people, me))).sort(
    (one, other) => place(one, me) - place(other, me) || named(one).localeCompare(named(other)),
  );
  const { matches, field } = findApps(lent, find);
  const caption = (/** @type {Lent} */ app) => says(app, me);
  const captions = new Set(lent.map(caption));
  const under = unsaid(lends, people) || (lent.length ? '' : 'Nobody lends anything here yet.');
  return html`
    <div class="index">
      ${field}
      ${[...captions].map(
        (words, at) =>
          html`<${Grid} matches=${matches} caption=${words} lent=${lent.filter((app) => caption(app) === words)} by=${`says-${group.id}-${at}`} g=${group} s=${state} me=${me} />`,
      )}
      ${under && html`<p>${under}</p>`}
    </div>
  `;
}

/** @type {{ index: (props: PlaceProps) => Drawn }} */
export const view = { index: Index };

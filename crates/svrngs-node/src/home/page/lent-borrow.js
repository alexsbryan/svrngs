// SPDX-License-Identifier: AGPL-3.0-or-later
// The groups a lend is lent to by a link, on its page
// (lent-row.js `LendPage`; svrn-docs rings/current/LENDING_CLUB_BORROW.md,
// "What the librarian does"): Lend by link, to a group its lender is not
// in, which says before anything is lent the short of what they can do
// and, behind its "?", an example (the operator, 2026-12-05: "Share like a
// library to anyone with a link, on your terms"; "the tldr and a question
// mark"), and gives the link to copy, a group this computer is in sent to its box
// above instead; where apps can't send to it yet, that, with the one
// button that lets them, its lender's yes (home.rs `LendChange::Sends`); then
// each group on a line of its own, from how many computers it was used
// and when, never whose (B7), with how many computers at once, empty until
// its librarian fills it, Stop lending, asked once, and New link, a stop
// and a fresh link in one press. The row's machine sends each (lend-change.js
// CHANGE, home.rs `borrowing`), and says once what a stop ended and who it
// left as they were.
import { html } from '../ui/view.js?v=__VERSION__';
import { Act, Field, Pop } from '../ui/parts.js?v=__VERSION__';
import { Copy } from '../ui/copy.js?v=__VERSION__';
import { many } from '../question.js?v=__VERSION__';
/** @import { Lend } from '../question.js?v=__VERSION__' */
/** @import { State, Message, Borrowed } from './lend-change.js?v=__VERSION__' */

/**
 * A group a lend's key lets in, as home.rs `lent` lists it: the librarian's
 * name for it, how many computers at once, and its use, how many computers,
 * the answers open and the seconds since the last, `null` when the door's
 * count can't be read; and `unsent`, where apps can't send yet: the
 * `sends:` rows the lend's lender has not allowed, each a method and a
 * path (share.rs `unsent`). A link's computers use the lend whatever these
 * say.
 * @typedef {{ name: string, at_once: number | null, used: [number, number, number | null] | null, unsent?: string[] }} Borrower
 */

// How long ago `seconds` was, in the largest whole unit.
const UNITS = Object.entries({ day: 86400, hour: 3600, minute: 60 });
const ago = (/** @type {number} */ seconds) => {
  const [unit, size] = UNITS.find(([, each]) => seconds >= each) ?? ['', 1];
  return unit ? `${many(Math.floor(seconds / size), unit)} ago` : 'just now';
};

// A group's use, as its line says it.
const use = (/** @type {Borrower['used']} */ used) => {
  if (!used) return 'svrngs can’t count its use right now';
  const [computers, open, last] = used;
  if (!computers) return 'not used since svrngs last started here';
  const when = open ? 'in use now' : `last used ${ago(last ?? 0)}`;
  return `used from ${many(computers, 'computer')}, ${when}`;
};

// The other groups, as a stop left them.
const unaffected = (/** @type {string[]} */ others) =>
  others.length ? ` ${others.join(' and ')} ${others.length === 1 ? 'is' : 'are'} unaffected.` : '';

// What the group's last change made: after a stop, who can no longer use
// it, the answers it ended, when counted, and the other groups, left as
// they were; and a link made, to copy.
/** @param {{ name: string, done?: Partial<Borrowed>, others: string[] }} props */
function Done({ name, done = {}, others }) {
  const { to, stop, link, stopped: ended } = done;
  if (!to) return null;
  const gone = link ? `${to}’s old link no longer works.` : `${to} can no longer use ${name}.`;
  const answers =
    ended != null && ended > 0
      ? ` ${many(ended, 'answer')} ${ended === 1 ? 'was' : 'were'} stopped.`
      : '';
  const said =
    stop && `${gone}${ended === 0 ? ' No answer was open.' : answers}${unaffected(others)} `;
  const copy =
    link &&
    html`Send ${to} this link: <code>${link}</code> <${Copy} key=${link} text=${link} words=${{ copy: 'Copy the link', copied: 'Copied.' }} />`;
  return html`<p>${said}${copy}</p>`;
}

/**
 * @typedef {{ lend: Lend & { borrowing?: Borrower[] }, groups?: import('./group-choice.js?v=__VERSION__').Choice[], state: State, doing: { state: string }, send: (message: Message) => void }} BorrowProps
 */

/** @param {BorrowProps & { k: Borrower }} props */
function Line({ lend, k, state, doing, send }) {
  const typed = state[`limit ${k.name}`] ?? String(k.at_once ?? '');
  /** @param {string | null} from */
  const borrow = (from) => ({ type: 'change', to: { borrow: [k.name, from, true] } });
  return html`
    <li>
      <p>${k.name}: ${use(k.used)}${k.at_once != null ? `, ${many(k.at_once, 'computer')} at once at most` : ''}.</p>
      <${Field} words="At once: " name=${`limit ${k.name}`} value=${typed} attrs=${{ type: 'number', min: 1, 'aria-label': `Computers ${k.name} may use it from at once` }} send=${send} />
      <${Act} words="Set" aria=${{ 'aria-label': `Set how many computers ${k.name} may use it from at once` }} doing=${doing} on=${{ type: 'at-once', to: k.name, value: typed }} send=${send} />
      <details>
        <summary aria-label=${`Stop lending to ${k.name}`}>Stop lending</summary>
        Stop lending ${lend.name} to ${k.name}? Their link stops working, and any answer open under it ends. <${Act} words="Yes, stop lending" doing=${doing} on=${borrow(null)} send=${send} />
      </details>
      <${Act} words="New link" aria=${{ 'aria-label': `New link for ${k.name}` }} doing=${doing} on=${borrow(state.library ?? '')} send=${send} />
    </li>
  `;
}

// What Lend to a group sends: the link asked for the group typed, or, for
// a group of this computer's, its box said instead, since such a group is
// lent to by that box and never by a link.
/**
 * @param {string} name
 * @param {import('./group-choice.js?v=__VERSION__').Choice[]} groups
 * @param {State} state
 * @returns {Message}
 */
const lendTo = (name, groups, { group = '', library = '' }) => {
  const mine = groups.find((held) => held.name?.toLowerCase() === group.trim().toLowerCase());
  if (!mine) return { type: 'change', to: { borrow: [group, library, false] } };
  const why = `You’re in ${mine.name} on this computer. To lend ${name} to it, check ${mine.name} under “Who can open it”, above, and press Save who can open this. A link is for a group you’re not in.`;
  return { type: 'refused', why };
};

// Where apps can't send to a lend yet (`Borrower.unsent`), that, and the
// one button that lets them, described by those words: its lender's yes,
// which makes no link again.
/** @param {{ name: string, unsent?: string[], doing: { state: string }, send: (message: Message) => void }} props */
const Unsent = ({ name, unsent = [], doing, send }) =>
  unsent.length > 0 &&
  html`
    <p id=${`unsent-${name}`}>Apps your friends open can’t send to ${name} at ${unsent.map((row) => row.split(' ')[1]).join(' and ')} yet. If you let them, they can, each only after the friend who opened it says yes. The links you’ve given out stay the same.</p>
    <${Act} words="Let them send" aria=${{ 'aria-describedby': `unsent-${name}` }} doing=${doing} on=${{ type: 'change', to: 'sends' }} send=${send} />
  `;

/** @param {BorrowProps} props */
export function Borrowing({ lend, groups = [], state, doing, send }) {
  if (lend.raw) return null;
  const lines = lend.borrowing ?? [];
  const others = lines.map((group) => group.name).filter((name) => name !== state.borrowed?.to);
  return html`
    <div>
      <h3>Lend by link</h3>
      <p>
        ${lend.measured?.set[0] ? `A link opens ${lend.name} only once you take away what you give each person: a link doesn’t say who is using it.` : `Anyone with the link can use ${lend.name}, with the same limits.`}
        <${Pop} id=${`link-${lend.name}`} name=${`About lending ${lend.name} by link`}>
          Like a library: say a book club you’re not in wants ${lend.name}. Type Book club below, send them the link, and they use it as you lend it, never your files, your other programs, or who else borrows it. Stop it here any time.
        <//>
      </p>
      <${Field} words="The group’s name: " name="group" value=${state.group ?? ''} send=${send} />
      <${Field} words="Your name or your library’s, as they will see it: " name="library" value=${state.library ?? ''} send=${send} />
      <${Act} words="Lend to a group" doing=${doing} on=${lendTo(lend.name, groups, state)} send=${send} />
      <${Done} name=${lend.name} done=${state.borrowed} others=${others} />
      <${Unsent} name=${lend.name} unsent=${lines[0]?.unsent} doing=${doing} send=${send} />
    </div>
    ${
      lines.length > 0 &&
      html`
      <div class="links">
        <h3>Groups with a link to ${lend.name}</h3>
        <ul aria-label=${`Groups ${lend.name} is lent to by a link`}>${lines.map((group) => html`<${Line} key=${group.name} lend=${lend} k=${group} state=${state} doing=${doing} send=${send} />`)}</ul>
      </div>
    `
    }
  `;
}

// SPDX-License-Identifier: AGPL-3.0-or-later
// "Its code", a part of a lend's own page (lent-row.js `LendPage`), and
// SHOWING, its machine, read from GET /code (source/page.rs `stands`). Not
// shown: the folder to show, prefilled with the one svrngs suggests at the
// terminal; See what would be shown lists every file and what is held back,
// then one button, which sends the token of that list, so a folder changed
// since shows nothing and its list is drawn again (page.rs `pressed`).
// Shown: who can read it and from where, what they can read and what is
// held back, each in a fold; the files and the groups added since, each
// shown by its own press and token; and Stop showing the code, which asks
// nothing. None of it lights Needs you: the lend works either way.
import { html, useMachine } from '../ui/view.js?v=__VERSION__';
import { assertNever, go, no } from '../ui/machine.js?v=__VERSION__';
import { Act, Field } from '../ui/parts.js?v=__VERSION__';
import { day, list, many } from '../question.js?v=__VERSION__';
import { again, get, refusal, sent } from './routes.js?v=__VERSION__';
import { codeAddress, size } from './code-view.js?v=__VERSION__';
/** @import { Machine } from '../ui/machine.js?v=__VERSION__' */
/** @import { Lend } from '../question.js?v=__VERSION__' */
/** @import * as HOME from './home-reading.js?v=__VERSION__' */

/**
 * A folder's files as page.rs lists them, and what it holds back, each
 * with its lender's words for why.
 * @typedef {{ files: { path: string, bytes: number, changed: number }[], held: [name: string, why: string][] }} Files
 */

/**
 * What POST /code answers a look: the folder, its files and the token a
 * yes to them sends.
 * @typedef {Files & { folder: string, token: string }} Listed
 */

/**
 * A lend's code shown (page.rs `shown`): from where, to which groups, its
 * files, those waiting and the groups not asked, each with its token, and
 * why the folder can't be read or files added since aren't offered.
 * @typedef {Files & { folder: string, groups: string, waiting: string[], unasked: string, tokens: [string, string], refused: string | null, unoffered: string | null }} Shown
 */

/**
 * A press, as page.rs `Press` takes it.
 * @typedef {{ look: string } | { yes: { folder: string, token: string } } | { files: string } | { groups: string } | 'stop' | 'not-now'} To
 */

/**
 * @typedef {object} State
 * @property {{ code: 'reading' | 'read' | 'pressing' }} at
 * @property {string} folder the folder typed
 * @property {{ suggested?: string | null, shown?: Shown } | null} [stands] none for a lend whose code is never asked about
 * @property {Listed} [listed] the list a yes would show
 * @property {string} said
 */

/**
 * @typedef {{ type: 'stands', stands: State['stands'] }
 *   | { type: 'typed', field: 'folder', value: string }
 *   | { type: 'press', to: To }
 *   | { type: 'listed', listed: Listed }
 *   | { type: 'done' }
 *   | { type: 'refused', why: string, listed?: Listed }} Message
 */

/** @typedef {{ run: 'read', failed: 'refused' } | { run: 'press', to: To, failed: 'refused' }} Effect */

/** @type {Effect} */
const READ = { run: 'read', failed: 'refused' };

// What the lender reads every time code is offered (share/code.rs PRIVACY).
const PRIVACY =
  'Look the list over: svrngs holds back files named like secrets, but it can’t see a password written inside your code. They read it from this computer while it’s on. Nothing is copied to them.';

/**
 * @param {string} lend
 * @param {HOME.PlaceProps['home']} home
 * @returns {Machine<State, Message, Effect>}
 */
export const SHOWING = (lend, home) => ({
  states: { code: ['reading', 'read', 'pressing'] },
  io: {
    read: () =>
      get(`/code?${new URLSearchParams({ lend })}`).then((stands) => ({ type: 'stands', stands })),
    // A look answers its list; any other press, once kept, has HOME read
    // the lends again, so the line says what changed.
    press: ({ to }) =>
      sent('/code', { lend, to }).then(({ response, answer }) => {
        if (!response.ok)
          return { type: 'refused', why: refusal(response, answer).message, listed: answer.list };
        if (typeof to === 'object' && 'look' in to)
          return { type: 'listed', listed: /** @type {Listed} */ (answer) };
        return again(home, () => /** @type {Message} */ ({ type: 'done' }))(answer);
      }),
  },
  step: (state, message) => {
    switch (message.type) {
      case 'stands': {
        const folder = state.folder || message.stands?.suggested || '';
        return go(state, { code: 'read' }, { stands: message.stands, folder });
      }
      case 'typed':
        return go(state, {}, { folder: message.value, listed: undefined, said: '' });
      case 'press':
        if (state.at.code === 'pressing') return no(state, 'a press is being answered');
        return go(
          state,
          { code: 'pressing' },
          { said: '' },
          { run: 'press', to: message.to, failed: 'refused' },
        );
      case 'listed':
        return go(state, { code: 'read' }, { listed: message.listed });
      case 'done':
        return go(state, { code: 'reading' }, { listed: undefined }, READ);
      case 'refused':
        return go(
          state,
          { code: 'read' },
          { said: message.why, listed: message.listed ?? state.listed },
        );
      default:
        return assertNever(state, message, 'a lend’s code');
    }
  },
});

// What a folder shows, every file with its size and when it changed, and
// what it holds back, each in a fold; the list before a yes drawn open.
/** @param {Files & { open?: boolean }} props */
function FileList({ files, held, open = false }) {
  const bytes = files.reduce((sum, file) => sum + file.bytes, 0);
  const row = (/** @type {Files['files'][number]} */ file) =>
    html`<tr><td>${file.path}</td><td>${size(file.bytes)}</td><td>${day(file.changed)}</td></tr>`;
  return html`
    <details open=${open}>
      <summary>What they can read (${many(files.length, 'file')}, ${size(bytes)})</summary>
      <table>
        <thead><tr><th scope="col">File</th><th scope="col">Size</th><th scope="col">Changed</th></tr></thead>
        <tbody>${files.map(row)}</tbody>
      </table>
    </details>
    <details open=${open && held.length > 0}>
      <summary>What’s held back (${held.length})</summary>
      <ul>${held.map(([name, why]) => html`<li>${name}: ${why}</li>`)}</ul>
    </details>
  `;
}

// The files added since a yes, at most five named, then how many more.
/** @param {string[]} waiting */
const named = (waiting) =>
  list([...waiting.slice(0, 5), ...(waiting.length > 5 ? [`${waiting.length - 5} more`] : [])]);

/**
 * What each state of the part is drawn from: the lend, the names of its
 * groups, the state, and a button for a press.
 * @typedef {{ lend: Lend, who: string, state: State, act: (words: string, to: To) => import('../ui/view.js?v=__VERSION__').Drawn }} Part
 */

// Not shown: the folder, its list once looked at, and the one yes to it.
/** @param {Part & { send: (message: Message) => void }} props */
function Unshown({ lend, who, state, act, send }) {
  const { listed } = state;
  const to = who || 'your group';
  const yes = listed && { yes: { folder: listed.folder, token: listed.token } };
  const proposed =
    lend.proposed &&
    html`<p>Your agent suggested showing ${lend.name}’s code to ${to}, from ${lend.proposed}. ${act('Not now', 'not-now')}</p>`;
  return html`
    ${proposed}
    <p>${who || 'Your group'} can’t see ${lend.name}’s code. Showing it lets their programs and agents learn how to use ${lend.name} from the code itself.</p>
    <${Field} id="code-folder" name="folder" words="Folder: " value=${state.folder} send=${send} />
    ${act('See what would be shown', { look: state.folder })}
    ${listed && html`<p>From ${listed.folder}:</p><${FileList} ...${listed} open=${true} /><p>${PRIVACY}</p>`}
    ${yes && act(`Show this code to ${to}`, yes)}
  `;
}

// The lend's code as its group reads it, read from this computer (code-view.js).
/** @param {Lend} lend @param {string} [me] */
const reader = ({ groups, name }, me) =>
  groups?.[0] &&
  me &&
  html` <a href=${codeAddress(groups[0], me, name)}>See it as your group does</a>`;

// Shown: to whom and from where, what they read, what waits, and Stop.
/** @param {Part & { shown: Shown, me?: string }} props */
function Showing({ lend, shown, me, act }) {
  const { waiting, unasked, tokens } = shown;
  const files = many(waiting.length, 'new file isn’t', 'new files aren’t');
  return html`
    <p>${shown.groups || 'None of its groups'} can read ${lend.name}’s code, from ${shown.folder} on this computer, shown since ${day(lend.source?.since ?? 0)}. Nothing is copied to them.</p>
    <p><small>People you gave a link or a key can’t.</small></p>
    ${shown.refused && html`<p class="bad">${shown.refused}</p>`}
    <${FileList} ...${shown} />
    ${waiting.length > 0 && html`<p>${files} shown: ${named(waiting)}. ${act('Show them too', { files: tokens[0] })}</p>`}
    ${shown.unoffered && html`<p>Files added since aren’t offered: ${shown.unoffered}</p>`}
    ${unasked && html`<p>${unasked} can’t read it yet: you said yes before ${lend.name} was lent to ${unasked}. ${act(`Show it to ${unasked} too`, { groups: tokens[1] })}</p>`}
    <p>${act('Stop showing the code', 'stop')}${reader(lend, me)}</p>
  `;
}

/** @param {{ lend: Lend, who: string, me?: string, home: HOME.PlaceProps['home'] }} props */
export function LendCode({ lend, who, me, home }) {
  const [state, send] = useMachine(
    'SHOWING',
    SHOWING(lend.name, home),
    { at: { code: 'reading' }, folder: lend.proposed ?? '', said: '' },
    [READ],
  );
  if (state.stands === null) return null;
  const doing = { state: state.at.code === 'read' ? 'idle' : 'busy' };
  /** @param {string} words @param {To} to */
  const act = (words, to) =>
    html`<${Act} words=${words} doing=${doing} on=${{ type: 'press', to }} send=${send} />`;
  const part = { lend, who, state, act };
  const shown = state.stands?.shown;
  const drawn = shown
    ? html`<${Showing} ...${part} shown=${shown} me=${me} />`
    : state.stands && html`<${Unshown} ...${part} send=${send} />`;
  return html`<div>
    <h3>Its code</h3>
    ${drawn}
    <p role="status">${state.said || (!state.stands && 'Reading…')}</p>
  </div>`;
}

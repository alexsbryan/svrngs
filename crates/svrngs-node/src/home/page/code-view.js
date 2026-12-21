// SPDX-License-Identifier: AGPL-3.0-or-later
// A lend's code, as its lender shows it to the group (source.rs), under All
// your groups: its files in a table, each a link with an address of its
// own, so Back and bookmarks work; then one file in a <pre> filled as text,
// so nothing the lender wrote runs here. It is read from the lender's
// computer as the page opens, and a refusal is said in its own words,
// which name what stopped and the fix (source/served.rs).
import { html, useEffect, useMachine, useRef } from '../ui/view.js?v=__VERSION__';
import { assertNever, go } from '../ui/machine.js?v=__VERSION__';
import { day, many, named } from '../question.js?v=__VERSION__';
import { get } from './routes.js?v=__VERSION__';
import { ROUTE } from '../contract.js?v=__VERSION__';
/** @import { Machine } from '../ui/machine.js?v=__VERSION__' */
/** @import { Drawn } from '../ui/view.js?v=__VERSION__' */
/** @import { State as Home } from './home-reading.js?v=__VERSION__' */
/** @import { Lent } from './group.js?v=__VERSION__' */

/**
 * A file as /v1/source lists it: shown, with the route it is read at, or
 * not, and why (source.rs `Why`).
 * @typedef {{ path: string, bytes: number, changed: number, shown?: boolean, why?: 'binary' | 'too-big' | 'link' | 'other-name', read?: string }} Entry
 */

/**
 * A lend's code as /v1/source answers: whose, the files, and how many wait
 * for its lender's yes.
 * @typedef {{ person: string, name: string, read_at: number, files: Entry[], waiting: number }} Listed
 */

/**
 * CODE's state: the list and the file, each where it is, with what was read
 * and why a read was refused.
 * @typedef {object} State
 * @property {{ list: 'reading' | 'read' | 'unread', file: 'none' | 'reading' | 'read' | 'unread' }} at
 * @property {string} [open] the file the address names, if any
 * @property {Listed} [listed]
 * @property {{ path: string, text: string }} [read]
 * @property {string} [why]
 */

/**
 * @typedef {{ type: 'listed', listed: Listed }
 *   | { type: 'read', read: { path: string, text: string } }
 *   | { type: 'unlisted' | 'unread', why: string }} Message
 */

/**
 * @typedef {{ run: 'list', failed: 'unlisted', route: string }
 *   | { run: 'file', failed: 'unread', route: string }} Effect
 */

// What a borrower reads of a file that isn't shown (source.rs `Why`).
const WHY = {
  binary: 'a picture or other binary file',
  'too-big': 'too big to show',
  link: 'a link, which svrngs doesn’t follow',
  'other-name': 'it has another name on its lender’s computer',
};

// The address of `name`'s code, lent by `key` in group `namespace`; with
// `file`, that file open.
/** @param {string} namespace @param {string} key @param {string} name @param {string} [file] */
export const codeAddress = (namespace, key, name, file) =>
  `/?${new URLSearchParams({ view: 'code', namespace, key, name, ...(file ? { file } : {}) })}`;

// A lend's Code link in its group's index, after Address, where its
// lender shows its code; nothing where they don't.
/** @param {{ l: Lent, g: { id: string } }} props */
export const CodeLink = ({ l: lend, g: group }) =>
  lend.source &&
  html` <a href=${codeAddress(group.id, lend.key, lend.name)} aria-label=${`Code of ${named(lend)}`}>Code</a>`;

// The file opened first: the one the address names, else a README.
/** @param {Listed} listed @param {string} [open] */
const first = (listed, open) =>
  listed.files.find(
    (entry) =>
      entry.read !== undefined && (open ? entry.path === open : /^readme/i.test(entry.path)),
  );

/** @type {Machine<State, Message, Effect>} */
export const CODE = {
  states: { list: ['reading', 'read', 'unread'], file: ['none', 'reading', 'read', 'unread'] },
  step: (state, message) => {
    switch (message.type) {
      case 'listed': {
        const file = first(message.listed, state.open);
        if (!file?.read)
          return go(state, { list: 'read', file: 'none' }, { listed: message.listed });
        const read = /** @type {Effect} */ ({ run: 'file', failed: 'unread', route: file.read });
        return go(state, { list: 'read', file: 'reading' }, { listed: message.listed }, read);
      }
      case 'read':
        return go(state, { file: 'read' }, { read: message.read });
      case 'unlisted':
        return go(state, { list: 'unread' }, { why: message.why });
      case 'unread':
        return go(state, { file: 'unread' }, { why: message.why });
      default:
        return assertNever(state, message, 'a lend’s code');
    }
  },
  io: {
    list: ({ route }) => get(route).then((listed) => ({ type: 'listed', listed })),
    file: ({ route }) => get(route).then((read) => ({ type: 'read', read })),
  },
};

// A size as a person reads one, as source.rs `size` says it.
/** @param {number} bytes */
export const size = (bytes) => {
  if (bytes < 1000) return `${bytes} bytes`;
  if (bytes < 1e6) return `${Math.ceil(bytes / 1000)} KB`;
  return `${(bytes / 1e6).toFixed(1)} MB`;
};

// A refusal's words as a sentence.
/** @param {string} why */
const sentence = (why) => `${why.charAt(0).toUpperCase()}${why.slice(1)}`;

// Files in a table, each as `name` draws it, with its size and when it changed.
/**
 * @template {{ bytes: number, changed: number }} F
 * @param {{ files: F[], name: (file: F) => Drawn }} props
 */
export const FileTable = ({ files, name }) => html`
  <table>
    <thead><tr><th scope="col">File</th><th scope="col">Size</th><th scope="col">Changed</th></tr></thead>
    <tbody>${files.map((file) => html`<tr><td>${name(file)}</td><td>${size(file.bytes)}</td><td>${day(file.changed)}</td></tr>`)}</tbody>
  </table>
`;

// The files, each shown one a link to its own address, the open one
// marked; one not shown named with why.
/** @param {{ listed: Listed, open?: string, at: (file: string) => string }} props */
function Files({ listed, open, at }) {
  const name = (/** @type {Entry} */ entry) =>
    entry.read
      ? html`<a href=${at(entry.path)} aria-current=${entry.path === open ? 'page' : undefined}>${entry.path}</a>`
      : html`${entry.path} <small>not shown: ${WHY[entry.why ?? 'binary']}</small>`;
  return html`<${FileTable} files=${listed.files} name=${name} />`;
}

// The file open, as text; a file the address names takes the focus once
// read, as a page it opened.
/** @param {{ state: State, focus: boolean }} props */
function Opened({ state, focus }) {
  const heading = useRef(/** @type {HTMLElement | null} */ (null));
  const at = state.at.file;
  useEffect(() => {
    if (at === 'read' && focus) heading.current?.focus();
  }, [at]);
  if (at === 'none') return html`<p>Choose a file above.</p>`;
  if (at === 'reading') return html`<p class="said">Reading the file…</p>`;
  if (at === 'unread' || !state.read)
    return html`<p class="bad">${sentence(state.why ?? 'the file couldn’t be read')}</p>`;
  const { path, text } = state.read;
  return html`<h2 tabindex="-1" ref=${heading}>${path}</h2><pre class="code" tabindex="0" aria-label=${path}>${text}</pre>`;
}

/** @param {{ s: Home, title: string }} props */
export function CodeView({ s: home, title }) {
  const asked = (/** @type {string} */ part) => home.q[part] ?? '';
  const [namespace, key, name, file] = [
    asked('namespace'),
    asked('key'),
    asked('name'),
    asked('file'),
  ];
  const route = `${ROUTE.SOURCE}?${new URLSearchParams({ namespace, key, name })}`;
  const start = /** @type {Effect[]} */ ([{ run: 'list', failed: 'unlisted', route }]);
  const [state] = useMachine(
    'CODE',
    CODE,
    { at: { list: 'reading', file: 'none' }, open: file },
    start,
  );
  const { listed } = state;
  if (state.at.list === 'reading')
    return html`<h1>${title}</h1><p class="said">Reading the code…</p>`;
  if (!listed)
    return html`<h1>${title}</h1><p class="bad">${sentence(state.why ?? 'the code couldn’t be read')}</p>`;
  const shown = listed.files.filter((entry) => entry.read);
  const all = shown.reduce((sum, entry) => sum + entry.bytes, 0);
  const waiting = listed.waiting
    ? ` ${listed.waiting} more ${listed.waiting === 1 ? 'file isn’t' : 'files aren’t'} shown yet.`
    : '';
  const at = (/** @type {string} */ path) => codeAddress(namespace, key, name, path);
  return html`
    <h1>${title}</h1>
    <p>Read from ${listed.person}’s computer just now. ${many(shown.length, 'file')}, ${size(all)}. You can read it here; nothing you do changes it.${waiting}</p>
    <div class="code-parts">
      <${Files} listed=${listed} open=${state.read?.path} at=${at} />
      <section><${Opened} state=${state} focus=${file !== ''} /></section>
    </div>
  `;
}

// SPDX-License-Identifier: AGPL-3.0-or-later
// A group's folders on this disk, in its section once its people are read:
// each with its button (group-folder.js), or why this computer cannot say
// where they are; then each file with several versions, whatever its type,
// and whose files are still only on their computer. What is waiting, and
// which files have several versions, are unread only when the group's
// record is (synced.rs `waiting_in`, `conflicts_in`), which the group's own
// read says already, so then nothing more is said here: a line nobody can
// act on tells nobody anything.
import { html, useState } from '../ui/view.js?v=__VERSION__';
import { its } from './folder.js?v=__VERSION__';
import { Folder } from './group-folder.js?v=__VERSION__';
import { post } from './routes.js?v=__VERSION__';
/** @import { Conflict, Group, Home, PlaceProps } from './group.js?v=__VERSION__' */

// One file's versions, each with Keep this one, and Keep both: each asks
// /folder/keep, a change this computer's person makes for everyone, then
// has HOME read the groups again, so the list says what is left.
/** @param {{ g: Group, c: Conflict, home: Home }} props */
function Versions({ g: group, c, home }) {
  const [refused, refuse] = useState('');
  /** @param {string | null} keep */
  const settle = (keep) =>
    post('/folder/keep', { group: group.id, dir: c.dir, path: c.path, keep }).then(
      () => home({ type: 'again' }),
      (/** @type {Error} */ why) => refuse(` It was not settled: ${why.message}.`),
    );
  const two = c.copies.length === 2;
  const keep = (/** @type {string} */ copy) =>
    html`<li key=${copy}>${copy} <button onClick=${() => settle(copy)} aria-label=${`Keep this one: ${copy}`}>Keep this one</button></li>`;
  return html`
    <fieldset>
      <legend>${c.path.split('/').pop()} changed on ${two ? 'two' : c.copies.length} computers</legend>
      <p>svrngs kept every version. Keep this one puts that version at ${c.path} for everyone and removes the others. ${two ? 'Keep both' : 'Keep all'} keeps each as a file of its own.</p>
      <ul>${c.copies.map(keep)}</ul>
      <p><button onClick=${() => settle(null)}>${two ? 'Keep both' : 'Keep all'}</button>${refused}</p>
    </fieldset>
  `;
}

/** @param {PlaceProps} props */
export function Folders({ g: group, s: state, home }) {
  if (!state.people) return null;
  if (group.folders === null) return html`<p>This computer cannot say where ${its(group)} is.</p>`;
  const folders = group.folders.map(
    (dir) => html`<${Folder} key=${dir} g=${group} dir=${dir} home=${home} />`,
  );
  const waiting = group.waiting?.map(([who, files]) => {
    const [count, they] = files === 1 ? ['1 file is', 'It'] : [`${files} files are`, 'They'];
    return html`<p>${count} still only on ${who ?? 'someone'}’s computer. ${they}’ll arrive when it’s back on.</p>`;
  });
  const conflicts = group.conflicts?.map(
    (one) => html`<${Versions} key=${one.dir + one.path} g=${group} c=${one} home=${home} />`,
  );
  return [folders, conflicts, waiting];
}

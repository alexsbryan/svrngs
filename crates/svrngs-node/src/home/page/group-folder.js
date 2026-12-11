// SPDX-License-Identifier: AGPL-3.0-or-later
// One of a group's folders on this disk: a button that opens it in this
// computer's file manager (folder.js FOLDER), Finder on a Mac, the files
// named apart from the group's apps (docs/APP_ACCESS_AND_STOP.md A2), and
// where it is under Folder location, closed at first. Of a group's several
// folders, each button names its own by the folder's name. Stop sharing,
// closed at first too, says what stopping keeps before its button, which
// asks /folder/stop and has HOME read the groups again, so the row goes.
import { html, useMachine, useState } from '../ui/view.js?v=__VERSION__';
import { FOLDER, its } from './folder.js?v=__VERSION__';
import { post } from './routes.js?v=__VERSION__';
/** @import { Group, Home, Waits } from './group.js?v=__VERSION__' */

/**
 * A folder of the group's, with its button.
 * @typedef {{ g: Group, dir: string, home: Home }} FolderProps
 */

/** @param {number} at Unix seconds */
export const clock = (at) => new Date(at * 1000).toLocaleTimeString([], { timeStyle: 'short' });

// Why a folder's changes wait, said on its row (A_RECORD_FOR_YEARS §5); '' when none waits.
/** @param {Group} group @param {string} dir */
function said(group, dir) {
  const name = dir.split(/[\\/]/).pop() ?? dir;
  const waits = group.waits?.find(([at]) => at === dir)?.[1];
  if (waits?.why === 'often') {
    const every = waits.every === 60 ? 'once a minute' : `once every ${waits.every} seconds`;
    return `${name} changes often, so it syncs ${every}.`;
  }
  if (waits?.why === 'paced')
    return `This computer is writing a lot, so ${name}’s changes wait until ${clock(waits.at)}, then sync as one.`;
  return '';
}

/** @param {FolderProps} props */
export function Folder({ g: group, dir, home }) {
  const [state, send] = useMachine('FOLDER', FOLDER, { at: { folder: 'idle' }, said: '' });
  const [refused, refuse] = useState('');
  const open = () => send({ type: 'open', group: group.id, dir });
  const stop = () =>
    post('/folder/stop', { group: group.id, dir }).then(
      () => home({ type: 'again' }),
      (/** @type {Error} */ why) => refuse(` It was not stopped: ${why.message}.`),
    );
  const which = (group.folders?.length ?? 0) > 1 ? ` (${dir.split(/[\\/]/).pop()})` : '';
  const where = /Mac/.test(navigator.platform) ? 'Finder' : 'your file manager';
  const waits = said(group, dir);
  const again = `svrngs share --folder ${dir} --group ${group.name ?? group.id.slice(0, 8)}`;
  return html`
    <p>
      <button onClick=${open}>Open shared files${which} in ${where}</button>
      ${state.said}
    </p>
    ${waits && html`<p>${waits}</p>`}
    ${group.vanished?.includes(dir) && html`<p>${dir} is gone from this computer, as when its disk is unplugged, so svrngs deleted nothing for the group. Plug it back in, or stop sharing this folder.</p>`}
    <details><summary>Folder location</summary><p class="folder">${its(group)} is on this computer at ${dir}</p></details>
    <details>
      <summary>Stop sharing${which}</summary>
      <p>This computer stops sharing ${dir}. Its files stay here, and nothing changes on anyone else’s computer. To share it again, run <code>${again}</code></p>
      <p><button onClick=${stop}>Stop sharing${which} on this computer</button>${refused}</p>
    </details>
  `;
}

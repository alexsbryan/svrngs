// SPDX-License-Identifier: AGPL-3.0-or-later
// Bringing things to a group, in its section: the shelf (ui/shelf.js), once
// the group's lends are read, brings by /shelf, then has HOME read the
// groups again (`again`). It is folded for the group HOME says was just
// joined here: a link someone joins from opens the page at `?joined=`, given
// through home-page.js and group.js as `joined`.
import { html } from '../ui/view.js?v=__VERSION__';
import { Shelf } from '../ui/shelf.js?v=__VERSION__';
import { named, once, spoken } from '../question.js?v=__VERSION__';
import { post } from './routes.js?v=__VERSION__';
/** @import { Group, PlaceProps } from './group.js?v=__VERSION__' */
/** @import { Shelved } from '../question.js?v=__VERSION__' */
/** @import { Drawn } from '../ui/view.js?v=__VERSION__' */

// The apps ticked, by kind, brought to `group`; /shelf answers each.
/**
 * @param {Group} group
 * @param {string[]} apps
 */
const bring = (group, apps) => post('/shelf', [group.id, apps]);

// What the person's other groups carry, as each was last read, one of each
// and none the shelf offers: a copy of it goes in this group, as this
// person runs it there (carried.rs `copied`). Each says its folder's name
// where its page calls it another, since what was brought is said by it.
// What this group has, its own among them, the part leaves out (`listed`).
/** @param {PlaceProps} props @param {Shelved[]} shelf */
const elsewhere = ({ groups, reads }, shelf) =>
  groups.flatMap(({ id, name }) =>
    once(reads[id]?.lends?.lent ?? [])
      .filter((lend) => lend.group === id && !shelf.some((app) => app.name === lend.kind))
      .map((lend) => {
        const [called, kind] = [named(lend), spoken(lend.kind)];
        const both = called === kind ? kind : `${called} (${kind})`;
        const from = `${both}, from ${name ?? 'another group'}`;
        return { name: lend.kind, words: lend.about, called: from, tick: `${id}/${lend.kind}` };
      }),
  );

/** @param {PlaceProps} props */
function GroupShelf(props) {
  const { g: group, s: state, home, joined } = props;
  if (!state.lends) return null;
  return html`
    <${Shelf}
      g=${group}
      lent=${state.lends.lent}
      shelf=${state.lends.shelf}
      copies=${elsewhere(props, state.lends.shelf)}
      unpacked=${state.lends.unpacked}
      joined=${joined === group.name}
      bring=${bring}
      after=${() => home({ type: 'again' })}
    />
  `;
}

/** @type {{ shelf: (props: PlaceProps) => Drawn }} */
export const view = { shelf: GroupShelf };

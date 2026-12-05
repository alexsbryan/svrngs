// SPDX-License-Identifier: AGPL-3.0-or-later
// "Security" on This computer (acts-read.js ACTS), drawn by ui/acts.js
// `Acts`: what opens friends' things as you, each with Remove access, and
// what apps use of each asking lend (ui/uses.js); who decides for you,
// your devices, by this computer's key; and, group by group, its apps' new
// versions (ui/changes.js). It draws each group's reads as HOME
// keeps them (group-reading.js `Told`), and is drawn once every group has
// told what it read and /reaching is read, and kept after. The machine is
// the section's own (ui/view.js `useMachine`).
import { html, useEffect, useMachine } from '../ui/view.js?v=__VERSION__';
import { machine } from '../ui/machine.js?v=__VERSION__';
import { Acts } from '../ui/acts.js?v=__VERSION__';
import { Changes } from '../ui/changes.js?v=__VERSION__';
import { Uses } from '../ui/uses.js?v=__VERSION__';
import { deciding, label, lentBy, reading, removing } from '../question.js?v=__VERSION__';
import { Badge } from '../ui/badge.js?v=__VERSION__';
import { ACTS } from './acts-read.js?v=__VERSION__';
import { awaited } from './group-reading.js?v=__VERSION__';
import { Reach } from './reach.js?v=__VERSION__';
/** @import { Group, Lends } from './group.js?v=__VERSION__' */
/** @import { Lend, PeopleRow } from '../question.js?v=__VERSION__' */
/** @import { Asked } from '../ui/uses.js?v=__VERSION__' */
/** @import { Change } from '../ui/changes.js?v=__VERSION__' */
/** @import { Acted, Choice, Message, State, Yes } from './acts-read.js?v=__VERSION__' */
/** @import { Told } from './group-reading.js?v=__VERSION__' */
/** @import * as HOME from './home-reading.js?v=__VERSION__' */

/**
 * What a group's Changes draws of each yes kept for it, by its app: the
 * yes under way said busy, the rest as answered.
 * @param {string} id
 * @param {State} state
 */
const doingIn = (id, state) => {
  const its = Object.entries(state.acted).filter(([key]) => key.startsWith(`${id} `));
  return Object.fromEntries(
    its.map(([key, act]) => {
      const busy = state.acting === key && state.at.doing === 'busy';
      return [key.slice(id.length + 1), busy ? { state: 'busy' } : act];
    }),
  );
};

/**
 * A group's new versions, and each one a yes has done, which the record no
 * longer lists, so it stays said; none when the record lists none.
 * @param {string} id
 * @param {Lends} lends
 * @param {Record<string, Acted>} acted
 */
const changedIn = (id, lends, acted) => {
  const listed = lends.changed;
  if (!listed) return listed;
  /** @type {Change[]} */
  const done = [];
  for (const act of Object.values(acted)) {
    const change = act.c;
    if (!change || change.group !== id || act.state !== 'done') continue;
    if (!listed.some((each) => each.app === change.app)) done.push(change);
  }
  return [...listed, ...done];
};

/** @param {HOME.PlaceProps} props */
export function Acting({ s: homeState, home }) {
  const { q } = homeState;
  const [state, send] = useMachine(() =>
    machine('ACTS', ACTS(home), {
      at: { reaching: 'reading', doing: 'idle' },
      acted: {},
      said: {},
      // Open where a new version is to review (`review`) and where a
      // Remove access's answer came back (`stopped`, home.rs `reaching`).
      folds: { acts: 'review' in q || 'stopped' in q, changes: 'review' in q },
    }),
  );
  // HOME draws the section once the groups are read (home-page.js `Home`).
  const groups = awaited(/** @type {Group[]} */ (homeState.groups));
  /** @param {Group} group */
  const told = (group) => homeState.reads[group.id]?.told;
  /** @param {Group} group */
  const rows = (group) => told(group)?.people ?? [];
  const lent = groups.flatMap((group) =>
    (told(group)?.lends?.lent ?? []).map((lend) => lentBy(lend, rows(group))),
  );
  const asking = lent.filter((lend) => lend.asks).map(label);
  const ready = groups.every(told);
  useEffect(() => {
    if (ready) send({ type: 'read', asking });
  }, [ready, homeState.round, asking.join()]);
  useEffect(() => {
    if (!ready || state.at.reaching === 'reading' || homeState.actsRead) return;
    home({ type: 'told', flow: 'acts', read: true, why: 'what acts as you is read' });
  }, [ready, state.at.reaching]);
  // Drawn once read; a group new in a round (one made or joined) is said
  // read until it is told, the rest kept, so the section never drops out
  // and comes back after each write.
  if (state.at.reaching === 'reading') return null;
  // Each group `shown` is told; the casts of `told(group)` below say so,
  // and that a part drawn for its lends or its people has them, as it
  // filtered by them.
  const shown = groups.filter(told);
  /** @param {Group} group */
  const lends = (group) => /** @type {{ lends: Lends }} */ (told(group)).lends;
  /**
   * Changes' messages, a yes given its group and its change.
   * @param {Group} group
   */
  const yes = (group) => /** @param {Omit<Yes, 'g' | 'c'> | Message} message */ (message) => {
    if (message.type !== 'yes') return send(message);
    const change = lends(group).changed?.find(
      (each) => each.group === group.id && each.app === message.app,
    );
    return send({ ...message, g: group.id, c: change });
  };
  /** @param {Group} group */
  const changesIn = (group) => {
    const each = Changes({
      g: group,
      changed: changedIn(group.id, lends(group), state.acted),
      rows: rows(group),
      me: homeState.key,
      doing: doingIn(group.id, state),
      open: state.folds?.changes,
      send: yes(group),
    });
    // A group's new versions under its name, as each group has its own.
    const row = html`<p><${Badge}>Group<//> ${group.name ?? 'Your group'}</p>`;
    return each.length > 0 ? [row, ...each] : [];
  };
  const changes = shown
    .filter((group) => /** @type {Told} */ (told(group)).lends)
    .flatMap(changesIn);
  // The yeses are read, or why not, once ACTS is past 'reading'.
  const unread = /** @type {{ why?: string }} */ (state.yeses).why;
  const yeses = /** @type {Record<string, Choice>} */ (state.yeses);
  const reached =
    unread !== undefined
      ? [
          html`<p>This computer cannot say which apps open your friends’ things as you: ${unread}</p>`,
        ]
      : Object.entries(yeses).map(([app, choice]) => {
          const lend = /** @type {(Lend & { reads: string[] }) | undefined} */ (
            lent.find((one) => label(one) === app && one.reads && one.reads.length > 0)
          );
          const stop =
            choice.said === 'yes' &&
            html`<${Reach} app=${app} words="Remove access" said="stop" aria-label=${removing(lend, choice)} />`;
          return html`<p>${reading(lend, choice)}${stop}</p>`;
        });
  // Read past `reading`, the choices are set: the read's, or none.
  const uses = Uses({
    lent,
    labelOf: label,
    choices: /** @type {Record<string, Asked>} */ (state.choices),
    tag: 'p',
    said: state.said,
    send,
  });
  /** @type {[string, PeopleRow[]][]} */
  const read = shown
    .filter((group) => /** @type {Told} */ (told(group)).people)
    .map((group) => [group.name ?? 'Your group', rows(group)]);
  const decides = deciding(read, /** @type {string} */ (homeState.key), 'computer').map(
    ([names, who]) => html`<p><${Badge}>Group<//> ${names} · ${who}</p>`,
  );
  const parts = { opens: [...reached, ...uses], decides, changes };
  const rereading = !ready && html`<p class="said">Reading your groups…</p>`;
  return html`
    <${Acts} parts=${parts} open=${state.folds?.acts} send=${send} />
    ${rereading}
  `;
}

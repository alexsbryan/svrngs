// SPDX-License-Identifier: AGPL-3.0-or-later
// HOME, the home page's machine: it reads the person's groups from
// /v1/groups, and the address once (`first`): the ask (/ask), a group on a
// screen (?screen=), or the page, with what was just done here (?made=,
// ?joined=, ?left=, ?unlent=). It takes `again` after a write, with the address that
// says what it did when it says so, and `visible` on coming back on
// screen, and each reads the groups again, but `visible` while a group's
// read is under way, so coming back to the page again and again stacks no
// reads. Each read of the groups begins a round of each group's own reads
// (group-reading.js), kept here by its id (`reads`), so every place that
// draws a group's reads draws one copy.
// Every other message names the feature's file that takes it (`flow`),
// each a file of FILES.
import { ask, go, late, no } from '../ui/machine.js?v=__VERSION__';
import { get } from './routes.js?v=__VERSION__';
import { ROUTE } from '../contract.js?v=__VERSION__';
import * as group from './group-reading.js?v=__VERSION__';
/** @import { Machine, Step, Store } from '../ui/machine.js?v=__VERSION__' */
/** @import { Drawn } from '../ui/view.js?v=__VERSION__' */
/** @import { Group as Held, GroupProps } from './group.js?v=__VERSION__' */
/** @import * as acts from './acts.js?v=__VERSION__' */
/** @import * as lending from './lending.js?v=__VERSION__' */

/**
 * What the address says, by name (`?made=`, `?screen=`, …), as the page
 * opens or as a write's `again` gives it: `null` for a folder that was
 * placed.
 * @typedef {Partial<Record<string, string | null>>} Said
 */

/**
 * HOME's state: its regions, the address read once (`first`), the groups
 * and this computer's key as last read, the number of that read (`round`,
 * new each round, which each place that reads again on a round watches),
 * each drawn group's reads by its id, or why they could not be read; and
 * the fields each feature's `take` sets. `sections` is `reading` while any
 * group's read is under way, else `waiting` while any group's lends are
 * read again by themselves (group-reading.js `waits`). `asked.lends`
 * counts the reads of the lends, each of every group in its round.
 * @typedef {object} Own
 * @property {{ groups: 'reading' | 'read' | 'rereading' | 'unread', said: Done, sections: 'reading' | 'waiting' | 'idle' }} at
 * @property {Record<string, number>} [asked]
 * @property {boolean} ask whether the address is /ask
 * @property {Said} q
 * @property {string} origin
 * @property {Held[]} [groups]
 * @property {string} [key]
 * @property {number | null} [share] when the door last refused a large
 *   answer over the shared relay, unix seconds, while its share is spent
 *   (share-refusal; surface.rs)
 * @property {number} [round]
 * @property {Record<string, group.State>} reads
 * @property {string} [why]
 * @typedef {Own & acts.Fields & lending.Fields} State
 */

/**
 * HOME's messages: a round of reading begun here (`again`, after a write,
 * `q` the address that says what it did: join.js, make.js, leaving.js,
 * lend-change.js; `visible`), the groups read or unread, a group's read
 * answered (group-reading.js), and each message a feature's `take` takes,
 * which names its file (`flow`).
 * @typedef {{ type: 'again', q?: Said }
 *   | { type: 'visible' }
 *   | { type: 'read', n: number, groups: Held[], key: string, share: number | null, why: string }
 *   | { type: 'unread', n: number, why: string }
 *   | group.Message
 *   | acts.Taken
 *   | lending.Taken} Message
 */

/**
 * The effect HOME's step answers: the groups read, read `n`; or a group's
 * own read (group-reading.js).
 * @typedef {{ run: 'groups', n: number, failed: 'unread' } | group.Effect} Effect
 */

/**
 * A feature's module, as HOME reads it: the step that takes its messages,
 * whether it holds the page's foot while it reads, and its places' views.
 * `take` is a method, so a `take` of its own file's `Taken` stands for any
 * message to a feature, `flow` its file's name.
 * @typedef {{
 *   take?(s: State, m: { type: string, flow: string }): Step<State, Effect>,
 *   holds?(s: State): boolean,
 *   view?: Record<string, (props: any) => Drawn>,
 * }} Flow
 */

/**
 * The features by their file's name (FILES); "Security" holds the page's
 * foot while it reads.
 * @typedef {Record<(typeof FILES)[number], Flow> & { acts: { holds(s: State): boolean } }} Flows
 */

/**
 * A place of HOME's, after the groups (home-page.js PLACES), drawn with its
 * state and its `dispatch`.
 * @typedef {{ s: State, home: Store<State, Message>['dispatch'] }} PlaceProps
 */

/**
 * Each place's view, HOME's and each group section's, by its name.
 * @typedef {Partial<Record<string, (props: PlaceProps) => Drawn>> & GroupProps['places']} Places
 */

// Each feature's file in home/page/, each served by its name (home.rs
// `served`), and each a module whose `view` names the places it draws.
export const FILES = /** @type {const} */ ([
  'shelf',
  'index',
  'lending',
  'door',
  'visits',
  'leave',
  'group-screen',
  'join-form',
  'make-form',
  'group-links',
  'link-box',
  'acts',
  'asked',
  'update-line',
]);

// What checking the connection did (home.rs `connection`), by the address's
// word: a state, said beside its button (home-page.js `Foot`), never at the
// page's top (#25). Which way this computer is reached is the trace's
// (tiers.rs `check_now`), never a person's (#25: "the public way" needed
// explaining).
export const CHECKED = /** @type {const} */ ({
  stayed: 'Connected',
  'stayed-own': 'Connected',
  moved: 'Reconnected',
  'moved-public': 'Reconnected',
  backup: 'Backup',
  nowhere: 'Not connected',
});
/** @typedef {keyof typeof CHECKED} Checked */
// What the address says was done here (home-page.js `SAID`, or `CHECKED`).
const DONE = /** @type {const} */ ([
  'made',
  'joined',
  'left',
  'unlent',
  .../** @type {Checked[]} */ (Object.keys(CHECKED)),
]);
/** @typedef {'none' | typeof DONE[number]} Done */
/** @param {Said} query @returns {Done} */
const done = (query) => DONE.find((said) => said in query) ?? 'none';

// After a write here (`again`), the groups drawn stay, said as read again
// until they are: "You made Trip." over the groups as they were looked
// done before the new one was there. A write that says what it did gives
// the address that says it (`q`, `?left=Trip`), and the page is as that
// address opens it (`first`), with no reload: All your groups, not the
// group just left (`?group=`).
/**
 * @param {State} state
 * @param {{ type: 'again', q?: Said } | { type: 'visible' }} message
 * @returns {Step<State, Effect>}
 */
const reading = (state, message) => {
  if (message.type === 'visible' && state.at.sections === 'reading')
    return no(state, 'a group is still being read');
  const [asked, serial] = ask(state, 'groups');
  const rereading = message.type === 'again' && state.at.groups === 'read';
  const query = message.type === 'again' ? (message.q ?? state.q) : state.q;
  return go(
    state,
    rereading ? { groups: 'rereading', said: done(query) } : { said: done(query) },
    { asked, q: query },
    { run: 'groups', n: serial, failed: 'unread' },
  );
};

// The address, read once as the page starts, and what it says was done
// here.
/**
 * @param {Location} location
 * @returns {State}
 */
export const first = ({ pathname, search, origin, hash }) => {
  const query = Object.fromEntries(new URLSearchParams(search));
  // Older links and form redirects point at the former home of network and security.
  const settings = ['review', 'stopped', ...Object.keys(CHECKED)].some((key) => key in query);
  if (query.view === 'computer' && !query.lend && settings) query.view = 'settings';
  if (pathname === '/' && !query.screen && hash.startsWith('#group-'))
    query.welcome = hash.slice(7);
  return {
    at: { groups: 'reading', said: done(query), sections: 'idle' },
    asked: { groups: 1 },
    reads: {},
    ask: pathname === '/ask',
    q: query,
    origin,
  };
};

// The page draws each group's section but on the ask, a screen, or a
// welcome, each drawn alone (home-page.js `Home`), so only then are the
// groups' own reads kept and read.
/** @param {State} state */
const sectioned = (state) => !state.ask && !state.q.screen && !state.q.welcome;

// Whether any group's read is under way, or else any waits to read again.
/**
 * @param {Record<string, group.State>} reads
 * @returns {State['at']['sections']}
 */
const sections = (reads) => {
  const all = Object.values(reads);
  if (all.some(({ at }) => Object.values(at).includes('reading'))) return 'reading';
  return all.some(group.waits) ? 'waiting' : 'idle';
};

// The groups' reads kept as `reads`, and the effects that read them.
/**
 * @param {State} state
 * @param {Record<string, group.State>} reads
 * @param {Effect[]} effects
 * @returns {Step<State, Effect>}
 */
const kept = (state, reads, effects) =>
  go(state, { sections: sections(reads) }, { reads }, ...effects);

// A round of the reads of `each` group, those kept `beside` them staying:
// each group's people, and one read of what the people of them all lend.
/**
 * @param {State} state
 * @param {group.State[]} each
 * @param {Record<string, group.State>} [beside]
 * @returns {Step<State, Effect>}
 */
const begin = (state, each, beside = state.reads) => {
  const [asked, serial] = ask(state, 'lends');
  const rounds = each.map((read) => group.reading(read, serial));
  const reads = Object.fromEntries(rounds.map(({ state: read }) => [read.id, read]));
  const effects = rounds.flatMap((one) => one.effects);
  if (rounds.length)
    effects.push({ run: 'get', kind: 'lends', n: serial, ids: Object.keys(reads) });
  return kept({ ...state, asked }, { ...beside, ...reads }, effects);
};

// A read answered (`answering`): each group's own answer to each group it read that is
// still read here and has asked no newer read of its kind, refused when no
// group takes it; then one wait to read the lends again while any group
// they answered waits (group-reading.js `waits`).
/**
 * @param {State} state
 * @param {Exclude<group.Message, { type: 'later' }>} message
 * @returns {Step<State, Effect>}
 */
const answering = (state, message) => {
  const { ids, kind, n } = message;
  const asked = Object.values(state.reads).filter((read) => ids.includes(read.id));
  const taken = asked.filter((read) => read.asked?.[kind] === n);
  if (!taken.length) return no(state, `no group read here waits for ${kind} ${n}`);
  const now = taken.map((read) => group.answered(read, group.one(message, read.id)));
  const reads = { ...state.reads, ...Object.fromEntries(now.map((read) => [read.id, read])) };
  const waits = kind === 'lends' && now.some(group.waits);
  return kept(state, reads, waits ? [{ run: 'later', n }] : []);
};

// A feature's message is taken by the feature its `flow` names, and a
// message no type declares, or one whose feature takes none, is refused by
// name: each feature's `Taken` is that file's. A message type HOME
// declares that no case names fails `typed lint`
// (switch-exhaustiveness-check), and one that names no flow fails `types`
// at `flows[message.flow]`.
/**
 * @param {Flows} flows
 * @returns {Machine<State, Message, Effect>}
 */
export const HOME = (flows) => ({
  states: {
    groups: ['reading', 'read', 'rereading', 'unread'],
    said: ['none', ...DONE],
    sections: ['reading', 'waiting', 'idle'],
  },
  step: (state, message) => {
    switch (message.type) {
      case 'again':
      case 'visible':
        return reading(state, message);
      case 'read':
      case 'unread': {
        const old = late(state, 'groups', message.n);
        if (old) return no(state, old);
        // Unread, the page draws no group's section, so none keeps its reads.
        if (message.type === 'unread')
          return go(state, { groups: 'unread', sections: 'idle' }, { why: message.why, reads: {} });
        // A round of each drawn group's reads, from what it read before, or
        // from none for a group new here. A group no longer drawn is read
        // no more and its reads go, as its section does.
        const { groups, key, share, n: round } = message;
        const read = go(state, { groups: 'read' }, { groups, key, share, round }).state;
        const drawn = sectioned(read) ? group.awaited(groups) : [];
        const each = drawn.map(({ id }) => read.reads[id] ?? group.unasked(id));
        return begin(read, each, {});
      }
      case 'answered':
      case 'unanswered':
        return answering(state, message);
      case 'later': {
        // No read of the lends was asked since the wait began: a newer one
        // has its own wait.
        const old = late(state, 'lends', message.n);
        if (old) return no(state, old);
        return begin(state, Object.values(state.reads).filter(group.waits));
      }
      case 'told':
      default: {
        // None for a message no type declares, which still reaches here as
        // the page runs (ui/machine.js `assertNever`).
        const flow = /** @type {Flow | undefined} */ (flows[message.flow]);
        return flow?.take?.(state, message) ?? no(state, `nothing here takes ${message.type}`);
      }
    }
  },
  io: {
    groups: ({ n: serial }) =>
      get(ROUTE.GROUPS).then(
        /** @param {{ groups: Held[], key: string, share: number | null }} answer */
        (answer) => ({
          ...answer,
          type: 'read',
          n: serial,
          why: `${answer.groups.length} group(s)`,
        }),
        (error) => ({ type: 'unread', n: serial, why: error.message }),
      ),
    ...group.io,
  },
});

// SPDX-License-Identifier: AGPL-3.0-or-later
// HOME, the home page's machine: it reads the person's groups from
// /v1/groups, and the address once (`first`): the ask (/ask), a group on a
// screen (?screen=), or the page, with what was just done here (?made=,
// ?joined=, ?left=). It takes `again` after a write, with the address that
// says what it did when it says so, and `visible` on coming back on
// screen, and each reads the groups again. Each read of the groups begins
// a round of each group's own reads (group-reading.js), kept here by its
// id (`reads`), so every place that draws a group's reads draws one copy.
// Every other message names the feature's file that takes it (`flow`),
// each a file of FILES.
import { ask, go, late, no } from '../ui/machine.js?v=__VERSION__';
import { get } from './routes.js?v=__VERSION__';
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
 * and this computer's key as last read, the round of reading they began,
 * each drawn group's reads by its id, or why they could not be read; and
 * the fields each feature's `take` sets. `sections` is `reading` while any
 * group's read is under way, else `waiting` while any group's lends are
 * read again by themselves (group-reading.js `waits`).
 * @typedef {object} Own
 * @property {{ groups: 'reading' | 'read' | 'rereading' | 'unread', said: Done, sections: 'reading' | 'waiting' | 'idle' }} at
 * @property {Record<string, number>} [asked]
 * @property {boolean} ask whether the address is /ask
 * @property {Said} q
 * @property {boolean} grouped layout B, `first` decides
 * @property {string} origin
 * @property {Held[]} [groups]
 * @property {string} [key]
 * @property {number | null} [share] when the door last refused a large
 *   answer over the shared relay, unix seconds, while its share is spent
 *   (share-refusal; surface.rs)
 * @property {{ type: Round }} [round]
 * @property {Record<string, group.State>} reads
 * @property {string} [why]
 * @typedef {Own & acts.Fields & lending.Fields} State
 */

/**
 * HOME's messages: a round of reading begun here (`again`, after a write,
 * `q` the address that says what it did: join.js, make.js, leaving.js;
 * `visible`), the groups read or unread, a group's read answered
 * (group-reading.js), and each message a feature's `take` takes, which
 * names its file (`flow`).
 * @typedef {{ type: 'again', q?: Said }
 *   | { type: 'visible' }
 *   | { type: 'read', n: number, groups: Held[], key: string, share: number | null, round: Round, why: string }
 *   | { type: 'unread', n: number, why: string }
 *   | group.Message
 *   | acts.Taken
 *   | lending.Taken} Message
 */

/**
 * The message that began a round of reading: the page opened (`read`), a
 * write here (`again`), or the page back in front (`visible`).
 * @typedef {'read' | 'again' | 'visible'} Round
 */

/**
 * The effect HOME's step answers: the groups read, read `n`, in a round
 * of `round`; or a group's own read (group-reading.js).
 * @typedef {{ run: 'groups', n: number, round: Round, failed: 'unread' } | group.Effect} Effect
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
 * The features by their file's name (FILES); "What acts as you" holds
 * "What you lend" while it reads.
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
  'running-here',
  'lending',
  'door',
  'visits',
  'leave',
  'group-screen',
  'join',
  'join-form',
  'make',
  'make-form',
  'group-links',
  'link-box',
  'acts',
  'asked',
  'wifi',
  'play',
  'update-line',
]);

// What the address says was done here (home-page.js `SAID`).
const DONE = /** @type {const} */ ([
  'made',
  'joined',
  'left',
  'stayed',
  'stayed-own',
  'moved',
  'moved-public',
  'backup',
  'nowhere',
]);
/** @typedef {'none' | typeof DONE[number]} Done */
/** @param {Said} query @returns {Done} */
const done = (query) => DONE.find((said) => said in query) ?? 'none';

// After a write here (`again`), the groups drawn stay, said as read again
// until they are: "You made Trip." over the groups as they were looked
// done before the new one was there. A write that says what it did gives
// the address that says it (`q`, `?left=Trip`), and the page is as that
// address opens it (`first`), with no reload: in B, All your groups, not
// the group just left (`?group=`).
/**
 * @param {State} state
 * @param {{ type: 'again', q?: Said } | { type: 'visible' }} message
 * @returns {Step<State, Effect>}
 */
const reading = (state, message) => {
  const [asked, serial] = ask(state, 'groups');
  const rereading = message.type === 'again' && state.at.groups === 'read';
  const query = message.type === 'again' ? (message.q ?? state.q) : state.q;
  return go(
    state,
    rereading ? { groups: 'rereading', said: done(query) } : { said: done(query) },
    { asked, q: query },
    { run: 'groups', n: serial, round: message.type, failed: 'unread' },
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
  if (pathname === '/' && !query.screen && hash.startsWith('#group-'))
    query.welcome = hash.slice(7);
  return {
    at: { groups: 'reading', said: done(query), sections: 'idle' },
    asked: { groups: 1 },
    reads: {},
    ask: pathname === '/ask',
    q: query,
    // The layout's one decider: `/` is B. A, `/?ui=a`, is frozen, nothing links
    // to it, and it goes within a couple of weeks of 2026-11-06.
    grouped: query.ui !== 'a',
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

// The groups read: a round of each drawn group's reads, from what it read
// before, or from none for a group new here. A group no longer drawn is
// read no more and its reads go, as its section does.
/**
 * @param {State} state
 * @param {Held[]} groups
 * @returns {Step<State, Effect>}
 */
const readEach = (state, groups) => {
  const drawn = sectioned(state) ? group.awaited(groups) : [];
  const rounds = drawn.map(({ id }) => group.reading(state.reads[id] ?? group.unasked(id)));
  const reads = Object.fromEntries(rounds.map(({ state: read }) => [read.id, read]));
  const effects = rounds.flatMap((each) => each.effects);
  return kept(state, reads, effects);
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
        const { groups, key, share } = message;
        const read = go(
          state,
          { groups: 'read' },
          { groups, key, share, round: { type: message.round } },
        );
        return readEach(read.state, groups);
      }
      case 'answered':
      case 'unanswered':
      case 'later': {
        const reads = state.reads[message.id];
        if (!reads) return no(state, `no group ${message.id} is read here`);
        const next = group.answered(reads, message);
        if (next.refused) return no(state, next.refused);
        return kept(state, { ...state.reads, [message.id]: next.state }, next.effects);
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
    groups: ({ n: serial, round }) =>
      get('/v1/groups').then(
        /** @param {{ groups: Held[], key: string, share: number | null }} answer */
        (answer) => ({
          ...answer,
          type: 'read',
          n: serial,
          round,
          why: `${answer.groups.length} group(s)`,
        }),
        (error) => ({ type: 'unread', n: serial, why: error.message }),
      ),
    ...group.io,
  },
});

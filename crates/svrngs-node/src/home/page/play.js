// SPDX-License-Identifier: AGPL-3.0-or-later
// Play: a port a member lends, UDP or TCP, opened on this computer while
// Play is on, for a program here to connect to, or a lend at an address
// let in there to a program here, said as /v1/play says it (play.rs
// `Open::said`), its address copied as it is turned on. PLAY is
// the page's one read of /v1/play, asked as this file loads and again once
// a round of the groups' reads. Each read is counted, so an older answer
// is refused by name. It feeds two lists: the index's cell for each port
// (lend-name.js), and each Play on with its Stop under "On your network"
// (`part`, for page/acts.js `Network`). What has Play on that cannot be read is said
// once, in `part`, never read as none; Play then writes it over.
import { html, useEffect, useRef, useStore } from '../ui/view.js?v=__VERSION__';
import { go, machine } from '../ui/machine.js?v=__VERSION__';
import { Act } from '../ui/parts.js?v=__VERSION__';
import { CONNECT } from './connect.js?v=__VERSION__';
import { keyOf, same, turns } from './lend-key.js?v=__VERSION__';
import { get, post } from './routes.js?v=__VERSION__';
/** @import { Machine } from '../ui/machine.js?v=__VERSION__' */
/** @import { Drawn } from '../ui/view.js?v=__VERSION__' */

/**
 * A port another computer lends, by that computer's key and the lend's
 * name, and its lender's name when it is said.
 * @typedef {{ key: string, name: string, person?: string | null, raw?: 'tcp' | 'udp' | null, local_port?: number }} Port
 */

/**
 * A lend with Play on, as /v1/play answers it (play.rs `Playing`): where
 * a program connects, where it is open or why not (play.rs `Open`, by
 * `is`), and that said.
 * @typedef {object} Playing
 * @property {string | null} person
 * @property {string} key
 * @property {string} name
 * @property {string} at
 * @property {{ is: 'at', words: string | null } | { is: 'apart' | 'unread' | 'taken' } | { is: 'unopened', words: string }} open
 * @property {string} said
 * @property {string} [part_of] the main it was turned on with (play.rs `On::part_of`)
 * @property {'tcp' | 'udp'} [raw]
 */

/**
 * PLAY's state: where its read or turn is, the round last read, each
 * port's refusals and what its press copied, by `keyOf`, what has Play on,
 * and, while a turn is under way, where it was and the port it turns.
 * @typedef {object} State
 * @property {{ play: 'reading' | 'read' | 'unread' | 'turning' }} at
 * @property {Record<string, number>} [asked]
 * @property {number} round
 * @property {Record<string, string>} said
 * @property {Record<string, string>} copied
 * @property {Playing[]} [plays]
 * @property {State['at']['play']} [was]
 * @property {Port} [l]
 * @property {string} [why]
 */

/**
 * What has Play on, read or turned `n`, and what a turn on copied.
 * @typedef {{ type: 'answered', n: number, plays: Playing[], why: string, copied?: string }} Answered
 */

/**
 * The messages PLAY takes: a round's read; a Play or Stop pressed; what
 * has Play on; or a read or turn that failed, with why. A read and a turn
 * carry no read's number: `old` reads `message.n` of every message.
 * @typedef {{ type: 'read', round: number, n?: undefined }
 *   | { type: 'turn', l: Port, off: boolean, n?: undefined }
 *   | Answered
 *   | { type: 'unread', n: number, why: string }
 *   | { type: 'refused', n: number, why: string }} Message
 */

/**
 * The effects its step answers: read `n` of what has Play on, and turn
 * `n`, Play on or off for the port `l`.
 * @typedef {{ run: 'read', n: number, failed: 'unread' }
 *   | { run: 'turn', n: number, l: Port, off: boolean, failed: 'refused' }} Effect
 */

/** @type {(serial: number, on: Playing[]) => Answered} */
const answer = (serial, on) => ({ type: 'answered', n: serial, plays: on, why: `${on.length} on` });
// Where a program here connects to what Play opened, copied, or why not.
/** @param {Playing | undefined} playing */
const copy = (playing) =>
  playing?.open.is === 'at'
    ? navigator.clipboard.writeText(playing.at).then(
        () => ' Copied.',
        () => ' Copy it from here.',
      )
    : '';
// A turn, a cell's Play or a Stop, is PLAY's: answered by what has Play on
// then, written over what was read, with what it copied kept for its lend
// (`copied`), and each refusal appended to its lend's (`said`), so every
// list draws it.
/** @type {Machine<State, Message, Effect>} */
export const PLAY = {
  states: { play: ['reading', 'read', 'unread', 'turning'] },
  io: {
    read: async ({ n }) => answer(n, await get('/v1/play')),
    turn: ({ n, l: lend, off }) =>
      post('/v1/play', { [off ? 'off' : 'on']: lend }).then(async (playing) => ({
        ...answer(n, playing),
        copied: off ? '' : await copy(playing.find(same(lend))),
      })),
  },
  step: turns('play', {
    busy: `what has ${CONNECT} on`,
    taker: CONNECT,
    refused: (said, why) => `${said ?? ''} ${why}`,
    // A read copies nothing, and keeps what a turn copied before it.
    answered: (state, message) => {
      const copied =
        message.copied === undefined
          ? state.copied
          : { ...state.copied, [keyOf(state.l)]: message.copied };
      return go(state, { play: 'read' }, { plays: message.plays, copied });
    },
  }),
};
export const play = machine(
  'PLAY',
  PLAY,
  { at: { play: 'reading' }, asked: { play: 1 }, round: 1, said: {}, copied: {} },
  [{ run: 'read', n: 1, failed: 'unread' }],
);
// What Play does, said once as the caption of the index's ports that have
// one (index.js), never beside each Play, of one port and of many alike.
export const PLAYS = `${CONNECT} opens one on this computer, for a program here to connect to.`;

/** @param {State} state */
const active = (state) => (state.at.play === 'unread' ? [] : (state.plays ?? []));

// A bundle (GIVE §6.1): what Play has on with `port`, and its other ports on a line of their own after the address,
// "Also open: 2457 (UDP)." (look.css `.also`).
/** @param {Playing[]} on @param {Port} port */
const going = (on, port) => on.filter((one) => one.key === port.key && one.part_of === port.name);
/** @param {Playing[]} set */
const also = (set) => {
  const ports = set
    .filter((one) => one.raw)
    .map((one) => `${one.at.split(':').pop()} (${one.raw?.toUpperCase()})`);
  return ports.length > 0 && html`<span class="also">Also open: ${ports.join(', ')}.</span>`;
};
// A set's names, to tell whether the lender's set listed now is the one turned on: fixed at Connect (GIVE §6.1 #5).
/** @param {Port[]} set */
const names = (set) =>
  set
    .map((one) => one.name)
    .sort()
    .join();

// What a set on says after its address: its other ports, and where the lender's set changed since, what to do.
/** @param {Playing[]} on @param {Port} lend @param {string} whose @param {Port[] | undefined} set */
export const setSaid = (on, lend, whose, set) => {
  if (!on.some(same(lend))) return '';
  const ports = going(on, lend);
  const changed = set && names(ports) !== names(set);
  return html`${also(ports)}${changed && ` ${whose} changed its ports. Stop, then Connect. `}`;
};

/**
 * A port's Play or Stop: the port; in "On your network", what is said of
 * it before its Stop; in the index, the round of its group's reads, the
 * id of the caption that says what Play does, and the lends listed going with it.
 * @typedef {{ l: Port, words?: (l: Port) => Drawn, round?: number, by?: string, id?: string, set?: Port[] }} TurnProps
 */

// A port's Play or Stop, in either list, drawn from PLAY alone: what has
// Play on said, with what its press copied, and why a turn was refused. In
// the index it asks PLAY again on each round of its group's reads, so PLAY
// reads once a round however many cells ask. Its button is named with its
// port, "Play Sam’s minecraft": a list of buttons each named "Play" says
// nothing. It stays beside PLAY, whose store it reads, as `plays` draws it,
// and web/tests/pages/play.test.mjs imports PLAY and `plays` from this file.
/** @param {TurnProps} props */
export function Turn({ l: lend, words, round, by, id, set }) {
  const fixed = useRef(/** @type {HTMLInputElement | null} */ (null));
  useEffect(() => {
    if (round !== undefined) play.dispatch({ type: 'read', round });
  }, [round]);
  const state = useStore(play);
  const open = active(state).find(same(lend));
  const said = open && `${open.said}${state.copied[keyOf(lend)] ?? ''} `;
  const before = words ? words(lend) : said;
  const Tag = words ? 'p' : 'span';
  const doing = { state: state.at.play === 'turning' ? 'busy' : 'idle' };
  /** @type {Extract<Message, { type: 'turn' }>} */
  const turn = { type: 'turn', l: { key: lend.key, name: lend.name }, off: Boolean(open) };
  const send = (/** @type {typeof turn} */ ask) => {
    const port = fixed.current;
    if (port && !port.reportValidity()) return;
    play.dispatch(port?.value ? { ...ask, l: { ...ask.l, local_port: port.valueAsNumber } } : ask);
  };
  const act = open ? 'Stop' : CONNECT;
  const whose = `${lend.person ? `${lend.person}’s ` : ''}${lend.name}`;
  return html`
    <${Tag}>
      ${before}${setSaid(active(state), lend, whose, set)}
      ${lend.raw && !open && html`<label class="port">Local port (optional) <input ref=${fixed} type="number" min="1" max="65535" aria-label=${`Local port for ${whose} (optional)`} /></label> `}
      <${Act}
        words=${act}
        doing=${doing}
        on=${turn}
        send=${send}
        aria=${{ 'aria-label': `${act} ${whose}`, 'aria-describedby': by, id }}
      />
      ${state.said[keyOf(lend)]}
    <//>
  `;
}

// A row of "On your network": whose, where a program on this computer
// connects or why it cannot, and its Stop (#25: a name, a state, a button).
/** @param {Port} port */
const stop = (port) => {
  const { open, at, said } = /** @type {Playing} */ (port);
  return `${port.person ? `${port.person}’s ` : ''}${port.name} · ${open.is === 'at' ? `on this computer: ${at}` : said} `;
};

// Each Play on, for "On your network" (page/acts.js `Network`), a row with
// its Stop, or why what has Play on cannot be read; none when nothing has.
/**
 * @param {State} state
 * @returns {Drawn[]}
 */
export function plays(state) {
  if (state.at.play === 'unread') return [html`<li>${state.why}</li>`];
  // A set is one row, its main's, with one Stop.
  const on = active(state);
  const mains = on.filter(
    (port) => !on.some((main) => main.key === port.key && main.name === port.part_of),
  );
  return mains.map((port) => html`<li key=${keyOf(port)}><${Turn} l=${port} words=${stop} /></li>`);
}

// A hook: page/acts.js `Network` calls it on each of its draws, so the list is drawn
// again with each read.
export const part = () => plays(useStore(play));

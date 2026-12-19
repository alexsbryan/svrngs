// SPDX-License-Identifier: AGPL-3.0-or-later
// RUNNING, the machine of Share and a managed program’s Lend (what-you-lend.js
// `Lending`): what runs on this computer and is not lent yet, as /running
// answers it, UDP ports among them, and why those can't be listed. It looks only when the person presses Look, as often as they
// like, never as the page loads: the look knocks at every address here,
// seconds of this computer's work; a kept program's Lend looks at its own
// port alone (#45). Each look is counted, so an older look's answer is
// refused by name.
import { reads } from '../ui/machine.js?v=__VERSION__';
import { get, post } from './routes.js?v=__VERSION__';
/** @import { Machine } from '../ui/machine.js?v=__VERSION__' */

/**
 * How a kind svrngs's table knows signs each person in, and what its
 * lender does for it (share.rs `Signs`, serde's lowercase): it keeps its
 * own accounts, or takes the person from a header.
 * @typedef {{ accounts: string, header?: undefined } | { header: string, accounts?: undefined }} Signs
 */

/**
 * A program running here, as /running answers it (home.rs `shown`): its
 * port, the kind the table knows, its name once lent, how it signs each
 * person in, and the paths svrngs keeps back of it; and, set by the look,
 * the program answering when the table knows that kind by name alone
 * (/running's `named`), for its fields.
 * @typedef {object} Shown
 * @property {number} port
 * @property {'udp' | null} [raw] a UDP port, which is lent as a port
 * @property {string | null} kind
 * @property {string | null} [program]
 * @property {string | null} name
 * @property {Signs | null} signs
 * @property {string[] | null} keeps
 * @property {string | null} [saved] once lent from the page, what became of its lender's yes to saving its paths
 * @property {string | null} [unknown]
 * @property {Answer | null} [answer] what answers on it, as svrngs read it
 *   (SHARE_BINDING §5.1): a program of this account's, or another account
 */

/**
 * What holds a port, as svrngs read it to show its lender (lend.rs
 * `Answer`): a program, by its process and start, another account, or a
 * systemd unit of this account's, by its name and description.
 * @typedef {{ pid?: number, start?: number, program?: string, folder?: string, account?: string, unit?: string, description?: string }} Answer
 */

// The job's description, or its name without the system's filename suffix.
// Old jobs carry a generated suffix in the description; it isn't a name.
/** @param {Answer} answer */
export const answered = ({ account, program, folder, unit, description }) => {
  if (unit)
    return description?.replace(/, kept by svrngs-keeper$/, '') ?? unit.replace(/\.service$/, '');
  return account
    ? `a program of the account ${account}`
    : `${program}${folder ? ` in ${folder}` : ''}`;
};

/**
 * RUNNING's state: where its look is, what it found, or why it could not
 * look.
 * @typedef {object} State
 * @property {{ running: 'unlooked' | 'looking' | 'looked' | 'unread' }} at
 * @property {Record<string, number>} [asked]
 * @property {Shown[]} [found]
 * @property {string | null} [unlisted] why UDP's ports can't be listed
 * @property {string} [why]
 * @property {Device} [device]
 * @property {Kept} [kept] the kept program a look read the port of alone (#45)
 */

// A single port is either named by the keeper or chosen by URL. The URL itself never leaves this page.
/** @typedef {{ name?: string, port: number, path?: boolean }} Kept */
/** @typedef {{ line: string, id: string, alpn: string, pair: boolean, name?: string, said?: string, groups?: string[] }} Device */
/** @typedef {{ kept?: Kept, source?: string, groups?: string[] }} Look */

/**
 * The messages RUNNING takes: Look pressed; look `n` answered, or why not.
 * @typedef {{ type: 'look' } & Look
 *   | { type: 'looked', n: number, found: Shown[], device?: Device, unlisted: string | null, kept?: Kept, why: string }
 *   | { type: 'unread', n: number, why: string }} Message
 */

/**
 * The effect its step answers: look `n`.
 * @typedef {{ run: 'look', n: number, failed: 'unread' } & Look} Effect
 */

// What a lend needs first, as /running says from svrngs's table, in a
// sentence each: its own accounts, a setting, or that svrngs keeps some of
// it back, whose paths its row folds under Details (running-here.js).
/** @param {Shown} shown */
export const needs = (shown) => {
  const accounts =
    shown.signs?.accounts &&
    `It keeps its own accounts, so make each person one in it: ${shown.signs.accounts}.`;
  const header =
    shown.signs?.header && `Before it knows who is who, set this in it: ${shown.signs.header}.`;
  const keeps = (shown.keeps?.length ?? 0) > 0 && 'svrngs keeps a few of its parts private.';
  return [accounts, header, keeps, shown.unknown].filter(Boolean).join(' ');
};

/** @type {Machine<State, Message, Effect>} */
export const RUNNING = {
  states: { running: ['unlooked', 'looking', 'looked', 'unread'] },
  io: {
    look: async ({ n: serial, kept, source, groups }) => {
      if (source !== undefined) {
        const line = source.trim();
        if (/^(?:share:\s*)?svrngs\s+share\s/.test(line)) {
          const answer = await post('/device', { line, groups });
          const device = { ...answer, groups, line: groups ? '' : line };
          return {
            type: 'looked',
            n: serial,
            found: [],
            unlisted: null,
            device,
            why: groups ? 'device shared' : 'device reviewed',
          };
        }
        // The node probes IPv4 exclusively. Never turn an IPv6 address into a different app on the same port.
        const match = /^(?:http:\/\/)?(?:localhost|127\.0\.0\.1):(\d{1,5})([/?#][^\s]*)?$/i.exec(
          line,
        );
        if (!match || !Number(match[1]) || Number(match[1]) > 65535)
          throw new Error(
            'Paste a local HTTP address with a port, like localhost:5173, or the device’s share line.',
          );
        kept = { port: Number(match[1]), path: !!match[2] && match[2] !== '/' };
      }
      return get(kept ? `/running?port=${kept.port}` : '/running').then(
        /** @param {{ running: Shown[], named: string[], unlisted: string | null }} answer */
        ({ running, named, unlisted }) => ({
          type: 'looked',
          n: serial,
          found: running.map((row) => {
            const program = row.answer?.program ?? '';
            const known = named.includes(program);
            if (kept?.name) row = { ...row, name: kept.name };
            else if (kept && !row.kind && !known && /^[a-zA-Z0-9_-]+$/.test(program))
              return { ...row, program, name: `${program}-${row.port}` };
            return { ...row, program: known ? program : null };
          }),
          unlisted,
          kept,
          why: `${running.length} running`,
        }),
      );
    },
  },
  step: reads({
    region: 'running',
    start: 'look',
    reading: 'looking',
    done: 'looked',
    at: 'looked',
    fields: ['found', 'unlisted', 'kept', 'device'],
    taker: 'what runs here',
  }),
};

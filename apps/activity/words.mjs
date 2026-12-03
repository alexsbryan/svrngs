// SPDX-License-Identifier: AGPL-3.0-or-later
// Every word the page says about the feed, made here from the state feed.mjs
// folds, so the page only places them. No I/O here.

import { DIRECTIONS, KEPT } from './feed.mjs';

/** The longest name the picture draws whole; the lists always say all of it. */
const PICTURED = 20;

const PATH = Object.freeze({
  direct: 'direct',
  relayed: 'relayed',
  unknown: 'path not known',
});

/**
 * What stopped an ask this computer's door refused, after "Refused: ". Each
 * is the door's own kind (crates/svrngs-node/src/door.rs `LendRefusal`), said
 * to the lender about the person who asked.
 */
const REFUSED_HERE = Object.freeze({
  away: 'the program you lend it from did not answer',
  pass: 'their pass does not open it now',
  unvouched: 'their pass was not accepted, for its time, its app, or a removal',
  closed: 'it is not open to them',
  unlent: 'you lend nothing by that name',
  path: 'it does not answer at that address',
  full: 'as many people as its limit allows were using it',
  fault: 'this computer could not read its own records',
  unasked: 'you have not said yes to the app that asked',
  stopped: 'you stopped the app that asked',
  removed: 'they were removed from the group',
  ended: 'their visit has ended',
  limit: 'the app that asked has reached its limit for now',
  share: 'this computer has used its share of the relay, so a large answer waits',
  using: 'you are using it yourself for now',
});

/** The same kinds from a friend's door, said to the person who asked. */
const REFUSED_THERE = Object.freeze({
  away: (lender) => `${lender.their} computer, or the program it lends, did not answer`,
  pass: () => 'your pass does not open it now',
  unvouched: () => 'your pass was not accepted, for its time, its app, or a removal',
  closed: () => 'it is not open to you',
  unlent: () => 'nothing is lent there by that name',
  path: () => 'it does not answer at that address',
  full: () => 'as many people as its limit allows are using it',
  fault: (lender) => `${lender.their} computer could not read its own records`,
  unasked: (lender) => `${lender.they} has not said yes to the app that asked`,
  stopped: (lender) => `${lender.they} stopped the app that asked`,
  removed: () => 'you were removed from the group',
  ended: () => 'your visit has ended',
  limit: () => 'the app that asked has reached its limit for now',
  share: (lender) =>
    `${lender.their} computer has used its share of the relay, so a large answer waits`,
  using: (lender) => `${lender.they} is using it for now`,
});

/** Why an ask reached no one, as a sentence about the other computer. */
const UNREACHED = Object.freeze({
  'no-path': (other) => `no way to ${other.their} computer was found`,
  'not-admitted': (other) => `${other.their} computer did not let this one in`,
  asleep: (other) => `${other.their} computer is asleep`,
  failed: (other) => `the ask did not get through to ${other.their} computer`,
});

const plural = (n, one, many = `${one}s`) => `${n.toLocaleString('en-US')} ${n === 1 ? one : many}`;
const capital = (words) => words[0].toUpperCase() + words.slice(1);

/** A size as people say it, in thousands: 412 bytes, 25 KB, 1.2 MB. */
export function size(bytes) {
  if (bytes < 1000) return plural(bytes, 'byte');
  const units = ['KB', 'MB', 'GB', 'TB'];
  let value = bytes / 1000;
  let unit = 0;
  while (Math.round(value) >= 1000 && unit < units.length - 1) {
    value /= 1000;
    unit += 1;
  }
  return `${value < 9.95 ? value.toFixed(1) : Math.round(value).toLocaleString('en-US')} ${units[unit]}`;
}

/** A length of time as people say it: 340 ms, 1.2 s, 2 min 5 s, 1 h 4 min. */
export function time(ms) {
  if (ms < 1000) return `${ms} ms`;
  if (ms < 9950) return `${(ms / 1000).toFixed(1)} s`;
  const seconds = Math.round(ms / 1000);
  if (seconds < 60) return `${seconds} s`;
  if (seconds < 3600) return `${Math.floor(seconds / 60)} min ${seconds % 60} s`;
  return `${Math.floor(seconds / 3600)} h ${Math.floor((seconds % 3600) / 60)} min`;
}

/** The other person as a sentence names them, known or not. */
function other(person, unknown) {
  const they = person === null ? unknown : person.name;
  return { they, their: `${they}'s` };
}

function lead(ask) {
  const lent = ask.group === undefined ? '' : ` to ${ask.group}`;
  if (ask.direction === 'asked-of-you') {
    const asker = ask.person === null ? 'Someone this computer does not know' : ask.person.name;
    return `${asker} asked your ${ask.lend}${lent && `, lent${lent}`}.`;
  }
  if (ask.person === null)
    return `You asked ${ask.lend}, lent${lent} by someone this computer does not know.`;
  return `You asked ${ask.person.name}'s ${ask.lend}${lent && `, lent${lent}`}.`;
}

/** What moved and how: each size that is not nothing, how long, and the path. */
function facts(ask) {
  const moved = [
    ask.in > 0 && `${size(ask.in)} in`,
    ask.out > 0 && `${size(ask.out)} out`,
    time(ask.ms),
    PATH[ask.path],
  ];
  return moved.filter(Boolean).join(', ');
}

const ENDED = Object.freeze({
  answered: (ask) => {
    const fine = ask.status >= 200 && ask.status < 300;
    return `${fine ? 'Answered' : `Answered with status ${ask.status}`}: ${facts(ask)}.`;
  },
  refused: (ask) => {
    if (ask.direction === 'asked-of-you') return `Refused: ${REFUSED_HERE[ask.refusal]}.`;
    return `Refused: ${REFUSED_THERE[ask.refusal](other(ask.person, 'the lender'))}.`;
  },
  cut: (ask) => `Cut off before it finished: ${facts(ask)}.`,
  unreached: (ask) => {
    const unknown = ask.direction === 'asked-of-you' ? 'the asker' : 'the lender';
    return `${capital(UNREACHED[ask.why](other(ask.person, unknown)))}. Waited ${time(ask.ms)}.`;
  },
});

/**
 * A row as the page shows it: which list, its number there, when it began,
 * its two sentences, and one word for how it stands, which the words say too.
 */
function shown(list, row) {
  if (row.kind === 'missed') {
    const missed = plural(row.count, 'update');
    return {
      list,
      n: row.n,
      at: null,
      stands: 'missed',
      lead: `This program fell behind here and missed ${missed} from svrngs.`,
      end: 'Asks near here may not be shown, or may still say running.',
    };
  }
  const running = row.state === 'began';
  return {
    list,
    n: row.n,
    at: row.at,
    stands: running ? 'running' : row.outcome,
    lead: lead(row),
    end: running ? `Running, ${PATH[row.path]}.` : ENDED[row.outcome](row),
  };
}

/** How many asks are running, in each list and with each person. */
function running(state) {
  const lists = Object.fromEntries(DIRECTIONS.map((list) => [list, 0]));
  const people = new Map();
  for (const held of state.running.values()) {
    lists[held.direction] += 1;
    people.set(held.who, (people.get(held.who) ?? 0) + 1);
  }
  return { lists, people };
}

const NONE_YET = Object.freeze({
  'asked-of-you': 'No one has asked this computer yet.',
  'you-asked': 'This computer has asked no one yet.',
});

/** Everything the page says outside its rows: none of it grows with the lists. */
function around(state) {
  const now = running(state);
  const counts = {};
  const capped = {};
  for (const list of DIRECTIONS) {
    const going = now.lists[list] === 0 ? 'none' : now.lists[list].toLocaleString('en-US');
    counts[list] =
      state.asks[list] === 0
        ? NONE_YET[list]
        : `${plural(state.asks[list], 'ask')}, ${going} running.`;
    capped[list] =
      state.older[list] === 0
        ? null
        : `The newest ${KEPT} rows are shown. ${plural(state.older[list], 'older row is', 'older rows are')} no longer on this page.`;
  }
  const notes = [];
  if (state.unreadable === 1)
    notes.push(
      '1 line of the feed could not be read, so it is not shown. The terminal running this program says why.',
    );
  if (state.unreadable > 1)
    notes.push(
      `${state.unreadable.toLocaleString('en-US')} lines of the feed could not be read, so they are not shown. The terminal running this program says why.`,
    );
  const people = [...state.people].map(([key, person]) => {
    const going = now.people.get(key) ?? 0;
    const name = person.name ?? 'Not known';
    return {
      name: name.length > PICTURED ? `${name.slice(0, PICTURED - 1)}…` : name,
      tally: `${plural(person.asks, 'ask')}${going ? `, ${going} running` : ''}`,
      running: going > 0,
    };
  });
  return { counts, capped, notes, people };
}

/** The whole page, for one that has just opened. */
export function all(state) {
  const rows = DIRECTIONS.flatMap((list) => state.rows[list].map((row) => shown(list, row)));
  return { rows, gone: [], ...around(state) };
}

/** What the last line of the feed changed, for a page already open. */
export function change(state) {
  const rows = state.last.rows.map(({ list, n }) =>
    shown(
      list,
      state.rows[list].find((row) => row.n === n),
    ),
  );
  return { rows, gone: state.last.gone, ...around(state) };
}

/** What the page says of a recorded feed, while it replays and once it is over. */
export const RECORDED = Object.freeze({
  waiting: (name) => `${name}, a recorded feed, starts when this page opens.`,
  during: (name) => `Replaying ${name}, a recorded feed.`,
  after: (name) => `Replayed ${name}, a recorded feed. It has ended, so nothing more will come.`,
});

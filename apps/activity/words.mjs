// SPDX-License-Identifier: AGPL-3.0-or-later
// Every word the page says about the feed, made here from the state feed.mjs
// folds, so the page only places them. No I/O here.

import { DIRECTIONS, KEPT } from './feed.mjs';
import { none } from './names.mjs';

/** The longest name the picture draws whole; the lists always say all of it. */
const PICTURED = 20;

const PATH = Object.freeze({
  direct: 'direct',
  relayed: 'relayed',
  unknown: 'path not known',
});

/**
 * What stopped an ask this computer's door refused, after "Refused: ". Each
 * is the door's own kind (contract/svrngs.yaml `Kind`), said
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
  kept: 'you keep that address back',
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
  kept: (lender) => `${lender.they} keeps that address back`,
});

/** Why an ask reached no one, as a sentence about the other computer. */
const UNREACHED = Object.freeze({
  'no-path': (other) => `no way to ${other.their} computer was found`,
  'not-admitted': (other) => `${other.their} computer did not let this one in`,
  asleep: (other) => `${other.their} computer is asleep`,
  late: (other) => `${other.their} computer is on, but its answer took too long`,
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

/**
 * Who asked what. `often` is how many times and over how long, for a run of
 * asks: it follows the lend, set off by a comma after words about who lent it.
 *
 * The feed names a group by its id and a lend this computer asked by its
 * label. `names` (names.mjs) has what people call them; neither an id nor a
 * label is ever said. A group with no name known is left out, and a lend
 * with none is said as a lend of its lender's.
 */
function lead(ask, names, often = '') {
  const group = ask.group === undefined ? undefined : names.groups.get(ask.group);
  const to = group === undefined ? '' : ` to ${group}`;
  const times = (after) => (often === '' ? '' : `${after ? ',' : ''} ${often}`);
  if (ask.direction === 'asked-of-you') {
    const asker = ask.person === null ? 'Someone this computer does not know' : ask.person.name;
    return `${asker} asked your ${ask.lend}${to && `, lent${to}`}${times(to !== '')}.`;
  }
  const lend = names.lends.get(ask.lend);
  if (ask.person === null)
    return `You asked ${lend ?? 'a lend'}, lent${to} by someone this computer does not know${times(true)}.`;
  const theirs =
    lend === undefined ? `one of ${ask.person.name}'s lends` : `${ask.person.name}'s ${lend}`;
  return `You asked ${theirs}${to && `, lent${to}`}${times(to !== '')}.`;
}

/** What moved and how: each size that is not nothing, how long where one is given, and the path. */
function facts({ in: came, out: went, ms, path }) {
  const moved = [
    came > 0 && `${size(came)} in`,
    went > 0 && `${size(went)} out`,
    ms !== undefined && time(ms),
    PATH[path] ?? `path ${path}`,
  ];
  return moved.filter(Boolean).join(', ');
}

/**
 * How an ask ended. `said` is what differs between one ask and a run of them:
 * `each` is nothing or " each time", `facts` one ask's or the run's totals,
 * and `waited` how long one ask waited, which a run's first sentence says.
 */
const ENDED = Object.freeze({
  answered: (ask, said) => {
    const fine = ask.status >= 200 && ask.status < 300;
    return `${fine ? 'Answered' : `Answered with status ${ask.status}`}${said.each}: ${said.facts}.`;
  },
  refused: (ask, said) => {
    // A word Activity has no words for is still a refusal, said as svrngs gave it.
    const given = () => `svrngs said “${ask.refusal}”`;
    if (ask.direction === 'asked-of-you')
      return `Refused${said.each}: ${REFUSED_HERE[ask.refusal] ?? given()}.`;
    const there = REFUSED_THERE[ask.refusal] ?? given;
    return `Refused${said.each}: ${there(other(ask.person, 'the lender'))}.`;
  },
  cut: (ask, said) => `Cut off before it finished${said.each}: ${said.facts}.`,
  unreached: (ask, said) => {
    const unknown = ask.direction === 'asked-of-you' ? 'the asker' : 'the lender';
    const why = UNREACHED[ask.why] ?? ((them) => `${UNREACHED.failed(them)}, “${ask.why}”`);
    return `${capital(why(other(ask.person, unknown)))}${said.each}.${said.waited}`;
  },
});

/** An ask with no end said: running, or lost when the feed stopped while it ran. */
const UNENDED = Object.freeze({
  began: (ask) => ['running', `Running, ${PATH[ask.path] ?? `path ${ask.path}`}.`],
  lost: () => ['lost', 'Not known how it ended: the feed stopped while it was running.'],
});

/** One ask as its two sentences, when it began, and one word for how it stands. */
function one(ask, names) {
  if (ask.state !== 'ended') {
    const [stands, end] = UNENDED[ask.state](ask);
    return { n: ask.n, at: ask.at, stands, lead: lead(ask, names), end };
  }
  const said = { each: '', facts: facts(ask), waited: ` Waited ${time(ask.ms)}.` };
  return {
    n: ask.n,
    at: ask.at,
    stands: ask.outcome,
    lead: lead(ask, names),
    end: ENDED[ask.outcome](ask, said),
  };
}

/**
 * A run of asks that ended alike as two sentences: how many times and over
 * how long, from the first one's start to the last one's end, then how each
 * ended with what moved in all.
 */
function run(asks, names) {
  const [first] = asks;
  const began = asks.map((ask) => Date.parse(ask.at));
  const over = Math.max(...asks.map((ask, at) => began[at] + ask.ms)) - Math.min(...began);
  const total = (name) => asks.reduce((sum, ask) => sum + ask[name], 0);
  const moved = { in: total('in'), out: total('out'), path: first.path };
  // "each time: 336 bytes in" would read as 336 bytes an ask, so a run's sizes say they are sums.
  const sums = moved.in + moved.out > 0 ? 'a total of ' : '';
  const said = { each: ' each time', facts: `${sums}${facts(moved)}`, waited: '' };
  return {
    at: first.at,
    stands: first.outcome,
    lead: lead(first, names, `${asks.length.toLocaleString('en-US')} times in ${time(over)}`),
    end: ENDED[first.outcome](first, said),
  };
}

/**
 * A row as the page shows it: which list, its number there, when it began,
 * its two sentences, and one word for how it stands, which the words say too.
 * A run of asks says how many `times`, and carries each ask of it that is in
 * `placed` (all of them, given none) to show under it as a row of one reads.
 */
function shown(list, row, names, { placed = null, dropped = [] } = {}) {
  const alone = { list, n: row.n, times: 1, asks: [], dropped: [] };
  if (row.kind === 'missed') {
    const missed = plural(row.count, 'update');
    return {
      ...alone,
      at: null,
      stands: 'missed',
      lead: `This program fell behind here and missed ${missed} from svrngs.`,
      end: 'Asks near here may not be shown, or may still say running.',
    };
  }
  if (row.kind === 'gap')
    return {
      ...alone,
      at: null,
      stands: 'gap',
      lead: "svrngs's feed stopped here and came back.",
      end: 'What its door did in between is not shown.',
    };
  if (row.asks.length === 1) return { ...one(row.asks[0], names), ...alone };
  const under = row.asks.filter((ask) => placed === null || placed.includes(ask.n));
  const each = under.map((ask) => one(ask, names));
  return { ...alone, ...run(row.asks, names), times: row.asks.length, asks: each, dropped };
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
        : `The newest ${KEPT} asks are shown. ${plural(state.older[list], 'older ask is', 'older asks are')} no longer on this page.`;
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

/** The whole page, for one that has just opened, or when a name is learned: every row is said again. */
export function all(state, names = none()) {
  const rows = DIRECTIONS.flatMap((list) => state.rows[list].map((row) => shown(list, row, names)));
  return { rows, gone: [], ...around(state) };
}

/** What the last line of the feed changed, for a page already open. */
export function change(state, names = none()) {
  const rows = state.last.rows.map(({ list, n, placed, dropped }) => {
    const row = state.rows[list].find((kept) => kept.n === n);
    return shown(list, row, names, { placed, dropped });
  });
  return { rows, gone: state.last.gone, ...around(state) };
}

/** What the page says of a recorded feed, while it replays and once it is over. */
export const RECORDED = Object.freeze({
  waiting: (name) => `${name}, a recorded feed, starts when this page opens.`,
  during: (name) => `Replaying ${name}, a recorded feed.`,
  after: (name) => `Replayed ${name}, a recorded feed. It has ended, so nothing more will come.`,
});

/** How the program says it keeps asking svrngs for its feed, so no wait is a blank one. */
const again = (seconds) => `Trying again every ${plural(seconds, 'second')}.`;

/**
 * What the page and the terminal say of svrngs's own feed, by how it stands:
 * a closed set, each but `asking` and `live` saying what to do.
 */
export const LIVE = Object.freeze({
  asking: () => 'Asking svrngs on this computer for its feed.',
  live: () =>
    'Live from svrngs on this computer: each ask shows here as it happens. Asks from before this program was listening are not shown.',
  away: ({ every }) =>
    `svrngs is not running on this computer. Start svrngs, and this page fills by itself. ${again(every)}`,
  'no-feed': ({ every }) =>
    `The svrngs running on this computer is older than this page and has no feed for it to read. Update svrngs and restart it, and this page fills by itself. ${again(every)}`,
  stopped: ({ every }) =>
    `svrngs's feed stopped: svrngs stopped or is starting again. What is shown stays. If svrngs stays stopped, start it, and this page carries on by itself. ${again(every)}`,
  // svrngs.mjs's own words for why it asked nothing, which say what to do.
  withheld: ({ every, why }) => `${why} ${again(every)}`,
  refused: ({ every, status }) =>
    `svrngs answered ${status} when asked for its feed, so there is nothing new to show. Run \`svrngs restart\`. If it answers the same, update svrngs. ${again(every)}`,
  failed: ({ every, why }) =>
    `Asking svrngs for its feed failed: ${why}. If svrngs is not running, start it. ${again(every)}`,
});

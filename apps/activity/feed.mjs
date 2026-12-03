// SPDX-License-Identifier: AGPL-3.0-or-later
// The feed of what this computer's door is doing, and the page's state as a
// fold of it. One JSON object a line: an ask that began, an ask that ended,
// or a count of lines the reader was not sent. No I/O here.
//
// A line is parsed into this closed shape whole or not at all: one that does
// not fit is an `unreadable` item with its reason, never half an ask.

/** Each closed set of the feed, in its one home. */
export const DIRECTIONS = Object.freeze(['asked-of-you', 'you-asked']);
export const STATES = Object.freeze(['began', 'ended']);
export const OUTCOMES = Object.freeze(['answered', 'refused', 'cut', 'unreached']);
export const REFUSALS = Object.freeze([
  'away',
  'pass',
  'unvouched',
  'closed',
  'unlent',
  'path',
  'full',
  'fault',
  'unasked',
  'stopped',
  'removed',
  'ended',
  'limit',
  'share',
  'using',
]);
export const WHYS = Object.freeze(['no-path', 'not-admitted', 'asleep', 'failed']);
export const PATHS = Object.freeze(['direct', 'relayed', 'unknown']);

/**
 * How many rows each list keeps. The page says so when a list is past it.
 * Chosen for the page, not by the feed: 200 rows is about five screens.
 */
export const KEPT = 200;

/** The fields every ask carries, then those an ended one adds, in the feed's order. */
const BEGAN = Object.freeze(['id', 'at', 'direction', 'person', 'group', 'lend', 'state']);
const ENDED = Object.freeze(['outcome', 'status', 'refusal', 'why', 'in', 'out', 'ms']);
/** The one more field each outcome carries, and its closed set where it has one. */
const DETAIL = Object.freeze({
  answered: 'status',
  refused: 'refusal',
  cut: null,
  unreached: 'why',
});
const AT = /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(\.\d+)?(Z|[+-]\d\d:\d\d)$/;

class Unreadable extends Error {}

const shown = (value) => (value === undefined ? 'missing' : JSON.stringify(value));

function oneOf(fields, name, words) {
  if (!words.includes(fields[name]))
    throw new Unreadable(`"${name}" is ${shown(fields[name])}, not one of: ${words.join(', ')}`);
  return fields[name];
}

function count(fields, name) {
  if (!Number.isSafeInteger(fields[name]) || fields[name] < 0)
    throw new Unreadable(`"${name}" is ${shown(fields[name])}, not a whole number`);
  return fields[name];
}

function text(fields, name) {
  if (typeof fields[name] !== 'string' || fields[name] === '')
    throw new Unreadable(`"${name}" is ${shown(fields[name])}, not a name`);
  return fields[name];
}

function only(fields, names, what) {
  const extra = Object.keys(fields).find((name) => !names.includes(name));
  if (extra !== undefined) throw new Unreadable(`${what} has no field "${extra}"`);
}

function person(value) {
  if (value === null) return null;
  if (typeof value !== 'object' || Array.isArray(value))
    throw new Unreadable(`"person" is ${shown(value)}, not a person or null`);
  only(value, ['name', 'key'], 'a person');
  return { name: text(value, 'name'), key: text(value, 'key') };
}

function began(fields) {
  if (typeof fields.at !== 'string' || !AT.test(fields.at) || Number.isNaN(Date.parse(fields.at)))
    throw new Unreadable(`"at" is ${shown(fields.at)}, not a time`);
  const ask = {
    kind: 'ask',
    id: count(fields, 'id'),
    at: fields.at,
    direction: oneOf(fields, 'direction', DIRECTIONS),
    person: person(fields.person),
    lend: text(fields, 'lend'),
    state: oneOf(fields, 'state', STATES),
    path: oneOf(fields, 'path', PATHS),
  };
  return 'group' in fields ? { ...ask, group: text(fields, 'group') } : ask;
}

function ended(fields) {
  const outcome = oneOf(fields, 'outcome', OUTCOMES);
  const detail = DETAIL[outcome];
  const said = { outcome };
  if (detail === 'status') {
    said.status = count(fields, 'status');
    if (said.status < 100 || said.status > 599)
      throw new Unreadable(`"status" is ${said.status}, not an HTTP status`);
  }
  if (detail === 'refusal') said.refusal = oneOf(fields, 'refusal', REFUSALS);
  if (detail === 'why') said.why = oneOf(fields, 'why', WHYS);
  for (const name of ['in', 'out', 'ms']) said[name] = count(fields, name);
  return { said, fields: ['outcome', 'in', 'out', 'ms', ...(detail ? [detail] : [])] };
}

function read(line) {
  let fields;
  try {
    fields = JSON.parse(line);
  } catch {
    throw new Unreadable('it is not JSON');
  }
  if (fields === null || typeof fields !== 'object' || Array.isArray(fields))
    throw new Unreadable('it is not a JSON object');
  if ('missed' in fields) {
    only(fields, ['missed'], 'a count of missed lines');
    if (count(fields, 'missed') === 0) throw new Unreadable('"missed" is 0, which misses nothing');
    return { kind: 'missed', count: fields.missed };
  }
  const ask = began(fields);
  if (ask.state === 'began') {
    only(fields, [...BEGAN, 'path'], 'an ask that began');
    return ask;
  }
  const end = ended(fields);
  only(fields, [...BEGAN, 'path', ...end.fields], `an ask that was ${end.said.outcome}`);
  return { ...ask, ...end.said };
}

/**
 * One line of the feed as an item: `{ kind: 'ask', ... }` with the line's own
 * fields, `{ kind: 'missed', count }`, or `{ kind: 'unreadable', why }`.
 */
export function parse(line) {
  try {
    return read(line);
  } catch (error) {
    if (!(error instanceof Unreadable)) throw error;
    return { kind: 'unreadable', why: error.message };
  }
}

/** An ask or a missed count as the line it was read from, field for field. */
export function line(item) {
  if (item.kind === 'missed') return JSON.stringify({ missed: item.count });
  if (item.kind !== 'ask') throw new Error('only an ask or a missed count has a line');
  const fields = [...BEGAN, ...ENDED, 'path'].filter((name) => item[name] !== undefined);
  return JSON.stringify(Object.fromEntries(fields.map((name) => [name, item[name]])));
}

/** When what a line says happened, in milliseconds: an end is its start and its length. */
export function happened(item) {
  if (item.kind !== 'ask') return null;
  return Date.parse(item.at) + (item.state === 'ended' ? item.ms : 0);
}

/** The key the feed names a person by, or null for one the door does not know. */
export const who = (ask) => (ask.person === null ? null : ask.person.key);

/** The page's state before any line. */
export function start() {
  return {
    // Each list's rows, oldest first, the newest KEPT of them.
    rows: Object.fromEntries(DIRECTIONS.map((list) => [list, []])),
    // How many asks each list has been told of, and how many rows it let go.
    asks: Object.fromEntries(DIRECTIONS.map((list) => [list, 0])),
    older: Object.fromEntries(DIRECTIONS.map((list) => [list, 0])),
    // The asks that began and have not ended, by their row's number.
    running: new Map(),
    // Each person this computer has spoken with, in the order first met.
    people: new Map(),
    unreadable: 0,
    next: 1,
    // What the last fold changed: the rows drawn again, and the rows let go.
    last: { rows: [], gone: [] },
  };
}

function draft(state) {
  return {
    ...state,
    rows: Object.fromEntries(DIRECTIONS.map((list) => [list, [...state.rows[list]]])),
    asks: { ...state.asks },
    older: { ...state.older },
    running: new Map(state.running),
    people: new Map(state.people),
    last: { rows: [], gone: [] },
  };
}

function add(next, list, row) {
  next.rows[list].push(row);
  next.last.rows.push({ list, n: row.n });
  if (next.rows[list].length <= KEPT) return;
  const [gone] = next.rows[list].splice(0, 1);
  next.older[list] += 1;
  next.last.gone.push({ list, n: gone.n });
}

/** A person met, by key, under the name the feed gave last; `asked` counts a new ask. */
function met(next, ask, asked) {
  const known = next.people.get(who(ask));
  next.people.set(who(ask), {
    name: ask.person === null ? null : ask.person.name,
    asks: (known ? known.asks : 0) + asked,
  });
}

function begin(state, ask) {
  const next = draft(state);
  const row = { ...ask, n: next.next++ };
  add(next, ask.direction, row);
  next.running.set(row.n, { id: ask.id, direction: ask.direction, who: who(ask) });
  next.asks[ask.direction] += 1;
  met(next, ask, 1);
  return next;
}

/** The row of the ask an end closes: the newest one running with its id, on its list. */
function opened(running, ask) {
  let found;
  for (const [n, held] of running)
    if (held.id === ask.id && held.direction === ask.direction) found = n;
  return found;
}

function end(state, ask) {
  const next = draft(state);
  const n = opened(next.running, ask);
  const list = next.rows[ask.direction];
  const at = n === undefined ? -1 : list.findIndex((row) => row.n === n);
  next.running.delete(n);
  if (at === -1) {
    // An end with no row to close: its start came before this reader did, or
    // its row was let go. The end repeats the facts, so it is a row whole.
    add(next, ask.direction, { ...ask, n: next.next++ });
  } else {
    list[at] = { ...ask, n };
    next.last.rows.push({ list: ask.direction, n });
  }
  // Counted when it began; an end heard alone is the first told of its ask.
  if (n === undefined) next.asks[ask.direction] += 1;
  met(next, ask, n === undefined ? 1 : 0);
  return next;
}

function miss(state, item) {
  const next = draft(state);
  // Nothing says which list the missed lines were for, so both say it.
  const row = { kind: 'missed', count: item.count, n: next.next++ };
  for (const list of DIRECTIONS) add(next, list, row);
  return next;
}

/** The state after one more item of the feed. The state given is left as it was. */
export function fold(state, item) {
  if (item.kind === 'unreadable')
    return { ...state, unreadable: state.unreadable + 1, last: { rows: [], gone: [] } };
  if (item.kind === 'missed') return miss(state, item);
  return item.state === 'began' ? begin(state, item) : end(state, item);
}

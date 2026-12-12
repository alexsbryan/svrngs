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
  'kept',
]);
export const WHYS = Object.freeze(['no-path', 'not-admitted', 'asleep', 'late', 'failed']);
export const PATHS = Object.freeze(['direct', 'relayed', 'unknown']);

/**
 * How many asks each list keeps, however its rows fold them. The page says
 * so when a list is past it. Chosen for the page, not by the feed.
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

/**
 * The page's state before any line.
 *
 * A list's rows are oldest first. A row is `{ n, kind: 'missed', count }`,
 * `{ n, kind: 'gap' }` where the feed stopped and came back, or
 * `{ n, kind: 'asks', asks }`: one ask, or a run of asks that ended alike, one
 * after another. An ask keeps the number it was first given, and so does the
 * row made for it, whatever asks the row gains or lets go.
 *
 * An ask in a row is as its last line said it, `state` 'began' or 'ended', or
 * 'lost' once the feed stopped while it ran: how it ended is not known.
 */
export function start() {
  return {
    rows: Object.fromEntries(DIRECTIONS.map((list) => [list, []])),
    // How many asks each list has been told of, and how many it let go.
    asks: Object.fromEntries(DIRECTIONS.map((list) => [list, 0])),
    older: Object.fromEntries(DIRECTIONS.map((list) => [list, 0])),
    // The asks that began and have not ended, by number.
    running: new Map(),
    // Those of them that ran as the feed stopped, kept apart: they run no
    // more that this program knows, and an end said after all is still theirs.
    lost: new Map(),
    // Each person this computer has spoken with, in the order first met.
    people: new Map(),
    unreadable: 0,
    next: 1,
    // What the last fold changed, for a page that has the state before it.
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
    lost: new Map(state.lost),
    people: new Map(state.people),
  };
}

/** A person met, by key, under the name the feed gave last; `asked` counts a new ask. */
function met(next, ask, asked) {
  const known = next.people.get(who(ask));
  next.people.set(who(ask), {
    name: ask.person === null ? null : ask.person.name,
    asks: (known ? known.asks : 0) + asked,
  });
}

/** Whether two asks ended alike: all a row of them says once is true of each. */
function alike(one, other) {
  const same = ['group', 'lend', 'outcome', 'status', 'refusal', 'why', 'path'];
  return who(one) === who(other) && same.every((name) => one[name] === other[name]);
}

/**
 * Whether a row and the row after it are one run: both of asks, alike, and
 * with nothing known to have come between them. A missed count is a row of
 * its own, and a row is `sealed` when a line that could not be read came
 * after it. A running ask is never part of a run: it has no outcome yet, so
 * it is alike to no ask that ended, and rows fold only as an ask ends.
 */
function folds(before, after) {
  if (before?.kind !== 'asks' || after?.kind !== 'asks' || before.sealed) return false;
  return alike(before.asks.at(-1), after.asks[0]);
}

/** The row at `at` with its neighbors folded into it, where they are one run. */
function join(list, at) {
  if (folds(list[at], list[at + 1])) merge(list, at);
  if (folds(list[at - 1], list[at])) merge(list, at - 1);
}

/** Two rows as the earlier one, which keeps its number and takes the later one's asks. */
function merge(list, at) {
  const [before, after] = [list[at], list[at + 1]];
  const run = { ...before, asks: [...before.asks, ...after.asks] };
  // What came after the later row came after the run.
  list.splice(at, 2, after.sealed ? { ...run, sealed: true } : run);
}

/** The list's oldest let go until it holds no more than KEPT asks. */
function trim(next, name) {
  const list = next.rows[name];
  while (next.asks[name] - next.older[name] > KEPT) {
    const [oldest] = list;
    if (oldest.kind !== 'asks' || oldest.asks.length === 1) list.shift();
    else list[0] = { ...oldest, asks: oldest.asks.slice(1) };
    if (oldest.kind === 'asks') next.older[name] += 1;
  }
}

function begin(state, ask) {
  const next = draft(state);
  const n = next.next++;
  next.rows[ask.direction].push({ n, kind: 'asks', asks: [{ ...ask, n }] });
  next.running.set(n, { id: ask.id, at: ask.at, direction: ask.direction, who: who(ask) });
  next.asks[ask.direction] += 1;
  trim(next, ask.direction);
  met(next, ask, 1);
  return next;
}

/**
 * Whether an end is of the ask `held`: its id, on its list, begun when it
 * began. An end repeats when its ask began, so an id svrngs gives again
 * after it starts again is never taken for the ask that had it before.
 */
const ends = (ask, held) =>
  held.id === ask.id && held.direction === ask.direction && held.at === ask.at;

/** The number of the newest ask in `held` that an end is of, if any. */
function newest(held, ask) {
  let found;
  for (const [n, one] of held) if (ends(ask, one)) found = n;
  return found;
}

/**
 * The number of the ask an end closes, which then is neither running nor
 * lost: the newest running ask it is of, or with none, one lost when the
 * feed stopped, whose end is said after all.
 */
function closes(next, ask) {
  const n = newest(next.running, ask) ?? newest(next.lost, ask);
  next.running.delete(n);
  next.lost.delete(n);
  return n;
}

function end(state, ask) {
  const next = draft(state);
  const list = next.rows[ask.direction];
  const n = closes(next, ask);
  // An ask with no end said is a row alone, the row made for it.
  let at = n === undefined ? -1 : list.findIndex((row) => row.n === n);
  if (at === -1) {
    // An end with no row to close: its start came before this reader did, or
    // its row was let go. The end repeats the facts, so it is a row whole.
    const made = next.next++;
    at = list.push({ n: made, kind: 'asks', asks: [{ ...ask, n: made }] }) - 1;
    // Counted when it began; an end heard alone is the first told of its ask.
    if (n === undefined) next.asks[ask.direction] += 1;
    else next.older[ask.direction] -= 1;
  } else {
    list[at] = { ...list[at], asks: [{ ...ask, n }] };
  }
  join(list, at);
  trim(next, ask.direction);
  met(next, ask, n === undefined ? 1 : 0);
  return next;
}

function miss(state, item) {
  const next = draft(state);
  // Nothing says which list the missed lines were for, so both say it. Two
  // counts with nothing between them are one count.
  const n = next.next++;
  for (const list of Object.values(next.rows)) {
    const last = list.at(-1);
    if (last?.kind === 'missed')
      list[list.length - 1] = { ...last, count: last.count + item.count };
    else list.push({ n, kind: 'missed', count: item.count });
  }
  return next;
}

/** A line that could not be read may have been an ask: no run folds across where it came. */
function unread(state) {
  const next = draft(state);
  next.unreadable += 1;
  for (const list of Object.values(next.rows)) {
    const last = list.at(-1);
    if (last?.kind === 'asks') list[list.length - 1] = { ...last, sealed: true };
  }
  return next;
}

/**
 * The feed stopped and came back. What svrngs did in between was said to no
 * one, so each list says so where it fell, in a row no run folds across, and
 * each ask that was running is lost: how it ended is not known.
 */
function gap(state) {
  const next = draft(state);
  for (const [n, held] of next.running) {
    next.lost.set(n, held);
    const list = next.rows[held.direction];
    const at = list.findIndex((row) => row.n === n);
    if (at !== -1) list[at] = { ...list[at], asks: [{ ...list[at].asks[0], state: 'lost' }] };
  }
  next.running.clear();
  const n = next.next++;
  for (const list of Object.values(next.rows))
    if (list.at(-1)?.kind !== 'gap') list.push({ n, kind: 'gap' });
  return next;
}

/** The asks a row shows one by one under it: those of a run, none of a row of one. */
const under = (row) => (row?.kind === 'asks' && row.asks.length > 1 ? row.asks : []);

/**
 * What a fold changed in one list, for a page that shows the list before it:
 * each row to draw again, with the asks newly `placed` under it and those
 * `dropped` from under it, and each row that is `gone`.
 */
function changed(list, before, after) {
  const was = new Map(before.map((row) => [row.n, row]));
  const now = new Set(after.map((row) => row.n));
  const rows = [];
  for (const row of after) {
    const old = was.get(row.n);
    if (old && old.asks === row.asks && old.count === row.count) continue;
    const [had, has] = [new Set(under(old)), new Set(under(row))];
    rows.push({
      list,
      n: row.n,
      placed: under(row)
        .filter((ask) => !had.has(ask))
        .map((ask) => ask.n),
      dropped: under(old)
        .filter((ask) => !has.has(ask))
        .map((ask) => ask.n),
    });
  }
  const gone = before.filter((row) => !now.has(row.n)).map((row) => ({ list, n: row.n }));
  return { rows, gone };
}

/** The state after one more item of the feed. The state given is left as it was. */
export function fold(state, item) {
  let next;
  if (item.kind === 'unreadable') next = unread(state);
  else if (item.kind === 'gap') next = gap(state);
  else if (item.kind === 'missed') next = miss(state, item);
  else next = item.state === 'began' ? begin(state, item) : end(state, item);
  const each = DIRECTIONS.map((list) => changed(list, state.rows[list], next.rows[list]));
  next.last = {
    rows: each.flatMap((list) => list.rows),
    gone: each.flatMap((list) => list.gone),
  };
  return next;
}

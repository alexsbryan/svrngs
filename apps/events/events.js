// Events: a post in a group, and the people who answer it (svrn-docs
// rings/current/EVENTS.md §1). This file is the app's fold; the runtime
// orders its acts and has never heard of an event.
//
// Four acts, each a payload in the group's record:
//
//   event   {kind, event, what, when, where}   written by whoever hosts
//   plan    {kind, event, start?, end?,        the host's, beside their event:
//            details?, cancelled?}             times in unix seconds
//   coming  {kind, event, guests?}             each person's own, guests by name
//   came    {kind, event, guest?}              each person's own, or, with
//                                              `guest`, a guest they brought
//
// `actsOf` reads them from the record a member's node serves over loopback
// (`GET /v1/rail/log`, DESIGN §3), or from the app's own file (`store.mjs`);
// `init` and `reduce` fold them as the record orders them; `answers` says
// what they come to. Tests beside it: `events.test.mjs`, the laws in
// `laws.test.mjs`; `canary.mjs` folds two computers' copies.
//
// ── the rules worth reading before you change anything ──
//
// **The person is the act's speaker, never a name in the payload.** A
// `coming` or `came` has nowhere to put anyone else, so no one answers in
// another's name; a guest is a name tied to the member who wrote it, so
// only that member can say their guest came.
//
// **A person is their first key, never their name** (keys-names; svrn-docs
// rings/current/WHAT_CAN_ACT_AS_YOU.md §7.4): two people called bo come as
// two, and one person's computer and phone as one. `answers` keys everyone
// so and says each one's name, `names`; an answer from an older svrngs names
// no key, and is kept by name, as it always was.
//
// **A correction counts only from the person whose act it corrects.** The
// record voids an act whoever corrects it (svrngs-core admit.rs, `voided`),
// so this fold reads every act, voided ones too, and decides the voids
// itself: Bo changes his own mind, and the host changes the event, which is
// the host's act. Anyone else's correction is a gap, and changes nothing.
//
// **Nothing records "no."** There is no act for it, and an answer carrying
// a field this fold does not read is not counted at all — a `coming` that
// also says `coming: false` is neither a yes nor a no. So no one can be shown
// declining or not showing up: the record never holds it.
//
// **An event grows by a second act, never by a field.** Each member runs
// the version they last said yes to, and an older copy drops an act with a
// field it does not read, and every answer to it with it. So `event` stays
// what, when and where, `when` the words an older copy shows, and the start,
// end, details and calling it off are the host's `plan` beside it, which an
// older copy says a newer version may read. The host's newest live plan is
// the one that stands, a whole: a change corrects it. Anyone else's is a gap.
//
// **The host is whoever wrote the event first in the record's order.** Its
// id is minted by the host's computer (`server.mjs`), the same in every group
// it is posted to, so the host's view joins them.
//
// **The state is JSON and nothing else**: no Set, no Map, no Date, and
// nothing kept between calls in a module variable.

export const EVENT = 'event';
export const COMING = 'coming';
export const CAME = 'came';
export const PLAN = 'plan';
export const MAX_WORDS = 200;
export const MAX_DETAILS = 2000;
// The last second a calendar file can write: 9999-12-31 23:59:59 UTC.
const LAST = 253_402_300_799;
const MAX_NAME = 60;
const MAX_GUESTS = 20;
/** What each kind may say: a field beyond these is a word this fold cannot read. */
const FIELDS = {
  [EVENT]: ['kind', 'event', 'what', 'when', 'where'],
  [COMING]: ['kind', 'event', 'guests'],
  [CAME]: ['kind', 'event', 'guest'],
  [PLAN]: ['kind', 'event', 'start', 'end', 'details', 'cancelled'],
};

const isObject = (v) => v !== null && typeof v === 'object' && !Array.isArray(v);
// A key of the state's maps. `__proto__` as a key would set a prototype
// rather than store a value.
const isKey = (k) => typeof k === 'string' && k.length > 0 && k.length <= 200 && k !== '__proto__';
const has = (map, k) => typeof k === 'string' && Object.prototype.hasOwnProperty.call(map, k);
const isWords = (s, max) => typeof s === 'string' && s.length <= max;
/** No time, or one in unix seconds a calendar can write. */
const isTime = (t) => t === undefined || (Number.isSafeInteger(t) && t >= 0 && t <= LAST);
/** Whom an act is by: their first key, else, from an older svrngs, their name. */
const who = (a) => a.key ?? a.by;

// A day from seconds, "3 Oct", in this computer's time, as svrngs's own
// pages say it (crates/svrngs-node/src/home/question.js `day`).
const day = (t, d = new Date(t * 1000)) =>
  `${d.getDate()} ${'Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec'.split(' ')[d.getMonth()]}`;

/**
 * How a page says the person whose first key is `key`, called `name`: by
 * name, and where another of `spans` (`svrngs/acts`'s, or the people the
 * server reads, in that shape) has it too, with when they joined, "bo
 * (joined 3 Oct)", as svrngs's own pages tell them apart (question.js
 * `called`). No spans, from an older svrngs, is the name.
 */
export function called(spans, key, name) {
  const same = (spans ?? []).filter((s) => s.person === name);
  const s = same.find((x) => x.person_key === key);
  return same.length > 1 && s
    ? `${name} (${s.joined == null ? 'started the group' : `joined ${day(s.joined)}`})`
    : name;
}
/** A guest's name as a member wrote it, trimmed; null when it is not one. */
export function guestName(text) {
  if (typeof text !== 'string') return null;
  const name = text.trim();
  return name && name.length <= MAX_NAME && name !== '__proto__' ? name : null;
}

/**
 * Everything wrong with one act, as gaps. **The one validator**, for the
 * server before anything is written and for `reduce` on what was. Every gap
 * is fatal: an answer read in part is not a cautious reading of it.
 */
export function validate(act) {
  const gap = (code, message) => ({ code, fatal: true, message });
  if (!isObject(act) || !isKey(act.id) || !Number.isSafeInteger(act.ts)) {
    return [gap('not_an_act', 'an entry with nothing in it')];
  }
  if (!isKey(act.by)) return [gap('no_one', 'an entry that no one in the group wrote')];
  if (act.corrects != null && !isKey(act.corrects))
    return [gap('not_an_act', 'a change of nothing')];
  if (act.op == null) {
    return act.corrects == null ? [gap('not_an_act', 'an entry with nothing in it')] : [];
  }
  const { op } = act;
  if (!isObject(op) || !has(FIELDS, op.kind)) {
    return [gap('unknown_kind', 'an entry a newer version of Events may know how to read')];
  }
  const extra = Object.keys(op).filter((k) => !FIELDS[op.kind].includes(k));
  if (extra.length) {
    return [
      gap(
        'unread_field',
        `${op.kind} saying more than this version reads (${extra.join(', ')}), so not counted`,
      ),
    ];
  }
  if (!isKey(op.event)) return [gap('no_event', `${op.kind} for no event`)];
  if (op.kind === EVENT) {
    const gaps = [];
    if (typeof op.what !== 'string' || !op.what.trim() || op.what.length > MAX_WORDS) {
      gaps.push(
        gap('no_what', `an event for nothing in particular, or over ${MAX_WORDS} characters`),
      );
    }
    if (!isWords(op.when, MAX_WORDS) || !isWords(op.where, MAX_WORDS)) {
      gaps.push(
        gap(
          'bad_when_where',
          `a when or a where that is not words, or over ${MAX_WORDS} characters`,
        ),
      );
    }
    return gaps;
  }
  if (op.kind === PLAN) {
    const gaps = [];
    if (!isTime(op.start) || !isTime(op.end) || (op.end !== undefined && !(op.start <= op.end)))
      gaps.push(
        gap('bad_time', 'a start or an end that is not a time, or an end before its start'),
      );
    if (op.details !== undefined && !isWords(op.details, MAX_DETAILS))
      gaps.push(
        gap('bad_details', `details that are not words, or over ${MAX_DETAILS} characters`),
      );
    // Calling it off is said once, as true: an event goes on unless its plan says otherwise.
    if (op.cancelled !== undefined && op.cancelled !== true)
      gaps.push(gap('bad_cancelled', 'cancelled said as anything but true'));
    return gaps;
  }
  if (op.kind === COMING) {
    if (op.guests === undefined) return [];
    const ok =
      Array.isArray(op.guests) &&
      op.guests.length <= MAX_GUESTS &&
      op.guests.every((g) => guestName(g) !== null);
    return ok
      ? []
      : [
          gap(
            'bad_guests',
            `guests that are not up to ${MAX_GUESTS} names of up to ${MAX_NAME} characters`,
          ),
        ];
  }
  return op.guest === undefined || guestName(op.guest) !== null
    ? []
    : [gap('bad_guest', 'a guest with no name')];
}

/**
 * The acts `reduce` folds, from the record's answer to `GET /v1/rail/log`:
 * every op that carries an app's act or a correction, in the record's
 * order, **voided ones included** — the record voids whoever corrects, and
 * this fold decides whose correction counts. `by` is `on_behalf_of` when
 * the op names one, else its `person`, and `key` that person's first key:
 * the writer's, or, when `on_behalf_of` names another, theirs where the
 * record could say whose (`on_behalf_of_key`), else null; `via` is the
 * `person` when `on_behalf_of` names another — whose computer wrote it for
 * them (svrn-docs rings/ralph/FINDING_ON_BEHALF_OF.md) — else null. A log with no list of
 * ops is an error, never a group with no answers.
 */
export function actsOf(log) {
  if (!Array.isArray(log?.ops))
    throw new Error(`the record answered no list of acts: ${JSON.stringify(log)}`);
  const other = (o) => o.on_behalf_of != null && o.on_behalf_of !== o.person;
  return log.ops
    .filter((o) => o.payload != null || o.corrects != null)
    .map((o) => ({
      id: o.id,
      ts: o.ts_unix,
      by: o.on_behalf_of ?? o.person,
      key: (other(o) ? o.on_behalf_of_key : o.person_key) ?? null,
      via: other(o) ? o.person : null,
      op: o.payload ?? null,
      corrects: o.corrects ?? null,
    }));
}

/** No acts yet. */
export function init() {
  return { acts: {}, order: [], gaps: [] };
}

/** Take one act in the record's order. One that cannot be read is a gap, never a throw (the totality law). */
export function reduce(state, act) {
  const gaps = validate(act);
  for (const g of gaps)
    state.gaps.push({ ...g, id: isObject(act) && typeof act.id === 'string' ? act.id : null });
  if (gaps.length || has(state.acts, act.id)) return state;
  state.acts[act.id] = {
    by: act.by,
    key: act.key ?? null,
    via: act.via ?? null,
    ts: act.ts,
    op: act.op ?? null,
    corrects: act.corrects ?? null,
  };
  state.order.push(act.id);
  return state;
}

const add = (list, item) => (list.includes(item) ? list : [...list, item].sort());
/** `via` added under `k` in `map`, when there is one: the computers an answer came through. */
const through = (map, k, via) => {
  if (via) map[k] = add(has(map, k) ? map[k] : [], via);
};

/**
 * What the acts come to: each event with its host, the host's `plan` (its
 * start, end, details and whether it is called off; null until there is one), who is coming (with the
 * guests each brings) and who came (with the guests each says came), each
 * person by their first key and said by `names`, and every act not counted,
 * as a gap saying why. Only what someone said is here: no one appears who
 * did not answer. `via` says whose computer wrote the post (`host`) and
 * each answer, where it was someone else's: under `coming`, `came` and
 * `guests_came`, as they are keyed, the computers each came through.
 */
export function answers(state) {
  const { voided, uncounted } = voids(state);
  const gaps = [...state.gaps, ...Object.values(uncounted)];
  const gap = (code, id, message) => gaps.push({ code, fatal: true, id, message });
  const events = {};
  const names = {};
  const first = new Map();
  for (const id of state.order) {
    const { op, corrects } = state.acts[id];
    if (op?.kind === EVENT && corrects == null && !first.has(op.event)) first.set(op.event, id);
  }
  // An edit replaces its own post, not the place that post took in the
  // group. A duplicate post cannot become the host when the original is edited.
  const original = (id, event) => {
    const seen = new Set();
    while (id != null && !seen.has(id)) {
      const a = state.acts[id];
      if (!a || a.op?.kind !== EVENT || a.op.event !== event || has(uncounted, id)) return null;
      if (a.corrects == null) return id;
      seen.add(id);
      id = a.corrects;
    }
    return null;
  };
  const live = state.order.filter(
    (id) => !has(voided, id) && !has(uncounted, id) && state.acts[id].op,
  );
  for (const id of live) names[who(state.acts[id])] = state.acts[id].by;
  for (const id of live) {
    const { by, via, op } = state.acts[id];
    if (op.kind !== EVENT) continue;
    const base = first.get(op.event);
    if (base != null && original(id, op.event) === base) {
      events[op.event] = {
        host: who(state.acts[id]),
        post: id,
        what: op.what.trim(),
        when: op.when,
        where: op.where,
        at: state.acts[base].ts,
        plan: null,
        coming: {},
        came: [],
        guests_came: {},
        via: { host: via, coming: {}, came: {}, guests_came: {} },
      };
    } else {
      const host = state.acts[base];
      gap(
        host && same(host, state.acts[id]) ? 'posted_twice' : 'not_the_host',
        id,
        host
          ? `${by} posted ${op.event} again; ${host.by} hosts it`
          : `${by} edited an event this copy does not hold`,
      );
    }
  }
  for (const id of live) {
    const { via, op } = state.acts[id];
    const by = who(state.acts[id]);
    if (op.kind === EVENT) continue;
    if (!has(events, op.event)) {
      gap('no_event', id, `${state.acts[id].by} answered an event this copy does not hold`);
      continue;
    }
    const e = events[op.event];
    if (op.kind === PLAN) {
      if (!same(state.acts[first.get(op.event)], state.acts[id])) {
        gap('not_the_host', id, `${state.acts[id].by} changed ${e.what}, which only its host can`);
        continue;
      }
      const { start = null, end = null, details = '', cancelled = false } = op;
      e.plan = { id, start, end, details, cancelled };
    } else if (op.kind === COMING) {
      // Saying it twice is saying it once; a guest named twice is one guest.
      let guests = has(e.coming, by) ? e.coming[by] : [];
      for (const g of op.guests ?? []) guests = add(guests, guestName(g));
      e.coming[by] = guests;
      through(e.via.coming, by, via);
    } else if (op.guest === undefined) {
      e.came = add(e.came, by);
      through(e.via.came, by, via);
    } else {
      e.guests_came[by] = add(has(e.guests_came, by) ? e.guests_came[by] : [], guestName(op.guest));
      if (via) through((e.via.guests_came[by] ??= {}), guestName(op.guest), via);
    }
  }
  return { events, gaps, names };
}

/** Fold a group's acts from scratch: what one group's record says. */
export function fold(acts) {
  return answers(acts.reduce(reduce, init()));
}

/**
 * The acts that change `person`'s own answers to `event`, `person` by their
 * first key as `answers` keys them, newest first: what a correction names
 * when they change their mind. Their live `coming` acts, or their live
 * `came` acts for themselves (`guest` null) or for one guest.
 */
export function ownActs(state, person, event, kind, guest = null) {
  const { voided } = voids(state);
  return state.order
    .filter((id) => !has(voided, id))
    .filter((id) => {
      const a = state.acts[id];
      return (
        who(a) === person &&
        a.op &&
        a.op.event === event &&
        a.op.kind === kind &&
        (kind !== CAME ||
          (a.op.guest === undefined ? guest === null : guestName(a.op.guest) === guest))
      );
    })
    .reverse();
}

// The same author, by first key where both acts carry one (capability-keys;
// svrn-docs rings/current/WHAT_CAN_ACT_AS_YOU.md §7.4), so two people of one
// name are two and one person's devices one; else by name, as an act written
// for someone through another's computer, or an older svrngs's, always was.
const same = (a, b) => (a.key && b.key ? a.key === b.key : a.by === b.by);

/** An act only an event's host writes, which no edit moves to another event or kind. */
const hosts = (op) => op?.kind === EVENT || op?.kind === PLAN;

/** A correction that counts for nothing, `id`, with its gap. */
const uncountable = (id, code, message) => ({ code, fatal: true, id, message });

/**
 * The acts voided, each by its own person's correction, and the corrections
 * that count for nothing, each with its gap: one by someone else, or of an
 * act this copy does not hold yet.
 */
function voids(state) {
  const voided = {};
  const uncounted = {};
  for (const id of state.order) {
    const c = state.acts[id];
    if (c.corrects == null) continue;
    const was = has(state.acts, c.corrects) ? state.acts[c.corrects] : null;
    if (was && same(was, c)) {
      if (
        c.op &&
        (hosts(was.op) || hosts(c.op)) &&
        (was.op?.kind !== c.op.kind || was.op.event !== c.op.event)
      ) {
        uncounted[id] = uncountable(
          id,
          'changes_event',
          'an edit cannot change which event it is for',
        );
        continue;
      }
      voided[c.corrects] = true;
    } else {
      uncounted[id] = was
        ? uncountable(
            id,
            'not_theirs',
            `${c.by} tried to change ${was.by}'s answer, which only ${was.by} can change`,
          )
        : uncountable(
            id,
            'changes_unheld',
            `${c.by} changed an answer this copy does not hold yet`,
          );
    }
  }
  return { voided, uncounted };
}

/**
 * Event `id`, `e` as `answers` says it, as a calendar file (RFC 5545) to add it to one, when its
 * host gave it a start; `now`, in unix seconds, is when the file was made.
 */
export function calendar(id, e, now) {
  const utc = (t) => new Date(t * 1000).toISOString().replace(/[-:]|\.\d+/g, '');
  const text = (s) => s.replace(/[\\;,]/g, '\\$&').replace(/\r?\n|\r/g, '\\n');
  const { start, end, details } = e.plan;
  const lines = [
    'BEGIN:VCALENDAR',
    'VERSION:2.0',
    'PRODID:-//svrngs//Events//EN',
    'BEGIN:VEVENT',
    `UID:${id}`,
    `DTSTAMP:${utc(now)}`,
    `DTSTART:${utc(start)}`,
    ...(end === null ? [] : [`DTEND:${utc(end)}`]),
    `SUMMARY:${text(e.what)}`,
    ...(e.where ? [`LOCATION:${text(e.where)}`] : []),
    ...(details ? [`DESCRIPTION:${text(details)}`] : []),
    'END:VEVENT',
    'END:VCALENDAR',
  ];
  // A long line folds, the next starting with a space (RFC 5545 §3.1); 60 characters keep ASCII under 75 octets.
  return `${lines.map((l) => l.match(/.{1,60}/gu).join('\r\n ')).join('\r\n')}\r\n`;
}

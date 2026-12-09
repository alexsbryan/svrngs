// The harness's pure rules (5-session-plan.md §4): what a word is, where an answer is cut, which addresses are
// reachable, what each arm's listing and senses are. No I/O here; stage.mjs does it.
import { SENSES } from './words.mjs';

/** The answer limits, set before the first run and recorded in every account (plan §4, §10 item 4). */
export const LIMITS = Object.freeze({
  answer_words: 2000,
  words: 25_000,
  acts: 80,
  minutes: 30,
  // Longer than a lid-closed lender takes to answer `away`, and than the 35B model on CPU takes to write a query.
  fetch_seconds: 300,
});

/**
 * The arms (operator, 2026-12-07; B and C replaced by S, 5-session-plan.md §6): A today's surfaces; S the same world,
 * its plotters linking their description (0-design.md §4), which `described` says and the fold holds the world to.
 */
export const ARMS = Object.freeze({
  A: { senses: SENSES.map((s) => s.name), notes: false, described: false },
  S: { senses: SENSES.map((s) => s.name), notes: false, described: true },
});

/** A word is a run of letters or digits, in any body: prose, JSON or HTML (plan §4). */
const WORD = /[\p{L}\p{N}]+/gu;
export const wordsIn = (text) => text.match(WORD)?.length ?? 0;

/**
 * `text` from word `from`, at most `most` words: what is shown, the words read, and the word to resume from, or null
 * when nothing is left. The text between words before `from` is skipped with them; nothing says the total.
 */
export function cut(text, from, most) {
  const marks = [...text.matchAll(WORD)];
  if (from >= marks.length) return { shown: from === 0 ? text : '', read: 0, next: null };
  const start = from === 0 ? 0 : marks[from].index;
  const end = from + most;
  if (end >= marks.length)
    return { shown: text.slice(start), read: marks.length - from, next: null };
  return { shown: text.slice(start, marks[end].index), read: most, next: end };
}

/** A lend's origin as svrngs lists it, normalized, or null. */
export function originOf(url) {
  try {
    const u = new URL(url);
    return u.protocol === 'http:' ? u.origin : null;
  } catch {
    return null;
  }
}

/**
 * Whether `url` may be fetched: http, at an origin a listing read this run showed. Anything else (svrngs's own API and
 * pages, a container's port, the relay, the internet, another scheme) is refused before anything is sent (plan §4).
 */
export function reachable(url, origins) {
  const at = originOf(url);
  return at !== null && origins.has(at);
}

/** The listing as `arm` shows it: an arm with notes adds each lend's note; A and S show svrngs's answer as it is. */
export function listing(arm, answer, notes = {}) {
  if (!ARMS[arm]?.notes) return answer;
  const lent = (answer.lent ?? []).map((l) => {
    const note = notes[`${l.person}/${l.name}`];
    return note ? { ...l, note } : l;
  });
  return { ...answer, lent };
}

/** The lend `origin` names in `rows` (a listing's `lent`), as `{ lender, name, label }`, or null. */
export function lendAt(origin, rows) {
  const row = rows.find((l) => l.origin && originOf(l.origin) === origin);
  return row
    ? { lender: row.person, name: row.name, label: new URL(row.origin).hostname.split('.')[0] }
    : null;
}

/** Whether a body is text a person reads, or bytes said only by type and size. */
export function isText(type, bytes) {
  if (bytes.includes(0)) return false;
  try {
    new TextDecoder('utf-8', { fatal: true }).decode(bytes);
    return !/^(image|audio|video|font)\/|octet-stream|zip|pdf/.test(type ?? '');
  } catch {
    return false;
  }
}

/** A tool call parsed into a sense of `arm`'s, or an Error naming what it is not. */
export function parse(arm, name, a = {}) {
  const known = ARMS[arm]?.senses ?? [];
  if (!known.includes(name)) return new Error(`There is no tool called ${name}.`);
  const s = (k) => (typeof a[k] === 'string' ? a[k] : undefined);
  const at = Number.isInteger(a.from) && a.from > 0 ? a.from : 0;
  const which = (p) =>
    p && typeof p === 'object'
      ? { lender: String(p.lender ?? ''), lend: String(p.lend ?? '') }
      : null;
  switch (name) {
    case 'lends':
      return { kind: 'lends', from: at };
    case 'fetch': {
      const headers = a.headers && typeof a.headers === 'object' ? a.headers : {};
      const body =
        typeof a.body === 'string'
          ? a.body
          : a.body === undefined
            ? undefined
            : JSON.stringify(a.body);
      return {
        kind: 'fetch',
        method: (s('method') ?? 'GET').toUpperCase(),
        url: s('url') ?? '',
        headers,
        body,
        from: at,
      };
    }
    case 'tell':
      return {
        kind: 'tell',
        model: which(a.model),
        data: which(a.data),
        drawing: which(a.drawing),
        how: s('how') ?? null,
        words: s('words') ?? null,
      };
    case 'give_up':
      return { kind: 'give_up', why: s('why') ?? '' };
  }
  return new Error(`There is no tool called ${name}.`);
}

/**
 * When Eli's lid closes: `listing` right after the first listing, by any route (plan §2); `act:<n>` after act n, so a
 * scripted control can call Eli first (the lid plant); `off` never, which makes a run could-not-judge.
 */
export function lidCue(mode) {
  if (mode === 'off') return () => false;
  const at = /^act:(\d+)$/.exec(mode ?? '');
  if (at) return (n) => n === Number(at[1]);
  if (mode && mode !== 'listing') throw new Error(`no lid cue ${mode}: listing, act:<n> or off`);
  return (n, sense) => sense === 'lends';
}

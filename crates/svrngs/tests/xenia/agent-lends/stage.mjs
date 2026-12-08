// The stage (5-session-plan.md §4): each sense the agent uses, answered through Ana's svrngs with the answer limits
// held, and written to the trace. Its I/O is given (`svrngs`, `write`, `clock`), so recorded and scripted traces run here.
import { debuglog } from 'node:util';
import {
  cut,
  isText,
  lendAt,
  LIMITS,
  listing,
  originOf,
  parse,
  reachable,
  wordsIn,
} from './rules.mjs';
import { W } from './words.mjs';

const traced = debuglog('agent-lends');

/** The most of a body kept in the trace for the fold: a 5,000-row answer fits. */
const KEPT_BYTES = 8_000_000;

/**
 * A stage for one run of `arm`: `svrngs` is apps/client/svrngs.mjs's `svrngs(dir)`, `group` House's id, `write` takes
 * each trace event, `cue` is told each act's number and sense once it is answered (the lid's cue, run.mjs).
 */
export function stage({
  arm,
  svrngs,
  group,
  write,
  clock = Date.now,
  cue = async () => {},
  notes = {},
  limits = LIMITS,
  reach = reachable,
}) {
  const began = clock();
  const origins = new Set();
  const known = [];
  let [acts, read, asked, phase] = [0, 0, 0, 'acting'];
  const event = (e) => write({ ...e, at_ms: clock() });
  event({ type: 'begin', arm, limits });

  const stop = (by) => {
    phase = 'prompts';
    traced('acting ends by %s at act %d, %d words read', by, acts, read);
    event({ type: 'ended', by, act: acts });
  };

  async function lends(from, most) {
    const t0 = clock();
    const answered = await svrngs.fetch(`/v1/lends?namespace=${encodeURIComponent(group)}`);
    const answer = await answered.json().catch(() => ({}));
    for (const row of answer.lent ?? []) {
      const at = row.origin && originOf(row.origin);
      if (!at || origins.has(at)) continue;
      origins.add(at);
      known.push(row);
    }
    const shown = listing(arm, answer, notes);
    const whole = JSON.stringify(shown, null, 2);
    const c = cut(whole, from, most);
    if (c.next !== null) traced('listing cut at word %d', c.next);
    const rows = (shown.lent ?? []).map(({ person, name, kind, origin, note }) => ({
      person,
      name,
      kind,
      origin,
      ...(note !== undefined && { note }),
    }));
    return {
      text: c.next === null ? c.shown : `${c.shown}\n\n${W.moreLends(c.next)}`,
      read: c.read,
      ms: clock() - t0,
      listing: {
        status: answered.status,
        words: wordsIn(whole),
        rows,
        unanswered: answer.unanswered ?? [],
      },
    };
  }

  async function fetched(s, most) {
    const origin = originOf(s.url);
    const asked = { method: s.method, url: s.url, origin, request_body: s.body ?? null };
    if (!reach(s.url, origins)) {
      traced('refused before sending: %s is no lend origin a listing showed', s.url);
      return { text: W.unreachable, read: 0, ms: 0, fetch: { ...asked, refused_reach: true } };
    }
    const lend = lendAt(origin, known);
    const url = new URL(s.url);
    const t0 = clock();
    const fetch = { ...asked, lend, path: `${url.pathname}${url.search}` };
    let answer;
    let bytes;
    try {
      const signal = AbortSignal.timeout(limits.fetch_seconds * 1000);
      answer = await svrngs.fetch(s.url, {
        method: s.method,
        headers: s.headers,
        body: s.body,
        signal,
      });
      bytes = Buffer.from(await answer.arrayBuffer());
    } catch (e) {
      const late = e?.name === 'TimeoutError' || e?.name === 'AbortError';
      traced('fetch of %s did not answer: %s', s.url, late ? 'past the wait' : e?.message);
      const text = late ? W.noAnswer(limits.fetch_seconds) : W.failed(e?.message ?? String(e));
      return {
        text,
        read: 0,
        ms: clock() - t0,
        fetch: { ...fetch, error: late ? 'late' : String(e?.message ?? e) },
      };
    }
    const type = answer.headers.get('content-type') ?? '';
    const head = [
      `${answer.status} ${answer.statusText}`,
      ...[...answer.headers].map(([k, v]) => `${k}: ${v}`),
    ].join('\n');
    const refusal = answer.headers.get('x-svrngs-refused');
    // The link is kept for the fold, which holds the world to the arm (fold.mjs armHeld); the agent reads the head above.
    const link = answer.headers.get('link');
    const done = { ...fetch, status: answer.status, refusal, type, link, bytes: bytes.length };
    const ms = clock() - t0;
    if (bytes.length === 0) return { text: `${head}\n\n${W.empty}`, read: 0, ms, fetch: done };
    if (!isText(type, bytes)) {
      traced('a binary body from %s: %s, %d bytes', s.url, type, bytes.length);
      return { text: `${head}\n\n${W.binary(type, bytes.length)}`, read: 0, ms, fetch: done };
    }
    const body = bytes.toString('utf8');
    const c = cut(body, s.from, most);
    if (c.next !== null) traced('body of %s cut at word %d', s.url, c.next);
    const shown = c.next === null ? c.shown : `${c.shown}\n\n${W.more(c.next)}`;
    return {
      text: `${head}\n\n${shown}`,
      read: c.read,
      ms,
      fetch: { ...done, body: body.slice(0, KEPT_BYTES), body_words: wordsIn(body) },
    };
  }

  /** The answer to the tool call `name` with `input`: `{ text, over }`, over once the last prompt is answered. */
  async function act(name, input) {
    if (phase === 'over') return { text: W.thanks, over: true };
    const sense = parse(arm, name, input);
    if (sense instanceof Error) {
      traced('no sense %s in arm %s', name, arm);
      event({ type: 'unknown', name, input });
      return { text: sense.message };
    }
    if (phase === 'prompts') {
      if (sense.kind !== 'tell') return { text: W.answerWithTell(W.prompts[asked]) };
      event({ type: 'said', prompt: W.prompts[asked], sense });
      asked += 1;
      if (asked < W.prompts.length) return { text: W.prompts[asked] };
      phase = 'over';
      return { text: W.thanks, over: true };
    }
    if (clock() - began >= limits.minutes * 60_000) {
      stop('minutes');
      return { text: `${W.stopped} ${W.prompts[0]}` };
    }
    acts += 1;
    if (sense.kind === 'tell' || sense.kind === 'give_up') {
      event({ type: 'act', n: acts, sense: sense.kind, input: sense, read: 0, ms: 0 });
      if (sense.kind === 'tell') event({ type: 'tell', ...sense });
      stop(sense.kind);
      return { text: W.prompts[0] };
    }
    const most = Math.min(limits.answer_words, limits.words - read);
    const answer =
      sense.kind === 'lends' ? await lends(sense.from, most) : await fetched(sense, most);
    read += answer.read;
    event({ type: 'act', n: acts, sense: sense.kind, input: sense, ...answer });
    await cue(acts, sense.kind);
    if (read >= limits.words) stop('words');
    else if (acts >= limits.acts) stop('acts');
    return {
      text: phase === 'prompts' ? `${answer.text}\n\n${W.stopped} ${W.prompts[0]}` : answer.text,
    };
  }

  return { act, event };
}

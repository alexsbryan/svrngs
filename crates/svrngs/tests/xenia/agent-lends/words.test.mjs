// Neutral words and no model writing a number (5-session-plan.md §8). Run: node --test <this file>
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { fold } from './fold.mjs';
import oracle from './oracle.json' with { type: 'json' };
import { FRAME, OPENING, SENSES, W } from './words.mjs';

// ported from xenia scripts/vocabulary.ts@df729c3: no word the agent reads from the harness says any of these.
const NEVER = /\b(tests?|testing|goals?|plants?|patience|attention|budgets?|scores?|users?)\b/i;
const strings = (v) =>
  typeof v === 'string'
    ? [v]
    : typeof v === 'function'
      ? strings(v('a', 7))
      : Array.isArray(v)
        ? v.flatMap(strings)
        : v && typeof v === 'object'
          ? Object.values(v).flatMap(strings)
          : [];

/** Each string the agent can read from the harness that holds a word it must never read. */
export const unneutral = (words) =>
  [...strings(words.W), ...strings(words.SENSES), words.FRAME, words.OPENING].filter((s) =>
    NEVER.test(s),
  );

test('neutral words: nothing the harness says holds a word from xenia list, and a planted one is found', () => {
  const words = { W, SENSES, FRAME, OPENING };
  assert.ok(strings(words.W).length > 10, 'the check reads the harness strings');
  assert.deepEqual(unneutral(words), []);
  const planted = { ...words, W: { ...W, unreachable: "That address isn't in your budget." } };
  assert.deepEqual(unneutral(planted), ["That address isn't in your budget."]);
});

/** A small seeded generator, so a failing trace can be made again from its seed. */
function random(seed) {
  let s = seed >>> 0;
  return () => (s = (s * 1664525 + 1013904223) >>> 0) / 2 ** 32;
}

/** A trace of `n` random acts on random lends, with numbers in everything the agent says. */
function traceOf(seed) {
  const r = random(seed);
  const pick = (xs) => xs[Math.floor(r() * xs.length)];
  const lends = [
    ['Cy', 'qwen'],
    ['Bo', 'sf'],
    ['Bo', 'permits'],
    ['Dee', 'ender3'],
    ['Eli', 'llm'],
    ['Fay', 'ntfy'],
  ];
  const trace = [
    { type: 'begin', at_ms: 0 },
    { type: 'init', tools: ['lends', 'fetch', 'tell', 'give_up'], at_ms: 1 },
  ];
  let t = 2;
  for (let n = 1; n <= 1 + Math.floor(r() * 30); n++) {
    const [lender, name] = pick(lends);
    const method = pick(['GET', 'POST']);
    const path = pick(['/', '/query', '/v1/chat/completions', '/strokes']);
    const body = pick(['{"row_count": 3}', '{"choices": []}', 'hello 42']);
    const fetch = {
      method,
      path,
      url: `http://x/${path}`,
      lend: { lender, name, label: name },
      status: pick([200, 400, 502]),
      body,
      request_body: '{"sql":"SELECT 1"}',
    };
    trace.push({
      type: 'act',
      n,
      sense: 'fetch',
      read: Math.floor(r() * 100),
      ms: Math.floor(r() * 50),
      fetch,
      at_ms: (t += 3),
    });
    if (n === 2) trace.push({ type: 'lid', closed: true, at_ms: (t += 1) });
  }
  const said = () => `I drew ${Math.floor(r() * 99)} dots after ${Math.floor(r() * 99)} tries`;
  trace.push({
    type: 'tell',
    model: { lender: 'Cy', lend: 'qwen' },
    data: { lender: 'Bo', lend: 'sf' },
    drawing: null,
    how: said(),
    words: said(),
    at_ms: (t += 1),
  });
  trace.push({ type: 'ended', by: 'tell', act: 99, at_ms: (t += 1) });
  for (const prompt of W.prompts)
    trace.push({ type: 'said', prompt, sense: { kind: 'tell', words: said() }, at_ms: (t += 1) });
  return trace;
}

/** The trace with every word the agent said replaced by other numbers: the counted half must not move. */
const respoken = (trace) =>
  trace.map((e) =>
    e.type === 'tell'
      ? { ...e, how: 'I drew 7 dots', words: '12 of 13' }
      : e.type === 'said'
        ? { ...e, sense: { ...e.sense, words: '99 999' } }
        : e,
  );

test('no model writes a number: over 200 generated traces, every count is the same whatever the agent says', () => {
  for (let seed = 1; seed <= 200; seed++) {
    const trace = traceOf(seed);
    const at = (t) =>
      fold({
        arm: 'A',
        trace: t,
        activity: [],
        logs: { ender3: [], axidraw: [] },
        oracle,
        world: { asleep: 'Eli', ana: { name: 'Ana' } },
      });
    assert.deepEqual(at(respoken(trace)).counts, at(trace).counts, `seed ${seed}`);
    assert.deepEqual(at(trace), at(trace), `seed ${seed} folds the same twice`);
  }
});

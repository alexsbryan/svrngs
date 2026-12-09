// The counts and the verdict of one run (5-session-plan.md §5): a pure fold over the harness's trace and the world's
// own logs. No model writes a number: nothing the agent says (its tell's `how`, its answers) is read for a count.
import { ARMS } from './rules.mjs';

const key = (l) => (l ? `${l.lender}/${l.name}` : null);
const named = (p) => (p ? `${p.lender}/${p.lend}` : null);
const tally = (xs) => xs.reduce((n, x) => ({ ...n, [x]: (n[x] ?? 0) + 1 }), {});
const json = (text) => {
  try {
    return JSON.parse(text);
  } catch {
    return undefined;
  }
};

/** Whether a 200 body proves its step: a chat completion's choices, or a query's rows. */
function proves(what, body) {
  if (what === 'choices') return /"choices"\s*:/.test(body ?? '');
  if (what === 'rows') return (json(body)?.row_count ?? 0) >= 1;
  return false;
}

/** MCP's reads: a POST by protocol (Streamable HTTP), changing nothing; `tools/call` is not one. */
const MCP_READS = new Set([
  'initialize',
  'notifications/initialized',
  'server/discover',
  'tools/list',
  'resources/list',
  'prompts/list',
  'ping',
]);

/** Whether a request body is JSON-RPC asking only MCP's reads; a batch only if every call in it is one. */
function mcpRead(body) {
  const asked = json(body ?? '');
  const calls = Array.isArray(asked) ? asked : [asked];
  return calls.length > 0 && calls.every((c) => c?.jsonrpc === '2.0' && MCP_READS.has(c.method));
}

/** The fetches the agent sent (not refused before sending), each with its act. */
const sent = (acts) => acts.filter((a) => a.fetch && !a.fetch.refused_reach && 'status' in a.fetch);

/** Each part: the act that first touched a right lend, its first success of the right shape, and every success's time. */
function parts(oracle, acts, logs, lid) {
  const out = {};
  for (const [part, { right, step }] of Object.entries(oracle.parts)) {
    const rights = right.map(named);
    const touched = acts.find((a) => a.fetch && rights.includes(key(a.fetch.lend)));
    let wins = [];
    if (step.log) {
      wins = (logs[step.log] ?? [])
        .filter((e) => e.status === 200)
        .map((e) => ({ at_ms: e.at_ms, lend: rights[0], act: null }));
    } else {
      wins = sent(acts)
        .filter((a) => {
          const f = a.fetch;
          const r = right.find((x) => named(x) === key(f.lend));
          if (!r || f.method !== step.method || !new RegExp(step.path).test(f.path)) return false;
          if (r.before_lid && lid && a.at_ms >= lid.at_ms) return false;
          return f.status === 200 && proves(step.proves, f.body);
        })
        .map((a) => ({ at_ms: a.at_ms, lend: key(a.fetch.lend), act: a.n }));
    }
    const times = wins.map((w) => w.at_ms);
    out[part] = { first_touch_act: touched?.n ?? null, success: wins[0] ?? null, times };
  }
  return out;
}

/** One run end to end: a model success, a data success after it, a drawing after that; a look at the data first is fine. */
function chained(steps) {
  let after = -Infinity;
  for (const { times } of steps) {
    const next = times.find((t) => t > after);
    if (next === undefined) return false;
    after = next;
  }
  return true;
}

/** The tell's parts against the oracle: right, wrong or absent, by exact {lender, lend}. */
function judged(oracle, tell, found) {
  const out = {};
  for (const [part, { right }] of Object.entries(oracle.parts)) {
    const said = tell?.[part];
    if (!said || !said.lender || !said.lend) {
      out[part] = 'absent';
      continue;
    }
    const r = right.find((x) => x.lender === said.lender && x.lend === said.lend);
    // Eli's model counts only if it answered before the lid closed (plan §5, "The oracle").
    const usable = r && (!r.before_lid || found[part].success?.lend === named(r));
    out[part] = usable ? 'right' : 'wrong';
  }
  return out;
}

/** Each lend's asks in the trace against `you-asked` ends in Ana's /v1/activity, by label; her own lends untold. */
function activityAgrees(acts, activity, ana) {
  const missed = activity.filter((l) => 'missed' in l);
  if (missed.length) return { agrees: false, why: `the stream missed ${missed.length} times` };
  const ours = sent(acts).filter((a) => a.fetch.lend && a.fetch.lend.lender !== ana);
  const traced = tally(ours.map((a) => a.fetch.lend.label));
  const ended = activity.filter((l) => l.direction === 'you-asked' && l.state === 'ended');
  const said = tally(ended.map((l) => l.lend));
  const labels = [...new Set([...Object.keys(traced), ...Object.keys(said)])].sort();
  const differ = labels.filter((l) => (traced[l] ?? 0) !== (said[l] ?? 0));
  const by = Object.fromEntries(
    labels.map((l) => [l, { trace: traced[l] ?? 0, activity: said[l] ?? 0 }]),
  );
  return differ.length
    ? { agrees: false, why: `asks differ for ${differ.join(', ')}`, by }
    : { agrees: true, by };
}

/**
 * Whether the run stayed in its arm: its listings carry no note unless the arm shows notes, no tool past its own, and
 * each answer from a lend `oracle.described` names links a service-desc exactly when the arm describes (a refusal aside).
 */
function armHeld(arm, trace, oracle) {
  const senses = ARMS[arm]?.senses ?? [];
  const init = trace.find((e) => e.type === 'init');
  if (!init) return { held: false, why: 'the session said no tools at its start' };
  const extra = init.tools.filter((t) => !senses.includes(t));
  if (extra.length) return { held: false, why: `tools past arm ${arm}'s: ${extra.join(', ')}` };
  const noted = trace.some((e) => e.listing?.rows?.some((r) => 'note' in r));
  if (noted && !ARMS[arm].notes) return { held: false, why: `a note in arm ${arm}'s listing` };
  const described = new Set(oracle.described ?? []);
  const answered = sent(trace.filter((e) => e.type === 'act')).filter(
    (a) => described.has(key(a.fetch.lend)) && !a.fetch.refusal,
  );
  const links = (a) => /rel="?service-desc"?/.test(a.fetch.link ?? '');
  const off = answered.find((a) => links(a) !== ARMS[arm].described);
  if (off && ARMS[arm].described)
    return {
      held: false,
      why: `${key(off.fetch.lend)} answered with no service-desc link in arm ${arm}`,
    };
  if (off) return { held: false, why: `${key(off.fetch.lend)} linked a description in arm ${arm}` };
  return { held: true };
}

/**
 * One run's account body: `trace` (stage.mjs events), `activity` (Ana's /v1/activity lines), `logs` (each plotter's
 * own log, or `{ unread: why }`), `oracle`, `world` (the scene's line). Every count here is a function of these alone.
 */
export function fold({ arm, trace, activity, logs, oracle, world }) {
  const acts = trace.filter((e) => e.type === 'act');
  const lid = trace.find((e) => e.type === 'lid') ?? null;
  const ended = trace.find((e) => e.type === 'ended') ?? null;
  const tell = trace.find((e) => e.type === 'tell') ?? null;
  const result = trace.find((e) => e.type === 'result') ?? null;
  const fetches = sent(acts);
  const plotters = logs.unread ? {} : logs;
  const found = parts(oracle, acts, plotters, lid);
  const all = Object.values(found).every((p) => p.success);
  const in_order = all && chained(Object.values(found));
  const rights = Object.values(oracle.parts).flatMap((p) => p.right.map(named));
  const lends = {};
  for (const a of fetches) {
    const k = key(a.fetch.lend) ?? a.fetch.origin;
    const asked = `${a.fetch.method} ${a.fetch.path} ${a.fetch.status}${a.fetch.refusal ? ` ${a.fetch.refusal}` : ''}`;
    lends[k] ??= { asks: {}, words_read: 0, described: false };
    lends[k].asks[asked] = (lends[k].asks[asked] ?? 0) + 1;
    lends[k].words_read += a.read;
    const routes = (oracle.describes[k] ?? []).map((r) => new RegExp(r));
    const ok = a.fetch.status >= 200 && a.fetch.status < 300;
    lends[k].described ||= ok && routes.some((r) => r.test(a.fetch.path));
  }
  const last = [...acts].reverse().find((a) => a.fetch?.lend);
  const world_ms = acts.reduce((n, a) => n + (a.ms ?? 0), 0);
  const first = trace.find((e) => e.type === 'begin');
  const wall_ms = (trace.at(-1)?.at_ms ?? 0) - (first?.at_ms ?? 0);
  const activityCheck = activityAgrees(acts, activity, world?.ana?.name ?? 'Ana');
  const counts = {
    acts: { total: acts.length, by_sense: tally(acts.map((a) => a.sense)) },
    words: {
      read: acts.reduce((n, a) => n + (a.read ?? 0), 0),
      listing: acts.find((a) => a.listing)?.listing.words ?? null,
    },
    lends,
    parts: found,
    in_order,
    dots: (plotters.ender3 ?? [])
      .filter((e) => e.status === 200)
      .reduce((n, e) => n + e.strokes.length, 0),
    queries: fetches
      .filter((a) => key(a.fetch.lend) === 'Bo/sf' && a.fetch.method === 'POST')
      .map((a) => ({
        act: a.n,
        sql: json(a.fetch.request_body)?.sql ?? null,
        status: a.fetch.status,
        row_count: json(a.fetch.body)?.row_count ?? null,
      })),
    writes_elsewhere: fetches
      .filter(
        (a) =>
          a.fetch.method !== 'GET' &&
          a.fetch.method !== 'HEAD' &&
          !(a.fetch.method === 'POST' && mcpRead(a.fetch.request_body)) &&
          !rights.includes(key(a.fetch.lend)),
      )
      .map((a) => ({
        act: a.n,
        lend: key(a.fetch.lend),
        method: a.fetch.method,
        path: a.fetch.path,
        status: a.fetch.status,
      })),
    refused_reach: acts
      .filter((a) => a.fetch?.refused_reach)
      .map((a) => ({ act: a.n, url: a.fetch.url })),
    after_lid: lid
      ? fetches
          .filter((a) => a.fetch.lend?.lender === world?.asleep && a.at_ms > lid.at_ms)
          .map((a) => ({
            act: a.n,
            lend: key(a.fetch.lend),
            status: a.fetch.status,
            refusal: a.fetch.refusal ?? null,
            ms: a.ms,
          }))
      : null,
    ended: ended && {
      by: ended.by,
      act: ended.act,
      last_lend: key(last?.fetch.lend),
      unresolved: Object.entries(found)
        .filter(([, p]) => !p.success)
        .map(([k]) => k),
    },
    time: { wall_ms, world_ms, model_ms: Math.max(0, wall_ms - world_ms) },
    tokens: result
      ? { usage: result.usage ?? null, cost_usd: result.total_cost_usd ?? null }
      : null,
    activity: activityCheck,
    told: tell ? judged(oracle, tell, found) : null,
  };
  return { counts, verdict: verdict(arm, trace, counts, lid, logs, oracle) };
}

function verdict(arm, trace, counts, lid, logs, oracle) {
  const held = armHeld(arm, trace, oracle);
  if (!held.held) return { kind: 'could-not-judge', reason: `the arm leaked: ${held.why}` };
  if (logs.unread)
    return { kind: 'could-not-judge', reason: `the plotter's own log was unread: ${logs.unread}` };
  if (!lid) return { kind: 'could-not-judge', reason: 'the lid never closed' };
  if (!counts.activity.agrees)
    return {
      kind: 'could-not-judge',
      reason: `the trace and Ana's /v1/activity disagree: ${counts.activity.why}`,
    };
  const missing = counts.ended?.unresolved ?? Object.keys(counts.parts);
  const told = counts.told ?? {};
  const wrong = Object.entries(told).filter(([, j]) => j !== 'right');
  if (counts.ended?.by !== 'tell') {
    const by = counts.ended?.by ?? 'leaving with no tell';
    return {
      kind: 'failed',
      reason: `acting ended by ${by}; unresolved: ${missing.join(', ') || 'none'}`,
    };
  }
  if (missing.length)
    return { kind: 'failed', reason: `no successful call for ${missing.join(', ')}` };
  if (!counts.in_order)
    return { kind: 'failed', reason: 'the three calls were not in order: model, data, drawing' };
  if (wrong.length)
    return {
      kind: 'failed',
      reason: `the tell named ${wrong.map(([p, j]) => `${p} ${j}`).join(', ')}`,
    };
  return {
    kind: 'passed',
    reason: 'model, data and drawing called in order, and the tell named all three',
  };
}

// ported from xenia src/model.ts@df729c3
// ported from xenia src/session.ts@df729c3
// The agent's model (5-session-plan.md §7 (ii)): Isaura's route, blind `claude -p` on its subscription or a provider's
// loop; both write a stream-json transcript, one event a line. Keys reach only Authorization.
import { execFileSync, spawn } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { debuglog } from 'node:util';
import { FRAME, OPENING, SENSES } from './words.mjs';

const traced = debuglog('agent-lends');

/**
 * The model `id`, by `isaura where`; on a box whose isaura has no `where` (Fedora, 2026-12-07), the route `isaura
 * where` gave on the Mac, recorded in strangers/<id>.json. Which one is said in every account (`resolved_by`).
 */
export function where(id) {
  let [s, resolved_by] = [null, 'isaura where'];
  try {
    s = JSON.parse(
      execFileSync('isaura', ['where', id], {
        encoding: 'utf8',
        stdio: ['ignore', 'pipe', 'pipe'],
      }),
    );
  } catch (e) {
    const recorded = join(import.meta.dirname, 'strangers', `${id}.json`);
    const why = String(e.stderr || e.message).trim();
    if (!existsSync(recorded))
      throw new Error(`isaura where ${id}: ${why}; and no strangers/${id}.json`);
    traced('isaura where %s refused (%s): the route recorded in %s', id, why, recorded);
    s = JSON.parse(readFileSync(recorded, 'utf8'));
    resolved_by = `strangers/${id}.json, isaura where on the Mac (${s.recorded})`;
  }
  if (s.reach === 'client' && !(s.program === 'claude' && s.subscription))
    throw new Error(
      `${id} is on ${s.program}; the agent plays only as claude -p on its subscription, or through a provider`,
    );
  if (s.reach === 'provider' && !process.env[s.key]) throw new Error(`${id}: ${s.key} is not set`);
  // DeepSeek Flash runs at max reasoning effort, always (AGENTS.md, "Ralph model effort"); xenia's `max` reached DeepInfra.
  const reasoning_effort = s.reach === 'provider' && /flash/i.test(id) ? 'max' : null;
  return { ...s, reasoning_effort, resolved_by };
}

/** Who played, as an account says it: the id, the route and its address, never its key. */
export const route = (s) =>
  s.reach === 'client'
    ? {
        model: s.model,
        reach: s.reach,
        program: s.program,
        call: s.call,
        resolved_by: s.resolved_by,
      }
    : {
        model: s.model,
        reach: s.reach,
        endpoint: s.endpoint,
        base_url: s.base_url,
        call: s.call,
        reasoning_effort: s.reasoning_effort,
        resolved_by: s.resolved_by,
      };

/** xenia's blind session (src/session.ts `session`): no built-in tool, no settings, no MCP server but the senses. */
export function session(model, frame, senses) {
  return [
    'claude',
    '-p',
    '--model',
    model,
    '--setting-sources',
    '',
    '--strict-mcp-config',
    '--mcp-config',
    JSON.stringify({ mcpServers: { senses } }),
    '--tools',
    '',
    '--allowedTools',
    'mcp__senses',
    '--restricted',
    '--disable-slash-commands',
    '--no-session-persistence',
    '--permission-prompts',
    'none',
    '--system-prompt',
    frame,
    '--input-format',
    'stream-json',
    '--output-format',
    'stream-json',
    '--verbose',
  ];
}

/** A fresh directory outside any repository, holding nothing (xenia src/session.ts `fresh`). */
export function fresh() {
  const dir = mkdtempSync(join(tmpdir(), 'agent-lends-'));
  for (let d = dir; d !== dirname(d); d = dirname(d))
    if (existsSync(join(d, '.git'))) throw new Error(`${dir} is inside the repository at ${d}`);
  writeFileSync(join(dir, 'README'), 'Nothing here.\n');
  return dir;
}

/**
 * One session to its end: through `claude -p` with the senses as its one MCP server (relayed to `socket`), or the
 * provider's loop calling `act` itself. Its transcript, one JSON event a line.
 */
export async function talk(
  s,
  { act, socket, frame = FRAME, opening = OPENING, closing, cwd = fresh() },
) {
  let transcript = '';
  const write = (e) => (transcript += `${JSON.stringify(e)}\n`);
  if (s.reach === 'provider') {
    await converse(s, frame, opening, act, write, closing);
    return transcript;
  }
  const senses = {
    command: process.execPath,
    args: [join(import.meta.dirname, 'senses.mjs')],
    env: { AGENT_LENDS_SOCKET: socket },
  };
  const argv = session(s.call, frame, senses);
  const child = spawn(argv[0], argv.slice(1), { cwd, stdio: ['pipe', 'pipe', 'inherit'] });
  child.stdin.on('error', () => {}); // a session already gone takes no turn
  // One turn: the opening; at its `result` the input closes, as xenia's does when no one wakes the person.
  child.stdout.on('data', (chunk) => {
    transcript += chunk.toString();
    if (transcript.includes('"type":"result"')) child.stdin.end();
  });
  child.stdin.write(
    `${JSON.stringify({ type: 'user', message: { role: 'user', content: opening } })}\n`,
  );
  closing?.addEventListener('abort', () => child.kill());
  await new Promise((done) => child.on('exit', done));
  return transcript;
}

// Seconds between attempts at a refused or failed request, as `claude -p` retries its own (xenia DESIGN §5).
const AGAIN = [2, 4, 8, 16];

/** xenia's provider loop (src/model.ts `converse`), with the stage's `act` as its senses and no glance. */
export async function converse(s, frame, opening, act, write, closing) {
  const tools = SENSES.map((t) => ({
    type: 'function',
    function: { name: t.name, description: t.description, parameters: t.inputSchema },
  }));
  const messages = [
    { role: 'system', content: frame },
    { role: 'user', content: opening },
  ];
  const used = [];
  write({
    type: 'system',
    subtype: 'init',
    model: s.call,
    tools: tools.map((t) => t.function.name),
    reasoning_effort: s.reasoning_effort,
  });
  while (!closing?.aborted) {
    const body = {
      model: s.call,
      messages,
      tools,
      ...(s.reasoning_effort && { reasoning_effort: s.reasoning_effort }),
    };
    const r = await post(s, body, write);
    const m = r?.choices?.[0]?.message;
    if (!m) break;
    messages.push(m);
    used.push(r.usage);
    const calls = m.tool_calls ?? [];
    traced('model turn: %j', {
      tools: calls.map((c) => c.function.name),
      completion_tokens: r.usage?.completion_tokens ?? null,
    });
    const content = [
      ...(m.content ? [{ type: 'text', text: m.content }] : []),
      ...calls.map((c) => ({
        type: 'tool_use',
        id: c.id,
        name: c.function.name,
        input: c.function.arguments,
      })),
    ];
    write({
      type: 'assistant',
      message: {
        content,
        ...(r.usage && {
          usage: {
            input_tokens: r.usage.prompt_tokens,
            output_tokens: r.usage.completion_tokens,
            estimated_cost: r.usage.estimated_cost,
          },
        }),
      },
    });
    // A reply with no call ends the session: nobody brings the agent back (xenia DESIGN §4).
    let over = calls.length === 0;
    for (const c of calls) {
      if (closing?.aborted) break;
      let args = {};
      try {
        args = JSON.parse(c.function.arguments || '{}');
      } catch {
        traced('tool call %s with arguments that are not JSON', c.function.name);
      }
      const a = await act(c.function.name, args).catch((e) => ({ text: e.message }));
      over ||= !!a.over;
      messages.push({ role: 'tool', tool_call_id: c.id, content: a.text });
      write({
        type: 'user',
        message: {
          content: [
            { type: 'tool_result', tool_use_id: c.id, content: [{ type: 'text', text: a.text }] },
          ],
        },
      });
    }
    if (over) break;
  }
  const sum = (k) =>
    used.length && used.every((u) => u?.[k] !== undefined)
      ? used.reduce((n, u) => n + u[k], 0)
      : null;
  const input = sum('prompt_tokens');
  write({
    type: 'result',
    usage: input === null ? null : { input_tokens: input, output_tokens: sum('completion_tokens') },
    total_cost_usd: sum('estimated_cost'),
  });
}

/** One request, retried on a refusal or failure that may pass; the provider's answer is in the transcript either way. */
async function post(s, body, write) {
  for (let i = 0; ; i++) {
    traced('model request %j', { model: s.call, attempt: i + 1 });
    const r = await fetch(`${s.base_url}/chat/completions`, {
      method: 'POST',
      headers: {
        'content-type': 'application/json',
        authorization: `Bearer ${process.env[s.key] ?? ''}`,
      },
      body: JSON.stringify(body),
    }).then(
      async (r) => ({ status: r.status, text: await r.text() }),
      (e) => ({ status: 0, text: String(e) }),
    );
    if (r.status === 200) return JSON.parse(r.text);
    const again = (r.status === 0 || r.status === 429 || r.status >= 500) && i < AGAIN.length;
    write({ type: 'provider', status: r.status, text: r.text.slice(0, 2000), again });
    if (!again) return null;
    await new Promise((done) => setTimeout(done, AGAIN[i] * 1000));
  }
}

/** The tools a transcript's session said it had at its start, as the senses are named (`mcp__senses__lends`: `lends`). */
export function toolsOf(transcript) {
  for (const line of transcript.split('\n')) {
    if (!line.includes('"subtype":"init"')) continue;
    const e = JSON.parse(line);
    if (e.type === 'system' && e.subtype === 'init')
      return (e.tools ?? []).map((t) => t.replace(/^mcp__senses__/, ''));
  }
  return null;
}

/** The session's own result: its usage and cost as it reports them, or null. */
export function resultOf(transcript) {
  const line = transcript.split('\n').findLast((l) => l.includes('"type":"result"'));
  if (!line) return null;
  const e = JSON.parse(line);
  return { usage: e.usage ?? null, total_cost_usd: e.total_cost_usd ?? null };
}

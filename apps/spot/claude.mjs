// SPDX-License-Identifier: AGPL-3.0-or-later
// Claude upstream: Anthropic's Messages API, OAuth or API key, translated to OpenAI Chat Completions.

import { PassThrough } from 'node:stream';
import { chunk, randomId, sse, textOf, upstreamError, usageChunk, writeSse } from './wire.mjs';

function toAnthropic(body, { model, maxOutput }) {
  const system = [];
  const messages = [];
  const push = (role, blocks) => {
    if (!blocks.length) return;
    const last = messages[messages.length - 1];
    if (last && last.role === role) last.content.push(...blocks);
    else messages.push({ role, content: blocks });
  };
  for (const m of Array.isArray(body.messages) ? body.messages : []) {
    if (!m || typeof m !== 'object') continue;
    if (m.role === 'system' || m.role === 'developer') {
      const text = textOf(m.content);
      if (text) system.push(text);
      continue;
    }
    if (m.role === 'tool') {
      push('user', [
        {
          type: 'tool_result',
          tool_use_id: m.tool_call_id ?? m.call_id ?? '',
          content: textOf(m.content),
        },
      ]);
      continue;
    }
    if (m.role === 'assistant') {
      const blocks = [];
      const text = textOf(m.content);
      if (text) blocks.push({ type: 'text', text });
      for (const tc of Array.isArray(m.tool_calls) ? m.tool_calls : []) {
        let input = {};
        const args = tc.function?.arguments ?? tc.arguments;
        if (typeof args === 'string') {
          try {
            input = JSON.parse(args || '{}');
          } catch {
            input = {};
          }
        } else if (args && typeof args === 'object') {
          input = args;
        }
        blocks.push({
          type: 'tool_use',
          id: tc.id ?? tc.call_id ?? randomId('toolu'),
          name: tc.function?.name ?? tc.name ?? '',
          input,
        });
      }
      push('assistant', blocks);
      continue;
    }
    const blocks = [];
    const parts = Array.isArray(m.content) ? m.content : [m.content];
    for (const part of parts) {
      if (typeof part === 'string') blocks.push({ type: 'text', text: part });
      else if (part && typeof part.text === 'string')
        blocks.push({ type: 'text', text: part.text });
    }
    if (!blocks.length) blocks.push({ type: 'text', text: '' });
    push('user', blocks);
  }
  const req = { model, max_tokens: maxOutput, messages, stream: Boolean(body.stream) };
  if (system.length) req.system = system.join('\n\n');
  const tools = (Array.isArray(body.tools) ? body.tools : []).flatMap((tool) => {
    const f = tool?.type === 'function' ? tool.function : (tool?.function ?? tool);
    if (!f || typeof f.name !== 'string' || !f.name) return [];
    const out = {
      name: f.name,
      input_schema: f.parameters ?? f.input_schema ?? { type: 'object', properties: {} },
    };
    if (typeof f.description === 'string') out.description = f.description;
    return [out];
  });
  if (tools.length && body.tool_choice !== 'none') {
    req.tools = tools;
    const choice = body.tool_choice;
    if (choice === 'auto') req.tool_choice = { type: 'auto' };
    else if (choice === 'required') req.tool_choice = { type: 'any' };
    else if (choice && typeof choice === 'object') {
      const name = choice.function?.name ?? choice.name;
      if (name) req.tool_choice = { type: 'tool', name };
    }
  }
  if (typeof body.temperature === 'number') req.temperature = body.temperature;
  if (typeof body.top_p === 'number') req.top_p = body.top_p;
  if (typeof body.stop === 'string') req.stop_sequences = [body.stop];
  else if (Array.isArray(body.stop)) {
    const stops = body.stop.filter((s) => typeof s === 'string');
    if (stops.length) req.stop_sequences = stops;
  }
  return req;
}

const newUsage = () => ({ input: 0, cacheCreate: 0, cacheRead: 0, output: 0, seen: false });

function applyUsage(u, state) {
  if (!u || typeof u !== 'object') return;
  if (typeof u.input_tokens === 'number') {
    state.input = u.input_tokens;
    state.seen = true;
  }
  if (typeof u.cache_creation_input_tokens === 'number') {
    state.cacheCreate = u.cache_creation_input_tokens;
    state.seen = true;
  }
  if (typeof u.cache_read_input_tokens === 'number') {
    state.cacheRead = u.cache_read_input_tokens;
    state.seen = true;
  }
  if (typeof u.output_tokens === 'number') {
    state.output = u.output_tokens;
    state.seen = true;
  }
}

function usageOf(state) {
  if (!state.seen) return null;
  const prompt = state.input + state.cacheCreate + state.cacheRead;
  const completion = state.output;
  const total = prompt + completion;
  return {
    detail: { prompt_tokens: prompt, completion_tokens: completion, total_tokens: total },
    total,
  };
}

function mapStop(reason) {
  if (reason === 'tool_use') return 'tool_calls';
  if (reason === 'max_tokens') return 'length';
  if (reason === 'refusal') return 'content_filter';
  return 'stop';
}

export function makeClaude({
  baseUrl = process.env.SPOT_CLAUDE_URL || 'https://api.anthropic.com',
  auth,
  fetchImpl = fetch,
}) {
  const root = baseUrl.replace(/\/$/, '');
  const url = root.endsWith('/v1') ? `${root}/messages` : `${root}/v1/messages`;
  const host = new URL(root).hostname;

  async function call(reqBody, signal, stream) {
    const send = async () => {
      const headers = {
        ...(await auth.headers()),
        'content-type': 'application/json',
        'anthropic-version': '2023-06-01',
        accept: stream ? 'text/event-stream' : 'application/json',
      };
      return fetchImpl(url, { method: 'POST', headers, body: JSON.stringify(reqBody), signal });
    };
    let answer = await send();
    if (answer.status === 401 && auth.canRefresh) {
      await auth.refresh();
      answer = await send();
    }
    return answer;
  }

  async function chat(body, { model, maxOutput, stream, signal, publicModel }) {
    const reqBody = toAnthropic(body, { model, maxOutput });
    const answer = await call(reqBody, signal, stream);
    if (!answer.ok) {
      const text = await answer.text();
      return {
        status: answer.status,
        contentType: 'application/json',
        json: { error: { message: upstreamError(text, answer.status), type: 'spot_upstream' } },
        usage: Promise.resolve(null),
      };
    }
    const id = randomId('chatcmpl');
    const created = Math.floor(Date.now() / 1000);
    if (!stream) {
      let msg;
      try {
        msg = JSON.parse(await answer.text());
      } catch {
        return {
          status: 502,
          contentType: 'application/json',
          json: { error: { message: 'Claude did not answer JSON', type: 'spot_upstream' } },
          usage: Promise.resolve(null),
        };
      }
      const blocks = Array.isArray(msg.content) ? msg.content : [];
      const text = blocks
        .filter((b) => b?.type === 'text')
        .map((b) => b.text ?? '')
        .join('');
      const thinking = blocks
        .filter((b) => b?.type === 'thinking')
        .map((b) => b.thinking ?? '')
        .join('');
      const tools = blocks
        .filter((b) => b?.type === 'tool_use')
        .map((b) => ({
          id: b.id,
          type: 'function',
          function: { name: b.name, arguments: JSON.stringify(b.input ?? {}) },
        }));
      const u = newUsage();
      applyUsage(msg.usage, u);
      const usageInfo = usageOf(u);
      const message = { role: 'assistant', content: text || null };
      if (thinking) message.reasoning_content = thinking;
      if (tools.length) message.tool_calls = tools;
      return {
        status: answer.status,
        contentType: 'application/json',
        json: {
          id: msg.id ?? id,
          object: 'chat.completion',
          created,
          model: publicModel,
          choices: [
            {
              index: 0,
              message,
              finish_reason: tools.length ? 'tool_calls' : mapStop(msg.stop_reason),
            },
          ],
          ...(usageInfo ? { usage: usageInfo.detail } : {}),
        },
        usage: Promise.resolve(usageInfo?.total ?? null),
      };
    }
    const out = new PassThrough();
    let resolveUsage;
    const usage = new Promise((resolve) => {
      resolveUsage = resolve;
    });
    const state = {
      id,
      text: '',
      reasoning: '',
      tools: [],
      toolByBlock: new Map(),
      finish: 'stop',
      usage: newUsage(),
      error: null,
    };
    const writeDelta = (delta) => writeSse(out, chunk(state.id, publicModel, created, delta));
    const task = (async () => {
      try {
        for await (const ev of sse(answer.body)) {
          if (ev.data === '[DONE]') continue;
          let obj;
          try {
            obj = JSON.parse(ev.data);
          } catch {
            continue;
          }
          const type = obj.type ?? ev.event;
          if (type === 'message_start') {
            const msg = obj.message ?? {};
            if (msg.id) state.id = msg.id;
            applyUsage(msg.usage, state.usage);
            writeDelta({ role: 'assistant', content: '' });
          } else if (type === 'content_block_start') {
            const block = obj.content_block;
            if (block?.type === 'text') {
              const text = block.text ?? '';
              if (text) {
                state.text += text;
                writeDelta({ content: text });
              }
            } else if (block?.type === 'tool_use') {
              const index = state.tools.length;
              state.tools.push({ id: block.id, name: block.name, arguments: '' });
              state.toolByBlock.set(obj.index, index);
              writeDelta({
                tool_calls: [
                  {
                    index,
                    id: block.id,
                    type: 'function',
                    function: { name: block.name, arguments: '' },
                  },
                ],
              });
            } else if (block?.type === 'thinking' && block.thinking) {
              state.reasoning += block.thinking;
              writeDelta({ reasoning_content: block.thinking });
            }
          } else if (type === 'content_block_delta') {
            const delta = obj.delta ?? {};
            if (delta.type === 'text_delta') {
              const text = delta.text ?? '';
              state.text += text;
              writeDelta({ content: text });
            } else if (delta.type === 'input_json_delta') {
              const index = state.toolByBlock.get(obj.index);
              const partial = delta.partial_json ?? '';
              if (index != null && partial) {
                state.tools[index].arguments += partial;
                writeDelta({ tool_calls: [{ index, function: { arguments: partial } }] });
              }
            } else if (delta.type === 'thinking_delta') {
              const thinking = delta.thinking ?? '';
              state.reasoning += thinking;
              writeDelta({ reasoning_content: thinking });
            }
          } else if (type === 'message_delta') {
            if (obj.delta?.stop_reason) state.finish = mapStop(obj.delta.stop_reason);
            applyUsage(obj.usage, state.usage);
          } else if (type === 'error') {
            state.error = obj.error?.message ?? obj.error?.type ?? 'Claude stream error';
          }
        }
      } catch (e) {
        if (!signal?.aborted)
          state.error = state.error ?? e?.message ?? 'Claude stream ended early';
      } finally {
        const usageInfo = state.error ? null : usageOf(state.usage);
        try {
          if (state.error) {
            writeSse(out, { error: { message: state.error, type: 'spot_upstream' } });
          } else {
            const finish =
              state.tools.length && state.finish === 'stop' ? 'tool_calls' : state.finish;
            writeSse(out, chunk(state.id, publicModel, created, {}, finish));
            if (usageInfo)
              writeSse(out, usageChunk(state.id, publicModel, created, usageInfo.detail));
          }
          writeSse(out, '[DONE]');
        } catch {}
        out.end();
        resolveUsage(usageInfo?.total ?? null);
      }
    })();
    void task;
    return {
      status: answer.status,
      contentType: 'text/event-stream; charset=utf-8',
      stream: out,
      usage,
    };
  }

  return { kind: 'claude', host, chat };
}

// SPDX-License-Identifier: AGPL-3.0-or-later
// ChatGPT subscription upstream: the Codex Responses endpoint, OAuth headers, and OpenAI Chat Completions in and out.

import { PassThrough } from 'node:stream';
import {
  chunk,
  randomId,
  sse,
  textOf,
  totalOf,
  upstreamError,
  usageChunk,
  writeSse,
} from './wire.mjs';

function toResponses(body, { model, maxOutput }) {
  const messages = Array.isArray(body.messages) ? body.messages : [];
  const systems = [];
  const input = [];
  for (const m of messages) {
    if (!m || typeof m !== 'object') continue;
    if (m.role === 'system' || m.role === 'developer') {
      const text = textOf(m.content);
      if (text) systems.push(text);
      continue;
    }
    if (m.role === 'tool') {
      input.push({
        type: 'function_call_output',
        call_id: m.tool_call_id ?? m.call_id ?? '',
        output: textOf(m.content),
      });
      continue;
    }
    if (m.role === 'assistant') {
      const text = textOf(m.content);
      if (text)
        input.push({
          type: 'message',
          role: 'assistant',
          content: [{ type: 'output_text', text }],
        });
      for (const tc of Array.isArray(m.tool_calls) ? m.tool_calls : []) {
        input.push({
          type: 'function_call',
          call_id: tc.id ?? tc.call_id ?? randomId('call'),
          name: tc.function?.name ?? tc.name ?? '',
          arguments: tc.function?.arguments ?? tc.arguments ?? '{}',
        });
      }
      continue;
    }
    input.push({
      type: 'message',
      role: 'user',
      content: [{ type: 'input_text', text: textOf(m.content) }],
    });
  }
  const req = {
    model,
    instructions: systems.join('\n\n') || 'You are a helpful assistant.',
    input,
    store: false,
    stream: true,
    reasoning: {
      effort: body.reasoning_effort ?? body.reasoning?.effort ?? 'medium',
      summary: 'auto',
    },
    include: ['reasoning.encrypted_content'],
    max_output_tokens: maxOutput,
  };
  const tools = (Array.isArray(body.tools) ? body.tools : []).flatMap((tool) => {
    const f = tool?.type === 'function' ? tool.function : (tool?.function ?? tool);
    if (!f || typeof f.name !== 'string' || !f.name) return [];
    const out = {
      type: 'function',
      name: f.name,
      parameters: f.parameters ?? f.input_schema ?? { type: 'object', properties: {} },
    };
    if (typeof f.description === 'string') out.description = f.description;
    if (typeof f.strict === 'boolean') out.strict = f.strict;
    return [out];
  });
  if (tools.length) {
    req.tools = tools;
    req.parallel_tool_calls = body.parallel_tool_calls ?? true;
    const choice = body.tool_choice;
    if (typeof choice === 'string' && ['auto', 'none', 'required'].includes(choice)) {
      req.tool_choice = choice;
    } else if (choice && typeof choice === 'object') {
      const name = choice.function?.name ?? choice.name;
      if (name) req.tool_choice = { type: 'function', name };
    }
  }
  return req;
}

export function makeChatGPT({
  baseUrl = process.env.SPOT_CHATGPT_BASE_URL || 'https://chatgpt.com/backend-api/codex',
  auth,
  fetchImpl = fetch,
}) {
  const root = baseUrl.replace(/\/$/, '');
  const url = `${root}/responses`;
  const host = new URL(root).hostname;

  async function call(reqBody, signal) {
    const send = async () => {
      const headers = {
        ...(await auth.headers()),
        'content-type': 'application/json',
        accept: 'text/event-stream',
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
    const reqBody = toResponses(body, { model, maxOutput });
    const answer = await call(reqBody, signal);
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
    const out = stream ? new PassThrough() : null;
    let resolveUsage;
    const usage = new Promise((resolve) => {
      resolveUsage = resolve;
    });
    const state = {
      text: '',
      reasoning: '',
      tools: [],
      byItem: new Map(),
      byIndex: new Map(),
      finish: 'stop',
      total: null,
      usageDetail: null,
      error: null,
      sawText: false,
    };
    const writeDelta = (delta) => {
      if (stream) writeSse(out, chunk(id, publicModel, created, delta));
    };
    const ensureTool = (item, outputIndex, announce) => {
      const keys = [item.id, item.call_id, item.item_id].filter(Boolean);
      let index = keys.map((k) => state.byItem.get(k)).find((v) => v != null);
      if (index == null && outputIndex != null) index = state.byIndex.get(outputIndex);
      if (index == null) {
        index = state.tools.length;
        state.tools.push({
          id: item.call_id ?? item.id ?? randomId('call'),
          name: item.name ?? '',
          arguments: typeof item.arguments === 'string' ? item.arguments : '',
        });
        if (announce) {
          writeDelta({
            tool_calls: [
              {
                index,
                id: state.tools[index].id,
                type: 'function',
                function: { name: state.tools[index].name, arguments: '' },
              },
            ],
          });
          if (state.tools[index].arguments) {
            writeDelta({
              tool_calls: [{ index, function: { arguments: state.tools[index].arguments } }],
            });
          }
        }
      } else if (item.name && !state.tools[index].name) {
        state.tools[index].name = item.name;
      }
      for (const key of keys) state.byItem.set(key, index);
      if (outputIndex != null) state.byIndex.set(outputIndex, index);
      return index;
    };
    const applyUsage = (u) => {
      if (!u || typeof u !== 'object') return;
      const total = totalOf(u);
      if (total == null) return;
      const prompt = typeof u.input_tokens === 'number' ? u.input_tokens : 0;
      const completion = typeof u.output_tokens === 'number' ? u.output_tokens : 0;
      state.total = total;
      state.usageDetail = {
        prompt_tokens: prompt,
        completion_tokens: completion,
        total_tokens: total,
      };
    };
    const messageText = (item) => {
      if (!item || !Array.isArray(item.content)) return '';
      return item.content
        .map((part) => (part && typeof part.text === 'string' ? part.text : ''))
        .join('');
    };
    const applyOutput = (output) => {
      if (!Array.isArray(output)) return;
      for (const item of output) {
        if (!item || typeof item !== 'object') continue;
        if (item.type === 'message') {
          const text = messageText(item);
          if (text && !state.sawText) {
            state.text += text;
            writeDelta({ content: text });
          }
        } else if (item.type === 'function_call') {
          ensureTool(item, null, stream);
        }
      }
    };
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
          if (type === 'response.output_text.delta') {
            const delta = obj.delta ?? '';
            state.sawText = true;
            state.text += delta;
            if (delta) writeDelta({ content: delta });
          } else if (
            type === 'response.reasoning_summary_text.delta' ||
            type === 'response.reasoning_text.delta'
          ) {
            const delta = obj.delta ?? '';
            state.reasoning += delta;
            if (delta) writeDelta({ reasoning_content: delta });
          } else if (type === 'response.output_item.added') {
            if (obj.item?.type === 'function_call') ensureTool(obj.item, obj.output_index, stream);
          } else if (type === 'response.function_call_arguments.delta') {
            const delta = obj.delta ?? '';
            const index =
              state.byItem.get(obj.item_id) ?? state.byIndex.get(obj.output_index) ?? null;
            if (index != null && delta) {
              state.tools[index].arguments += delta;
              writeDelta({ tool_calls: [{ index, function: { arguments: delta } }] });
            }
          } else if (type === 'response.output_item.done') {
            const item = obj.item;
            if (item?.type === 'function_call') {
              const index = ensureTool(item, obj.output_index, false);
              if (
                !state.tools[index].arguments &&
                typeof item.arguments === 'string' &&
                item.arguments
              ) {
                state.tools[index].arguments = item.arguments;
                writeDelta({ tool_calls: [{ index, function: { arguments: item.arguments } }] });
              }
            } else if (item?.type === 'message' && !state.sawText) {
              const text = messageText(item);
              if (text) {
                state.text += text;
                writeDelta({ content: text });
              }
            }
          } else if (type === 'response.completed' || type === 'response.incomplete') {
            const response = obj.response ?? obj;
            applyUsage(response.usage);
            if (
              response.status === 'incomplete' ||
              response.incomplete_details?.reason === 'max_output_tokens'
            ) {
              state.finish = 'length';
            }
            applyOutput(response.output);
          } else if (type === 'response.failed') {
            const response = obj.response ?? obj;
            state.error =
              response.error?.message ?? obj.error?.message ?? 'ChatGPT response failed';
            applyUsage(response.usage);
          } else if (type === 'error') {
            state.error = obj.error?.message ?? obj.message ?? 'ChatGPT stream error';
          }
        }
      } catch (e) {
        if (!signal?.aborted)
          state.error = state.error ?? e?.message ?? 'ChatGPT stream ended early';
      } finally {
        const total = state.error && state.total == null ? null : state.total;
        if (stream) {
          try {
            if (state.error) {
              writeSse(out, { error: { message: state.error, type: 'spot_upstream' } });
            } else {
              const finish =
                state.tools.length && state.finish === 'stop' ? 'tool_calls' : state.finish;
              writeSse(out, chunk(id, publicModel, created, {}, finish));
              if (state.usageDetail) {
                writeSse(out, usageChunk(id, publicModel, created, state.usageDetail));
              }
            }
            writeSse(out, '[DONE]');
          } catch {}
          out.end();
        }
        resolveUsage(total);
      }
    })();
    if (stream) {
      return {
        status: answer.status,
        contentType: 'text/event-stream; charset=utf-8',
        stream: out,
        usage,
      };
    }
    await task;
    if (state.error) {
      return {
        status: 502,
        contentType: 'application/json',
        json: { error: { message: state.error, type: 'spot_upstream' } },
        usage: Promise.resolve(null),
      };
    }
    const finish = state.tools.length && state.finish === 'stop' ? 'tool_calls' : state.finish;
    const message = { role: 'assistant', content: state.text || null };
    if (state.reasoning) message.reasoning_content = state.reasoning;
    if (state.tools.length) {
      message.tool_calls = state.tools.map((tool) => ({
        id: tool.id,
        type: 'function',
        function: { name: tool.name, arguments: tool.arguments || '{}' },
      }));
    }
    return {
      status: answer.status,
      contentType: 'application/json',
      json: {
        id,
        object: 'chat.completion',
        created,
        model: publicModel,
        choices: [{ index: 0, message, finish_reason: finish }],
        ...(state.usageDetail ? { usage: state.usageDetail } : {}),
      },
      usage,
    };
  }

  return { kind: 'chatgpt', host, chat, minOutput: 16 };
}

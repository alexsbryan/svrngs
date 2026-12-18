// SPDX-License-Identifier: AGPL-3.0-or-later
// Small shared pieces of Spot's wire: SSE parsing, usage sums, and the prompt bound a hold reserves.

import { randomBytes } from 'node:crypto';

export const n = (x) => x.toLocaleString('en-US');

export const randomId = (prefix) =>
  `${prefix}-${Date.now().toString(36)}${randomBytes(4).toString('hex')}`;

/** `HH:MM` as its next time on this computer's clock, or a date and time; none for none. */
export function endOf(until, now = new Date()) {
  if (until == null) return null;
  const hm = String(until).match(/^(\d{1,2}):(\d{2})$/);
  const end = hm ? new Date(now) : new Date(until);
  if (hm) {
    end.setHours(Number(hm[1]), Number(hm[2]), 0, 0);
    if (end <= now) end.setDate(end.getDate() + 1);
  }
  if (isNaN(end) || end <= now) throw new Error(`--until ${until}: not "HH:MM" or a time to come`);
  return end;
}

/** The text of an OpenAI-style content field: a string, or text parts of an array. */
export function textOf(content) {
  if (typeof content === 'string') return content;
  if (!Array.isArray(content)) return content == null ? '' : String(content);
  return content
    .map((part) => {
      if (typeof part === 'string') return part;
      if (part && typeof part.text === 'string') return part.text;
      return '';
    })
    .join('');
}

/** Tokens a provider reported, from OpenAI, Responses or Anthropic usage shapes; none when it reported none. */
export function totalOf(usage) {
  if (!usage || typeof usage !== 'object') return null;
  if (typeof usage.total_tokens === 'number') return usage.total_tokens;
  const input =
    typeof usage.prompt_tokens === 'number'
      ? usage.prompt_tokens
      : typeof usage.input_tokens === 'number'
        ? usage.input_tokens
        : null;
  const output =
    typeof usage.completion_tokens === 'number'
      ? usage.completion_tokens
      : typeof usage.output_tokens === 'number'
        ? usage.output_tokens
        : null;
  if (input === null && output === null) return null;
  return (input ?? 0) + (output ?? 0);
}

/** A conservative upper bound on a request's prompt tokens: its serialized bytes plus hidden-instruction room. */
export function promptBound(body) {
  return Buffer.byteLength(JSON.stringify(body), 'utf8') + 4096;
}

/** One error message from an upstream's text, never echoing more than a short line. */
export function upstreamError(text, status) {
  let said = '';
  try {
    const json = JSON.parse(text);
    said =
      json?.error?.message ??
      json?.error?.type ??
      json?.message ??
      json?.detail ??
      (typeof json?.error === 'string' ? json.error : '');
  } catch {
    said = typeof text === 'string' ? text : '';
  }
  const words = String(said || `upstream answered ${status}`)
    .replace(/\s+/g, ' ')
    .trim();
  return words.slice(0, 400);
}

/** Server-sent events from a web or Node body, each `{ event, data }` with its data lines joined. */
export async function* sse(body) {
  const decoder = new TextDecoder();
  let buf = '';
  const parse = function* (block) {
    let event = null;
    const data = [];
    for (const raw of block.split('\n')) {
      const line = raw.endsWith('\r') ? raw.slice(0, -1) : raw;
      if (!line || line.startsWith(':')) continue;
      if (line.startsWith('event:')) event = line.slice(6).trim();
      else if (line.startsWith('data:')) data.push(line.slice(5).replace(/^ /, ''));
    }
    if (data.length) yield { event, data: data.join('\n') };
  };
  for await (const chunk of body) {
    buf += decoder.decode(chunk, { stream: true });
    buf = buf.replaceAll('\r\n', '\n');
    let cut;
    while ((cut = buf.indexOf('\n\n')) >= 0) {
      const block = buf.slice(0, cut);
      buf = buf.slice(cut + 2);
      yield* parse(block);
    }
  }
  buf += decoder.decode();
  buf = buf.replaceAll('\r\n', '\n');
  if (buf.trim()) yield* parse(buf);
}

export function writeSse(out, data) {
  out.write(`data: ${typeof data === 'string' ? data : JSON.stringify(data)}\n\n`);
}

export function chunk(id, model, created, delta, finish_reason = null) {
  return {
    id,
    object: 'chat.completion.chunk',
    created,
    model,
    choices: [{ index: 0, delta, finish_reason }],
  };
}

export function usageChunk(id, model, created, usage) {
  return { id, object: 'chat.completion.chunk', created, model, choices: [], usage };
}

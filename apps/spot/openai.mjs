// SPDX-License-Identifier: AGPL-3.0-or-later
// OpenAI-compatible upstream: Chat Completions with a bearer key, streaming or whole, usage tapped on the way.

import { PassThrough, Readable } from 'node:stream';
import { totalOf, upstreamError } from './wire.mjs';

export function makeOpenAI({ provider, auth, fetchImpl = fetch }) {
  if (!provider) throw new Error("say the provider's OpenAI address: --provider <url>");
  const base = provider.replace(/\/$/, '');
  const url = `${base}/chat/completions`;
  const host = new URL(base).hostname;

  async function chat(body, { model, maxOutput, stream, signal }) {
    const reqBody = { ...body, model };
    const hasCompletion = reqBody.max_completion_tokens != null;
    const hasMax = reqBody.max_tokens != null;
    if (hasCompletion) reqBody.max_completion_tokens = maxOutput;
    if (hasMax) reqBody.max_tokens = maxOutput;
    if (!hasCompletion && !hasMax) reqBody.max_tokens = maxOutput;
    if (stream) {
      reqBody.stream = true;
      reqBody.stream_options = { ...reqBody.stream_options, include_usage: true };
    } else if (reqBody.stream != null) {
      reqBody.stream = false;
    }
    const payload = JSON.stringify(reqBody);
    const send = async () => {
      const headers = {
        ...(await auth.headers()),
        'content-type': 'application/json',
        accept: stream ? 'text/event-stream' : 'application/json',
      };
      return fetchImpl(url, { method: 'POST', headers, body: payload, signal });
    };
    let answer = await send();
    if (answer.status === 401 && auth.canRefresh) {
      await auth.refresh();
      answer = await send();
    }
    if (!answer.ok) {
      const text = await answer.text();
      let parsed = null;
      try {
        parsed = JSON.parse(text);
      } catch {}
      return {
        status: answer.status,
        contentType: 'application/json',
        json:
          parsed && typeof parsed === 'object'
            ? parsed
            : { error: { message: upstreamError(text, answer.status), type: 'spot_upstream' } },
        usage: Promise.resolve(null),
      };
    }
    if (stream) {
      const out = new PassThrough();
      let resolveUsage;
      const usage = new Promise((resolve) => {
        resolveUsage = resolve;
      });
      (async () => {
        const decoder = new TextDecoder();
        let buf = '';
        let tail = '';
        let last = null;
        const scanLine = (line) => {
          const clean = line.endsWith('\r') ? line.slice(0, -1) : line;
          if (!clean.startsWith('data:')) return;
          const data = clean.slice(5).trim();
          if (!data || data === '[DONE]') return;
          try {
            const obj = JSON.parse(data);
            const u = totalOf(obj.usage);
            if (u != null) last = u;
          } catch {}
        };
        try {
          for await (const piece of Readable.fromWeb(answer.body)) {
            out.write(piece);
            const text = decoder.decode(piece, { stream: true });
            buf += text;
            tail = (tail + text).slice(-65536);
            let cut;
            while ((cut = buf.indexOf('\n')) >= 0) {
              scanLine(buf.slice(0, cut));
              buf = buf.slice(cut + 1);
            }
          }
          buf += decoder.decode();
          if (buf) scanLine(buf);
          if (last == null) {
            const found = [...tail.matchAll(/"usage"\s*:\s*(\{[^{}]*\})/g)].pop();
            if (found) {
              try {
                last = totalOf(JSON.parse(found[1]));
              } catch {}
            }
          }
        } catch {
          last = null;
        }
        out.end();
        resolveUsage(last);
      })();
      return {
        status: answer.status,
        contentType: answer.headers.get('content-type') ?? 'text/event-stream; charset=utf-8',
        stream: out,
        usage,
      };
    }
    const text = await answer.text();
    let json;
    try {
      json = JSON.parse(text);
    } catch {
      return {
        status: 502,
        contentType: 'application/json',
        json: { error: { message: 'the provider did not answer JSON', type: 'spot_upstream' } },
        usage: Promise.resolve(null),
      };
    }
    if (json?.error && !json?.choices) {
      return {
        status: 502,
        contentType: 'application/json',
        json,
        usage: Promise.resolve(null),
      };
    }
    const tokens = totalOf(json?.usage);
    return {
      status: answer.status,
      contentType: 'application/json',
      json,
      usage: Promise.resolve(tokens),
    };
  }

  return { kind: 'openai', host, chat };
}

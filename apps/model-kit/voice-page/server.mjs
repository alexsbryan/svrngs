#!/usr/bin/env node
// The voice model's llama-server serves a chat page that POSTs to
// /v1/chat/completions. Kokoro answers /v1/audio/speech instead. This page
// lends that one job to a browser and carries the same API for programs.
import http from 'node:http';
import { readFileSync } from 'node:fs';
import { Readable } from 'node:stream';

const files = new Map([
  ['/', ['text/html; charset=utf-8', readFileSync(new URL('./index.html', import.meta.url))]],
  [
    '/app.js',
    ['text/javascript; charset=utf-8', readFileSync(new URL('./app.js', import.meta.url))],
  ],
  [
    '/style.css',
    ['text/css; charset=utf-8', readFileSync(new URL('./style.css', import.meta.url))],
  ],
]);
const policy =
  "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; media-src 'self' blob:; base-uri 'none'; form-action 'none'";
const MAX_BODY = 64 * 1024;

function json(res, status, message) {
  res.writeHead(status, {
    'content-type': 'application/json; charset=utf-8',
    'cache-control': 'no-store',
  });
  res.end(JSON.stringify({ error: message }));
}

async function bodyOf(req) {
  const chunks = [];
  let size = 0;
  for await (const chunk of req) {
    size += chunk.length;
    if (size > MAX_BODY) throw new Error('the speech request is too large');
    chunks.push(chunk);
  }
  return Buffer.concat(chunks);
}

export function handler({ upstream = 'http://127.0.0.1:8103', fetcher = fetch } = {}) {
  const base = new URL(upstream);
  if (!['127.0.0.1', 'localhost', '::1'].includes(base.hostname) || base.protocol !== 'http:') {
    throw new Error('the voice model must answer on this computer');
  }
  return async (req, res) => {
    res.setHeader('x-content-type-options', 'nosniff');
    res.setHeader('cache-control', 'no-store');
    if (req.method === 'GET' && files.has(req.url)) {
      const [type, bytes] = files.get(req.url);
      res.writeHead(200, { 'content-type': type, 'content-security-policy': policy });
      res.end(bytes);
      return;
    }
    const models = req.method === 'GET' && req.url === '/v1/models';
    const speech = req.method === 'POST' && req.url === '/v1/audio/speech';
    if (!models && !speech) return json(res, 404, 'voice answers /v1/models and /v1/audio/speech');
    if (speech && !req.headers['content-type']?.startsWith('application/json')) {
      return json(res, 415, 'send JSON to /v1/audio/speech');
    }
    let body;
    try {
      body = speech ? await bodyOf(req) : undefined;
    } catch (error) {
      return json(res, 413, error.message);
    }
    try {
      const answer = await fetcher(new URL(req.url, base), {
        method: req.method,
        headers: speech ? { 'content-type': 'application/json' } : undefined,
        body,
      });
      res.writeHead(answer.status, {
        'content-type': answer.headers.get('content-type') ?? 'application/octet-stream',
        'cache-control': 'no-store',
      });
      if (answer.body) Readable.fromWeb(answer.body).pipe(res);
      else res.end();
    } catch (error) {
      console.error(`voice page: upstream did not answer: ${error.message}`);
      if (!res.headersSent) json(res, 502, 'the voice model did not answer');
      else res.destroy(error);
    }
  };
}

export async function start({ port = 8113, upstream = 'http://127.0.0.1:8103' } = {}) {
  const server = http.createServer(handler({ upstream }));
  await new Promise((resolve, reject) => {
    server.once('error', reject);
    server.listen(port, '127.0.0.1', resolve);
  });
  return {
    port: server.address().port,
    close: () => new Promise((resolve) => server.close(resolve)),
  };
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const at = process.argv.indexOf('--port');
  const upstream = process.argv.indexOf('--upstream');
  start({
    port: at < 0 ? 8113 : Number(process.argv[at + 1]),
    upstream: upstream < 0 ? 'http://127.0.0.1:8103' : process.argv[upstream + 1],
  })
    .then(({ port }) => console.log(`voice page answers on 127.0.0.1:${port}`))
    .catch((error) => {
      console.error(`voice page: ${error.message}`);
      process.exitCode = 1;
    });
}

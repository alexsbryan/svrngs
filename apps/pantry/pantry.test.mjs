// The pantry's minimum (CHARTER.md, "The minimum"; bars C1, C2, C3, C6):
// stand-in people in a group lend stand-in servers, and the pantry finds
// them by asking their protocol, never by a kind it keeps a list of. Every
// server here is a handler in this process, with no listener: the pantry's
// own (pantry.mjs `handler`), asked as a socket would ask it
// (in-process.mjs), and the record and each lend behind a stand-in svrngs
// (apps/client/standin.mjs), the record at its API and each lend at its
// address, `<label>.localhost`, which refuses Bearer and lets in only the
// code made for the connection it comes on. A held answer is a promise the
// test releases, never a wait.

import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { once } from 'node:events';
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, statSync } from 'node:fs';
import http from 'node:http';
import { join } from 'node:path';
import { test } from 'node:test';

import { PORT, standin as svrngsWith, wire as inMemory } from '../client/standin.mjs';
import { TIMED_OUT, fetch as wire, serveAt } from './in-process.mjs';
import { FOUND_FOR, LENDS_FOR, formatList, handler, list } from './pantry.mjs';

const HERE = new URL('.', import.meta.url).pathname;
const clients = new Map();
const CLIENT_KEY = 'pantry-test-interface';
// This computer's own data dir is never read: a test's pantry asks only
// the stand-in svrngs it is handed. On a computer whose svrngs wrote its
// `token`, a friend's lend was sent that real token (2026-11-02).
// A fresh checkout has no target/ until something builds there.
mkdirSync(join(process.cwd(), 'target'), { recursive: true });
process.env.SVRNGS_DIR = mkdtempSync(join(process.cwd(), 'target', 'pantry-home-'));
const fetch = (url, init = {}) => {
  const key = clients.get(new URL(url).origin);
  const headers = new Headers(init.headers);
  if (key && !headers.has('authorization')) headers.set('authorization', `Bearer ${key}`);
  return wire(url, { ...init, headers });
};

function body(req) {
  return new Promise((resolve, reject) => {
    const chunks = [];
    req.on('data', (c) => chunks.push(c));
    req.on('end', () => resolve(Buffer.concat(chunks)));
    req.on('error', reject);
  });
}

function json(res, status, value) {
  res.writeHead(status, { 'content-type': 'application/json' });
  res.end(JSON.stringify(value));
}

/** Each lend's handler by its label, as svrngs answers at a lend's address. */
const lent = new Map();
let labels = 0;

/** `handler` lent at an address of its own on svrngs, `<label>.localhost`,
 * every request it is asked kept; TIMED_OUT, a lend that never answers. */
async function standin(handler) {
  const requests = [];
  const label = `lend${++labels}`;
  const handle = async (req, res) => {
    const raw = await body(req);
    const seen = { method: req.method, path: req.url, headers: req.headers, body: raw };
    requests.push(seen);
    try {
      await handler(req, res, seen);
    } catch (e) {
      json(res, 500, { error: String(e) });
    }
  };
  lent.set(label, handler === TIMED_OUT ? TIMED_OUT : handle);
  const origin = `http://${label}.localhost:${PORT}/`;
  return { origin, requests, handle, close: () => lent.delete(label) };
}

/** A lend whose protocol never answers: the probe's bound ends it, as
 * in-process.mjs's TIMED_OUT does, at once. */
function timedOut(url, init) {
  if (!init.signal) throw new Error(`${url} was asked with no bound, so it would wait forever`);
  throw new DOMException('The operation was aborted due to timeout', 'TimeoutError');
}

/** svrngs whose record `record` answers at its API, each lend at its
 * address: the stand-in's client, the svrngs a pantry is handed. */
function svrngsOf(record) {
  const svrngs = svrngsWith((req, res) => {
    if (req.headers.host === `127.0.0.1:${PORT}`) return record.handle(req, res);
    const at = lent.get(req.headers.host.split('.localhost')[0]);
    return at ? at(req, res) : json(res, 404, { error: 'nothing is lent here' });
  });
  const label = (url) => new URL(url, 'http://127.0.0.1').hostname.split('.localhost')[0];
  const fetch = (url, init = {}) =>
    lent.get(label(url)) === TIMED_OUT ? timedOut(url, init) : svrngs.client.fetch(url, init);
  return {
    client: { ...svrngs.client, fetch },
    close: () => (record.close(), svrngs.close()),
  };
}

/** The record's stand-in; `held(n)` keeps its nth `/v1/lends` answer until it resolves. */
async function group(lends, unlisted = {}, { held, older = [] } = {}) {
  let asked = 0;
  const record = await standin(async (req, res) => {
    if (req.url === '/v1/groups') {
      return json(res, 200, {
        groups: [
          ...older.map((id) => ({ id, name: id, older: `${id} was made by an older svrngs` })),
          ...[...new Set(lends.map((l) => l.group))].map((id) => ({ id, name: id })),
        ],
      });
    }
    const at = new URL(req.url, 'http://record');
    if (at.pathname === '/v1/lends') {
      asked += 1;
      if (held) await held(asked);
      const namespace = at.searchParams.get('namespace');
      // svrngs answers 410 for a group an older svrngs made: nothing in it changes.
      if (older.includes(namespace)) return json(res, 410, { error: 'made by an older svrngs' });
      fsLends(
        res,
        lends.filter((l) => l.group === namespace),
        unlisted,
      );
      return;
    }
    json(res, 404, { error: 'not a record route' });
  });
  return { ...record, ...svrngsOf(record) };
}

function fsLends(res, lends, unlisted) {
  json(res, 200, {
    namespace: lends[0]?.group ?? null,
    lent: lends.map(({ group, ...l }) => l),
    unanswered: unlisted.unanswered ?? [],
    unheard: unlisted.unheard ?? [],
    refused: unlisted.refused ?? [],
    older: unlisted.older ?? [],
  });
}

function modelLend({ id, reply = 'ok', extra = [] }) {
  return standin(async (req, res, seen) => {
    if (req.url === '/v1/models') {
      return json(res, 200, { object: 'list', data: [{ id, object: 'model' }] });
    }
    if (req.url === '/v1/chat/completions') {
      const asked = JSON.parse(seen.body);
      if (asked.stream) {
        res.writeHead(200, { 'content-type': 'text/event-stream' });
        res.write(`data: ${JSON.stringify({ choices: [{ delta: { content: 'first' } }] })}\n\n`);
        await new Promise((r) => (seen.sendSecond = r));
        seen.secondSent = true;
        res.write(`data: ${JSON.stringify({ choices: [{ delta: { content: 'second' } }] })}\n\n`);
        res.end('data: [DONE]\n\n');
        return;
      }
      return json(res, 200, {
        object: 'chat.completion',
        model: asked.model,
        choices: [{ index: 0, message: { role: 'assistant', content: reply } }],
        seen: asked,
      });
    }
    if (req.url === '/v1/audio/transcriptions') {
      const form = await new Response(seen.body, { headers: seen.headers }).formData();
      return json(res, 200, {
        text: await form.get('file').text(),
        model: form.get('model'),
        language: form.get('language'),
      });
    }
    if (req.url === '/v1/audio/speech') {
      const asked = JSON.parse(seen.body);
      return json(res, 200, { model: asked.model, seen: asked });
    }
    if (extra.includes(req.url)) {
      const asked = JSON.parse(seen.body || '{}');
      return json(res, 200, { path: req.url, model: asked.model, seen: asked });
    }
    json(res, 404, { error: 'no such route' });
  });
}

/** What a client of `toolLend` sends once its session is open. */
const SESSION = { 'mcp-session-id': 'standin-session', 'mcp-protocol-version': '2025-06-18' };

/** A stand-in MCP server over Streamable HTTP at `/mcp`: the session the
 * pantry's own discovery opens (initialize, tools/list), and what a client
 * asks of one by path. A tools/call is answered as an event stream of two
 * progress events and its result, each after the first written only once
 * the test calls `seen.next()`. GET opens a stream, its head flushed with no
 * event behind it, that `seen.push(message)` writes to and `seen.end()` ends;
 * DELETE ends every such stream. `seen.closed` settles when a stream's
 * connection closes. */
function toolLend(tools) {
  const streams = new Set();
  const event = (res, message) => res.write(`event: message\ndata: ${JSON.stringify(message)}\n\n`);
  return standin(async (req, res, seen) => {
    if (req.url !== '/mcp') return json(res, 404, { error: 'no such route' });
    const session = SESSION['mcp-session-id'];
    const rpc = req.method === 'POST' ? JSON.parse(seen.body) : {};
    if (rpc.method === 'initialize') {
      res.setHeader('mcp-session-id', session);
      return json(res, 200, {
        jsonrpc: '2.0',
        id: rpc.id,
        result: {
          protocolVersion: SESSION['mcp-protocol-version'],
          capabilities: { tools: {} },
          serverInfo: { name: 'standin', version: '0' },
        },
      });
    }
    if (seen.headers['mcp-session-id'] !== session) {
      const error = { code: -32001, message: 'Session not found' };
      return json(res, 404, { jsonrpc: '2.0', id: rpc.id ?? null, error });
    }
    if (req.method === 'GET') {
      seen.pushed = 0;
      seen.push = (message) => {
        seen.pushed += 1;
        event(res, message);
      };
      seen.end = () => res.end();
      seen.closed = new Promise((resolve) => res.on('close', resolve));
      streams.add(res);
      res.writeHead(200, { 'content-type': 'text/event-stream' });
      return res.flushHeaders();
    }
    if (req.method === 'DELETE') {
      for (const stream of streams) stream.end();
      streams.clear();
      res.writeHead(200);
      return res.end();
    }
    if (rpc.method === 'notifications/initialized') {
      res.writeHead(202);
      return res.end();
    }
    if (rpc.method === 'tools/list') {
      return json(res, 200, { jsonrpc: '2.0', id: rpc.id, result: { tools } });
    }
    if (rpc.method === 'tools/call') {
      const progress = (n) => ({
        jsonrpc: '2.0',
        method: 'notifications/progress',
        params: { progress: n },
      });
      const result = {
        jsonrpc: '2.0',
        id: rpc.id,
        result: { content: [{ type: 'text', text: 'done' }] },
      };
      seen.closed = new Promise((resolve) => res.on('close', resolve));
      res.writeHead(200, { 'content-type': 'text/event-stream' });
      seen.written = 0;
      for (const message of [progress(1), progress(2), result]) {
        if (seen.written) await new Promise((release) => (seen.next = release));
        event(res, message);
        seen.written += 1;
      }
      return res.end();
    }
    json(res, 200, { jsonrpc: '2.0', id: rpc.id, error: { code: -32601, message: 'no' } });
  });
}

/** A stand-in MCP server that speaks only revision 2026-07-28, as its
 * Streamable HTTP page says one answers: no `initialize` and no session; each
 * request names its version in `_meta` and in `MCP-Protocol-Version`, and its
 * method in `Mcp-Method`, or it is refused 400 with a modern error. */
function modernToolLend(tools) {
  const VERSION = '2026-07-28';
  const refuse = (res, status, id, code, message, data) =>
    json(res, status, { jsonrpc: '2.0', id: id ?? null, error: { code, message, data } });
  return standin(async (req, res, seen) => {
    if (req.url !== '/mcp') return json(res, 404, { error: 'no such route' });
    if (req.method !== 'POST') return json(res, 405, { error: 'POST only' });
    const rpc = JSON.parse(seen.body);
    const asked = rpc.params?._meta?.['io.modelcontextprotocol/protocolVersion'];
    const header = seen.headers['mcp-protocol-version'];
    if (!header || seen.headers['mcp-method'] !== rpc.method || header !== asked) {
      return refuse(res, 400, rpc.id, -32020, 'Header mismatch');
    }
    if (asked !== VERSION) {
      const data = { supported: [VERSION], requested: asked };
      return refuse(res, 400, rpc.id, -32022, 'Unsupported protocol version', data);
    }
    const cache = { ttlMs: 0, cacheScope: 'private' };
    if (rpc.method === 'server/discover') {
      const result = {
        resultType: 'complete',
        supportedVersions: [VERSION],
        capabilities: { tools: {} },
      };
      return json(res, 200, { jsonrpc: '2.0', id: rpc.id, result: { ...result, ...cache } });
    }
    if (rpc.method === 'tools/list') {
      const result = { resultType: 'complete', tools, ...cache };
      return json(res, 200, { jsonrpc: '2.0', id: rpc.id, result });
    }
    refuse(res, 404, rpc.id, -32601, 'Method not found');
  });
}

function silent() {
  return standin((req, res) => json(res, 404, { error: 'not me' }));
}

/** The pantry's handler on `record`, at an origin of its own, as `serve` gives it its listener. */
async function pantry({ record, clock }) {
  const at = serveAt(handler({ record, access: CLIENT_KEY, clock }));
  const url = at.origin.replace(/\/$/, '');
  clients.set(url, CLIENT_KEY);
  return { url, close: at.close };
}

// C1: discovery by protocol, no registration.
test('list names each lend by asking it, with whose computer, its address and its tools', async (t) => {
  const ana = await modelLend({ id: 'coder' });
  const sam = await toolLend([
    { name: 'whoami', annotations: { readOnlyHint: true } },
    { name: 'erase', annotations: { destructiveHint: true } },
    { name: 'plain' },
  ]);
  const cy = await silent();
  const record = await group([
    {
      group: 'g1',
      name: 'ana-coder',
      person: 'ana',
      origin: ana.origin,
      kind: 'anything-at-all',
      limit: null,
      using: 0,
    },
    {
      group: 'g1',
      name: 'cy-odd',
      person: 'cy',
      origin: cy.origin,
      kind: 'unheard-of',
      limit: null,
      using: 0,
    },
    {
      group: 'g2',
      name: 'sam-tools',
      person: 'sam',
      origin: sam.origin,
      kind: 'mcp',
      limit: null,
      using: 0,
    },
  ]);
  t.after(() => Promise.all([ana.close(), sam.close(), cy.close(), record.close()]));

  const found = await list({ record: record.client });
  const by = Object.fromEntries(found.lends.map((l) => [l.person, l]));

  assert.equal(by.ana.protocol, 'model');
  assert.equal(by.ana.group, 'g1');
  assert.match(by.ana.origin, new RegExp(`^http://lend\\d+\\.localhost:${PORT}/$`));
  assert.deepEqual(
    by.ana.models.map((m) => m.id),
    ['coder'],
  );
  assert.equal(by.ana.models[0].as, 'ana/coder');

  assert.equal(by.sam.protocol, 'tool');
  assert.equal(by.sam.group, 'g2');
  assert.deepEqual(
    by.sam.tools.map((x) => [x.name, x.effect]),
    [
      ['whoami', 'read-only'],
      ['erase', 'destructive'],
      ['plain', 'not declared'],
    ],
  );

  assert.equal(by.cy.protocol, 'neither');
  assert.match(by.cy.why, /\/v1\/models/);
  assert.match(by.cy.why, /MCP/);
});

// MCP revision 2026-07-28 removed `initialize`: a server on it alone is a
// tool, asked the newest way first; one that still opens with `initialize`
// is asked that way after (the test above).
test('a tool server that speaks only MCP 2026-07-28 is listed with its tools', async (t) => {
  const sam = await modernToolLend([
    { name: 'whoami', annotations: { readOnlyHint: true } },
    { name: 'plain' },
  ]);
  const record = await group([
    {
      group: 'g1',
      name: 'sam-tools',
      person: 'sam',
      origin: sam.origin,
      kind: 'mcp',
      limit: null,
      using: 0,
    },
  ]);
  t.after(() => Promise.all([sam.close(), record.close()]));

  const [found] = (await list({ record: record.client })).lends;

  assert.equal(found.protocol, 'tool', found.why);
  assert.deepEqual(
    found.tools.map((x) => [x.name, x.effect]),
    [
      ['whoami', 'read-only'],
      ['plain', 'not declared'],
    ],
  );
  const asked = sam.requests.filter((r) => r.path === '/mcp').map((r) => JSON.parse(r.body).method);
  assert.deepEqual(asked, ['tools/list'], 'asked the newest way, once, with no initialize');
});

test('a group an older svrngs made lends nothing, and the rest are still listed', async (t) => {
  const ana = await modelLend({ id: 'coder' });
  const lend = { group: 'g1', name: 'ana-coder', person: 'ana', origin: ana.origin };
  const record = await group(
    [{ ...lend, kind: 'llama-server', limit: null, using: 0 }],
    {},
    {
      older: ['g0'],
    },
  );
  t.after(() => Promise.all([ana.close(), record.close()]));

  const found = await list({ record: record.client });

  assert.deepEqual(
    found.lends.map((l) => [l.group, l.models[0].as]),
    [['g1', 'ana/coder']],
  );
  assert.ok(!record.requests.some((r) => r.path.includes('namespace=g0')));
});

// C2: one address, routed by model, every endpoint, everything else untouched.
test('serve routes chat, multipart transcription and speech by the prefixed model', async (t) => {
  const ana = await modelLend({ id: 'coder' });
  const stt = await modelLend({ id: 'stt' });
  const voice = await modelLend({ id: 'voice' });
  const record = await group([
    {
      group: 'g',
      name: 'ana-coder',
      person: 'ana',
      origin: ana.origin,
      kind: 'x',
      limit: null,
      using: 0,
    },
    {
      group: 'g',
      name: 'sam-stt',
      person: 'sam',
      origin: stt.origin,
      kind: 'x',
      limit: null,
      using: 0,
    },
    {
      group: 'g',
      name: 'sam-voice',
      person: 'sam',
      origin: voice.origin,
      kind: 'x',
      limit: null,
      using: 0,
    },
  ]);
  const at = await pantry({ record: record.client });
  t.after(() => Promise.all([ana.close(), stt.close(), voice.close(), record.close(), at.close()]));

  const models = await (await fetch(`${at.url}/v1/models`)).json();
  assert.deepEqual(models.data.map((m) => m.id).sort(), ['ana/coder', 'sam/stt', 'sam/voice']);

  const tools = [
    { type: 'function', function: { name: 'weather', parameters: { type: 'object' } } },
  ];
  const chat = {
    model: 'ana/coder',
    temperature: 0.3,
    tools,
    tool_choice: 'auto',
    messages: [{ role: 'user', content: 'hi' }],
  };
  const answer = await (
    await fetch(`${at.url}/v1/chat/completions`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify(chat),
    })
  ).json();
  assert.equal(ana.requests.filter((r) => r.path === '/v1/chat/completions').length, 1);
  assert.equal(stt.requests.filter((r) => r.path === '/v1/chat/completions').length, 0);
  assert.equal(answer.seen.model, 'coder', 'the lend is asked for its own id');
  assert.deepEqual(answer.seen.tools, tools, 'tools pass through untouched');
  assert.equal(answer.seen.temperature, 0.3);
  assert.equal(answer.seen.tool_choice, 'auto');

  const form = new FormData();
  form.set('model', 'sam/stt');
  form.set('language', 'en');
  form.set(
    'file',
    new Blob([Buffer.from('the quick brown fox')], { type: 'audio/wav' }),
    'say.wav',
  );
  const heard = await (
    await fetch(`${at.url}/v1/audio/transcriptions`, { method: 'POST', body: form })
  ).json();
  assert.equal(heard.model, 'stt', 'the multipart model is read from the form and written back');
  assert.equal(heard.language, 'en');
  assert.equal(heard.text, 'the quick brown fox', 'the file bytes pass through untouched');

  const said = await (
    await fetch(`${at.url}/v1/audio/speech`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ model: 'sam/voice', input: 'hello', voice: 'af_heart' }),
    })
  ).json();
  assert.equal(said.seen.model, 'voice');
  assert.equal(said.seen.voice, 'af_heart');
});

// A pantry that buffered would hold the first chunk until the lend sent its
// last, which it sends only once the test has read the first: a wait nothing
// ends. node:test keeps a file with a test still pending alive, so what fails
// it, by its name, is the runner's cut (web/tests/run.mjs `TEST_TIMEOUT_MS`).
test('a streamed answer reaches the client chunk by chunk, not buffered', async (t) => {
  const ana = await modelLend({ id: 'coder' });
  const record = await group([
    {
      group: 'g',
      name: 'ana-coder',
      person: 'ana',
      origin: ana.origin,
      kind: 'x',
      limit: null,
      using: 0,
    },
  ]);
  const at = await pantry({ record: record.client });
  t.after(() => Promise.all([ana.close(), record.close(), at.close()]));

  const res = await fetch(`${at.url}/v1/chat/completions`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({
      model: 'ana/coder',
      stream: true,
      messages: [{ role: 'user', content: 'hi' }],
    }),
  });
  const reader = res.body.getReader();
  const first = await reader.read();
  const seen = ana.requests.find((r) => r.path === '/v1/chat/completions');
  assert.match(Buffer.from(first.value).toString(), /first/);
  assert.equal(
    seen.secondSent,
    undefined,
    'the first chunk arrived before the lend sent the second',
  );
  seen.sendSecond();
  assert.match(Buffer.from((await reader.read()).value).toString(), /second/);
  await reader.cancel();
});

// C3: a server the pantry has never seen works as it is.
test('an unregistered server, path and body are listed and answered with the pantry unchanged', async (t) => {
  const cy = await modelLend({ id: 'never-seen-id', extra: ['/v7/odd/path'] });
  const record = await group([
    {
      group: 'g',
      name: 'cy-thing',
      person: 'cy',
      origin: cy.origin,
      kind: 'a-kind-no-one-registered',
      limit: null,
      using: 0,
    },
  ]);
  const at = await pantry({ record: record.client });
  t.after(() => Promise.all([cy.close(), record.close(), at.close()]));

  const before = hashFiles(HERE);
  const found = await list({ record: record.client });
  assert.equal(found.lends[0].protocol, 'model');
  assert.equal(found.lends[0].models[0].as, 'cy/never-seen-id');

  const odd = { what: 'ever', nested: { a: [1, 2, 3] }, model: 'cy/never-seen-id' };
  const answer = await (
    await fetch(`${at.url}/v7/odd/path`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify(odd),
    })
  ).json();
  assert.equal(answer.path, '/v7/odd/path');
  assert.equal(answer.seen.model, 'never-seen-id');
  assert.equal(answer.seen.what, 'ever');
  assert.deepEqual(answer.seen.nested, { a: [1, 2, 3] });

  assert.deepEqual(hashFiles(HERE), before, 'the pantry learned nothing');
});

function hashFiles(dir) {
  const out = {};
  for (const name of readdirSync(dir)) {
    if (!name.endsWith('.mjs') || name.endsWith('.test.mjs')) continue;
    const p = join(dir, name);
    if (statSync(p).isFile())
      out[name] = createHash('sha256').update(readFileSync(p)).digest('hex');
  }
  return out;
}

// C6: the refusal is the payload, and no other model answers.
test('an asleep, full or unknown lender is named and never substituted', async (t) => {
  const sam = await modelLend({ id: 'voice' });
  const full = await standin((req, res) => {
    if (req.url === '/v1/models')
      return json(res, 200, { object: 'list', data: [{ id: 'full', object: 'model' }] });
    if (req.url === '/v1/chat/completions') {
      res.writeHead(429, { 'content-type': 'application/json', 'x-svrngs-refused': 'full' });
      return res.end(JSON.stringify({ error: 'sam-full is full (1 of 1)', kind: 'full' }));
    }
    return json(res, 404, { error: 'not me' });
  });
  const record = await group(
    [
      {
        group: 'g',
        name: 'sam-voice',
        person: 'sam',
        origin: sam.origin,
        kind: 'x',
        limit: null,
        using: 0,
      },
      {
        group: 'g',
        name: 'sam-full',
        person: 'sam',
        origin: full.origin,
        kind: 'x',
        limit: 1,
        using: 1,
      },
    ],
    { unanswered: ['ana'] },
  );
  const at = await pantry({ record: record.client });
  t.after(() => Promise.all([sam.close(), full.close(), record.close(), at.close()]));

  const models = await (await fetch(`${at.url}/v1/models`)).json();
  assert.deepEqual(models.data.map((m) => m.id).sort(), ['sam/full', 'sam/voice']);

  const asleep = await fetch(`${at.url}/v1/chat/completions`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ model: 'ana/coder', messages: [{ role: 'user', content: 'hi' }] }),
  });
  assert.equal(asleep.status, 503);
  const asleepBody = await asleep.text();
  assert.match(asleepBody, /ana/);
  assert.match(asleepBody, /did not answer|asleep/);
  assert.equal(sam.requests.filter((r) => r.path === '/v1/chat/completions').length, 0);

  const limited = await fetch(`${at.url}/v1/chat/completions`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ model: 'sam/full', messages: [{ role: 'user', content: 'hi' }] }),
  });
  assert.equal(limited.status, 429);
  const limitedBody = await limited.text();
  assert.match(limitedBody, /sam/);
  assert.match(limitedBody, /full/);
  assert.match(limitedBody, /full/);
  assert.equal(
    limited.headers.get('x-svrngs-refused'),
    'full',
    'the door refused it, and the pantry passed that through',
  );
  assert.equal(
    full.requests.filter((r) => r.path === '/v1/chat/completions').length,
    1,
    'the door decided, not the pantry',
  );
  assert.equal(sam.requests.filter((r) => r.path === '/v1/chat/completions').length, 0);

  const unknown = await fetch(`${at.url}/v1/chat/completions`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ model: 'nobody/none', messages: [{ role: 'user', content: 'hi' }] }),
  });
  assert.equal(unknown.status, 404);
  assert.match(await unknown.text(), /nobody\/none/);
  assert.equal(sam.requests.filter((r) => r.path === '/v1/chat/completions').length, 0);
});

// (0)(i): a lend whose protocol did not answer in time is could-not-judge,
// absent from /v1/models with its reason in list, and a request naming it is
// a 503 naming the lend and why, never 404 "no lend answers" (AGENTS.md 6).
test('a lend that did not answer in time is could-not-judge, absent, and refused by name', async (t) => {
  let clock = 1000;
  const now = () => clock;
  const mute = await standin(TIMED_OUT);
  const sam = await modelLend({ id: 'voice' });
  const record = await group([
    {
      group: 'g',
      key: 'ana-key',
      name: 'ana-coder',
      person: 'ana',
      origin: mute.origin,
      kind: 'x',
      limit: null,
      using: 0,
    },
    {
      group: 'g',
      key: 'sam-key',
      name: 'sam-voice',
      person: 'sam',
      origin: sam.origin,
      kind: 'x',
      limit: null,
      using: 0,
    },
  ]);
  const at = await pantry({ record: record.client, clock: now });
  t.after(() => Promise.all([mute.close(), sam.close(), record.close(), at.close()]));

  const models = await (await fetch(`${at.url}/v1/models`)).json();
  assert.deepEqual(
    models.data.map((m) => m.id),
    ['sam/voice'],
    'the silent lend is absent',
  );

  const seen = await list({ record: record.client, clock: now });
  const ana = seen.lends.find((l) => l.person === 'ana');
  assert.equal(ana.protocol, 'neither');
  assert.equal(ana.couldNotJudge, true);
  assert.match(ana.why, /did not answer/);
  assert.match(await formatList(seen), /could-not-judge/);

  clock += 1000;
  const asleep = await fetch(`${at.url}/v1/chat/completions`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ model: 'ana/coder', messages: [{ role: 'user', content: 'hi' }] }),
  });
  assert.equal(asleep.status, 503, 'never 404 "no lend answers"');
  const body = await asleep.text();
  assert.match(body, /ana/);
  assert.match(body, /did not answer|could-not-judge/);
  assert.match(body, /looked 1s ago/, 'the error says how old the look was');
  assert.equal(
    sam.requests.filter((r) => r.path === '/v1/chat/completions').length,
    0,
    'another lend never answers it',
  );
});

// (0)(ii): ids stay readable but are unique by identity, from the lend's key
// in /v1/lends, and never one dropped in silence (AGENTS.md 8).
test('two people of one name are told apart by their key and both routed', async (t) => {
  const first = await modelLend({ id: 'coder', reply: 'first' });
  const second = await modelLend({ id: 'coder', reply: 'second' });
  const record = await group([
    {
      group: 'g',
      key: 'aa'.repeat(32),
      name: 'sam-one',
      person: 'sam',
      origin: first.origin,
      kind: 'x',
      limit: null,
      using: 0,
    },
    {
      group: 'g',
      key: 'bb'.repeat(32),
      name: 'sam-two',
      person: 'sam',
      origin: second.origin,
      kind: 'x',
      limit: null,
      using: 0,
    },
  ]);
  const at = await pantry({ record: record.client });
  t.after(() => Promise.all([first.close(), second.close(), record.close(), at.close()]));

  const models = await (await fetch(`${at.url}/v1/models`)).json();
  const ids = models.data.map((m) => m.id).sort();
  assert.equal(ids.length, 2, 'neither one is dropped');
  assert.notEqual(ids[0], ids[1]);
  for (const id of ids) assert.match(id, /^sam[~.-]/);
  for (const id of ids) assert.match(id, /\/coder$/);

  const chats = (lend) => lend.requests.filter((r) => r.path === '/v1/chat/completions').length;
  for (const [id, target, spare, said] of [
    [ids[0], first, second, 'first'],
    [ids[1], second, first, 'second'],
  ]) {
    const before = chats(spare);
    const answer = await (
      await fetch(`${at.url}/v1/chat/completions`, {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ model: id, messages: [{ role: 'user', content: 'hi' }] }),
      })
    ).json();
    assert.equal(answer.choices[0].message.content, said, `${id} reaches its own computer`);
    assert.equal(chats(target), 1);
    assert.equal(chats(spare), before, `${id} reaches no other computer`);
  }
});

test("one person's two lends of one model id are both listed as serve routes them", async (t) => {
  const first = await modelLend({ id: 'coder', reply: 'first' });
  const second = await modelLend({ id: 'coder', reply: 'second' });
  const record = await group([
    {
      group: 'g',
      key: 'aa'.repeat(32),
      name: 'ana-one',
      person: 'ana',
      origin: first.origin,
      kind: 'x',
      limit: null,
      using: 0,
    },
    {
      group: 'g',
      key: 'aa'.repeat(32),
      name: 'ana-two',
      person: 'ana',
      origin: second.origin,
      kind: 'x',
      limit: null,
      using: 0,
    },
  ]);
  const at = await pantry({ record: record.client });
  t.after(() => Promise.all([first.close(), second.close(), record.close(), at.close()]));

  const listed = (await list({ record: record.client })).lends.flatMap((l) =>
    l.models.map((m) => m.as),
  );
  const served = (await (await fetch(`${at.url}/v1/models`)).json()).data.map((m) => m.id);
  assert.deepEqual(listed, ['ana/coder', 'ana/ana-two/coder']);
  assert.deepEqual(served, listed, 'list shows the ids serve routes by');

  for (const [id, said] of [
    ['ana/coder', 'first'],
    ['ana/ana-two/coder', 'second'],
  ]) {
    const answer = await (
      await fetch(`${at.url}/v1/chat/completions`, {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ model: id, messages: [{ role: 'user', content: 'hi' }] }),
      })
    ).json();
    assert.equal(answer.choices[0].message.content, said, `${id} reaches its own lend`);
  }
});

// (0)(iii): discovery is kept for a short time, named once, its age said in
// list and in each error, so an asleep friend does not cost every message a
// dial (crates/svrngs-node/src/dial.rs:30).
test('discovery is kept for a short time and its age is said', async (t) => {
  let clock = 1000;
  const now = () => clock;
  const ana = await modelLend({ id: 'coder' });
  const record = await group([
    {
      group: 'g',
      key: 'k',
      name: 'ana-coder',
      person: 'ana',
      origin: ana.origin,
      kind: 'x',
      limit: null,
      using: 0,
    },
  ]);
  const at = await pantry({ record: record.client, clock: now });
  t.after(() => Promise.all([ana.close(), record.close(), at.close()]));

  const probes = () => ana.requests.filter((r) => r.path === '/v1/models').length;
  await fetch(`${at.url}/v1/models`);
  assert.equal(probes(), 1);
  await fetch(`${at.url}/v1/models`);
  assert.equal(probes(), 1, 'the second request does not dial again');

  clock += 1000;
  await fetch(`${at.url}/v1/models`);
  assert.equal(probes(), 1, 'still inside the time it is kept');
  const seen = await list({ record: record.client, clock: now });
  assert.match(await formatList(seen), /looked 1s ago/);

  clock += FOUND_FOR;
  await fetch(`${at.url}/v1/models`);
  assert.equal(probes(), 2, 'older than FOUND_FOR, it is asked again');
});

// models-fresh (a): one friend asleep costs one ask of the record, not one
// per message. The record's `/v1/lends` is where an asleep friend's dial is
// waited on (`crates/svrngs-node/src/node.rs:109`), so the stand-in record
// holds every answer after its first until it is released; a request
// between refreshes that asked it again would wait on it, and loses its race
// to that ask.
test('a lender asleep costs one ask of the record, not every message', async (t) => {
  let clock = 1000;
  const now = () => clock;
  let waited;
  const askedAgain = new Promise((resolve) => (waited = resolve));
  let release;
  const released = new Promise((resolve) => (release = resolve));
  const held = (n) => {
    if (n === 1) return undefined;
    waited(`the record was asked again (ask ${n}), and the request waited on it`);
    return released;
  };
  /** What `asking` answered, refused if the record was asked again first. */
  const unwaited = async (asking) => {
    const out = await Promise.race([asking, askedAgain]);
    assert.equal(typeof out, 'object', out);
    return out;
  };
  const ana = await standin(async () => {});
  const sam = await modelLend({ id: 'voice' });
  const record = await group(
    [
      {
        group: 'g',
        key: 'sam-key',
        name: 'sam-voice',
        person: 'sam',
        origin: sam.origin,
        kind: 'x',
        limit: null,
        using: 0,
      },
    ],
    { unanswered: ['ana'] },
    { held },
  );
  const at = await pantry({ record: record.client, clock: now });
  t.after(() => Promise.all([ana.close(), sam.close(), record.close(), at.close()]));

  const lendsAsked = () => record.requests.filter((r) => r.path.startsWith('/v1/lends')).length;
  const chat = async () => {
    const answer = await fetch(`${at.url}/v1/chat/completions`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ model: 'sam/voice', messages: [{ role: 'user', content: 'hi' }] }),
    });
    return { status: answer.status, body: await answer.text() };
  };

  const first = await chat();
  assert.equal(first.status, 200);
  assert.equal(lendsAsked(), 1, 'the first request asks the record');

  for (let i = 0; i < 3; i += 1) {
    clock += FOUND_FOR + 1000;
    const again = await unwaited(chat());
    assert.equal(again.status, 200, `request ${i + 2}`);
  }
  assert.equal(lendsAsked(), 1, 'the record is asked once while its answer is kept');

  clock += 1000;
  const asleep = await unwaited(
    fetch(`${at.url}/v1/chat/completions`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ model: 'ana/whisper-1', messages: [{ role: 'user', content: 'hi' }] }),
    }),
  );
  const asleepBody = await asleep.text();
  assert.equal(asleep.status, 503, 'the asleep lender is named, never answered by another');
  assert.match(asleepBody, /ana/);
  assert.match(asleepBody, /asleep|did not answer/);
  assert.match(asleepBody, /looked \d+s ago/, 'the refusal says the age of what it used');
  assert.equal(
    lendsAsked(),
    1,
    'the asleep lender is kept too, so asking for it asks nothing again',
  );

  clock = 1000 + LENDS_FOR;
  release();
  const older = await chat();
  assert.equal(older.status, 200);
  assert.equal(lendsAsked(), 2, 'the record is asked again once its answer outlives its time');
});

// (0)(iv): the door decides limits. The pantry keeps no `using` check and
// passes the door's JSON refusal and its refusal header back unchanged
// (crates/svrngs-node/src/door.rs:254-268; AGENTS.md 8, 12).
test('the door decides limits: its refusal and header pass through unchanged', async (t) => {
  const door = await standin((req, res) => {
    if (req.url === '/v1/models')
      return json(res, 200, { object: 'list', data: [{ id: 'strong', object: 'model' }] });
    if (req.url === '/v1/chat/completions') {
      const refusal = { error: 'sam-strong is full (1 of 1)', kind: 'full' };
      res.writeHead(429, { 'content-type': 'application/json', 'x-svrngs-refused': 'full' });
      return res.end(JSON.stringify(refusal));
    }
    return json(res, 404, { error: 'not me' });
  });
  const record = await group([
    {
      group: 'g',
      key: 'k',
      name: 'sam-strong',
      person: 'sam',
      origin: door.origin,
      kind: 'x',
      limit: 1,
      using: 1,
    },
  ]);
  const at = await pantry({ record: record.client });
  t.after(() => Promise.all([door.close(), record.close(), at.close()]));

  const refused = await fetch(`${at.url}/v1/chat/completions`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ model: 'sam/strong', messages: [{ role: 'user', content: 'hi' }] }),
  });
  assert.equal(refused.status, 429);
  assert.equal(refused.headers.get('x-svrngs-refused'), 'full');
  assert.deepEqual(await refused.json(), { error: 'sam-strong is full (1 of 1)', kind: 'full' });
  assert.equal(
    door.requests.filter((r) => r.path === '/v1/chat/completions').length,
    1,
    'the pantry did not preempt the door',
  );
});

// (0)(v): glassbox. With PANTRY_LOG=debug every probe and its answer, every
// route, and every skip is written; a routed answer names whose computer and
// which lend (AGENTS.md 1).
test('PANTRY_LOG=debug writes each probe, route and skip, and the answer names both', async (t) => {
  const written = [];
  const was = process.stderr.write;
  const before = process.env.PANTRY_LOG;
  process.stderr.write = (chunk) => {
    written.push(String(chunk));
    return true;
  };
  process.env.PANTRY_LOG = 'debug';
  t.after(() => {
    process.stderr.write = was;
    if (before === undefined) delete process.env.PANTRY_LOG;
    else process.env.PANTRY_LOG = before;
  });

  const ana = await modelLend({ id: 'coder' });
  const cy = await silent();
  const record = await group([
    {
      group: 'g',
      key: 'k1',
      name: 'ana-coder',
      person: 'ana',
      origin: ana.origin,
      kind: 'x',
      limit: null,
      using: 0,
    },
    {
      group: 'g',
      key: 'k2',
      name: 'cy-odd',
      person: 'cy',
      origin: cy.origin,
      kind: 'x',
      limit: null,
      using: 0,
    },
  ]);
  const at = await pantry({ record: record.client });
  t.after(() => Promise.all([ana.close(), cy.close(), record.close(), at.close()]));

  await list({ record: record.client });
  const answer = await fetch(`${at.url}/v1/chat/completions`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ model: 'ana/coder', messages: [{ role: 'user', content: 'hi' }] }),
  });
  assert.equal(answer.headers.get('x-pantry-person'), 'ana');
  assert.equal(answer.headers.get('x-pantry-lend'), 'ana-coder');

  const said = written.join('');
  assert.match(said, /probed .*\/v1\/models/);
  assert.match(said, /ana-coder/);
  assert.match(said, /routed ana\/coder/);
  assert.match(said, /ana-coder/);
  assert.match(said, /skipped cy-odd/);
});

// (0)(vi): Authorization and Cookie are never forwarded to a friend's lend.
test("a client's Authorization and Cookie never reach a friend's lend", async (t) => {
  const ana = await modelLend({ id: 'coder' });
  const record = await group([
    {
      group: 'g',
      key: 'k',
      name: 'ana-coder',
      person: 'ana',
      origin: ana.origin,
      kind: 'x',
      limit: null,
      using: 0,
    },
  ]);
  const at = await pantry({ record: record.client });
  t.after(() => Promise.all([ana.close(), record.close(), at.close()]));

  await fetch(`${at.url}/v1/chat/completions`, {
    method: 'POST',
    headers: {
      'content-type': 'application/json',
      authorization: `Bearer ${CLIENT_KEY}`,
      cookie: 'svrngs=not-for-ana',
      'x-keep-me': 'yes',
    },
    body: JSON.stringify({ model: 'ana/coder', messages: [{ role: 'user', content: 'hi' }] }),
  });
  const heard = ana.requests.find((r) => r.path === '/v1/chat/completions');
  assert.equal(heard.headers.authorization, undefined);
  assert.equal(heard.headers.cookie, undefined);
  assert.equal(heard.headers['x-keep-me'], 'yes', 'everything else still passes');
});

/** A lend that answers no protocol the pantry asks by, only paths of its own. */
function pathLend() {
  return standin(async (req, res) => {
    if (req.url.startsWith('/v1/systemone') || req.url === '/health' || req.url === '/') {
      res.writeHead(req.url === '/health' ? 204 : 207, {
        'content-type': 'application/json',
        'x-lend-own': 'kept',
      });
      return res.end(req.url === '/health' ? undefined : JSON.stringify({ path: req.url }));
    }
    json(res, 404, { error: 'not me' });
  });
}

/** How many requests a lend was sent, the pantry's asks by protocol apart. */
const sent = (to) => to.requests.filter((r) => r.path !== '/v1/models' && r.path !== '/mcp').length;

const lend = (person, name, at, more = {}) => ({
  group: 'g',
  name,
  person,
  origin: at.origin,
  kind: 'x',
  limit: null,
  using: 0,
  ...more,
});

// What it found, as data: `list`'s own structure, on the address.
test('GET /pantry/lends is what list found, as data, behind the same key', async (t) => {
  const ana = await standin((req, res) =>
    req.url === '/v1/models'
      ? json(res, 200, {
          object: 'list',
          data: [{ id: 'painter', architecture: { output_modalities: ['image'] } }],
        })
      : json(res, 404, { error: 'not me' }),
  );
  const sam = await toolLend([{ name: 'whoami', annotations: { readOnlyHint: true } }]);
  const cy = await silent();
  const record = await group(
    [lend('ana', 'ana-painter', ana), lend('sam', 'sam-tools', sam), lend('cy', 'cy-odd', cy)],
    { unanswered: ['fay'] },
  );
  let now = 1_000_000;
  const clock = () => now;
  const at = await pantry({ record: record.client, clock });
  t.after(() => Promise.all([ana.close(), sam.close(), cy.close(), record.close(), at.close()]));

  const keyless = await wire(`${at.url}/pantry/lends`);
  assert.equal(keyless.status, 401, 'the same key as every other route');
  await keyless.body?.cancel();

  await (await fetch(`${at.url}/pantry/lends`)).body?.cancel();
  now += 2000;
  const answer = await fetch(`${at.url}/pantry/lends`);
  assert.equal(answer.status, 200);
  assert.match(answer.headers.get('content-type'), /^application\/json/);
  assert.equal(answer.headers.get('x-pantry-looked'), '2s');
  const found = await answer.json();
  assert.deepEqual(
    found,
    JSON.parse(JSON.stringify(await list({ record: record.client, clock }))),
    'the structure list returns, nothing added or dropped',
  );

  const by = Object.fromEntries(found.lends.map((l) => [l.handle, l]));
  assert.deepEqual(
    [by.ana.person, by.ana.group, by.ana.name, by.ana.protocol],
    ['ana', 'g', 'ana-painter', 'model'],
  );
  assert.equal(by.ana.models[0].as, 'ana/painter');
  assert.deepEqual(
    by.ana.models[0].architecture,
    { output_modalities: ['image'] },
    "the server's own model fields",
  );
  assert.equal(by.ana.looked, 2, 'when it last answered');
  assert.deepEqual(
    by.sam.tools.map((x) => [x.name, x.effect]),
    [['whoami', 'read-only']],
  );
  assert.equal(by.cy.protocol, 'neither');
  assert.match(by.cy.why, /\/v1\/models/);
  assert.deepEqual(found.unlisted, [{ person: 'fay', why: 'asleep', group: 'g' }]);
});

// A route for a request that names no model: by its path, to that lend's path as is.
test('a request whose body names no model reaches the lend its path names, as is', async (t) => {
  const cy = await pathLend();
  const record = await group([lend('cy', 'megatron', cy)]);
  const at = await pantry({ record: record.client });
  t.after(() => Promise.all([cy.close(), record.close(), at.close()]));

  const asked = JSON.stringify({ state: { a: 1 }, files: [], questions: ['what next?'] });
  const answer = await fetch(`${at.url}/cy/megatron/v1/systemone?trace=1`, {
    method: 'POST',
    headers: {
      'content-type': 'application/json',
      cookie: 'mine=1',
      'x-svrngs-append': 'sign-this',
      'x-own': 'kept',
    },
    body: asked,
  });
  assert.equal(answer.status, 207, "the lend's own status");
  assert.equal(answer.headers.get('x-lend-own'), 'kept');
  assert.equal(answer.headers.get('x-pantry-person'), 'cy');
  assert.equal(answer.headers.get('x-pantry-lend'), 'megatron');
  assert.match(answer.headers.get('x-pantry-looked'), /^\d+s$/);
  assert.deepEqual(await answer.json(), { path: '/v1/systemone?trace=1' });

  assert.equal(cy.requests.length, 1, 'asked once, and never by a protocol first');
  const [seen] = cy.requests;
  assert.equal(seen.method, 'POST');
  assert.equal(seen.path, '/v1/systemone?trace=1');
  assert.equal(seen.body.toString(), asked, 'the body, byte for byte');
  assert.equal(seen.headers['x-own'], 'kept');
  assert.equal(seen.headers.cookie, undefined);
  assert.equal(seen.headers['x-svrngs-append'], undefined);
  assert.notEqual(
    seen.headers.authorization,
    `Bearer ${CLIENT_KEY}`,
    "the pantry's key stays here",
  );

  const health = await fetch(`${at.url}/cy/megatron/health`);
  assert.equal(health.status, 204);
  assert.deepEqual([cy.requests[1].method, cy.requests[1].path], ['GET', '/health']);
  assert.equal(cy.requests[1].body.length, 0);

  await (await fetch(`${at.url}/cy/megatron`)).body?.cancel();
  assert.equal(cy.requests[2].path, '/', 'no path after the lend is its root');
  await (await fetch(`${at.url}/cy/megatron?x=1`)).body?.cancel();
  assert.equal(cy.requests[3].path, '/?x=1');
});

test('a path that names no one lend is refused with what would be right, and reaches nobody', async (t) => {
  const first = await pathLend();
  const second = await pathLend();
  const ana = await pathLend();
  const record = await group(
    [
      lend('sam', 'megatron', first, { key: 'aa'.repeat(32) }),
      lend('sam', 'megatron', second, { key: 'bb'.repeat(32) }),
      lend('ana', 'coder', ana),
      lend('ana', 'images', ana),
    ],
    { unanswered: ['fay'] },
  );
  const at = await pantry({ record: record.client });
  t.after(() =>
    Promise.all([first.close(), second.close(), ana.close(), record.close(), at.close()]),
  );
  const ask = async (path) => {
    const res = await fetch(`${at.url}${path}`, { method: 'POST', body: '{"questions":[]}' });
    return [res.status, await res.json()];
  };

  // Two people of one name: the bare name is refused with both handles,
  // and each handle reaches its own computer.
  const [twice, both] = await ask('/sam/megatron/v1/systemone');
  assert.equal(twice, 409);
  assert.match(both.error, /2 people in your groups are called sam/);
  assert.equal(both.handles.length, 2);
  for (const handle of both.handles) assert.match(both.error, new RegExp(handle));
  assert.equal(sent(first) + sent(second), 0, 'neither is guessed at');
  const byHandle = Object.fromEntries(
    (await list({ record: record.client })).lends.map((l) => [l.origin, l.handle]),
  );
  assert.equal((await ask(`/${byHandle[first.origin]}/megatron/v1/systemone`))[0], 207);
  assert.deepEqual([sent(first), sent(second)], [1, 0]);
  assert.equal((await ask(`/${byHandle[second.origin]}/megatron/v1/systemone`))[0], 207);
  assert.deepEqual([sent(first), sent(second)], [1, 1]);

  // A lend that person does not lend: their lends are named.
  const [missing, none] = await ask('/ana/megatron/v1/systemone');
  assert.equal(missing, 404);
  assert.match(none.error, /ana lends nothing called megatron/);
  assert.deepEqual(none.lends, ['coder', 'images']);

  // The second segment is the lend's whole name, never part of a path.
  assert.equal((await ask('/ana/v1/systemone'))[0], 404);
  assert.equal((await ask('/ana/coder%2Fv1/systemone'))[0], 404);

  // A person whose computer did not answer is named with why.
  const [asleep, fay] = await ask('/fay/megatron/v1/systemone');
  assert.equal(asleep, 503);
  assert.match(fay.error, /fay's computer did not answer \(asleep\)/);

  // A path that names nobody the record holds, and no model: both forms are said.
  const [unknown, neither] = await ask('/v1/systemone');
  assert.equal(unknown, 400);
  assert.match(neither.error, /names its model in its body, or its lend by its path/);
  assert.match(neither.error, /\/<person>\/<lend>\/<path>/);

  // The rest of the path stays at the lend.
  const [away, why] = await ask('/ana/coder//elsewhere.example/v1');
  assert.equal(away, 400);
  assert.match(why.error, /never another authority/);
  assert.equal(sent(ana), 0, 'nothing refused reached a lend');
});

test('a body that names a model is routed by it, whatever its path', async (t) => {
  // A person and a lend named as an API path's first two segments take no
  // request that names its model: the body decides, never a friend's name.
  const v1 = await pathLend();
  const ana = await modelLend({ id: 'coder', reply: 'from ana' });
  const record = await group([lend('v1', 'chat', v1), lend('ana', 'ana-coder', ana)]);
  const at = await pantry({ record: record.client });
  t.after(() => Promise.all([v1.close(), ana.close(), record.close(), at.close()]));

  const answer = await (
    await fetch(`${at.url}/v1/chat/completions`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ model: 'ana/coder', messages: [{ role: 'user', content: 'hi' }] }),
    })
  ).json();
  assert.equal(answer.choices[0].message.content, 'from ana');
  assert.equal(sent(v1), 0, "v1's lend was sent no chat");
});

// MCP's Streamable HTTP transport by the path route, `/<person>/<lend>/mcp`:
// the pantry carries a session as it carries any request that names no
// model, and reads none of it.

const ACCEPT = 'application/json, text/event-stream';
const INITIALIZE = {
  jsonrpc: '2.0',
  id: 'init-1',
  method: 'initialize',
  // A `model` inside a message is not a body that names one: only its top level routes.
  params: { protocolVersion: SESSION['mcp-protocol-version'], capabilities: {}, model: 'x/y' },
};

/** Sam lending a stand-in MCP server as `tools`, and a client's POST to it by path. */
async function mcpByPath(t) {
  const sam = await toolLend([{ name: 'slow' }]);
  const record = await group([lend('sam', 'tools', sam)]);
  const at = await pantry({ record: record.client });
  t.after(() => Promise.all([sam.close(), record.close(), at.close()]));
  const url = `${at.url}/sam/tools/mcp`;
  const post = (message, headers = {}) =>
    fetch(url, {
      method: 'POST',
      headers: { accept: ACCEPT, 'content-type': 'application/json', ...headers },
      body: typeof message === 'string' ? message : JSON.stringify(message),
    });
  return { sam, record, url, post };
}

/** An event stream's messages, one at a time, however its chunks were cut; null at its end. */
function eventsOf(answer) {
  const reader = answer.body.getReader();
  let kept = '';
  return async () => {
    for (;;) {
      const cut = kept.indexOf('\n\n');
      if (cut >= 0) {
        const data = /^data: (.*)$/m.exec(kept.slice(0, cut))[1];
        kept = kept.slice(cut + 2);
        return JSON.parse(data);
      }
      const { value, done } = await reader.read();
      if (done) return null;
      kept += Buffer.from(value).toString();
    }
  };
}

test('an MCP session opened by path: its id reaches the client, and its headers the lend', async (t) => {
  const { sam, post } = await mcpByPath(t);

  const opened = await post(INITIALIZE);
  assert.equal(opened.status, 200);
  const id = opened.headers.get('mcp-session-id');
  assert.equal(id, SESSION['mcp-session-id'], "the lend's session id reaches the client");
  assert.equal((await opened.json()).id, 'init-1');
  assert.equal(opened.headers.get('x-pantry-lend'), 'tools');

  const session = { 'mcp-session-id': id, 'mcp-protocol-version': SESSION['mcp-protocol-version'] };
  const ready = await post({ jsonrpc: '2.0', method: 'notifications/initialized' }, session);
  assert.equal(ready.status, 202);
  assert.equal(await ready.text(), '');
  const listed = await post({ jsonrpc: '2.0', id: 2, method: 'tools/list', params: {} }, session);
  assert.equal(listed.status, 200);
  assert.deepEqual((await listed.json()).result.tools, [{ name: 'slow' }]);

  assert.equal(sam.requests.length, 3, 'asked once each, and never by a protocol first');
  for (const seen of sam.requests.slice(1)) {
    assert.equal(seen.headers['mcp-session-id'], id, "the client's session id reaches the lend");
    assert.equal(seen.headers['mcp-protocol-version'], SESSION['mcp-protocol-version']);
    assert.equal(seen.headers.accept, ACCEPT);
  }
});

test('an MCP message crosses by path as it was sent, and the pantry key stays here', async (t) => {
  const { sam, post } = await mcpByPath(t);

  // Spaced as no JSON.stringify writes it, so a body parsed and written again differs.
  const asked = JSON.stringify(INITIALIZE, null, 3);
  const opened = await post(asked, { authorization: `Bearer ${CLIENT_KEY}` });
  assert.equal(opened.status, 200, await opened.text());

  const [seen] = sam.requests;
  assert.equal(seen.path, '/mcp');
  assert.equal(seen.body.toString(), asked, 'the body, byte for byte');
  assert.equal(seen.headers.authorization, undefined);
  assert.ok(!JSON.stringify(seen.headers).includes(CLIENT_KEY), 'the key is in no header');
});

// A pantry that buffered would hold the first event until the lend sent its
// last, and the lend writes each event only once the test, holding the one
// before, releases it: a wait nothing ends, cut as the streamed answer's above is.
test("a tool call's event stream reaches the client event by event", async (t) => {
  const { sam, post } = await mcpByPath(t);

  const call = { jsonrpc: '2.0', id: 7, method: 'tools/call', params: { name: 'slow' } };
  const answer = await post(call, SESSION);
  assert.equal(answer.status, 200);
  assert.match(answer.headers.get('content-type'), /^text\/event-stream/);
  const [seen] = sam.requests;
  const next = eventsOf(answer);

  for (const n of [1, 2]) {
    assert.equal((await next()).params.progress, n);
    assert.equal(seen.written, n, `event ${n} arrived before the lend wrote the next`);
    seen.next();
  }
  const result = await next();
  assert.deepEqual([result.id, result.result.content[0].text], [7, 'done']);
  assert.equal(await next(), null, 'the stream ends as the lend ends it');
});

test('GET opens a stream from the lend and DELETE ends the session, each carried as it is', async (t) => {
  const { sam, url } = await mcpByPath(t);

  const stream = await fetch(url, {
    headers: { ...SESSION, accept: 'text/event-stream', 'last-event-id': 'ev-41' },
  });
  assert.equal(stream.status, 200);
  assert.match(stream.headers.get('content-type'), /^text\/event-stream/);
  const [opened] = sam.requests;
  assert.deepEqual([opened.method, opened.path, opened.body.length], ['GET', '/mcp', 0]);
  assert.equal(opened.headers['mcp-session-id'], SESSION['mcp-session-id']);
  assert.equal(opened.headers['last-event-id'], 'ev-41');
  const next = eventsOf(stream);
  opened.push({ jsonrpc: '2.0', method: 'notifications/tools/list_changed' });
  assert.equal((await next()).method, 'notifications/tools/list_changed');

  const ended = await fetch(url, { method: 'DELETE', headers: SESSION });
  const closed = sam.requests[1];
  assert.deepEqual([closed.method, closed.path, closed.body.length], ['DELETE', '/mcp', 0]);
  assert.equal(closed.headers['mcp-session-id'], SESSION['mcp-session-id']);
  assert.equal(ended.status, 200);
  assert.equal(await ended.text(), '');
  assert.equal(await next(), null, 'the stream the lend ended ends at the client');
});

// A client that frames its body in chunks says so in Transfer-Encoding. The
// pantry sends the body it collected whole, under a Content-Length, and that
// header carried beside it is a request svrngs refuses before any lend.
test('a body that arrived chunked is carried whole, under one length', async (t) => {
  const { sam, post } = await mcpByPath(t);

  const opened = await post(INITIALIZE, { 'transfer-encoding': 'chunked' });
  assert.equal(opened.status, 200);
  const [seen] = sam.requests;
  assert.equal(seen.headers['transfer-encoding'], undefined);
  assert.equal(seen.headers['content-length'], String(seen.body.length));
  assert.equal(seen.body.toString(), JSON.stringify(INITIALIZE));
});

/** The pantry's handler on node's own http.Server, each connection a stream
 * pair in memory (standin.mjs's `wire`) and no listener: node's response, which
 * keeps its head until it has a byte of body or is flushed, and closes when
 * its connection does. in-process.mjs's stand-in for a response does neither.
 * `ask(path, init)` is the request, sent; `once(request, 'response')` its head. */
function onNode({ record }) {
  const connect = inMemory(http.createServer(handler({ record, access: CLIENT_KEY })));
  return (path, { method = 'GET', headers = {}, body } = {}) =>
    http
      .request({
        createConnection: connect,
        path,
        method,
        headers: { authorization: `Bearer ${CLIENT_KEY}`, ...headers },
      })
      .end(body);
}

// The stream an MCP client opens by GET has no first byte until the lend has
// something to say, and a client waits for its head before it goes on. The
// lend here sends its first event only when the test, holding the head, asks
// it to, so a pantry that kept the head for a first byte leaves both waiting:
// a wait nothing ends, cut as the streamed answer's above is.
test("a stream's head reaches the client before the lend has sent an event", async (t) => {
  const { sam, record } = await mcpByPath(t);
  const ask = onNode({ record: record.client });

  const stream = ask('/sam/tools/mcp', { headers: { ...SESSION, accept: 'text/event-stream' } });
  const [head] = await once(stream, 'response');
  const [seen] = sam.requests;
  assert.equal(head.statusCode, 200);
  assert.match(head.headers['content-type'], /^text\/event-stream/);
  assert.equal(seen.pushed, 0, 'the head is here, and the lend has sent no event');

  seen.push({ jsonrpc: '2.0', method: 'notifications/tools/list_changed' });
  assert.match(String((await once(head, 'data'))[0]), /list_changed/);
  // Ended by the lend, so no caller is left to go once this test is over.
  seen.end();
  await once(stream, 'close');
});

// A caller that gives up closes its connection, and says nothing to the
// lend. Each lend here settles `closed` when its own answer's connection
// closes, so a pantry that only stopped carrying leaves the test waiting on
// it: a wait nothing ends, cut as above. An answer carried to its end closes
// the caller's connection too, and so does one the lend breaks off: neither
// is a caller gone.
test('a caller gone ends the ask of the lend, before its answer and in the middle of one', async (t) => {
  const written = [];
  const was = process.stderr.write;
  const before = process.env.PANTRY_LOG;
  process.stderr.write = (chunk) => {
    written.push(String(chunk));
    return true;
  };
  process.env.PANTRY_LOG = 'debug';
  t.after(() => {
    process.stderr.write = was;
    if (before === undefined) delete process.env.PANTRY_LOG;
    else process.env.PANTRY_LOG = before;
  });
  const gone = () => written.join('').match(/caller gone .*/g) ?? [];

  let arrived;
  const asked = new Promise((resolve) => (arrived = resolve));
  // A lend that takes its time: asked, it answers nothing.
  const slow = await standin((req, res, seen) => {
    seen.closed = new Promise((resolve) => res.on('close', resolve));
    arrived(seen);
  });
  const tools = await toolLend([{ name: 'slow' }]);
  // A lend whose answer breaks off after its first bytes, when the test says.
  const frail = await standin((req, res, seen) => {
    seen.breakOff = () => res.destroy();
    res.writeHead(200, { 'content-type': 'text/event-stream' });
    res.write('data: first\n\n');
  });
  const record = await group([
    lend('sam', 'slow', slow),
    lend('sam', 'tools', tools),
    lend('sam', 'frail', frail),
  ]);
  t.after(() => Promise.all([slow.close(), tools.close(), frail.close(), record.close()]));
  const ask = onNode({ record: record.client });
  const json = { accept: ACCEPT, 'content-type': 'application/json' };

  // Gone while the lend has yet to answer. A request ended with no answer says so as an error.
  const waiting = ask('/sam/slow/v1/anything', { method: 'POST', headers: json, body: '{}' });
  waiting.on('error', () => {});
  const unanswered = await asked;
  waiting.destroy();
  await unanswered.closed;
  assert.deepEqual(gone(), ['caller gone sam/slow/v1/anything → ended the ask of sam slow']);

  // Gone with the first of a tool call's three events in hand.
  const call = { jsonrpc: '2.0', id: 7, method: 'tools/call', params: { name: 'slow' } };
  const calling = ask('/sam/tools/mcp', {
    method: 'POST',
    headers: { ...json, ...SESSION },
    body: JSON.stringify(call),
  });
  const [answer] = await once(calling, 'response');
  assert.match(String((await once(answer, 'data'))[0]), /"progress":1/);
  calling.destroy();
  await tools.requests[0].closed;
  assert.equal(tools.requests[0].written, 1, 'the lend was not left to write the rest');
  assert.equal(gone().length, 2);
  assert.match(gone()[1], /^caller gone sam\/tools\/mcp → ended the ask of sam tools$/);

  // An answer carried to its end: the caller's connection closes, and no one is said gone.
  const whole = ask('/sam/tools/mcp', { headers: json });
  const [refusal] = await once(whole, 'response');
  assert.equal(refusal.statusCode, 404, "the lend's own refusal of an ask with no session");
  refusal.resume();
  await once(whole, 'close');
  assert.equal(gone().length, 2, 'an answer that ended is not a caller gone');

  // An answer the lend broke off: the pantry ends the caller's, and no one is said gone.
  const cut = ask('/sam/frail/v1/anything', { headers: json });
  cut.on('error', () => {});
  const [partial] = await once(cut, 'response');
  partial.on('error', () => {});
  assert.match(String((await once(partial, 'data'))[0]), /first/);
  frail.requests[0].breakOff();
  await once(cut, 'close');
  assert.equal(gone().length, 2, 'an answer the lend broke off is not a caller gone');
});

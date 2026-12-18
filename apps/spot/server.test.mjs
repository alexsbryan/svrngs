// What Spot's server does with a chat, against a stand-in provider and a
// stand-in svrngs: the request each person's door would carry is sent as
// the door sends it (x-svrngs-key, x-svrngs-person, the lender's key as
// authorization). That the door adds the key in place of a friend's and
// never lets it back is svrngs's: crates/svrngs-node/tests/home.rs
// `a_header_the_door_adds_is_given_on_the_home_page`.
//
// Plants, each watched failing in server.mjs, then put back: named in the
// commit that brought these laws.

import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import http from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { makeChatGPTAuth, makeClaudeAuth } from './auth.mjs';
import { openLedger, reportJournal } from './ledger.mjs';
import { check, endOf, start as listen } from './server.mjs';
import { promptBound } from './wire.mjs';

// The lend on a free port, closed when its test ends, passed or failed.
async function start(t, options) {
  const lend = await listen({ port: 0, ...options });
  t.after(() => lend.server.close() && lend.server.closeAllConnections());
  return lend;
}

// A provider: what it was sent, and a streamed or whole answer with usage.
async function provider(t) {
  const seen = [];
  const server = http.createServer(async (req, res) => {
    let body = '';
    for await (const c of req) body += c;
    seen.push({ url: req.url, headers: req.headers, body: JSON.parse(body) });
    if (JSON.parse(body).stream) {
      res.writeHead(200, { 'content-type': 'text/event-stream' });
      res.write(`data: ${JSON.stringify({ choices: [{ delta: { content: 'hi' } }] })}\n\n`);
      res.write(`data: ${JSON.stringify({ choices: [], usage: { total_tokens: 7 } })}\n\n`);
      return res.end('data: [DONE]\n\n');
    }
    res.writeHead(200, { 'content-type': 'application/json' });
    res.end(
      JSON.stringify({ choices: [{ message: { content: 'ok' } }], usage: { total_tokens: 5 } }),
    );
  });
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  t.after(() => server.close() && server.closeAllConnections());
  return { seen, url: `http://127.0.0.1:${server.address().port}/v1/openai`, server };
}

// A request as svrngs's door carries it to the lend: as `who`, with the key.
const as = (who, key = `key-of-${who}`) => ({
  'x-svrngs-key': key,
  'x-svrngs-person': who,
  authorization: 'Bearer lenders-key',
  cookie: 'a=1',
  'x-svrngs-device': 'phone',
});
async function ask(lend, method, path, headers = {}, body) {
  const r = await fetch(`http://127.0.0.1:${lend.port}${path}`, {
    method,
    headers: { 'content-type': 'application/json', ...headers },
    body: body && JSON.stringify(body),
  });
  return { status: r.status, text: await r.text() };
}
const chat = (model, more = {}) => ({
  model,
  messages: [{ role: 'user', content: 'hi' }],
  ...more,
});
const settled = () => new Promise((done) => setTimeout(done, 50));

test('a chat goes to the provider as its model, with the key and nothing of the person', async (t) => {
  const p = await provider(t);
  const lend = await start(t, { provider: p.url, models: new Map([['flash', 'org/Flash-1']]) });
  const r = await ask(lend, 'POST', '/v1/chat/completions', as('bo'), chat('flash'));
  assert.equal(r.status, 200, r.text);
  assert.equal(JSON.parse(r.text).choices[0].message.content, 'ok');
  const [sent] = p.seen;
  assert.equal(sent.url, '/v1/openai/chat/completions');
  assert.equal(sent.body.model, 'org/Flash-1');
  assert.equal(sent.headers.authorization, 'Bearer lenders-key');
  const named = Object.keys(sent.headers).filter((h) => /svrngs|cookie/.test(h));
  assert.deepEqual(named, [], 'no x-svrngs-* and no cookie reach the provider');
});

test('tokens are counted per person by the door’s key, two of one name apart, a stream’s too', async (t) => {
  const p = await provider(t);
  const lend = await start(t, { provider: p.url, models: new Map([['flash', 'org/Flash-1']]) });
  await ask(lend, 'POST', '/v1/chat/completions', as('sam', 'k1'), chat('flash'));
  await ask(lend, 'POST', '/v1/chat/completions', as('sam', 'k2'), chat('flash', { stream: true }));
  await settled();
  assert.equal(
    p.seen[1].body.stream_options.include_usage,
    true,
    'a stream is asked for its usage',
  );
  assert.deepEqual(Object.fromEntries(lend.used), {
    k1: { name: 'sam', tokens: 5 },
    k2: { name: 'sam', tokens: 7 },
  });
  const mine = JSON.parse((await ask(lend, 'GET', '/spot.json', as('sam', 'k2'))).text);
  assert.equal(mine.yours, 7);
  assert.equal(mine.spent, 12);
});

test('each refusal is said, and the provider is never asked', async (t) => {
  const p = await provider(t);
  const lend = await start(t, { provider: p.url, models: new Map([['flash', 'org/Flash-1']]) });
  const { authorization, ...noKey } = as('bo');
  const { 'x-svrngs-key': _, ...notThrough } = as('bo');
  for (const [headers, method, path, body, status] of [
    [noKey, 'POST', '/v1/chat/completions', chat('flash'), 401],
    [notThrough, 'POST', '/v1/chat/completions', chat('flash'), 401],
    [as('bo'), 'POST', '/v1/chat/completions', chat('org/Flash-1'), 400],
    [as('bo'), 'POST', '/v1/embeddings', chat('flash'), 404],
    [as('bo'), 'GET', '/slots', undefined, 404],
  ]) {
    const r = await ask(lend, method, path, headers, body);
    assert.equal(r.status, status, `${method} ${path}: ${r.text}`);
    assert.equal(JSON.parse(r.text).error.type, 'spot_refused');
  }
  assert.equal(p.seen.length, 0);
});

test('past its end, or its budget spent, a chat is refused and the page says why', async (t) => {
  const p = await provider(t);
  const ended = await start(t, {
    provider: p.url,
    models: new Map([['flash', 'org/Flash-1']]),
    until: new Date(Date.now() - 1000),
  });
  assert.equal(
    (await ask(ended, 'POST', '/v1/chat/completions', as('bo'), chat('flash'))).status,
    403,
  );
  const lend = await start(t, {
    provider: p.url,
    models: new Map([['flash', 'org/Flash-1']]),
    budget: 5,
  });
  assert.equal(
    (await ask(lend, 'POST', '/v1/chat/completions', as('bo'), chat('flash'))).status,
    200,
  );
  await settled();
  const r = await ask(lend, 'POST', '/v1/chat/completions', as('cy'), chat('flash'));
  assert.equal(r.status, 403, r.text);
  assert.match(
    JSON.parse((await ask(lend, 'GET', '/spot.json', as('cy'))).text).ended,
    /5 tokens are spent/,
  );
  assert.equal(p.seen.length, 1);
});

// Spot is an app that runs: it asks svrngs nothing, so its page names the
// models lent and nobody's account (home page lines already say whose).
// Planted, watched failing: spot.json's `lender`, and /v1/models owned by a name.
test('the page lists what is lent, and names nobody', async (t) => {
  const p = await provider(t);
  const models = new Map([
    ['flash', 'org/Flash-1'],
    ['pro', 'org/Pro-2'],
  ]);
  const lend = await start(t, { provider: p.url, models });
  const said = JSON.parse((await ask(lend, 'GET', '/spot.json', as('bo'))).text);
  assert.equal('lender' in said, false, JSON.stringify(said));
  assert.deepEqual(said.models, ['flash', 'pro']);
  assert.equal(said.provider, '127.0.0.1');
  const listed = JSON.parse((await ask(lend, 'GET', '/v1/models', as('bo'))).text);
  assert.deepEqual(
    listed.data.map((m) => [m.id, m.owned_by]),
    [
      ['flash', 'spot'],
      ['pro', 'spot'],
    ],
  );
  const page = await ask(lend, 'GET', '/', as('bo'));
  assert.equal(page.status, 200);
  assert.match(page.text, /<script type="module" src="page.js">/);
});

test('--until HH:MM is its next time; a time gone is refused', () => {
  const now = new Date(2026, 10, 17, 23, 0);
  assert.equal(endOf('02:00', now).getTime(), new Date(2026, 10, 18, 2, 0).getTime());
  assert.equal(endOf('23:30', now).getTime(), new Date(2026, 10, 17, 23, 30).getTime());
  assert.equal(endOf(null, now), null);
  assert.throws(() => endOf('2026-11-01T02:00', now), /a time to come/);
  assert.throws(() => endOf('2am', now), /a time to come/);
});

// ---- metered Spot: terms, ledger, and the three upstreams ----

const temp = (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'spot-test-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  return dir;
};
const jwt = (claims) => `e30.${Buffer.from(JSON.stringify(claims)).toString('base64url')}.sig`;
const writeAuth = (dir, name, doc) => {
  const path = join(dir, name);
  writeFileSync(path, `${JSON.stringify(doc)}\n`, { mode: 0o600 });
  return path;
};
const codexAuth = (
  dir,
  { access, refresh = 'rt_1', account = 'acct_1', client = 'client_1' } = {},
) => {
  const token =
    access ??
    jwt({
      exp: Math.floor(Date.now() / 1000) + 3600,
      'https://api.openai.com/auth': { chatgpt_account_id: account },
    });
  return writeAuth(dir, 'codex-auth.json', {
    auth_mode: 'chatgpt',
    tokens: {
      access_token: token,
      refresh_token: refresh,
      account_id: account,
      oauth_provenance: { client_id: client },
    },
    last_refresh: '',
  });
};
const claudeAuth = (dir, overrides = {}) =>
  writeAuth(dir, 'claude-auth.json', {
    claudeAiOauth: {
      accessToken: 'claude-access',
      refreshToken: 'claude-refresh',
      expiresAt: Date.now() + 3600_000,
      refreshTokenExpiresAt: Date.now() + 86400_000,
      scopes: ['user:inference'],
      subscriptionType: 'max',
      ...overrides,
    },
  });
const secretFile = (dir, value = 'lend-secret') => {
  const path = join(dir, 'secret');
  writeFileSync(path, `${value}\n`, { mode: 0o600 });
  return path;
};
const keyFile = (dir, value = 'sk-test') => {
  const path = join(dir, 'key');
  writeFileSync(path, `${value}\n`, { mode: 0o600 });
  return path;
};
const termsHeader = (terms) =>
  JSON.stringify({
    allowances: terms
      ? [
          {
            measure: { service: 'tokens' },
            per_person: terms.per,
            reset: 'explicit',
            ...(terms.period ? { period: terms.period } : {}),
          },
        ]
      : [],
    conditions: [],
  });
const door = (who, key, secret, terms, more = {}) => ({
  ...(key ? { 'x-svrngs-key': key } : {}),
  'x-svrngs-person': who,
  authorization: `Bearer ${readFileSync(secret, 'utf8').trim()}`,
  ...(terms === undefined ? {} : { 'x-svrngs-terms': termsHeader(terms) }),
  ...more,
});

async function openaiServer(t, respond) {
  const seen = [];
  const server = http.createServer(async (req, res) => {
    let raw = '';
    for await (const c of req) raw += c;
    const body = raw ? JSON.parse(raw) : null;
    seen.push({ url: req.url, headers: req.headers, body });
    if (respond) return respond(req, res, body, seen.length);
    if (body?.stream) {
      res.writeHead(200, { 'content-type': 'text/event-stream' });
      res.write(`data: ${JSON.stringify({ choices: [{ delta: { content: 'hi' } }] })}\n\n`);
      res.write(`data: ${JSON.stringify({ choices: [], usage: { total_tokens: 7 } })}\n\n`);
      return res.end('data: [DONE]\n\n');
    }
    res.writeHead(200, { 'content-type': 'application/json' });
    res.end(
      JSON.stringify({ choices: [{ message: { content: 'ok' } }], usage: { total_tokens: 5 } }),
    );
  });
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  t.after(() => server.close() && server.closeAllConnections());
  return { seen, url: `http://127.0.0.1:${server.address().port}/v1` };
}

async function chatgptServer(t, { events, status = 200 } = {}) {
  const calls = [];
  const server = http.createServer(async (req, res) => {
    let raw = '';
    for await (const c of req) raw += c;
    calls.push({ url: req.url, headers: req.headers, body: raw ? JSON.parse(raw) : {} });
    if (status !== 200) {
      res.writeHead(status, { 'content-type': 'application/json' });
      return res.end(JSON.stringify({ error: { message: 'upstream said no' } }));
    }
    res.writeHead(200, { 'content-type': 'text/event-stream' });
    const list = events ?? [
      { type: 'response.output_text.delta', delta: 'hel' },
      { type: 'response.output_text.delta', delta: 'lo' },
      {
        type: 'response.completed',
        response: {
          status: 'completed',
          usage: { input_tokens: 10, output_tokens: 5, total_tokens: 15 },
        },
      },
    ];
    for (const ev of list) res.write(`data: ${JSON.stringify(ev)}\n\n`);
    res.end();
  });
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  t.after(() => server.close() && server.closeAllConnections());
  return { calls, url: `http://127.0.0.1:${server.address().port}/codex` };
}

async function claudeServer(t, { events, json, status = 200 } = {}) {
  const calls = [];
  const server = http.createServer(async (req, res) => {
    let raw = '';
    for await (const c of req) raw += c;
    const body = raw ? JSON.parse(raw) : {};
    calls.push({ url: req.url, headers: req.headers, body });
    if (status !== 200) {
      res.writeHead(status, { 'content-type': 'application/json' });
      return res.end(
        JSON.stringify({ type: 'error', error: { type: 'authentication_error', message: 'no' } }),
      );
    }
    if (body.stream) {
      res.writeHead(200, { 'content-type': 'text/event-stream' });
      const list = events ?? [
        {
          type: 'message_start',
          message: { id: 'msg_1', usage: { input_tokens: 10, cache_read_input_tokens: 2 } },
        },
        { type: 'content_block_start', index: 0, content_block: { type: 'text', text: '' } },
        { type: 'content_block_delta', index: 0, delta: { type: 'text_delta', text: 'hi' } },
        { type: 'message_delta', delta: { stop_reason: 'end_turn' }, usage: { output_tokens: 5 } },
        { type: 'message_stop' },
      ];
      for (const ev of list) res.write(`data: ${JSON.stringify(ev)}\n\n`);
      return res.end();
    }
    res.writeHead(200, { 'content-type': 'application/json' });
    res.end(
      JSON.stringify(
        json ?? {
          id: 'msg_1',
          type: 'message',
          role: 'assistant',
          content: [{ type: 'text', text: 'hi' }],
          stop_reason: 'end_turn',
          usage: { input_tokens: 10, cache_read_input_tokens: 2, output_tokens: 5 },
        },
      ),
    );
  });
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  t.after(() => server.close() && server.closeAllConnections());
  return { calls, url: `http://127.0.0.1:${server.address().port}` };
}

test('metered Spot declares tokens, refuses without the door secret, and enforces per-person terms', async (t) => {
  const dir = temp(t);
  const secret = secretFile(dir);
  const p = await openaiServer(t);
  const lend = await start(t, {
    upstream: 'openai',
    provider: p.url,
    apiKeyFile: keyFile(dir),
    secret,
    journal: join(dir, 'tokens.jsonl'),
    models: new Map([['chat', 'org/model']]),
    budget: 20_000,
  });
  const says = await ask(lend, 'GET', '/svrngs.json');
  assert.equal(says.status, 200);
  assert.deepEqual(JSON.parse(says.text), { svrngs: { v: 1, counts: ['tokens'] } });
  const page = await fetch(`http://127.0.0.1:${lend.port}/`);
  assert.match(page.headers.get('link'), /svrngs\.json/);
  assert.equal(
    (await ask(lend, 'POST', '/v1/chat/completions', as('bo'), chat('chat'))).status,
    401,
  );
  assert.equal(
    (
      await ask(
        lend,
        'POST',
        '/v1/chat/completions',
        door('bo', 'k1', secret, undefined),
        chat('chat'),
      )
    ).status,
    403,
    'no token allowance set: fail closed',
  );
  assert.equal(
    (
      await ask(
        lend,
        'POST',
        '/v1/chat/completions',
        door('bo', null, secret, { per: 5000 }),
        chat('chat'),
      )
    ).status,
    403,
    'no person key: fail closed',
  );
  assert.equal(p.seen.length, 0);
  const r = await ask(
    lend,
    'POST',
    '/v1/chat/completions',
    door('bo', 'k1', secret, { per: 5000 }),
    chat('chat', { max_tokens: 50 }),
  );
  assert.equal(r.status, 200, r.text);
  assert.equal(JSON.parse(r.text).choices[0].message.content, 'ok');
  assert.equal(p.seen[0].body.model, 'org/model');
  assert.equal(p.seen[0].body.max_tokens, 50);
  assert.equal(p.seen[0].headers.authorization, 'Bearer sk-test');
  assert.equal(lend.used.get('k1').tokens, 5);
  const spot = JSON.parse(
    (await ask(lend, 'GET', '/spot.json', door('bo', 'k1', secret, { per: 5000 }))).text,
  );
  assert.equal(spot.allowance, 5000);
  assert.equal(spot.yours, 5);
  assert.equal(spot.yoursLeft, 4995);
  assert.equal(spot.budget, 20_000);
  assert.equal(spot.spent, 5);
  assert.equal(spot.budgetLeft, 19_995);
  assert.equal(spot.provider, '127.0.0.1');
});

test('per-person allowance is shared by one key, apart for another, and the global cap binds everyone', async (t) => {
  const dir = temp(t);
  const secret = secretFile(dir);
  const p = await openaiServer(t);
  const lend = await start(t, {
    upstream: 'openai',
    provider: p.url,
    apiKeyFile: keyFile(dir),
    secret,
    journal: join(dir, 'tokens.jsonl'),
    models: new Map([['chat', 'org/model']]),
    budget: 100_000,
  });
  const [one, two] = await Promise.all([
    ask(
      lend,
      'POST',
      '/v1/chat/completions',
      door('sam', 'k1', secret, { per: 5000 }),
      chat('chat', { max_tokens: 50 }),
    ),
    ask(
      lend,
      'POST',
      '/v1/chat/completions',
      door('sam', 'k1', secret, { per: 5000 }),
      chat('chat', { max_tokens: 50 }),
    ),
  ]);
  assert.deepEqual([one.status, two.status].sort(), [200, 429], `${one.text} ${two.text}`);
  assert.equal(p.seen.length, 1, 'the refused ask never reached the provider');
  await settled();
  const other = await ask(
    lend,
    'POST',
    '/v1/chat/completions',
    door('bo', 'k2', secret, { per: 5000 }),
    chat('chat', { max_tokens: 50 }),
  );
  assert.equal(other.status, 200, 'Bo has his own allowance');
  const spot = JSON.parse(
    (await ask(lend, 'GET', '/spot.json', door('sam', 'k1', secret, { per: 5000 }))).text,
  );
  assert.equal(spot.yours, 5);
  assert.equal(spot.spent, 10);

  const tight = await start(t, {
    upstream: 'openai',
    provider: p.url,
    apiKeyFile: keyFile(dir),
    secret,
    journal: join(dir, 'tight.jsonl'),
    models: new Map([['chat', 'org/model']]),
    budget: 4300,
  });
  const [a, b] = await Promise.all([
    ask(
      tight,
      'POST',
      '/v1/chat/completions',
      door('sam', 'k1', secret, { per: 5000 }),
      chat('chat', { max_tokens: 50 }),
    ),
    ask(
      tight,
      'POST',
      '/v1/chat/completions',
      door('bo', 'k2', secret, { per: 5000 }),
      chat('chat', { max_tokens: 50 }),
    ),
  ]);
  assert.deepEqual([a.status, b.status].sort(), [200, 429], 'the global cap binds across people');
  await settled();
  const again = await ask(
    tight,
    'POST',
    '/v1/chat/completions',
    door('bo', 'k2', secret, { per: 5000 }),
    chat('chat', { max_tokens: 50 }),
  );
  assert.equal(again.status, 200, 'after the first settles at 5, the other fits');
});

test('the ledger keeps spent and open holds across restarts, cuts a torn line, and refuses a bad journal', async (t) => {
  const dir = temp(t);
  const path = join(dir, 'ledger.jsonl');
  const ledger = openLedger(path);
  const first = ledger.reserve({ key: 'k1', period: 0, maximum: 100, personLimit: 150 });
  assert.equal(first.ok, true);
  const second = ledger.reserve({ key: 'k2', period: 0, maximum: 50, personLimit: 100 });
  assert.equal(second.ok, true);
  assert.equal(ledger.close(first.hold, 30), true);
  assert.equal(ledger.close(first.hold, 0), false, 'a second close frees nothing');
  ledger.end();
  const reopened = openLedger(path);
  assert.equal(reopened.personUsed('k1', 0), 30);
  assert.equal(reopened.globalUsed(), 80, 'the open hold counts at its maximum');
  assert.equal(
    reopened.reserve({ key: 'k1', period: 0, maximum: 121, personLimit: 150 }).ok,
    false,
  );
  const third = reopened.reserve({ key: 'k1', period: 0, maximum: 120, personLimit: 150 });
  assert.equal(third.ok, true);
  assert.equal(reopened.close(second.hold, 40), true);
  reopened.end();
  assert.equal(reportJournal(path).global.used, 190);
  const torn = readFileSync(path, 'utf8') + '{"hold":99,"key":"k1"';
  writeFileSync(path, torn);
  const cut = openLedger(path);
  assert.equal(cut.reserve({ key: 'k3', period: 0, maximum: 1, personLimit: 10 }).ok, true);
  cut.end();
  assert.match(readFileSync(path, 'utf8'), /\n$/);
  writeFileSync(path, `garbage\n${readFileSync(path, 'utf8')}`);
  assert.throws(() => openLedger(path), /not JSON|not a hold/);
});

test('a metered lend survives restart, an open hold counts at max, and a reset period starts fresh', async (t) => {
  const dir = temp(t);
  const secret = secretFile(dir);
  const p = await openaiServer(t);
  const base = {
    upstream: 'openai',
    provider: p.url,
    apiKeyFile: keyFile(dir),
    secret,
    journal: join(dir, 'tokens.jsonl'),
    models: new Map([['chat', 'org/model']]),
    budget: 10_000,
  };
  const first = await listen({ port: 0, ...base });
  const r = await ask(
    first,
    'POST',
    '/v1/chat/completions',
    door('sam', 'k1', secret, { per: 5000 }),
    chat('chat', { max_tokens: 50 }),
  );
  assert.equal(r.status, 200, r.text);
  first.server.close();
  first.server.closeAllConnections();
  first.ledger.end();
  const second = await listen({ port: 0, ...base });
  t.after(() => second.server.close() && second.server.closeAllConnections());
  let spot = JSON.parse(
    (await ask(second, 'GET', '/spot.json', door('sam', 'k1', secret, { per: 5000 }))).text,
  );
  assert.equal(spot.yours, 5);
  const again = await ask(
    second,
    'POST',
    '/v1/chat/completions',
    door('sam', 'k1', secret, { per: 5000 }),
    chat('chat', { max_tokens: 50 }),
  );
  assert.equal(again.status, 200, again.text);
  spot = JSON.parse(
    (await ask(second, 'GET', '/spot.json', door('sam', 'k1', secret, { per: 5000, period: 1 })))
      .text,
  );
  assert.equal(spot.yours, 0, 'period 1 is a new balance for each person');
  assert.equal(spot.spent, 10, 'the global total keeps every period');
  const lowered = JSON.parse(
    (await ask(second, 'GET', '/spot.json', door('sam', 'k1', secret, { per: 5 }))).text,
  );
  assert.equal(lowered.yours, 10);
  assert.equal(lowered.yoursLeft, 0);
  const refused = await ask(
    second,
    'POST',
    '/v1/chat/completions',
    door('sam', 'k1', secret, { per: 5 }),
    chat('chat', { max_tokens: 50 }),
  );
  assert.equal(refused.status, 429);
  // An open hold left by a crash counts whole against its person and the global total.
  second.server.close();
  second.server.closeAllConnections();
  second.ledger.end();
  const journal = join(dir, 'tokens.jsonl');
  writeFileSync(
    journal,
    `${readFileSync(journal, 'utf8')}${JSON.stringify({ hold: 999, key: 'k1', period: 0, maximum: 4990 })}\n`,
  );
  const third = await listen({ port: 0, ...base });
  t.after(() => third.server.close() && third.server.closeAllConnections());
  const held = await ask(
    third,
    'POST',
    '/v1/chat/completions',
    door('sam', 'k1', secret, { per: 5000 }),
    chat('chat', { max_tokens: 50 }),
  );
  assert.equal(held.status, 429, '5 + 5 + 4990 fills the 5000 allowance');
});

test('missing usage holds at the maximum, and an upstream refusal charges nothing', async (t) => {
  const dir = temp(t);
  const secret = secretFile(dir);
  const noUsage = await openaiServer(t, (req, res, body) => {
    if (body.stream) {
      res.writeHead(200, { 'content-type': 'text/event-stream' });
      res.write(`data: ${JSON.stringify({ choices: [{ delta: { content: 'hi' } }] })}\n\n`);
      return res.end('data: [DONE]\n\n');
    }
    res.writeHead(200, { 'content-type': 'application/json' });
    res.end(JSON.stringify({ choices: [{ message: { content: 'ok' } }] }));
  });
  const lend = await start(t, {
    upstream: 'openai',
    provider: noUsage.url,
    apiKeyFile: keyFile(dir),
    secret,
    journal: join(dir, 'tokens.jsonl'),
    models: new Map([['chat', 'org/model']]),
    budget: 20_000,
  });
  const body = chat('chat', { max_tokens: 50, stream: true });
  const want = promptBound(body) + 50;
  const r = await ask(
    lend,
    'POST',
    '/v1/chat/completions',
    door('sam', 'k1', secret, { per: 5000 }),
    body,
  );
  assert.equal(r.status, 200);
  await settled();
  assert.equal(lend.used.get('k1').tokens, want, 'no usage reported: the whole hold is charged');
  const refused = await ask(
    lend,
    'POST',
    '/v1/chat/completions',
    door('sam', 'k1', secret, { per: 5000 }),
    chat('chat', { max_tokens: 50 }),
  );
  assert.equal(refused.status, 429);
  const fail = await openaiServer(t, (req, res) => {
    res.writeHead(500, { 'content-type': 'application/json' });
    res.end(JSON.stringify({ error: { message: 'provider down' } }));
  });
  const other = await start(t, {
    upstream: 'openai',
    provider: fail.url,
    apiKeyFile: keyFile(dir),
    secret,
    journal: join(dir, 'fail.jsonl'),
    models: new Map([['chat', 'org/model']]),
    budget: 20_000,
  });
  const bad = await ask(
    other,
    'POST',
    '/v1/chat/completions',
    door('sam', 'k1', secret, { per: 5000 }),
    chat('chat', { max_tokens: 50 }),
  );
  assert.equal(bad.status, 500);
  assert.equal(other.used.get('k1'), undefined, 'a non-2xx answer charges nothing');
  const spot = JSON.parse(
    (await ask(other, 'GET', '/spot.json', door('sam', 'k1', secret, { per: 5000 }))).text,
  );
  assert.equal(spot.spent, 0);
});

test('OpenAI-compatible upstream keeps its wire, streams usage, and passes tools through', async (t) => {
  const dir = temp(t);
  const secret = secretFile(dir);
  const p = await openaiServer(t);
  const lend = await start(t, {
    upstream: 'openai',
    provider: p.url,
    apiKeyFile: keyFile(dir),
    secret,
    journal: join(dir, 'tokens.jsonl'),
    models: new Map([['chat', 'org/model']]),
    budget: 20_000,
  });
  const tools = [
    {
      type: 'function',
      function: { name: 'read_file', description: 'read', parameters: { type: 'object' } },
    },
  ];
  const r = await ask(
    lend,
    'POST',
    '/v1/chat/completions',
    door('sam', 'k1', secret, { per: 5000 }),
    chat('chat', { max_tokens: 50, stream: true, tools }),
  );
  assert.equal(r.status, 200);
  assert.match(r.text, /data: /);
  assert.match(r.text, /\[DONE\]/);
  await settled();
  assert.equal(p.seen[0].body.tools[0].function.name, 'read_file');
  assert.equal(p.seen[0].body.stream_options.include_usage, true);
  assert.equal(p.seen[0].headers.authorization, 'Bearer sk-test');
  assert.equal(lend.used.get('k1').tokens, 7);
});

test('ChatGPT upstream sends Codex Responses shape, translates text and tool calls, and settles usage', async (t) => {
  const dir = temp(t);
  const secret = secretFile(dir);
  const auth = codexAuth(dir);
  const gpt = await chatgptServer(t);
  const lend = await start(t, {
    upstream: 'chatgpt',
    auth,
    chatgptUrl: gpt.url,
    secret,
    journal: join(dir, 'tokens.jsonl'),
    models: new Map([['gpt', 'gpt-test']]),
    budget: 100_000,
  });
  const r = await ask(
    lend,
    'POST',
    '/v1/chat/completions',
    door('sam', 'k1', secret, { per: 50_000 }),
    {
      model: 'gpt',
      messages: [
        { role: 'system', content: 'be brief' },
        { role: 'user', content: 'hi' },
      ],
      max_tokens: 20,
    },
  );
  assert.equal(r.status, 200, r.text);
  const said = JSON.parse(r.text);
  assert.equal(said.choices[0].message.content, 'hello');
  assert.equal(said.usage.total_tokens, 15);
  assert.equal(lend.used.get('k1').tokens, 15);
  const sent = gpt.calls[0];
  assert.equal(sent.url, '/codex/responses');
  assert.equal(
    sent.headers.authorization,
    `Bearer ${JSON.parse(readFileSync(auth, 'utf8')).tokens.access_token}`,
  );
  assert.equal(sent.headers['chatgpt-account-id'], 'acct_1');
  assert.equal(sent.headers.originator, 'codex_cli_rs');
  assert.equal(sent.headers['openai-beta'], 'responses=experimental');
  assert.equal(sent.body.model, 'gpt-test');
  assert.equal(sent.body.instructions, 'be brief');
  assert.equal(sent.body.store, false);
  assert.equal(sent.body.stream, true);
  assert.equal(sent.body.max_output_tokens, 20);
  assert.deepEqual(sent.body.include, ['reasoning.encrypted_content']);
  assert.equal(sent.body.input[0].type, 'message');
  assert.equal(sent.body.input[0].content[0].text, 'hi');

  const toolGpt = await chatgptServer(t, {
    events: [
      {
        type: 'response.output_item.added',
        output_index: 0,
        item: {
          type: 'function_call',
          id: 'fc_1',
          call_id: 'call_1',
          name: 'read_file',
          arguments: '',
        },
      },
      {
        type: 'response.function_call_arguments.delta',
        item_id: 'fc_1',
        output_index: 0,
        delta: '{"path":',
      },
      {
        type: 'response.function_call_arguments.delta',
        item_id: 'fc_1',
        output_index: 0,
        delta: '"a.txt"}',
      },
      {
        type: 'response.completed',
        response: {
          status: 'completed',
          usage: { input_tokens: 20, output_tokens: 10, total_tokens: 30 },
        },
      },
    ],
  });
  const tools = [
    {
      type: 'function',
      function: { name: 'read_file', description: 'read', parameters: { type: 'object' } },
    },
  ];
  const toolLend = await start(t, {
    upstream: 'chatgpt',
    auth,
    chatgptUrl: toolGpt.url,
    secret,
    journal: join(dir, 'tools.jsonl'),
    models: new Map([['gpt', 'gpt-test']]),
    budget: 100_000,
  });
  const streamed = await ask(
    toolLend,
    'POST',
    '/v1/chat/completions',
    door('sam', 'k1', secret, { per: 50_000 }),
    {
      model: 'gpt',
      messages: [{ role: 'user', content: 'read a' }],
      tools,
      tool_choice: { type: 'function', function: { name: 'read_file' } },
      max_tokens: 100,
      stream: true,
    },
  );
  assert.equal(streamed.status, 200, streamed.text);
  const chunks = streamed.text
    .split('\n\n')
    .filter((block) => block.startsWith('data: '))
    .map((block) => block.slice(6).trim())
    .filter((data) => data && data !== '[DONE]')
    .map((data) => JSON.parse(data));
  const toolDeltas = chunks.flatMap((c) => c.choices?.[0]?.delta?.tool_calls ?? []);
  assert.equal(toolDeltas[0].function.name, 'read_file');
  assert.equal(toolDeltas[0].id, 'call_1');
  assert.equal(toolDeltas.map((d) => d.function?.arguments ?? '').join(''), '{"path":"a.txt"}');
  assert.equal(
    chunks.find((c) => c.choices?.[0]?.finish_reason)?.choices[0].finish_reason,
    'tool_calls',
  );
  await settled();
  assert.equal(toolLend.used.get('k1').tokens, 30);
  assert.deepEqual(toolGpt.calls[0].body.tools[0], {
    type: 'function',
    name: 'read_file',
    description: 'read',
    parameters: { type: 'object' },
  });
  assert.deepEqual(toolGpt.calls[0].body.tool_choice, { type: 'function', name: 'read_file' });
});

test('Claude upstream sends Messages shape, OAuth or API key, translates tools and settles cache-aware usage', async (t) => {
  const dir = temp(t);
  const secret = secretFile(dir);
  const auth = claudeAuth(dir);
  const cl = await claudeServer(t);
  const lend = await start(t, {
    upstream: 'claude',
    auth,
    claudeUrl: cl.url,
    secret,
    journal: join(dir, 'tokens.jsonl'),
    models: new Map([['claude', 'claude-test']]),
    budget: 100_000,
  });
  const r = await ask(
    lend,
    'POST',
    '/v1/chat/completions',
    door('sam', 'k1', secret, { per: 50_000 }),
    {
      model: 'claude',
      messages: [
        { role: 'system', content: 'be brief' },
        { role: 'user', content: 'hi' },
      ],
      max_tokens: 20,
    },
  );
  assert.equal(r.status, 200, r.text);
  const said = JSON.parse(r.text);
  assert.equal(said.choices[0].message.content, 'hi');
  assert.equal(said.usage.total_tokens, 17, '10 input + 2 cache read + 5 output');
  assert.equal(lend.used.get('k1').tokens, 17);
  const sent = cl.calls[0];
  assert.equal(sent.url, '/v1/messages');
  assert.equal(sent.headers.authorization, 'Bearer claude-access');
  assert.match(sent.headers['anthropic-beta'], /oauth-2025-04-20/);
  assert.equal(sent.headers['anthropic-version'], '2023-06-01');
  assert.equal(sent.body.model, 'claude-test');
  assert.equal(sent.body.system, 'be brief');
  assert.equal(sent.body.max_tokens, 20);
  assert.equal(sent.body.messages[0].role, 'user');
  assert.equal(sent.body.messages[0].content[0].text, 'hi');

  const toolCl = await claudeServer(t, {
    events: [
      {
        type: 'message_start',
        message: { id: 'msg_2', usage: { input_tokens: 12, cache_read_input_tokens: 3 } },
      },
      {
        type: 'content_block_start',
        index: 0,
        content_block: { type: 'tool_use', id: 'toolu_1', name: 'read_file', input: {} },
      },
      {
        type: 'content_block_delta',
        index: 0,
        delta: { type: 'input_json_delta', partial_json: '{"path":"a.txt"}' },
      },
      { type: 'message_delta', delta: { stop_reason: 'tool_use' }, usage: { output_tokens: 7 } },
      { type: 'message_stop' },
    ],
  });
  const toolLend = await start(t, {
    upstream: 'claude',
    auth,
    claudeUrl: toolCl.url,
    secret,
    journal: join(dir, 'tools.jsonl'),
    models: new Map([['claude', 'claude-test']]),
    budget: 100_000,
  });
  const tools = [
    {
      type: 'function',
      function: { name: 'read_file', description: 'read', parameters: { type: 'object' } },
    },
  ];
  const streamed = await ask(
    toolLend,
    'POST',
    '/v1/chat/completions',
    door('sam', 'k1', secret, { per: 50_000 }),
    {
      model: 'claude',
      messages: [
        { role: 'user', content: 'read a' },
        {
          role: 'assistant',
          content: null,
          tool_calls: [
            {
              id: 'toolu_0',
              type: 'function',
              function: { name: 'read_file', arguments: '{"path":"a.txt"}' },
            },
          ],
        },
        { role: 'tool', tool_call_id: 'toolu_0', content: 'hello' },
      ],
      tools,
      max_tokens: 100,
      stream: true,
    },
  );
  assert.equal(streamed.status, 200, streamed.text);
  assert.match(streamed.text, /"tool_calls"/);
  assert.match(streamed.text, /"name":"read_file"/);
  assert.match(streamed.text, /"arguments":"\{\\"path\\":\\"a\.txt\\"\}"/);
  await settled();
  assert.equal(toolLend.used.get('k1').tokens, 22, '12 + 3 + 7');
  const body = toolCl.calls[0].body;
  assert.equal(body.tools[0].name, 'read_file');
  assert.equal(body.tools[0].input_schema.type, 'object');
  assert.equal(body.messages[1].content[0].type, 'tool_use');
  assert.equal(body.messages[2].content[0].type, 'tool_result');
  assert.equal(body.messages[2].content[0].tool_use_id, 'toolu_0');

  const keyCl = await claudeServer(t);
  const keyLend = await start(t, {
    upstream: 'claude',
    apiKeyFile: keyFile(dir, 'sk-ant-test'),
    claudeUrl: keyCl.url,
    secret,
    journal: join(dir, 'key.jsonl'),
    models: new Map([['claude', 'claude-test']]),
    budget: 100_000,
  });
  const keyed = await ask(
    keyLend,
    'POST',
    '/v1/chat/completions',
    door('sam', 'k1', secret, { per: 50_000 }),
    chat('claude', { max_tokens: 20 }),
  );
  assert.equal(keyed.status, 200, keyed.text);
  assert.equal(keyCl.calls[0].headers['x-api-key'], 'sk-ant-test');
  assert.equal(keyCl.calls[0].headers.authorization, undefined);
});

test('OAuth credentials refresh and rewrite their auth files atomically', async (t) => {
  const dir = temp(t);
  const token = await (async () => {
    const calls = [];
    const server = http.createServer(async (req, res) => {
      let raw = '';
      for await (const c of req) raw += c;
      const body = JSON.parse(raw || '{}');
      calls.push({ headers: req.headers, body });
      res.writeHead(200, { 'content-type': 'application/json' });
      if (body.client_id === 'client_1') {
        res.end(
          JSON.stringify({
            access_token: jwt({
              exp: Math.floor(Date.now() / 1000) + 3600,
              'https://api.openai.com/auth': { chatgpt_account_id: 'acct_new' },
            }),
            refresh_token: 'rt_new',
            expires_in: 3600,
          }),
        );
      } else {
        res.end(
          JSON.stringify({
            access_token: 'claude-new',
            refresh_token: 'claude-rt-new',
            expires_in: 28800,
          }),
        );
      }
    });
    await new Promise((done) => server.listen(0, '127.0.0.1', done));
    t.after(() => server.close() && server.closeAllConnections());
    return { calls, url: `http://127.0.0.1:${server.address().port}/oauth/token` };
  })();
  const old = jwt({
    exp: Math.floor(Date.now() / 1000) - 10,
    'https://api.openai.com/auth': { chatgpt_account_id: 'acct_old' },
  });
  const chatPath = codexAuth(dir, { access: old, refresh: 'rt_old', client: 'client_1' });
  const chatAuth = makeChatGPTAuth({ auth: chatPath, tokenUrl: token.url });
  const chatHeaders = await chatAuth.headers();
  assert.match(chatHeaders.authorization, /^Bearer e30\./);
  assert.equal(chatHeaders['chatgpt-account-id'], 'acct_new');
  const chatDoc = JSON.parse(readFileSync(chatPath, 'utf8'));
  assert.equal(chatDoc.tokens.refresh_token, 'rt_new');
  assert.equal(chatDoc.tokens.account_id, 'acct_new');
  assert.equal(token.calls[0].body.grant_type, 'refresh_token');
  assert.equal(token.calls[0].body.client_id, 'client_1');
  assert.equal(token.calls[0].body.refresh_token, 'rt_old');

  const clPath = claudeAuth(dir, {
    accessToken: 'claude-old',
    refreshToken: 'claude-rt-old',
    expiresAt: Date.now() - 1000,
  });
  const clAuth = makeClaudeAuth({ auth: clPath, tokenUrl: token.url });
  const clHeaders = await clAuth.headers();
  assert.equal(clHeaders.authorization, 'Bearer claude-new');
  assert.match(clHeaders['anthropic-beta'], /oauth-2025-04-20/);
  const clDoc = JSON.parse(readFileSync(clPath, 'utf8'));
  assert.equal(clDoc.claudeAiOauth.accessToken, 'claude-new');
  assert.equal(clDoc.claudeAiOauth.refreshToken, 'claude-rt-new');
  assert.ok(clDoc.claudeAiOauth.expiresAt > Date.now());
  const clCall = token.calls[1].body;
  assert.equal(clCall.client_id, '9d1c250a-e61b-44d9-88ed-5944d1962f5e');
  assert.equal(clCall.refresh_token, 'claude-rt-old');
});

test('check() runs a tiny chat through every upstream', async (t) => {
  const dir = temp(t);
  const open = await openaiServer(t);
  const gpt = await chatgptServer(t);
  const cl = await claudeServer(t);
  const models = new Map([['chat', 'model-id']]);
  const a = await check({
    upstream: 'openai',
    provider: open.url,
    apiKeyFile: keyFile(dir),
    models,
  });
  assert.equal(a.ok, true, JSON.stringify(a));
  assert.equal(a.tokens, 5);
  const b = await check({ upstream: 'chatgpt', auth: codexAuth(dir), chatgptUrl: gpt.url, models });
  assert.equal(b.ok, true, JSON.stringify(b));
  assert.equal(b.tokens, 15);
  const c = await check({ upstream: 'claude', auth: claudeAuth(dir), claudeUrl: cl.url, models });
  assert.equal(c.ok, true, JSON.stringify(c));
  assert.equal(c.tokens, 17);
});

// SPDX-License-Identifier: AGPL-3.0-or-later
// Spot's metered lend: the door's secret, per-person token terms and a durable hold ledger over
// OpenAI-compatible, ChatGPT (Codex Responses) and Claude upstreams.

import { readFileSync } from 'node:fs';
import { detectAuthKind, makeApiKeyAuth, makeChatGPTAuth, makeClaudeAuth } from './auth.mjs';
import { makeChatGPT } from './chatgpt.mjs';
import { makeClaude } from './claude.mjs';
import { openLedger } from './ledger.mjs';
import { makeOpenAI } from './openai.mjs';
import { endOf, n, promptBound } from './wire.mjs';

const SAYS = JSON.stringify({ svrngs: { v: 1, counts: ['tokens'] } });

/** A header svrngs's door set, read as the UTF-8 it wrote. */
const told = (req, name) => {
  const v = req.headers[name];
  return typeof v === 'string' && v.length ? Buffer.from(v, 'latin1').toString('utf8') : null;
};

const isTokens = (measure) =>
  measure &&
  typeof measure === 'object' &&
  !Array.isArray(measure) &&
  Object.keys(measure).length === 1 &&
  measure.service === 'tokens';

function termsFrom(req) {
  const raw = told(req, 'x-svrngs-terms');
  if (!raw) return { allowance: null, bad: false };
  try {
    const terms = JSON.parse(raw);
    const list = Array.isArray(terms?.allowances) ? terms.allowances : [];
    const found = list.find((a) => isTokens(a?.measure));
    if (!found) return { allowance: null, bad: false };
    const period = found.period == null ? 0 : found.period;
    if (
      !Number.isInteger(found.per_person) ||
      found.per_person <= 0 ||
      !Number.isInteger(period) ||
      period < 0
    ) {
      return { allowance: null, bad: true };
    }
    return { allowance: { per_person: found.per_person, period }, bad: false };
  } catch {
    return { allowance: null, bad: true };
  }
}

export function buildProvider(opts) {
  const fetchImpl = opts.fetchImpl ?? fetch;
  const kind = opts.upstream ?? (opts.provider ? 'openai' : detectAuthKind(opts.auth));
  if (kind === 'openai') {
    const auth = makeApiKeyAuth({
      auth: opts.auth,
      authProvider: opts.authProvider,
      apiKeyFile: opts.apiKeyFile,
    });
    return makeOpenAI({ provider: opts.provider, auth, fetchImpl });
  }
  if (kind === 'chatgpt') {
    const auth = makeChatGPTAuth({
      auth: opts.auth,
      authProvider: opts.authProvider,
      tokenUrl: opts.chatgptTokenUrl,
      fetchImpl,
    });
    return makeChatGPT({ baseUrl: opts.chatgptUrl, auth, fetchImpl });
  }
  if (kind === 'claude') {
    const auth = makeClaudeAuth({
      auth: opts.auth,
      authProvider: opts.authProvider,
      apiKeyFile: opts.apiKeyFile,
      tokenUrl: opts.claudeTokenUrl,
      fetchImpl,
    });
    return makeClaude({ baseUrl: opts.claudeUrl, auth, fetchImpl });
  }
  throw new Error(
    `spot: unknown upstream ${JSON.stringify(kind)}: say --upstream openai, chatgpt or claude`,
  );
}

export async function meteredSpot(opts) {
  const { models, until = null, budget = null } = opts;
  if (!models || models.size === 0)
    throw new Error('lend a model: --model <name>=<the provider’s id>');
  if (budget != null && (!Number.isInteger(budget) || budget < 0)) {
    throw new Error('--budget: a whole number of tokens');
  }
  const secret = (() => {
    if (!opts.secret) throw new Error('say the lend secret file: --secret <file>');
    const value = readFileSync(opts.secret, 'utf8').trim();
    if (!value) throw new Error(`spot: ${opts.secret} is empty`);
    return value;
  })();
  if (!opts.journal) throw new Error('say the token journal: --journal <file>');
  const ledger = openLedger(opts.journal);
  const provider = buildProvider(opts);
  const end = until instanceof Date ? until : endOf(until);
  const files = new Map(
    [
      ['/', 'page.html', 'text/html'],
      ['/page.js', 'page.js', 'text/javascript'],
      ['/markdown.js', 'markdown.js', 'text/javascript'],
    ].map(([at, f, type]) => [
      at,
      [`${type}; charset=utf-8`, readFileSync(new URL(f, import.meta.url))],
    ]),
  );
  const used = new Map();
  const overEnd = () =>
    end && Date.now() > end ? `this lend ended at ${end.toLocaleTimeString()}` : null;
  const json = (res, status, body) => {
    res.writeHead(status, { 'content-type': 'application/json', 'cache-control': 'no-store' });
    res.end(JSON.stringify(body));
  };
  const refuse = (res, name, status, why) => {
    console.log(`spot: ${name}, refused: ${why}`);
    if (!res.writableEnded) json(res, status, { error: { message: why, type: 'spot_refused' } });
  };
  const secretOk = (req) => req.headers.authorization === `Bearer ${secret}`;
  const logAnswer = (name, asked, what) => {
    console.log(
      `spot: ${name}, ${asked}, ${what}${budget != null ? ` (${n(ledger.globalUsed())} of ${n(budget)})` : ''}`,
    );
  };

  const handle = async (req, res) => {
    const key = told(req, 'x-svrngs-key');
    const name = told(req, 'x-svrngs-person') ?? 'nobody';
    const route = new URL(req.url, 'http://spot').pathname;
    if (req.method === 'GET' && files.has(route)) {
      const [type, bytes] = files.get(route);
      const headers = { 'content-type': type, 'cache-control': 'no-cache' };
      if (route === '/') headers.link = '</svrngs.json>; rel="service-desc"';
      res.writeHead(200, headers);
      return res.end(bytes);
    }
    if (req.method === 'GET' && route === '/svrngs.json') {
      res.writeHead(200, {
        'content-type': 'application/json; charset=utf-8',
        'cache-control': 'no-store',
        link: '</svrngs.json>; rel="service-desc"',
      });
      return res.end(SAYS);
    }
    if (!secretOk(req)) {
      return refuse(res, name, 401, 'a request comes through svrngs, which adds the lend’s secret');
    }
    const { allowance, bad } = termsFrom(req);
    if (req.method === 'GET' && route === '/spot.json') {
      const period = allowance?.period ?? 0;
      const b = ledger.balance({
        key: key ?? '',
        period,
        personLimit: allowance?.per_person ?? null,
        globalLimit: budget,
      });
      const ended =
        overEnd() ??
        (budget != null && b.globalUsed >= budget ? `its ${n(budget)} tokens are spent` : null);
      return json(res, 200, {
        models: [...models.keys()],
        provider: provider.host,
        until: end?.toISOString() ?? null,
        budget,
        spent: b.globalUsed,
        yours: key ? b.personUsed : 0,
        ended,
        allowance: allowance?.per_person ?? null,
        period: allowance ? period : null,
        yoursLeft: allowance ? b.personLeft : null,
        budgetLeft: budget != null ? b.globalLeft : null,
      });
    }
    if (req.method === 'GET' && route === '/v1/models') {
      return json(res, 200, {
        object: 'list',
        data: [...models.keys()].map((id) => ({ id, object: 'model', owned_by: 'spot' })),
      });
    }
    if (!(req.method === 'POST' && route === '/v1/chat/completions')) {
      return refuse(
        res,
        name,
        404,
        `only the page and two OpenAI paths are lent, not ${req.method} ${route}`,
      );
    }
    const ended = overEnd();
    if (ended) return refuse(res, name, 403, ended);
    if (!key) return refuse(res, name, 403, 'svrngs told no person, so this starts nothing');
    if (bad)
      return refuse(res, name, 403, 'its lender’s terms could not be read, so this starts nothing');
    if (!allowance) {
      return refuse(
        res,
        name,
        403,
        'Its lender set no per-person token allowance for this lend, so this starts nothing.',
      );
    }
    const before = ledger.balance({
      key,
      period: allowance.period,
      personLimit: allowance.per_person,
      globalLimit: budget,
    });
    if (budget != null && before.globalLeft === 0) {
      return refuse(res, name, 429, `its ${n(budget)} tokens are spent`);
    }
    if (before.personLeft === 0) {
      return refuse(
        res,
        name,
        429,
        `You’ve used all ${n(allowance.per_person)} tokens this lend gives each person.`,
      );
    }
    const chunks = [];
    let size = 0;
    for await (const c of req) {
      if ((size += c.length) > 16 << 20) return refuse(res, name, 413, 'a request over 16 MiB');
      chunks.push(c);
    }
    let body;
    try {
      body = JSON.parse(Buffer.concat(chunks));
    } catch {
      return refuse(res, name, 400, 'the body is not JSON');
    }
    if (!body || typeof body !== 'object' || Array.isArray(body) || !Array.isArray(body.messages)) {
      return refuse(res, name, 400, 'the body is not a chat request');
    }
    const asked = body.model;
    if (!models.has(asked)) {
      return refuse(
        res,
        name,
        400,
        `${JSON.stringify(asked)} is not lent: ${[...models.keys()].join(', ')}`,
      );
    }
    const stated =
      body.max_completion_tokens != null
        ? body.max_completion_tokens
        : body.max_tokens != null
          ? body.max_tokens
          : null;
    if (stated != null && (!Number.isInteger(stated) || stated <= 0)) {
      return refuse(res, name, 400, 'max_tokens is a whole number above 0');
    }
    const prompt = promptBound(body);
    const b = ledger.balance({
      key,
      period: allowance.period,
      personLimit: allowance.per_person,
      globalLimit: budget,
    });
    const left = Math.min(b.personLeft ?? Infinity, b.globalLeft ?? Infinity);
    const minOutput = provider.minOutput ?? 1;
    let reply;
    let want;
    if (stated != null) {
      if (stated < minOutput) {
        return refuse(res, name, 400, `max_tokens must be at least ${minOutput} for this provider`);
      }
      want = prompt + stated;
      if (want > left) {
        const whose =
          b.personLeft != null && want > b.personLeft
            ? `you have ${n(b.personLeft)} left`
            : `everyone has ${n(b.globalLeft)} left`;
        return refuse(res, name, 429, `This needs up to ${n(want)} tokens; ${whose}.`);
      }
      reply = stated;
    } else {
      reply = left - prompt;
      if (reply < minOutput) {
        return refuse(
          res,
          name,
          429,
          `You have ${n(Math.max(0, Number.isFinite(left) ? left : 0))} tokens left, not enough for this prompt and a reply.`,
        );
      }
      want = prompt + reply;
    }
    const reserved = ledger.reserve({
      key,
      period: allowance.period,
      name,
      maximum: want,
      personLimit: allowance.per_person,
      globalLimit: budget,
    });
    if (!reserved.ok) {
      const why =
        reserved.which === 'person'
          ? `You have ${n(reserved.personLeft)} tokens left.`
          : `its ${n(budget)} tokens are spent`;
      return refuse(res, name, 429, why);
    }
    const hold = reserved.hold;
    let settled = false;
    const settle = (actual) => {
      if (settled) return;
      settled = true;
      const charged = Number.isFinite(actual) && actual >= 0 ? Math.floor(actual) : want;
      ledger.close(hold, charged);
      if (charged > 0) {
        const u = used.get(key) ?? { name, tokens: 0 };
        u.name = name;
        u.tokens += charged;
        used.set(key, u);
      }
    };
    const hasCompletion = body.max_completion_tokens != null;
    const hasMax = body.max_tokens != null;
    if (hasCompletion) body.max_completion_tokens = reply;
    if (hasMax) body.max_tokens = reply;
    if (!hasCompletion && !hasMax) body.max_tokens = reply;
    const ac = new AbortController();
    let clientGone = false;
    const onClose = () => {
      if (!res.writableEnded) {
        clientGone = true;
        ac.abort();
      }
    };
    res.on('close', onClose);
    let result;
    try {
      result = await provider.chat(body, {
        model: models.get(asked),
        maxOutput: reply,
        stream: Boolean(body.stream),
        signal: ac.signal,
        publicModel: asked,
      });
    } catch (e) {
      res.off('close', onClose);
      settle(clientGone ? want : 0);
      if (clientGone) {
        console.log(`spot: ${name}, ${asked}, left before an answer`);
        return;
      }
      return refuse(
        res,
        name,
        502,
        `${provider.host} did not answer: ${e.cause?.code ?? e.message}`,
      );
    }
    const ok = result.status >= 200 && result.status < 300;
    if (result.stream) {
      res.writeHead(result.status, {
        'content-type': result.contentType ?? 'text/event-stream; charset=utf-8',
        'cache-control': 'no-store',
      });
      const stream = result.stream;
      const finished = new Promise((resolve) => {
        let done = false;
        const end = () => {
          if (done) return;
          done = true;
          if (!res.writableEnded) res.end();
          resolve();
        };
        stream.on('data', (c) => {
          try {
            if (!res.writableEnded) res.write(c);
          } catch {}
        });
        stream.on('end', end);
        stream.on('error', end);
      });
      let actual = null;
      try {
        [actual] = await Promise.all([result.usage, finished]);
      } catch {
        actual = null;
      }
      res.off('close', onClose);
      const reported = typeof actual === 'number' && actual >= 0;
      if (ok) settle(reported ? actual : want);
      else settle(0);
      const what = ok
        ? reported
          ? `${n(Math.floor(actual))} tokens`
          : `unreported tokens, held ${n(want)}`
        : `${provider.host} answered ${result.status}`;
      logAnswer(name, asked, what);
      return;
    }
    res.off('close', onClose);
    let actual = null;
    try {
      actual = await result.usage;
    } catch {
      actual = null;
    }
    const reported = typeof actual === 'number' && actual >= 0;
    if (ok) settle(reported ? actual : want);
    else settle(0);
    if (!res.writableEnded) {
      json(
        res,
        result.status,
        result.json ?? {
          error: { message: `${provider.host} answered ${result.status}`, type: 'spot_upstream' },
        },
      );
    }
    const what = ok
      ? reported
        ? `${n(Math.floor(actual))} tokens`
        : `unreported tokens, held ${n(want)}`
      : `${provider.host} answered ${result.status}`;
    logAnswer(name, asked, what);
  };

  return { handle, used, ledger, provider };
}

export async function check(opts) {
  const models = opts.models;
  if (!models || models.size === 0)
    throw new Error('lend a model: --model <name>=<the provider’s id>');
  const provider = buildProvider(opts);
  const [name, id] = [...models.entries()][0];
  const maxOutput = Math.max(16, provider.minOutput ?? 1);
  const body = {
    model: name,
    messages: [{ role: 'user', content: 'Reply with OK.' }],
    max_tokens: maxOutput,
    stream: false,
  };
  const result = await provider.chat(body, {
    model: id,
    maxOutput,
    stream: false,
    publicModel: name,
  });
  if (result.stream) {
    let tokens = null;
    try {
      for await (const chunk of result.stream) {
        if (!chunk) continue;
      }
      tokens = await result.usage;
    } catch {
      tokens = null;
    }
    return {
      ok: result.status >= 200 && result.status < 300,
      status: result.status,
      provider: provider.kind,
      tokens,
      text: null,
      error: null,
    };
  }
  let tokens = null;
  try {
    tokens = await result.usage;
  } catch {
    tokens = null;
  }
  return {
    ok: result.status >= 200 && result.status < 300,
    status: result.status,
    provider: provider.kind,
    tokens,
    text: result.json?.choices?.[0]?.message?.content ?? null,
    error: result.json?.error?.message ?? null,
  };
}

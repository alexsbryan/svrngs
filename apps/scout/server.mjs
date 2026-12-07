// SPDX-License-Identifier: AGPL-3.0-or-later
// Scout's server: a search page for your group, on your search account and
// your model.
//
//   node apps/scout/server.mjs [--port <port>] [--settings <file>] [--keep <file>]
//     [--model <its OpenAI address>] [--model-name <id>] [--each <n>]
//     [--budget <n>] [--most <n>] [--wait <seconds>] [--search <the search's address>]
//
// Its search key, model, time limit and budgets are set on its own page, at
// its own address on this computer (http://localhost:<port>/): whoever asks
// there, with nothing carried in between, is its lender (`here`). What is
// saved there is kept in `--settings` and wins over a flag, which only
// says where a setting starts.
//
// An app that runs, and asks svrngs nothing. Its search key comes one of two
// ways. Started with TAVILY_API_KEY, it has it, and lending its port is all
// there is to do. Or it holds none: you give your key as the lend's
// Authorization header, svrngs keeps it, and its door adds it to each
// request in place of any a friend sends (crates/svrngs-node/src/door.rs
// `rewrite_headers`); that one is used when both are given. With neither,
// its page says so before anyone types a question. The server sends the key
// to the search with a query, and nothing of who asked: no x-svrngs-*, no
// cookie, nobody's name.
//
// It serves its page (page.html, page.js), what the page shows
// (/scout.json), a question's answer as lines of JSON, a step at a time
// (POST /search), and what the group kept (GET /kept, POST /keep, POST
// /unkeep). It counts the searches each person spends in a day, by the key
// the door names them by (`x-svrngs-key`), and refuses one past `--each`
// or once the day's `--budget` is spent. A search is one of the search
// account's credits (Tavily's basic search, docs.tavily.com "API Credits").

import { randomUUID } from 'node:crypto';
import { mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import http from 'node:http';
import { homedir } from 'node:os';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { scout as agent } from './agent.mjs';
import { AT, show } from './widgets.mjs';

/** A header svrngs's door set, read as the UTF-8 it wrote (door.rs sets the name's bytes). */
const told = (req, name) => {
  const v = req.headers[name];
  return typeof v === 'string' && v.length ? Buffer.from(v, 'latin1').toString('utf8') : null;
};
/** One question as another: its case, its spaces and its last mark aside. */
export const same = (q) =>
  q
    .toLowerCase()
    .replace(/\s+/g, ' ')
    .replace(/[?.! ]+$/, '')
    .trim();
const day = (now = new Date()) => now.toLocaleDateString('en-CA');
// What each person asked last, held for them to keep; and how long a question may be.
const [RECENT, LONGEST] = [20, 500];

// A whole number a setting may be, `from` to `to`; `none` (null) where it may be left empty.
const whole = (v, from, to, none) => {
  if (none && (v === null || v === '')) return null;
  const n = Number(v);
  if (v === '' || v === null || !Number.isInteger(n) || n < from || n > to)
    throw new Error(`a whole number from ${from} to ${to}${none ? ', or empty for no limit' : ''}`);
  return n;
};
// Each setting its page may change, read from what was sent or refused in words. A key left empty stays.
const SETTINGS = {
  model(v) {
    if (v === '' || v === null) return null;
    if (typeof v !== 'string' || !/^https?:\/\/[^\s]+$/.test(v))
      throw new Error('an address starting http:// or https://');
    return v.replace(/\/$/, '');
  },
  modelName: (v) => (v === '' || v === null ? null : String(v).slice(0, 200)),
  searchKey: (v, had) => (v === '' ? had : v === null ? null : String(v).trim().slice(0, 400)),
  wait: (v) => whole(v, 5, 900) * 1000,
  each: (v) => whole(v, 0, 100_000, true),
  budget: (v) => whole(v, 0, 100_000, true),
  most: (v) => whole(v, 1, 10),
};
// Each setting as its page labels it, for saying which one was refused.
const SAID = {
  model: 'Model address',
  modelName: 'Model name',
  searchKey: 'Search key',
  wait: 'Seconds the model has',
  each: 'Searches a person may spend in a day',
  budget: 'Searches everyone may spend in a day',
  most: 'Searches one question may spend',
};
// Whoever asks at this computer's own address, nothing carried in between: its lender. A page elsewhere can't post as them.
const here = (req) =>
  !Object.keys(req.headers).some((h) => h.startsWith('x-svrngs-') || h === 'x-forwarded-for') &&
  /^(localhost|127\.0\.0\.1)(:\d+)?$/.test(req.headers.host ?? '') &&
  (!req.headers.origin || req.headers.origin === `http://${req.headers.host}`) &&
  ['same-origin', 'none', undefined].includes(req.headers['sec-fetch-site']);

/**
 * The lend, with no listener: `handle(req, res)` answers each request.
 * `model` is where /chat/completions goes on; `search` takes Tavily's
 * POST /search; `each` and `budget` are searches a day, a person's and
 * everyone's, null for none; `most` is the searches one question may spend,
 * and `wait` the milliseconds the model has for each of its two answers.
 */
export async function scout({
  model = null,
  modelName = null,
  modelKey = process.env.SCOUT_MODEL_KEY ?? null,
  searchKey = process.env.TAVILY_API_KEY ?? null,
  search = 'https://api.tavily.com',
  each = 20,
  budget = 200,
  most = 3,
  wait = 120_000,
  keep = null,
  settings = null,
  at = AT,
}) {
  // What its page may change, starting as it was started and then as `settings` last saved it.
  const conf = {
    model: model?.replace(/\/$/, '') ?? null,
    modelName,
    searchKey,
    each,
    budget,
    most,
    wait,
  };
  if (settings)
    try {
      Object.assign(conf, JSON.parse(readFileSync(settings, 'utf8')));
    } catch (e) {
      if (e.code !== 'ENOENT') throw new Error(`${settings} could not be read: ${e.message}`);
    }
  // The settings sent, each read by its own rule, saved for the next start: the first that isn't one is said.
  const set = (sent) => {
    const next = { ...conf };
    for (const [name, read] of Object.entries(SETTINGS)) {
      if (!(name in sent)) continue;
      try {
        next[name] = read(sent[name], conf[name]);
      } catch (e) {
        throw new Error(`${SAID[name]}: ${e.message}`, { cause: e });
      }
    }
    if (settings) {
      mkdirSync(dirname(settings), { recursive: true });
      writeFileSync(`${settings}.new`, JSON.stringify(next), { mode: 0o600 });
      renameSync(`${settings}.new`, settings);
    }
    Object.assign(conf, next);
    [heard, picked] = [{ at: 0, is: Promise.resolve(true) }, null];
  };
  const finder = search.replace(/\/$/, '');
  // Its own address on this computer, where its lender sets it up: said to whoever finds it not ready.
  let home = 'its own address';
  const files = new Map(
    [
      ['/', 'page.html', 'text/html'],
      ['/page.js', 'page.js', 'text/javascript'],
    ].map(([route, f, type]) => [
      route,
      [`${type}; charset=utf-8`, readFileSync(new URL(f, import.meta.url))],
    ]),
  );

  // What the group kept, newest first; in `keep` when given, else until this stops.
  let kept = [];
  if (keep)
    try {
      kept = JSON.parse(readFileSync(keep, 'utf8'));
    } catch (e) {
      if (e.code !== 'ENOENT') throw new Error(`${keep} could not be read: ${e.message}`);
    }
  const save = () => {
    if (!keep) return;
    writeFileSync(`${keep}.new`, JSON.stringify(kept));
    renameSync(`${keep}.new`, keep);
  };

  // The day's count, per person and whole; a new day starts it again.
  let today = day();
  let spent = 0;
  const used = new Map();
  const recent = new Map();
  const turn = () => {
    if (day() === today) return;
    [today, spent] = [day(), 0];
    used.clear();
  };
  const left = (key) =>
    conf.each !== null && (used.get(key)?.searches ?? 0) >= conf.each
      ? `you've used your ${conf.each} searches for today`
      : conf.budget !== null && spent >= conf.budget
        ? `the group's ${conf.budget} searches for today are spent`
        : null;

  // The search's key: the one svrngs's door added to this request, else the one set here.
  const keyOf = (req) =>
    req.headers.authorization ?? (conf.searchKey ? `Bearer ${conf.searchKey}` : null);
  const json = (res, status, body) => {
    res.writeHead(status, { 'content-type': 'application/json', 'cache-control': 'no-store' });
    res.end(JSON.stringify(body));
  };
  const refuse = (res, name, status, why) => {
    console.log(`scout: ${name}, refused: ${why}`);
    json(res, status, { error: why });
  };
  const body = async (req) => {
    let text = '';
    for await (const c of req) if ((text += c).length > 1 << 16) return null;
    try {
      return JSON.parse(text);
    } catch {
      return null;
    }
  };

  // Whether the model's address answers at all, asked at most every ten seconds: a refused or silent one is not ready.
  let heard = { at: 0, is: Promise.resolve(true) };
  // The model's name where none is set: the first its address serves, asked once.
  let picked = null;
  const hears = () => {
    if (!conf.model) return Promise.resolve(false);
    if (Date.now() - heard.at < 10_000) return heard.is;
    const asked = fetch(`${conf.model}/models`, {
      headers: { ...(modelKey && { authorization: `Bearer ${modelKey}` }) },
      signal: AbortSignal.timeout(2000),
    });
    heard = {
      at: Date.now(),
      is: asked.then(
        (r) => (r.body?.cancel(), true),
        () => false,
      ),
    };
    return heard.is;
  };

  // The model, given `wait` to answer: a search page is no use behind a busy model's queue.
  async function think(system, user, gone) {
    const [brain, wait] = [conf.model, conf.wait];
    const signal = AbortSignal.any([gone, AbortSignal.timeout(wait)]);
    const slow = (e) => {
      if (e.name !== 'TimeoutError')
        throw new Error(`the model did not answer: ${e.cause?.code ?? e.message}`);
      throw new Error(`the model took over ${Math.round(wait / 1000)} s`);
    };
    const listed = await fetch(`${brain}/models`, { signal }).catch(slow);
    picked ??= (await listed.json().catch(slow)).data?.[0]?.id;
    const r = await fetch(`${brain}/chat/completions`, {
      method: 'POST',
      signal,
      headers: {
        'content-type': 'application/json',
        ...(modelKey && { authorization: `Bearer ${modelKey}` }),
      },
      body: JSON.stringify({
        model: conf.modelName ?? picked,
        temperature: 0.2,
        max_tokens: 4000,
        response_format: { type: 'json_object' },
        messages: [
          { role: 'system', content: system },
          { role: 'user', content: user },
        ],
      }),
    }).catch(slow);
    if (!r.ok) throw new Error(`the model answered ${r.status}`);
    return (await r.json().catch(slow)).choices?.[0]?.message?.content ?? '';
  }

  // One search, with the lender's key as the door gave it and the query alone.
  async function find(authorization, q, topic, signal) {
    const r = await fetch(`${finder}/search`, {
      method: 'POST',
      signal,
      headers: { authorization, 'content-type': 'application/json' },
      body: JSON.stringify({ query: q, topic, search_depth: 'basic', max_results: 8 }),
    });
    if (r.status === 401) throw new Error('the search refused its lender’s key');
    if ([429, 432, 433].includes(r.status)) throw new Error('the search account is at its limit');
    if (!r.ok) throw new Error(`the search answered ${r.status}`);
    return ((await r.json()).results ?? [])
      .filter((x) => typeof x.url === 'string' && /^https?:\/\//.test(x.url))
      .map((x) => ({
        title: String(x.title ?? x.url),
        url: x.url,
        snippet: String(x.content ?? ''),
      }));
  }

  const handle = async (req, res) => {
    const owner = here(req);
    // Its lender, at its own address, asks as themself: so it can be tried with nothing in between.
    const key = told(req, 'x-svrngs-key') ?? (owner ? 'here' : null);
    const name = told(req, 'x-svrngs-person') ?? (owner ? 'its lender' : 'nobody');
    const url = new URL(req.url, 'http://scout');
    const route = url.pathname;
    turn();
    if (route === '/settings' || route === '/settings/try') {
      if (!owner) return refuse(res, name, 403, `its settings are at ${home} on its computer`);
      if (req.method === 'POST' && route === '/settings/try') {
        // One small answer from the model, timed: what its lender reads to choose its wait.
        const from = Date.now();
        const tried = await think(
          'Reply with the JSON {"ok":true}.',
          'ok?',
          AbortSignal.timeout(900_000),
        )
          .then(() => ({ ok: true, name: conf.modelName ?? picked }))
          .catch((e) => ({ ok: false, why: e.message }));
        return json(res, 200, { ...tried, seconds: Math.round((Date.now() - from) / 100) / 10 });
      }
      if (req.method === 'POST') {
        try {
          set((await body(req)) ?? {});
        } catch (e) {
          return refuse(res, name, 400, e.message);
        }
        console.log('scout: its settings were changed on its page');
      }
      // The key itself is never sent back: only whether there is one.
      return json(res, 200, { ...conf, wait: conf.wait / 1000, searchKey: !!conf.searchKey });
    }
    if (req.method === 'GET' && files.has(route)) {
      const [type, bytes] = files.get(route);
      // With no key or no model the page still draws, as 503 Service Unavailable: what anything asking reads as not ready.
      res.writeHead(route === '/' && !(keyOf(req) && (await hears())) ? 503 : 200, {
        'content-type': type,
        'cache-control': 'no-cache',
      });
      return res.end(bytes);
    }
    if (req.method === 'GET' && route === '/scout.json')
      return json(res, 200, {
        search: new URL(finder).hostname,
        each: conf.each,
        budget: conf.budget,
        spent,
        yours: used.get(key)?.searches ?? 0,
        keyed: !!keyOf(req),
        model: await hears(),
        owner,
        home,
        ended: key ? left(key) : null,
      });
    if (req.method === 'GET' && route === '/kept') {
      const one = url.searchParams.get('id');
      if (one) {
        const k = kept.find((x) => x.id === one);
        return k
          ? json(res, 200, { ...k, yours: k.key === key, key: undefined })
          : json(res, 404, {});
      }
      return json(
        res,
        200,
        kept.map((k) => ({ id: k.id, question: k.question, by: k.by, at: k.at })),
      );
    }
    if (!key) return refuse(res, name, 401, 'this comes through svrngs, which says who asks');
    if (req.method === 'POST' && (route === '/keep' || route === '/unkeep')) {
      const id = (await body(req))?.id;
      if (route === '/unkeep') {
        // Whoever kept it takes it back.
        const mine = kept.findIndex((k) => k.id === id && k.key === key);
        if (mine < 0) return refuse(res, name, 404, 'that is not yours to take back');
        kept.splice(mine, 1);
        save();
        return json(res, 200, {});
      }
      // Only what this server found for this person is kept: a page can't hand in its own.
      const found = recent.get(key)?.find((r) => r.id === id);
      if (!found) return refuse(res, name, 404, 'search it again, then keep it');
      if (!kept.some((k) => k.id === id)) {
        kept.unshift({ ...found, by: name, key, at: new Date().toISOString() });
        save();
      }
      return json(res, 200, {});
    }
    if (!(req.method === 'POST' && route === '/search'))
      return refuse(res, name, 404, `not lent: ${req.method} ${route}`);

    const asked = await body(req);
    const question = typeof asked?.q === 'string' ? asked.q.trim() : '';
    if (!question || question.length > LONGEST)
      return refuse(res, name, 400, `a question is 1 to ${LONGEST} letters`);
    // What the group kept answers the same question again, with nothing spent.
    const had = !asked.again && kept.find((k) => same(k.question) === same(question));
    res.writeHead(200, { 'content-type': 'application/x-ndjson', 'cache-control': 'no-store' });
    const say = (line) => res.write(`${JSON.stringify(line)}\n`);
    if (had) {
      say({ done: { ...had, yours: had.key === key, key: undefined } });
      return res.end();
    }
    if (!keyOf(req)) {
      say({ error: 'it has no search key yet, so it can’t search' });
      return res.end();
    }
    if (!(await hears())) {
      say({ error: 'its model isn’t answering, so it can’t read what a search finds' });
      return res.end();
    }
    if (left(key)) {
      say({ error: left(key) });
      return res.end();
    }
    const gone = new AbortController();
    res.on('close', () => gone.abort());
    const mine = used.get(key) ?? { name, searches: 0 };
    used.set(key, mine);
    const purse = {
      take() {
        const why = left(key);
        if (!why) [spent, mine.searches] = [spent + 1, mine.searches + 1];
        return why;
      },
      back: () => ([spent, mine.searches] = [spent - 1, mine.searches - 1]),
    };
    const before = mine.searches;
    try {
      for await (const step of agent({
        question,
        most: conf.most,
        purse,
        today,
        think: (system, user) => think(system, user, gone.signal),
        find: (q, topic) => find(keyOf(req), q, topic, gone.signal),
        show: (widget) => show(widget, { at, signal: gone.signal }),
      })) {
        if (!step.done) {
          say(step);
          continue;
        }
        const result = { id: randomUUID(), ...step.done };
        recent.set(key, [result, ...(recent.get(key) ?? [])].slice(0, RECENT));
        say({ done: result });
      }
    } catch (e) {
      if (!gone.signal.aborted) say({ error: e.message });
    }
    const cost = mine.searches - before;
    console.log(
      `scout: ${name}, ${cost} search${cost === 1 ? '' : 'es'}` +
        (conf.budget === null ? '' : ` (${spent} of ${conf.budget} today)`),
    );
    res.end();
  };
  return {
    handle,
    used,
    kept: () => kept,
    conf,
    at: (port) => (home = `http://localhost:${port}/`),
  };
}

/** The lend listening on this computer's loopback alone: svrngs carries everyone else to it. */
export async function start({ port, ...options }) {
  const lend = await scout(options);
  const server = http.createServer(lend.handle);
  await new Promise((done, failed) => server.once('error', failed).listen(port, '127.0.0.1', done));
  lend.at(server.address().port);
  return { ...lend, server, port: server.address().port };
}

if (process.argv[1] && fileURLToPath(import.meta.url) === resolve(process.argv[1])) {
  const one = (flag) =>
    process.argv.flatMap((a, i) => (a === flag ? [process.argv[i + 1]] : []))[0];
  // A count a flag gives: its default when absent, null for "none".
  const count = (flag, otherwise) => {
    const v = one(flag);
    if (v === undefined) return otherwise;
    if (v === 'none') return null;
    if (!/^\d+$/.test(v)) throw new Error(`${flag} ${v}: a whole number, or none`);
    return Number(v);
  };
  try {
    const port = Number(one('--port') ?? 8091);
    if (!Number.isInteger(port) || port <= 0)
      throw new Error('its port is a number: --port <port>');
    const lend = await start({
      port,
      settings: one('--settings') ?? resolve(homedir(), '.config/scout/settings.json'),
      model: one('--model') ?? null,
      modelName: one('--model-name') ?? null,
      search: one('--search') ?? undefined,
      each: count('--each', 20),
      budget: count('--budget', 200),
      most: count('--most', 3) ?? 3,
      wait: (count('--wait', 120) ?? 120) * 1000,
      keep: one('--keep') ?? null,
    });
    console.log(`scout: at http://localhost:${lend.port}/ : open it here to set it up or try it`);
    for (const [has, what] of [
      [lend.conf.searchKey, 'search key'],
      [lend.conf.model, 'model'],
    ])
      if (!has) console.log(`scout: no ${what} yet. Its page says so; set one there.`);
    const bye = () => {
      const who = [...lend.used.values()].map((u) => `${u.name} ${u.searches}`).join(', ');
      console.log(`scout: stopped. Searches today: ${who || 'none'}.`);
      process.exit(0);
    };
    process.on('SIGINT', bye);
    process.on('SIGTERM', bye);
  } catch (e) {
    console.error(`scout: ${e.message}`);
    process.exit(1);
  }
}

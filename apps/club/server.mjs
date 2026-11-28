// SPDX-License-Identifier: AGPL-3.0-or-later
// The club's allocator: in front of the library's one model, it keeps each
// ring's slots and allowance, keyed by the key svrngs says vouched for the
// request.
//
//   node apps/club/server.mjs --port <port> --backend <url> --slots <n>
//     --allowance <units> --window <seconds> [--test-clock]
//
// svrngs lets in a request whose pass a key the library trusts signed, and
// tells this app only which key vouched (`x-svrngs-vouched`), never a
// person. Whether that key is listed is svrngs's to decide; this app trusts
// the header, so it listens on loopback alone and svrngs carries everyone
// to it.
//
// A chat names the most it may use (`max_tokens`). In one step, with no
// wait inside it, the allocator takes a free slot and reserves that much of
// the key's allowance; only then does the job start. When the job ends it
// settles: the reservation goes, and the completion tokens the model
// reported are spent (an answer that ends with no usage is charged all it
// reserved). Reserved plus spent never passes the allowance. Each key's
// spending starts again at every window, counted from the allocator's start.
//
// The model backend gets the body, `content-type` and `accept`, and nothing
// of svrngs (as apps/spot does). Its protocol is llama-server's: `id_slot`
// names the slot a chat runs in.
//
// The slot count, allowance and window are the library's to choose, so each
// is required. `--test-clock` is for a test that must open a fresh window
// from outside this process: with it, a line `step <seconds>` on standard
// input moves the allocator's clock forward. Without it, standard input is
// never read.

import http from 'node:http';
import { resolve } from 'node:path';
import { Readable } from 'node:stream';
import { fileURLToPath } from 'node:url';
import { createInterface } from 'node:readline';

const whole = (n) => Number.isInteger(n) && n > 0;

/** A header svrngs's door set, read as the UTF-8 it wrote. */
const told = (req, name) => {
  const v = req.headers[name];
  return typeof v === 'string' && v.length ? Buffer.from(v, 'latin1').toString('utf8') : null;
};

/** A key as a log line names it: enough to tell two apart, not the whole key. */
const short = (key) => key.slice(0, 8);

/**
 * The slots and every key's account, with no I/O. `take` reserves a slot
 * and a charge at once or says why not; `settle` gives both back and spends
 * what was used. `now` is the clock, in milliseconds.
 */
export function allocator({ slots, allowance, window, now }) {
  if (!whole(slots)) throw new Error('say how many jobs the model runs at once: --slots <n>');
  if (!whole(allowance)) throw new Error("say each key's units a window: --allowance <units>");
  if (!whole(window)) throw new Error('say how long a window is: --window <seconds>');
  if (typeof now !== 'function') throw new Error('give the allocator its clock');
  const since = now();
  const span = window * 1000;
  const held = Array(slots).fill(null);
  const accounts = new Map();
  const windowAt = () => Math.floor((now() - since) / span);
  const resets = () => new Date(since + (windowAt() + 1) * span);

  // A new window starts spending again; a job running across it keeps its
  // reservation, so it still counts until it settles.
  function account(key) {
    const at = windowAt();
    const a = accounts.get(key) ?? { window: at, spent: 0, reserved: 0 };
    if (a.window !== at) Object.assign(a, { window: at, spent: 0 });
    accounts.set(key, a);
    return a;
  }

  function take(key, charge) {
    if (charge > allowance)
      return { refused: 'never', why: `${charge} is more than a window's ${allowance} units` };
    const a = account(key);
    if (a.spent + a.reserved + charge > allowance)
      return {
        refused: 'spent',
        resets: resets(),
        why: `${a.spent} spent and ${a.reserved} reserved of ${allowance}, so ${charge} more does not fit`,
      };
    const slot = held.indexOf(null);
    if (slot < 0) return { refused: 'busy', why: `all ${slots} slots are running` };
    const ticket = { key, slot, charge, settled: false };
    held[slot] = ticket;
    a.reserved += charge;
    return { ticket };
  }

  function settle(ticket, used) {
    if (ticket.settled) return accountOf(ticket.key);
    ticket.settled = true;
    held[ticket.slot] = null;
    const a = account(ticket.key);
    a.reserved -= ticket.charge;
    a.spent += Math.min(used, ticket.charge);
    return accountOf(ticket.key);
  }

  const accountOf = (key) => {
    const { spent, reserved } = account(key);
    return { spent, reserved, allowance, resets: resets() };
  };

  return { take, settle, accountOf, slots: () => held.map((t) => t?.key ?? null) };
}

/** The completion tokens in the last usage an answer reported, or null for none. */
function usageIn(tail) {
  const usage = [...tail.matchAll(/"usage"\s*:\s*(\{[^{}]*\})/g)].pop()?.[1];
  const used = usage ? JSON.parse(usage).completion_tokens : null;
  return Number.isInteger(used) && used >= 0 ? used : null;
}

/** The allocator, with no listener: `handle(req, res)` answers each request. */
export function club({ backend, now = () => Date.now(), log = console.log, ...terms }) {
  if (!backend) throw new Error("say the model's address: --backend <url>");
  const upstream = backend.replace(/\/$/, '');
  const pool = allocator({ ...terms, now });

  const json = (res, status, body, headers = {}) => {
    res.writeHead(status, { 'content-type': 'application/json', ...headers });
    res.end(JSON.stringify(body));
  };
  const refuse = (res, who, status, why, extra = {}, headers = {}) => {
    log(`club: ${who}, refused: ${why}`);
    json(res, status, { error: { message: why, type: 'club_refused', ...extra } }, headers);
  };

  const handle = async (req, res) => {
    const route = new URL(req.url, 'http://club').pathname;
    if (!(req.method === 'POST' && route === '/v1/chat/completions'))
      return refuse(res, 'nobody', 404, `only a chat is lent, not ${req.method} ${route}`);
    const key = told(req, 'x-svrngs-vouched');
    if (!key)
      return refuse(
        res,
        'nobody',
        401,
        'the club opens only to a pass from a ring the library trusts, carried by svrngs',
      );
    const who = short(key);
    const chunks = [];
    let size = 0;
    for await (const c of req) {
      if ((size += c.length) > 16 << 20) return refuse(res, who, 413, 'a request over 16 MiB');
      chunks.push(c);
    }
    let body;
    try {
      body = JSON.parse(Buffer.concat(chunks));
    } catch {
      return refuse(res, who, 400, 'the body is not JSON');
    }
    const charge = body?.max_tokens;
    if (!whole(charge))
      return refuse(
        res,
        who,
        400,
        'say max_tokens: the most this answer may use is what it reserves',
      );

    const { ticket, refused, why, resets } = pool.take(key, charge);
    if (refused === 'spent') {
      const wait = Math.max(1, Math.ceil((resets - now()) / 1000));
      return refuse(
        res,
        who,
        429,
        `this ring's allowance is used up until ${resets.toISOString()}: ${why}`,
        { resets: resets.toISOString() },
        { 'retry-after': String(wait) },
      );
    }
    if (refused === 'never') return refuse(res, who, 400, `ask for less: ${why}`);
    if (refused === 'busy') return refuse(res, who, 503, `try again soon: ${why}`);
    log(`club: ${who}, slot ${ticket.slot}, reserved ${charge}`);

    const close = (used, how) => {
      const a = pool.settle(ticket, used ?? charge);
      log(
        `club: ${who}, slot ${ticket.slot} free, ${how}: ${a.spent} spent of ${a.allowance} this window`,
      );
    };
    const stop = new AbortController();
    res.on('close', () => stop.abort());
    body.id_slot = ticket.slot;
    // A stream says its usage only when asked to, in its last event.
    if (body.stream) body.stream_options = { ...body.stream_options, include_usage: true };
    let answer;
    try {
      answer = await fetch(`${upstream}/v1/chat/completions`, {
        method: 'POST',
        headers: {
          'content-type': 'application/json',
          accept: req.headers.accept ?? '*/*',
        },
        body: JSON.stringify(body),
        signal: stop.signal,
      });
    } catch (e) {
      close(0, 'never started');
      return refuse(res, who, 502, `the model did not answer: ${e.cause?.code ?? e.message}`);
    }
    if (!answer.ok) {
      close(0, `the model answered ${answer.status}`);
      res.writeHead(502, { 'content-type': 'application/json' });
      return Readable.fromWeb(answer.body).pipe(res);
    }
    res.writeHead(200, {
      'content-type': answer.headers.get('content-type') ?? 'application/json',
    });
    res.flushHeaders();
    let tail = '';
    const stream = Readable.fromWeb(answer.body);
    stream.on('data', (c) => {
      tail = (tail + c).slice(-8192);
      res.write(c);
    });
    stream.on('error', () => {
      const used = usageIn(tail);
      close(used, used === null ? `cut, charged all ${charge}` : `cut at ${used}`);
      res.end();
    });
    stream.on('end', () => {
      const used = usageIn(tail);
      close(used, used === null ? `no usage said, charged all ${charge}` : `settled at ${used}`);
      res.end();
    });
  };
  return { handle, accountOf: pool.accountOf, slots: pool.slots };
}

/** The allocator listening on this computer's loopback alone. */
export async function start({ port, ...options }) {
  const lend = club(options);
  const server = http.createServer(lend.handle);
  await new Promise((done, failed) => server.once('error', failed).listen(port, '127.0.0.1', done));
  return { ...lend, server, port: server.address().port };
}

if (process.argv[1] && fileURLToPath(import.meta.url) === resolve(process.argv[1])) {
  const one = (flag) => {
    const i = process.argv.indexOf(flag);
    return i < 0 ? null : process.argv[i + 1];
  };
  let ahead = 0;
  const testClock = process.argv.includes('--test-clock');
  try {
    const port = Number(one('--port'));
    if (!Number.isInteger(port) || port < 0) throw new Error('say its port: --port <port>');
    const lend = await start({
      port,
      backend: one('--backend'),
      slots: Number(one('--slots')),
      allowance: Number(one('--allowance')),
      window: Number(one('--window')),
      now: testClock ? () => Date.now() + ahead : () => Date.now(),
    });
    console.log(`club: in front of ${one('--backend')}, at http://127.0.0.1:${lend.port}/`);
    if (testClock) {
      console.log('club: test clock on: "step <seconds>" on standard input moves it forward');
      createInterface({ input: process.stdin }).on('line', (line) => {
        const step = line.match(/^step (\d+)$/);
        if (!step) return console.log(`club: test clock: "${line}" is not "step <seconds>"`);
        ahead += Number(step[1]) * 1000;
        console.log(`club: test clock stepped ${step[1]} s`);
      });
    }
  } catch (e) {
    console.error(`club: ${e.message}`);
    process.exit(1);
  }
}

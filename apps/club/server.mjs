// SPDX-License-Identifier: AGPL-3.0-or-later
// The club's allocator: in front of the library's one model, it keeps each
// ring's slots and allowance, keyed by the key svrngs says vouched for the
// request.
//
//   node apps/club/server.mjs --port <port> --backend <url> --slots <n>
//     --per-key <n> --queue <n> --allowance <units> --window <seconds>
//     [--test-clock]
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
// A key runs at most `--per-key` jobs at once. A streamed chat that finds
// no slot it may take waits in a line of at most `--queue`, first come
// first served. Its allowance is judged when its ring may run: one under
// its ring's limit that cannot fit is refused at once, and one in line that
// no longer fits at its turn is refused then, as its last event.
//
// A waiting chat's head is answered at once, `200` and a line saying it
// waits, so svrngs's door watches it from the start: when the door cuts it
// (its key was removed), the connection closes and the chat leaves the line
// before it ever starts. A closed connection stops a running job too. Its
// slot frees only when the model says, at `GET /slots`, that the slot no
// longer runs: a stop the model has not finished still holds its slot.
//
// A retry is not a second job. svrngs tells a marked ask's mark
// (`x-svrngs-ask`, a hash of the holder, the lend and the client's
// `Idempotency-Key`), the same whichever ring's pass the retry comes under,
// and the allocator keys each ask by that mark alone: a retry of an ask
// that runs, waits or was answered starts nothing and is charged nothing,
// to its ring or another. An answered ask is remembered until the window
// it was charged in ends; one that never ran (it left the line, or the
// model did not take it) is forgotten, so it may be asked again. An ask
// with no mark is always a new one.
//
// The model backend gets the body, `content-type` and `accept`, and nothing
// of svrngs (as apps/spot does). Its protocol is llama-server's: `id_slot`
// names the slot a chat runs in.
//
// The slots, per-key jobs, line, allowance and window are the library's to
// choose, so each is required. `--test-clock` is for a test that must open
// a fresh window from outside this process: with it, a line `step
// <seconds>` on standard input moves the allocator's clock forward. Without
// it, standard input is never read.

import http from 'node:http';
import { resolve } from 'node:path';
import { Readable } from 'node:stream';
import { fileURLToPath } from 'node:url';
import { createInterface } from 'node:readline';

const whole = (n) => Number.isInteger(n) && n > 0;

/**
 * How often a stopped job's slot is asked after, in milliseconds: a slot is
 * held until the model says it is free, and this only sets how soon after
 * that the next job starts.
 */
const ASK_SLOTS_EVERY = 100;

/** A header svrngs's door set, read as the UTF-8 it wrote. */
const told = (req, name) => {
  const v = req.headers[name];
  return typeof v === 'string' && v.length ? Buffer.from(v, 'latin1').toString('utf8') : null;
};

/** A key as a log line names it: enough to tell two apart, not the whole key. */
const short = (key) => key.slice(0, 8);

/**
 * The slots and every key's account, with no I/O. `take` reserves a slot
 * and a charge at once or says why not; `settle` drops the reservation and
 * spends what was used; `free` gives the slot back. `now` is the clock, in
 * milliseconds.
 */
export function allocator({ slots, perKey, allowance, window, now }) {
  if (!whole(slots)) throw new Error('say how many jobs the model runs at once: --slots <n>');
  if (!whole(perKey)) throw new Error('say how many jobs one key runs at once: --per-key <n>');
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
    // A ring at its limit waits before its allowance is judged: what its
    // running job settles at decides whether this one fits.
    const live = held.filter((t) => t?.key === key).length;
    if (live >= perKey)
      return { refused: 'busy', why: `this ring already runs ${live} of its ${perKey} at once` };
    const a = account(key);
    if (a.spent + a.reserved + charge > allowance)
      return {
        refused: 'spent',
        resets: resets(),
        why: `${a.spent} spent and ${a.reserved} reserved of ${allowance}, so ${charge} more does not fit`,
      };
    const slot = held.indexOf(null);
    if (slot < 0) return { refused: 'busy', why: `all ${slots} slots are running` };
    const ticket = { key, slot, charge, settled: false, freed: false };
    held[slot] = ticket;
    a.reserved += charge;
    return { ticket };
  }

  function settle(ticket, used) {
    if (ticket.settled) return accountOf(ticket.key);
    ticket.settled = true;
    const a = account(ticket.key);
    a.reserved -= ticket.charge;
    a.spent += Math.min(used, ticket.charge);
    return accountOf(ticket.key);
  }

  function free(ticket) {
    if (ticket.freed) return;
    ticket.freed = true;
    held[ticket.slot] = null;
  }

  const accountOf = (key) => {
    const { spent, reserved } = account(key);
    return { spent, reserved, allowance, resets: resets() };
  };

  return { take, settle, free, accountOf, slots: () => held.map((t) => t?.key ?? null) };
}

/**
 * The completion tokens in the last usage an answer reported, or null for
 * none. Read by its key alone: llama-server's usage holds objects of its
 * own (`prompt_tokens_details`), and a long answer that is not a stream
 * keeps only its tail here, so neither the usage nor the answer can be
 * parsed whole. Text the model writes is a JSON string, where its quotes
 * are escaped, so no answer's words can match.
 */
function usageIn(tail) {
  const said = [...tail.matchAll(/"completion_tokens"\s*:\s*(\d+)/g)].pop()?.[1];
  return said === undefined ? null : Number(said);
}

/** The allocator, with no listener: `handle(req, res)` answers each request. */
export function club({ backend, queue, now = () => Date.now(), log = console.log, ...terms }) {
  if (!backend) throw new Error("say the model's address: --backend <url>");
  if (!Number.isInteger(queue) || queue < 0)
    throw new Error('say how many chats may wait in line: --queue <n>');
  const upstream = backend.replace(/\/$/, '');
  const pool = allocator({ ...terms, now });
  const line = [];
  // Each marked ask, by its mark alone: `{ state }`, where state is
  // 'waits', 'runs', or 'answered' with `until`, its window's end.
  const asks = new Map();
  const forget = ({ mark }) => mark && asks.delete(mark);
  const remember = ({ mark }, state, until) => mark && asks.set(mark, { state, until });
  const RETRIED = {
    waits: 'this ask already waits in line',
    runs: 'this ask is already running',
    answered: 'this ask was already answered',
  };
  // What a retry of `mark` meets, or null when it is a new ask.
  const retried = (mark) => {
    for (const [m, a] of asks) if (a.state === 'answered' && now() >= a.until) asks.delete(m);
    const a = mark && asks.get(mark);
    return a ? `${RETRIED[a.state]}, under the ring that first sent it` : null;
  };

  const json = (res, status, body, headers = {}) => {
    res.writeHead(status, { 'content-type': 'application/json', ...headers });
    res.end(JSON.stringify(body));
  };
  const refuse = (res, who, status, why, extra = {}, headers = {}) => {
    log(`club: ${who}, refused: ${why}`);
    if (!res.headersSent)
      return json(
        res,
        status,
        { error: { message: why, type: 'club_refused', ...extra } },
        headers,
      );
    // A waiting chat's head is already sent: the refusal is its last event.
    const error = { message: why, type: 'club_refused', status, ...extra };
    res.end(`data: ${JSON.stringify({ error })}\n\n`);
  };

  // A slot freed: the first in line whose ring may run now starts. One that
  // no longer fits its allowance is refused, and the rest are asked again.
  const next = () => {
    for (let i = 0; i < line.length;) {
      const waiting = line[i];
      const { ticket, refused, why, resets } = pool.take(waiting.key, waiting.charge);
      if (refused === 'busy') {
        i += 1;
        continue;
      }
      line.splice(i, 1);
      if (ticket) run(waiting, ticket);
      else {
        forget(waiting);
        refuse(
          waiting.res,
          waiting.who,
          429,
          `this ring's allowance is used up until ${resets.toISOString()}: ${why}`,
          { resets: resets.toISOString() },
        );
      }
    }
  };

  // The model's own word that `slot` runs nothing, asked until it says so.
  const stopped = async (slot, who) => {
    let said = false;
    for (;;) {
      try {
        const r = await fetch(`${upstream}/slots`);
        const s = r.ok ? (await r.json()).find((x) => x.id === slot) : null;
        if (s && !s.is_processing) return;
        if (!s && !said) log(`club: ${who}, slot ${slot}: the model's /slots does not list it`);
      } catch (e) {
        if (!said)
          log(`club: ${who}, slot ${slot}: the model's /slots did not answer: ${e.message}`);
      }
      said = true;
      // Unref'd: asking after a slot never keeps the process alive alone.
      await new Promise((done) => setTimeout(done, ASK_SLOTS_EVERY).unref());
    }
  };

  const wait = (waiting, why) => {
    line.push(waiting);
    const ahead = line.length - 1;
    log(`club: ${waiting.who}, waits in line, ${ahead} ahead: ${why}`);
    waiting.res.writeHead(200, { 'content-type': 'text/event-stream' });
    waiting.res.write(`: waits in line, ${ahead} ahead: ${why}\n\n`);
    waiting.res.on('close', () => {
      const at = line.indexOf(waiting);
      if (at < 0) return;
      line.splice(at, 1);
      forget(waiting);
      log(`club: ${waiting.who}, left the line before it started`);
    });
  };

  const run = async (asked, ticket) => {
    const { who, charge, body, req, res } = asked;
    remember(asked, 'runs');
    log(`club: ${who}, slot ${ticket.slot}, reserved ${charge}`);
    const settle = (used, how) => {
      const a = pool.settle(ticket, used ?? charge);
      remember(asked, 'answered', a.resets.getTime());
      log(`club: ${who}, slot ${ticket.slot}, ${how}: ${a.spent} spent of ${a.allowance}`);
    };
    const free = (how) => {
      pool.free(ticket);
      log(`club: ${who}, slot ${ticket.slot} free, ${how}`);
      next();
    };
    // A stopped job may still run in the model: its slot is held until the
    // model says it is not.
    const stop = async (used, how) => {
      settle(used, how);
      if (!res.writableEnded) res.end();
      log(`club: ${who}, slot ${ticket.slot} stopping, held until the model says it stopped`);
      await stopped(ticket.slot, who);
      free('the model says it stopped');
    };
    const halt = new AbortController();
    res.on('close', () => halt.abort());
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
        signal: halt.signal,
      });
    } catch (e) {
      if (halt.signal.aborted) return stop(0, 'closed before the model answered');
      settle(0, 'never started');
      forget(asked);
      free('never started');
      return refuse(res, who, 502, `the model did not answer: ${e.cause?.code ?? e.message}`);
    }
    if (!answer.ok) {
      settle(0, `the model answered ${answer.status}`);
      forget(asked);
      free(`the model answered ${answer.status}`);
      if (res.headersSent) return refuse(res, who, 502, `the model answered ${answer.status}`);
      res.writeHead(502, { 'content-type': 'application/json' });
      return Readable.fromWeb(answer.body).pipe(res);
    }
    if (!res.headersSent) {
      res.writeHead(200, {
        'content-type': answer.headers.get('content-type') ?? 'application/json',
      });
      res.flushHeaders();
    }
    let tail = '';
    const stream = Readable.fromWeb(answer.body);
    stream.on('data', (c) => {
      tail = (tail + c).slice(-8192);
      res.write(c);
    });
    stream.on('error', () => {
      const used = usageIn(tail);
      stop(used, used === null ? `cut, charged all ${charge}` : `cut at ${used}`);
    });
    stream.on('end', () => {
      const used = usageIn(tail);
      settle(used, used === null ? `no usage said, charged all ${charge}` : `settled at ${used}`);
      res.end();
      free('the answer ended');
    });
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

    const asked = { key, who, charge, body, req, res, mark: told(req, 'x-svrngs-ask') };
    const again = retried(asked.mark);
    if (again)
      return refuse(
        res,
        who,
        409,
        `${again}: a retry starts no second job and is charged nothing; to ask again, send a new Idempotency-Key`,
      );
    const { ticket, refused, why, resets } = pool.take(key, charge);
    if (ticket) return run(asked, ticket);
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
    // Only a stream can say it waits, so only a stream joins the line.
    if (!body.stream)
      return refuse(res, who, 503, `try again soon, or ask with stream: true to wait: ${why}`);
    if (line.length >= queue)
      return refuse(res, who, 503, `try again soon: ${why}, and ${queue} already wait`);
    remember(asked, 'waits');
    wait(asked, why);
  };
  return { handle, accountOf: pool.accountOf, slots: pool.slots, waiting: () => line.length };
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
      perKey: Number(one('--per-key')),
      queue: one('--queue') === null ? undefined : Number(one('--queue')),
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

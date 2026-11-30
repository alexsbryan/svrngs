// SPDX-License-Identifier: AGPL-3.0-or-later
// The club's fixture model backend: a stand-in for one model on the
// library's computer, whose every job the test starts, holds, feeds and ends.
//
//   node apps/club/backend.mjs --port <port> --slots <n> --usage <tokens>
//
// It speaks the part of llama-server's protocol the allocator uses, so the
// same allocator runs against it and against a real llama-server (a probe of
// llama-server b10180 with `-np 2`: a chat naming `id_slot` ran in that slot,
// and `GET /slots` listed `{ id, is_processing }` for each):
//
// - `POST /v1/chat/completions`, its body naming `id_slot`, starts a job in
//   that slot and streams it as server-sent events. A slot already busy is
//   refused 503 where llama-server would queue: a fixture that queued would
//   hide an allocator that started more jobs than it holds slots.
// - The stop signal is the job's connection closing, as llama-server takes
//   it. The confirmation is `GET /slots` no longer saying the slot is
//   processing. A stop the test holds (`hold-stops`) keeps the job stopping,
//   its slot processing, until the test confirms it.
//
// The test drives it under `/fixture`, which the allocator never forwards to:
//
//   GET  /fixture                     starts, stops, refused, usage, jobs
//                                     (each with the header names it came with)
//   POST /fixture/usage               { usage }: what each job reports at its end
//   POST /fixture/hold-stops          { hold }: hold each stop until confirmed
//   POST /fixture/jobs/<id>/write     { text }: one chunk of output
//   POST /fixture/jobs/<id>/end       { usage? }: its usage, then the end
//   POST /fixture/jobs/<id>/confirm   a held stop, now stopped
//
// The slot count and usage are the test's fixture values, so both are said.

import http from 'node:http';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const tokens = (n) => Number.isInteger(n) && n >= 0;

/** A job's states. Running and stopping hold the slot; done and stopped free it. */
const HOLDS_SLOT = new Set(['running', 'stopping']);

export function backend({ slots, usage }) {
  if (!Number.isInteger(slots) || slots < 1) throw new Error('say how many slots: --slots <n>');
  if (!tokens(usage)) throw new Error('say what each job reports: --usage <tokens>');
  const state = { starts: 0, stops: 0, refused: 0, usage, holdStops: false };
  const jobs = new Map();
  const busy = (slot) => [...jobs.values()].some((j) => j.slot === slot && HOLDS_SLOT.has(j.state));

  const event = (res, data) => res.write(`data: ${JSON.stringify(data)}\n\n`);
  const job = {
    write(j, text) {
      if (j.state !== 'running') return false;
      event(j.res, { id: j.id, choices: [{ index: 0, delta: { content: text } }] });
      return true;
    },
    end(j, used = state.usage) {
      if (j.state !== 'running' || !tokens(used)) return false;
      j.state = 'done';
      const counted = { prompt_tokens: 0, completion_tokens: used, total_tokens: used };
      event(j.res, { id: j.id, choices: [], usage: counted });
      j.res.end('data: [DONE]\n\n');
      return true;
    },
    confirm(j) {
      if (j.state !== 'stopping') return false;
      j.state = 'stopped';
      return true;
    },
  };

  function start(req, res, body) {
    const slot = body.id_slot ?? [...Array(slots).keys()].find((s) => !busy(s));
    if (!Number.isInteger(slot) || slot < 0 || slot >= slots || busy(slot)) {
      state.refused += 1;
      return answer(res, 503, {
        error: `slot ${body.id_slot ?? 'free'} is busy or not one of ${slots}`,
      });
    }
    state.starts += 1;
    const j = {
      id: `job-${state.starts}`,
      slot,
      state: 'running',
      max_tokens: body.max_tokens ?? null,
      // What reached the model beside the body, so a test can say nothing
      // of svrngs or the library did.
      heads: Object.keys(req.headers).sort(),
      res,
    };
    jobs.set(j.id, j);
    res.on('close', () => {
      if (j.state !== 'running') return;
      state.stops += 1;
      j.state = 'stopping';
      if (!state.holdStops) job.confirm(j);
    });
    res.writeHead(200, { 'content-type': 'text/event-stream', 'x-fixture-job': j.id });
    res.flushHeaders();
  }

  const view = () => ({
    starts: state.starts,
    stops: state.stops,
    refused: state.refused,
    usage: state.usage,
    holdStops: state.holdStops,
    jobs: [...jobs.values()].map(({ id, slot, state, max_tokens, heads }) => ({
      id,
      slot,
      state,
      max_tokens,
      heads,
    })),
  });

  function control(path, body) {
    if (path === '/fixture/usage' && tokens(body.usage)) return ((state.usage = body.usage), true);
    if (path === '/fixture/hold-stops' && typeof body.hold === 'boolean')
      return ((state.holdStops = body.hold), true);
    const [, id, verb] = path.match(/^\/fixture\/jobs\/([^/]+)\/(write|end|confirm)$/) ?? [];
    const j = jobs.get(id);
    if (!j) return false;
    if (verb === 'write') return typeof body.text === 'string' && job.write(j, body.text);
    if (verb === 'end') return job.end(j, body.usage);
    return job.confirm(j);
  }

  async function handle(req, res) {
    const path = new URL(req.url, 'http://fixture').pathname;
    if (req.method === 'GET' && path === '/slots')
      return answer(
        res,
        200,
        [...Array(slots).keys()].map((id) => ({ id, is_processing: busy(id) })),
      );
    if (req.method === 'GET' && path === '/fixture') return answer(res, 200, view());
    if (req.method !== 'POST') return answer(res, 404, { error: `no ${req.method} ${path} here` });
    let text = '';
    for await (const c of req) text += c;
    let body;
    try {
      body = text ? JSON.parse(text) : {};
    } catch {
      return answer(res, 400, { error: 'the body is not JSON' });
    }
    if (path === '/v1/chat/completions') return start(req, res, body);
    if (!path.startsWith('/fixture/')) return answer(res, 404, { error: `no POST ${path} here` });
    return control(path, body)
      ? answer(res, 200, view())
      : answer(res, 409, { error: `${path} does not apply now`, ...view() });
  }

  return { handle, view, jobs, job, state };
}

function answer(res, status, data) {
  res.writeHead(status, { 'content-type': 'application/json' });
  res.end(JSON.stringify(data));
}

/** The backend on this computer's loopback, on `port` (0 for any free one). */
export async function start({ port, ...options }) {
  const model = backend(options);
  const server = http.createServer(model.handle);
  await new Promise((done, failed) => server.once('error', failed).listen(port, '127.0.0.1', done));
  return { ...model, server, port: server.address().port };
}

if (process.argv[1] && fileURLToPath(import.meta.url) === resolve(process.argv[1])) {
  const one = (flag) => {
    const i = process.argv.indexOf(flag);
    return i < 0 ? null : Number(process.argv[i + 1]);
  };
  try {
    const port = one('--port');
    if (!Number.isInteger(port) || port < 0) throw new Error('say its port: --port <port>');
    const model = await start({ port, slots: one('--slots'), usage: one('--usage') });
    console.log(
      `club backend: ${model.state.usage} tokens a job, at http://127.0.0.1:${model.port}/`,
    );
  } catch (e) {
    console.error(`club backend: ${e.message}`);
    process.exit(1);
  }
}

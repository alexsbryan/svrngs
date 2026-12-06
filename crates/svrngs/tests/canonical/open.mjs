// A lend of the canonical group opened on a member's computer, as a program
// there opens it (canonical/walk.rs): a lend at an address through
// apps/client/svrngs.mjs, asking as the computer's person, and a port with
// Play on at the address Play gave. What comes back is held to what its
// stand-in sends (stand-in.mjs).
//
//   node open.mjs <data dir> <kind> <its address: an origin, or 127.0.0.1:<port>>
//
// Prints one JSON line: `{"ok": true}`; `{"ok": false, "why": ...}`; or, for
// an answer svrngs made in the lend's place, `{"refused": <its kind,
// x-svrngs-refused>, "status": ..., "words": ...}`.
import { createHash, randomBytes } from 'node:crypto';
import { createSocket } from 'node:dgram';
import { once } from 'node:events';
import { readFileSync } from 'node:fs';
import http from 'node:http';
import net from 'node:net';
import { join } from 'node:path';

import { code, svrngs } from '../../../../apps/client/svrngs.mjs';
import { FILM, FILM_SHA256, TILES, frame, page, unframe } from './stand-in.mjs';

const [dir, kind, at] = process.argv.slice(2);
const said = (line) => {
  console.log(JSON.stringify(line));
  process.exit(0);
};
const held = (ok, why) => ok || said({ ok: false, why });
const within = (ms, what) =>
  setTimeout(() => said({ ok: false, why: `${what}: nothing within ${ms / 1000} s` }), ms).unref();

/** `GET`, or `init`, of `path` at the lend: its answer, or the refusal said. */
async function asked(path, init) {
  const answer = await svrngs(dir).fetch(new URL(path, at).href, init);
  const body = Buffer.from(await answer.arrayBuffer());
  const refused = answer.headers.get('x-svrngs-refused');
  if (refused) {
    const words = JSON.parse(body.toString()).error;
    said({ refused, status: answer.status, words });
  }
  return { answer, body };
}

/** A WebSocket at the lend, on a connection svrngs proved, its echo of `sent`. */
async function echoed(sent) {
  const api = new URL(readFileSync(join(dir, 'api'), 'utf8').trim());
  const token = readFileSync(join(dir, 'token'), 'utf8');
  const agent = new http.Agent({ keepAlive: true, maxSockets: 1 });
  let socket;
  agent.createConnection = () => (socket = net.connect(Number(api.port), api.hostname));
  const request = (host, path, options) =>
    http.request({
      agent,
      host: api.hostname,
      port: api.port,
      path,
      ...options,
      headers: { host, ...options.headers },
    });
  const challenge = randomBytes(32).toString('hex');
  const proving = request(api.host, '/v1/proof', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
  });
  proving.end(JSON.stringify({ challenge }));
  const [proved] = await once(proving, 'response');
  const chunks = [];
  for await (const c of proved) chunks.push(c);
  const { nonce } = JSON.parse(Buffer.concat(chunks).toString());
  const ends = (address, port) =>
    net.isIPv6(address) ? `[${address}]:${port}` : `${address}:${port}`;
  const asking = code(
    token,
    nonce,
    ends(socket.localAddress, socket.localPort),
    ends(socket.remoteAddress, socket.remotePort),
  );
  const upgrade = request(new URL(at).host, '/', {
    headers: {
      authorization: `Svrngs ${asking}`,
      connection: 'Upgrade',
      upgrade: 'websocket',
      'sec-websocket-version': '13',
      'sec-websocket-key': randomBytes(16).toString('base64'),
    },
  });
  upgrade.end();
  upgrade.on('response', (r) =>
    said({ ok: false, why: `the WebSocket was answered ${r.statusCode}, not switched` }),
  );
  const [, line] = await once(upgrade, 'upgrade');
  line.write(frame(sent, randomBytes(4)));
  let got = Buffer.alloc(0);
  for await (const c of line) {
    got = Buffer.concat([got, c]);
    const back = unframe(got);
    if (back) return (line.destroy(), back);
  }
  return null;
}

within(60_000, `${kind} at ${at}`);
if (kind === 'walkie') {
  const [host, port] = at.split(':');
  const program = createSocket('udp4');
  const sent = Buffer.from('over, by UDP');
  program.on('message', (m) =>
    said(m.equals(sent) ? { ok: true } : { ok: false, why: `heard ${m}` }),
  );
  const send = () => program.send(sent, Number(port), host);
  program.bind(0, '127.0.0.1', send);
  setInterval(send, 500);
} else if (kind === 'board') {
  const [host, port] = at.split(':');
  const sent = Buffer.from('pinned, by TCP');
  const program = net.connect(Number(port), host, () => program.write(sent));
  program.on('error', (e) => said({ ok: false, why: `${e}` }));
  let got = Buffer.alloc(0);
  for await (const c of program) {
    got = Buffer.concat([got, c]);
    if (got.length >= sent.length) said(held(got.equals(sent), `heard ${got}`) && { ok: true });
  }
  said({ ok: false, why: `closed after ${got}` });
} else if (kind === 'tiles') {
  const { answer, body } = await asked('/', { headers: { 'accept-encoding': 'gzip' } });
  held(answer.status === 200, `answered ${answer.status}`);
  held(
    answer.headers.get('content-encoding') === 'gzip',
    `its encoding ${answer.headers.get('content-encoding')}`,
  );
  said(
    held(body.equals(TILES), `${body.length} bytes, not the ${TILES.length} tiles sent`) && {
      ok: true,
    },
  );
} else if (kind === 'films') {
  const { answer, body } = await asked('/', { headers: { range: 'bytes=1000000-1065535' } });
  held(answer.status === 206, `a range answered ${answer.status}`);
  held(
    body.equals(FILM.subarray(1000000, 1065536)),
    `a range's ${body.length} bytes are not the film's`,
  );
  const whole = await asked('/');
  const sha = createHash('sha256').update(whole.body).digest('hex');
  held(
    sha === FILM_SHA256,
    `the film streamed whole is ${whole.body.length} bytes, hashing ${sha}`,
  );
  const sent = 'a WebSocket, sent back';
  const back = await echoed(sent);
  said(held(back?.toString() === sent, `the WebSocket answered ${back}`) && { ok: true });
} else {
  const { answer, body } = await asked('/');
  held(answer.status === 200 && body.toString() === page(kind), `GET: ${answer.status} ${body}`);
  const sent = `{"from":"a POST to ${kind}, sent back"}`;
  const posted = await asked('/', { method: 'POST', body: sent });
  said(
    held(posted.body.toString() === sent, `POST: ${posted.answer.status} ${posted.body}`) && {
      ok: true,
    },
  );
}

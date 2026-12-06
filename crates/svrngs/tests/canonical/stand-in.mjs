// A program the canonical group lends (canonical/walk.rs, its MANIFEST.tsv):
// one stand-in a lend, on the port the fixture lent, started fresh each
// round. What each answers is fixed here and read back by open.mjs, which
// imports these constants, so the two cannot drift.
//
//   node stand-in.mjs <kind> <port>
//
// Prints `ready` once it listens, or `taken` and exits 3 when another
// program holds the port: the round is could-not-judge, not failed.
import { createHash } from 'node:crypto';
import { createSocket } from 'node:dgram';
import { createServer } from 'node:http';
import { createServer as createTcp } from 'node:net';
import { pathToFileURL } from 'node:url';
import { gzipSync } from 'node:zlib';

/** What a page lend (notes, away, spare) answers a GET with: its name in it. */
export const page = (kind) => `${kind}: read back whole.\n`;
/** What tiles answers, gzip alone, whatever the asker accepts. */
export const TILES = gzipSync(Buffer.from('tile '.repeat(4096)), { level: 9 });
/** The film films streams: 16 MiB, each byte from its place, so any slice is known. */
export const FILM = Buffer.alloc(16 * 1024 * 1024, 0);
for (let i = 0; i < FILM.length; i++) FILM[i] = (i * 31 + (i >>> 11)) & 0xff;
export const FILM_SHA256 = createHash('sha256').update(FILM).digest('hex');

/** A WebSocket frame's payload, unmasked, and the frame that echoes it (RFC 6455 §5.2). */
export function frame(data, mask = null) {
  const head = [0x81];
  const len = data.length;
  const masked = mask ? 0x80 : 0;
  if (len < 126) head.push(masked | len);
  else head.push(masked | 126, len >> 8, len & 0xff);
  const body = Buffer.from(data);
  if (mask) for (let i = 0; i < body.length; i++) body[i] ^= mask[i % 4];
  return Buffer.concat([Buffer.from(head), mask ? Buffer.from(mask) : Buffer.alloc(0), body]);
}

/** The first whole frame in `bytes`: its payload, unmasked, or null for too few bytes. */
export function unframe(bytes) {
  if (bytes.length < 2) return null;
  let len = bytes[1] & 0x7f;
  let at = 2;
  if (len === 126) {
    if (bytes.length < 4) return null;
    len = bytes.readUInt16BE(2);
    at = 4;
  }
  const mask = bytes[1] & 0x80 ? bytes.subarray(at, (at += 4)) : null;
  if (bytes.length < at + len) return null;
  const body = Buffer.from(bytes.subarray(at, at + len));
  if (mask) for (let i = 0; i < body.length; i++) body[i] ^= mask[i % 4];
  return body;
}

const http = (kind) =>
  createServer((q, r) => {
    const got = [];
    q.on('data', (c) => got.push(c));
    q.on('end', () => {
      if (kind === 'tiles')
        return r
          .writeHead(200, { 'content-type': 'text/plain', 'content-encoding': 'gzip' })
          .end(TILES);
      if (kind !== 'films')
        return r
          .writeHead(200, { 'content-type': 'text/plain' })
          .end(q.method === 'POST' ? Buffer.concat(got) : page(kind));
      const range = /^bytes=(\d+)-(\d+)$/.exec(q.headers.range ?? '');
      if (!range) return r.writeHead(200, { 'content-type': 'video/mp4' }).end(FILM);
      const [from, to] = [Number(range[1]), Number(range[2])];
      r.writeHead(206, {
        'content-type': 'video/mp4',
        'content-range': `bytes ${from}-${to}/${FILM.length}`,
      }).end(FILM.subarray(from, to + 1));
    });
  }).on('upgrade', (q, socket) => {
    const accept = createHash('sha1')
      .update(`${q.headers['sec-websocket-key']}258EAFA5-E914-47DA-95CA-C5AB0DC85B11`)
      .digest('base64');
    socket.write(
      `HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`,
    );
    let held = Buffer.alloc(0);
    socket.on('data', (c) => {
      held = Buffer.concat([held, c]);
      const said = unframe(held);
      if (said) socket.write(frame(said));
    });
  });

// Run, not imported by open.mjs.
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [kind, port] = process.argv.slice(2);
  const served =
    kind === 'walkie'
      ? createSocket('udp4').on('message', (m, from) => served.send(m, from.port, from.address))
      : kind === 'board'
        ? createTcp((c) => c.pipe(c))
        : http(kind);
  served.on('error', (e) => {
    console.log(e.code === 'EADDRINUSE' ? 'taken' : `failed: ${e}`);
    process.exit(3);
  });
  const ready = () => console.log('ready');
  if (kind === 'walkie') served.bind(Number(port), '127.0.0.1', ready);
  else served.listen(Number(port), '127.0.0.1', ready);
}

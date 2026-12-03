import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { open } from 'node:fs/promises';
import { join } from 'node:path';
import { pipeline } from 'node:stream/promises';

const MAX_CLIP = 16 * 1024 * 1024;
export const RENDER_MS = 30_000;
export const CLIP_TYPE = 'video/mp2t';

export async function clipBytes(stream) {
  const chunks = [];
  let size = 0;
  for await (const chunk of stream) {
    size += chunk.length;
    if (size > MAX_CLIP) throw new Error('Clip exceeds 16 MiB');
    chunks.push(chunk);
  }
  if (size === 0) throw new Error('Empty clip');
  return Buffer.concat(chunks, size);
}

export async function ffmpeg(args, { input, signal, cwd } = {}) {
  const child = spawn('ffmpeg', ['-nostdin', '-hide_banner', '-loglevel', 'error', ...args], {
    cwd,
    signal,
    stdio: [input ? 'pipe' : 'ignore', 'pipe', 'inherit'],
    windowsHide: true,
  });
  const done = new Promise((resolve, reject) => {
    child.once('error', reject);
    child.once('close', (code) => {
      if (code === 0) resolve();
      else reject(new Error(`ffmpeg exited ${code ?? 'without a status'}`));
    });
  });
  if (input) {
    child.stdin.on('error', (error) => {
      if (error.code !== 'EPIPE') console.error(error.message);
    });
    child.stdin.end(input);
  }
  const output = input ? clipBytes(child.stdout) : child.stdout.resume();
  try {
    const [bytes] = await Promise.all([output, done]);
    return bytes;
  } finally {
    if (child.exitCode === null && child.signalCode === null) child.kill();
  }
}

export function serve(role, port, folder) {
  let busy = false;
  const server = createServer(async (req, res) => {
    function reply(status, text) {
      res.writeHead(status, { 'content-type': 'text/plain; charset=utf-8' }).end(text);
    }
    if (req.method === 'GET' && req.url === '/') return reply(200, `Megatron ${role}\n`);
    // The lend door sets this on named group requests.
    if (!req.headers['x-svrngs-key']) return reply(403, 'Open this through the group lend');

    if (role === 'camera') {
      const name = /^\/clips\/(0|[1-9][0-9]{0,3})$/.exec(req.url)?.[1];
      if (req.method !== 'GET' || name === undefined) return reply(404, 'No such route');
      try {
        const file = await open(join(folder, `${name}.ts`));
        try {
          const { size } = await file.stat();
          if (!size || size > MAX_CLIP) return reply(422, 'Clip is empty or exceeds 16 MiB');
          res.writeHead(200, { 'content-type': CLIP_TYPE, 'content-length': size });
          await pipeline(file.createReadStream({ autoClose: false }), res);
        } finally {
          await file.close();
        }
      } catch (error) {
        if (res.headersSent) res.destroy(error);
        else if (error.code === 'ENOENT') reply(404, 'Clip not ready');
        else {
          console.error(`Camera clip ${name}: ${error.message}`);
          reply(500, 'Camera could not read the clip');
        }
      }
      return;
    }

    if (req.method !== 'POST' || req.url !== '/render') return reply(404, 'No such route');
    if (busy) return reply(409, 'Worker is already rendering');
    if (req.headers['content-type'] !== CLIP_TYPE) return reply(415, 'Expected a MPEG-TS clip');
    busy = true;
    const finished = new AbortController();
    res.once('close', () => finished.abort());
    try {
      const input = await clipBytes(req);
      console.log(`Rendering ${input.length} bytes for ${req.headers['x-svrngs-key']}`);
      // Accept only transport streams and a pipe, with a fixed operation.
      const output = await ffmpeg(
        [
          '-copyts',
          '-protocol_whitelist',
          'pipe',
          '-f',
          'mpegts',
          '-i',
          'pipe:0',
          '-map',
          '0:v:0',
          '-map',
          '0:a:0?',
          '-c:v',
          'libx264',
          '-preset',
          'medium',
          '-pix_fmt',
          'yuv420p',
          '-threads',
          '2',
          '-fps_mode',
          'passthrough',
          '-c:a',
          'copy',
          // Keep the camera's clock and allow each clip its own continuity counters.
          '-mpegts_copyts',
          '1',
          '-mpegts_flags',
          '+initial_discontinuity',
          '-f',
          'mpegts',
          'pipe:1',
        ],
        { input, signal: AbortSignal.any([finished.signal, AbortSignal.timeout(RENDER_MS)]) },
      );
      res.writeHead(200, { 'content-type': CLIP_TYPE, 'content-length': output.length });
      res.end(output);
    } catch (error) {
      console.error(`Render refused: ${error.message}`);
      if (!res.destroyed) reply(422, 'Worker could not render the clip');
    } finally {
      busy = false;
    }
  });
  server.requestTimeout = 30_000;
  server.listen(port, '127.0.0.1', () => console.log(`Megatron ${role}: ${server.address().port}`));
}

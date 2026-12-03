import { appendFile, link, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { dirname, join, resolve } from 'node:path';
import { setTimeout as wait } from 'node:timers/promises';
import { svrngs } from '../client/svrngs.mjs';
import { clipBytes, ffmpeg, CLIP_TYPE, RENDER_MS, serve } from './media.mjs';

const usage = `node apps/megatron/megatron.mjs camera PORT CLIP_FOLDER
node apps/megatron/megatron.mjs worker PORT
node apps/megatron/megatron.mjs record GROUP CAMERA OUTPUT.mp4 COUNT WORKER [WORKER ...] [-- CAPTIONS.vtt]`;

async function offered(record, groupName) {
  const { groups } = await record.ask('/v1/groups');
  const matches = groups.filter((group) => group.id === groupName || group.name === groupName);
  if (matches.length !== 1) throw new Error(`Name one group by exact name or id: ${groupName}`);
  const { lent } = await record.ask(`/v1/lends?namespace=${encodeURIComponent(matches[0].id)}`);
  return (name, role) => {
    const matches = lent.filter((lend) => lend.name === name && lend.kind === `megatron-${role}`);
    if (matches.length !== 1 || !matches[0].origin)
      throw new Error(`Expected one reachable ${role} named ${name} in ${groupName}`);
    return matches[0];
  };
}

async function cameraClip(record, camera, number) {
  const url = new URL(`/clips/${number}`, camera.origin);
  const deadline = performance.now() + 30_000;
  do {
    const response = await record.fetch(url, { signal: AbortSignal.timeout(10_000) });
    if (response.ok) return clipBytes(response.body);
    await response.body?.cancel();
    if (response.status !== 404 || response.headers.has('x-svrngs-refused'))
      throw new Error(`${camera.name} refused clip ${number}: HTTP ${response.status}`);
    await wait(250);
  } while (performance.now() < deadline);
  throw new Error(`${camera.name} did not publish clip ${number}`);
}

async function render(record, worker, job) {
  const url = new URL('/render', worker.origin);
  const response = await record.fetch(url, {
    method: 'POST',
    headers: { 'content-type': CLIP_TYPE },
    body: job.bytes,
    signal: AbortSignal.timeout(RENDER_MS + 10_000),
  });
  if (!response.ok) {
    const refusal = response.headers.get('x-svrngs-refused');
    await response.body?.cancel();
    throw new Error(`HTTP ${response.status}${refusal ? ` (${refusal})` : ''}`);
  }
  return clipBytes(response.body);
}

async function recordVideo(group, cameraName, output, count, workers, captions) {
  const start = performance.now();
  const record = svrngs();
  const find = await offered(record, group);
  const camera = find(cameraName, 'camera');
  let active = workers.map((name) => find(name, 'worker'));
  const final = resolve(output);
  const staging = await mkdtemp(join(dirname(final), '.megatron-'));
  const waiting = [];
  let next = 0;
  try {
    while (waiting.length || next < count) {
      if (!active.length) throw new Error('No approved worker remains; no recording published');
      // Each worker gets a clip as soon as that clip is available. A failed
      // worker is retired for this recording; only its unfinished clip retries.
      const wave = active.slice(0, waiting.length + count - next);
      const attempts = wave.map(async (worker) => {
        const job = waiting.shift() ?? { number: next++ };
        job.bytes ??= await cameraClip(record, camera, job.number);
        console.log(`Clip ${job.number} → ${worker.name}`);
        let bytes;
        try {
          bytes = await render(record, worker, job);
        } catch (error) {
          console.error(`${worker.name} dropped clip ${job.number}: ${error.message}; retrying`);
          waiting.push(job);
          return worker;
        }
        await writeFile(join(staging, `${job.number}.ts`), bytes);
        console.log(`Clip ${job.number} done by ${worker.name}`);
        return null;
      });
      const settled = await Promise.allSettled(attempts);
      const failure = settled.find((attempt) => attempt.status === 'rejected');
      if (failure) throw failure.reason;
      const retired = new Set(settled.map((attempt) => attempt.value));
      active = active.filter((worker) => !retired.has(worker));
    }

    // The clips belong to one continuous capture. Joining their transport
    // packets preserves that clock, including the audio across clip boundaries.
    const joined = join(staging, 'joined.ts');
    for (let number = 0; number < count; number++)
      await appendFile(joined, await readFile(join(staging, `${number}.ts`)));
    const inputs = ['-xerror', '-f', 'mpegts', '-i', 'joined.ts'];
    const tracks = ['-map', '0:v:0', '-map', '0:a:0?', '-c', 'copy'];
    if (captions) {
      inputs.push('-i', resolve(captions));
      tracks.push('-map', '1:s:0', '-c:s', 'mov_text');
    }
    await ffmpeg([...inputs, ...tracks, '-movflags', '+faststart', 'finished.mp4'], {
      cwd: staging,
      signal: AbortSignal.timeout(60_000),
    });
    // Publish only the complete mux, and only if nobody already named it.
    await link(join(staging, 'finished.mp4'), final);
    console.log(
      `Saved ${final} (${count} clips, ${((performance.now() - start) / 1000).toFixed(2)} s)`,
    );
  } finally {
    await rm(staging, { recursive: true, force: true });
  }
}

async function main([role, ...args]) {
  if (role === 'camera' || role === 'worker') {
    const [port, folder] = args;
    if (
      !/^[1-9][0-9]{0,4}$/.test(port) ||
      Number(port) > 65535 ||
      args.length !== (role === 'camera' ? 2 : 1)
    )
      throw new Error(usage);
    serve(role, Number(port), folder);
    return;
  }
  if (role !== 'record') throw new Error(usage);
  const [group, camera, output, count, ...tail] = args;
  const separator = tail.indexOf('--');
  const workers = separator === -1 ? tail : tail.slice(0, separator);
  const captions = separator === -1 ? undefined : tail[separator + 1];
  if (
    !group ||
    !camera ||
    !output?.endsWith('.mp4') ||
    !/^[1-9][0-9]{0,3}$/.test(count) ||
    !workers.length ||
    new Set(workers).size !== workers.length ||
    (separator !== -1 && (tail.length !== separator + 2 || !captions?.endsWith('.vtt')))
  )
    throw new Error(usage);
  await recordVideo(group, camera, output, Number(count), workers, captions);
}

main(process.argv.slice(2)).catch((error) => {
  console.error(error.message);
  process.exitCode = 1;
});

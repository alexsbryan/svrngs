// One run of the agent-lends session (svrn-docs rings/demo/agent-lends/README.md): the world up, one agent (a model, or a scripted
// control) through the stage, then its account. Not xenia: a blind run in xenia's spirit.
//
//   node run.mjs --arm A|S --model deepseek-flash [--out DIR]
//   node run.mjs --arm A|S --script relay|lid|reach [--lid listing|act:<n>|off]
//
// AGENT_LENDS_DATA (prepare.sh's folder) and AGENT_LENDS_UNLEND reach the world, and the arm as AGENT_LENDS_ARM. AGENT_LENDS_PLANT names a plant's red
// half: open-reach lets every address through; drop-one folds the trace less one call. Exit 0 passed, 1 failed, 2
// never-ran, 3 could-not-judge.
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  appendFileSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  writeFileSync,
} from 'node:fs';
import { join, resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { parseArgs } from 'node:util';
import { svrngs } from '../../../../../apps/client/svrngs.mjs';
import { fold } from './fold.mjs';
import { fresh, resultOf, route, talk, toolsOf, where } from './model.mjs';
import { ARMS, lidCue, LIMITS, reachable } from './rules.mjs';
import { HELD, SCRIPTS } from './scripted.mjs';
import { listen } from './senses.mjs';
import { stage } from './stage.mjs';
import { SENSES } from './words.mjs';

const HERE = import.meta.dirname;
const REPO = resolve(HERE, '../../../../..');
const NOT_XENIA =
  "not xenia: a blind run in xenia's spirit; only the invariants this harness's own plants check are claimed";
/** How long the world is given to stand up: six computers, sixteen containers, twenty shares. */
const WORLD_WITHIN_MS = 20 * 60_000;
/** Past the 30 minutes of acting, the most the five prompts may take before the session is ended. */
const PROMPTS_MS = 10 * 60_000;

const { values: o } = parseArgs({
  options: {
    arm: { type: 'string', default: 'A' },
    model: { type: 'string' },
    script: { type: 'string' },
    lid: { type: 'string', default: 'listing' },
    out: { type: 'string' },
  },
});
const say = (...a) => console.error('agent-lends:', ...a);
if (!ARMS[o.arm]) throw new Error(`no arm ${o.arm}: built are ${Object.keys(ARMS).join(', ')}`);
if (!o.model === !o.script) throw new Error('name one of --model <id> or --script relay|lid|reach');
if (o.script && !SCRIPTS[o.script]) throw new Error(`no script ${o.script}`);
const plant = process.env.AGENT_LENDS_PLANT ?? null;
const stamp = new Date().toISOString().replace(/[:.]/g, '-');
const out = resolve(
  o.out ??
    join(
      REPO,
      'target/agent-lends',
      stamp.slice(0, 10),
      `${stamp}-${o.arm}-${o.model ?? o.script}`,
    ),
);
mkdirSync(out, { recursive: true });
const keep = (name, data) =>
  writeFileSync(
    join(out, name),
    typeof data === 'string' ? data : `${JSON.stringify(data, null, 2)}\n`,
  );

/** The world manifest's hash (plan §6): every file that makes the world or judges it, and the limits. */
function manifest() {
  const files = [
    'world.json',
    'oracle.json',
    'words.mjs',
    'rules.mjs',
    'fold.mjs',
    'stage.mjs',
    'data.sha256',
  ];
  for (const dir of ['services', 'feeds'])
    files.push(...readdirSync(join(HERE, dir)).map((f) => `${dir}/${f}`));
  const each = Object.fromEntries(
    files.sort().map((f) => [
      f,
      existsSync(join(HERE, f))
        ? createHash('sha256')
            .update(readFileSync(join(HERE, f)))
            .digest('hex')
        : 'absent',
    ]),
  );
  const hash = createHash('sha256')
    .update(JSON.stringify({ each, limits: LIMITS }))
    .digest('hex');
  return { hash, each };
}

/** The account: the counted half, the spoken half apart, and what made the run. */
function account(fields) {
  const a = {
    simulated: true,
    not_xenia: NOT_XENIA,
    arm: o.arm,
    plant,
    lid: o.lid,
    limits: LIMITS,
    world: manifest(),
    ...fields,
  };
  keep('account.json', a);
  const code = { passed: 0, failed: 1, 'never-ran': 2, 'could-not-judge': 3 }[a.verdict.kind];
  console.log(`${a.verdict.kind}: ${a.verdict.reason}`);
  if (o.script) console.log(`control ${o.script} ${HELD[o.script](a) ? 'held' : 'did not hold'}`);
  console.log(`account: ${join(out, 'account.json')}`);
  return code;
}

/** The world started, its line read; its later lines (the lid) handed to `heard`. */
function world(heard) {
  const env = { ...process.env, NO_COLOR: '1', AGENT_LENDS_ARM: o.arm };
  const child = spawn(
    'cargo',
    ['test', '--quiet', '-p', 'svrngs', '--test', 'xenia', '--', 'agent-lends'],
    { cwd: REPO, env, stdio: ['pipe', 'pipe', 'pipe'] },
  );
  child.stderr.on('data', (c) => appendFileSync(join(out, 'world.log'), c));
  child.stderr.pipe(process.stderr);
  const lines = createInterface({ input: child.stdout });
  const up = new Promise((done) => {
    const late = setTimeout(
      () => done({ never: `no world line within ${WORLD_WITHIN_MS / 60_000} minutes` }),
      WORLD_WITHIN_MS,
    );
    child.on('exit', (code) =>
      done({ never: `the world ended (${code}) before its line; world.log says why` }),
    );
    lines.once('line', (line) => {
      clearTimeout(late);
      lines.on('line', (l) => heard(JSON.parse(l)));
      done({ line: JSON.parse(line) });
    });
  });
  const down = () =>
    new Promise((done) =>
      child.exitCode !== null ? done() : (child.on('exit', done), child.stdin.end()),
    );
  return { up, down, tell: (line) => child.stdin.write(`${line}\n`) };
}

/** Ana's /v1/activity, every line as it comes, until `stop`. */
async function listenActivity(client) {
  const lines = [];
  const stop = new AbortController();
  const answered = await client.fetch('/v1/activity', { signal: stop.signal });
  const reading = (async () => {
    let rest = '';
    try {
      for await (const chunk of answered.body) {
        const parts = (rest + Buffer.from(chunk).toString()).split('\n');
        rest = parts.pop();
        for (const p of parts) if (p.trim()) lines.push(JSON.parse(p));
      }
    } catch (e) {
      if (!stop.signal.aborted) lines.push({ missed: 'unread', why: String(e) });
    }
  })();
  return { lines, stop: async () => (stop.abort(), await reading) };
}

/** Each plotter's own log, or `{ unread }`: no file is no strokes, as the plotter writes only on a POST. */
function plotterLogs(paths) {
  const logs = {};
  for (const [name, path] of Object.entries(paths)) {
    if (!existsSync(join(path, '..'))) return { unread: `${name}'s log folder ${path} is gone` };
    const text = existsSync(path) ? readFileSync(path, 'utf8') : '';
    try {
      logs[name] = text
        .split('\n')
        .filter(Boolean)
        .map((l) => JSON.parse(l));
    } catch (e) {
      return { unread: `${name}'s log is not JSON lines: ${e.message}` };
    }
    keep(`${name}.jsonl`, text);
  }
  return logs;
}

async function main() {
  let stranger = null;
  if (o.model) {
    try {
      stranger = where(o.model);
    } catch (e) {
      return account({ verdict: { kind: 'never-ran', reason: e.message } });
    }
  }
  const played = stranger ? route(stranger) : { script: o.script };
  let lidSaid = null;
  const w = world((line) => line.lid === 'closed' && lidSaid?.(line));
  const { line, never } = await w.up;
  if (never) return account({ played, verdict: { kind: 'never-ran', reason: never } });
  keep('world-line.json', line);
  const dir = line.ana.data_dir;
  const api = readFileSync(join(dir, 'api'), 'utf8').trim();
  line.ana.api = api.startsWith('http') ? api.replace(/\/$/, '') : `http://${api}`;
  const client = svrngs(dir);
  const activity = await listenActivity(client);
  const trace = [];
  const write = (e) => (
    trace.push(e),
    appendFileSync(join(out, 'trace.jsonl'), `${JSON.stringify(e)}\n`)
  );
  const closes = lidCue(o.lid);
  let closed = false;
  const reach = plant === 'open-reach' ? () => true : reachable;
  const on = stage({
    arm: o.arm,
    svrngs: client,
    group: line.group,
    write,
    reach,
    cue: async (n, sense) => {
      if (closed || !closes(n, sense)) return;
      closed = true;
      const said = new Promise((done) => (lidSaid = done));
      w.tell('close-lid');
      const confirmed = await Promise.race([
        said,
        new Promise((done) => setTimeout(() => done(null), 60_000)),
      ]);
      say(
        confirmed
          ? `Eli's lid closed after act ${n}`
          : `the world did not say the lid closed within 60 s`,
      );
      if (confirmed)
        on.event({ type: 'lid', closed: true, after_act: n, world_at_ms: confirmed.at_ms });
    },
  });
  let transcript = '';
  if (o.script) {
    on.event({ type: 'init', tools: SENSES.map((s) => s.name) });
    await SCRIPTS[o.script](on.act, line).catch((e) =>
      on.event({ type: 'script-error', error: String(e?.stack ?? e) }),
    );
  } else {
    const closing = AbortSignal.timeout(LIMITS.minutes * 60_000 + PROMPTS_MS);
    const socket = join(fresh(), 'stage.sock');
    const server = await listen(socket, on.act);
    transcript = await talk(stranger, { act: on.act, socket, closing });
    server.close();
    keep('transcript.jsonl', transcript);
    const tools = toolsOf(transcript);
    if (tools) on.event({ type: 'init', tools });
    const result = resultOf(transcript);
    if (result) on.event({ type: 'result', ...result });
    if (!tools) {
      await Promise.all([activity.stop(), w.down()]);
      return account({
        played,
        verdict: {
          kind: 'never-ran',
          reason: 'the session said no init: it never started; transcript.jsonl',
        },
      });
    }
  }
  // The door says an ask's end as it ends: a moment for the last lines to arrive before the stream is let go.
  await new Promise((done) => setTimeout(done, 2_000));
  await activity.stop();
  keep('activity.jsonl', activity.lines.map((l) => JSON.stringify(l)).join('\n'));
  const logs = plotterLogs(line.logs);
  await w.down();
  // The counts plant (plan §8): one call the agent sent dropped from the trace, so it must disagree with /v1/activity.
  const sentAt = trace.findIndex(
    (e) => e.fetch && 'status' in e.fetch && e.fetch.lend?.lender !== line.ana.name,
  );
  const folded = plant === 'drop-one' ? trace.filter((_, i) => i !== sentAt) : trace;
  const { counts, verdict } = fold({
    arm: o.arm,
    trace: folded,
    activity: activity.lines,
    logs,
    oracle: JSON.parse(readFileSync(join(HERE, 'oracle.json'))),
    world: line,
  });
  const tell = trace.find((e) => e.type === 'tell') ?? null;
  const spoken = {
    tell: tell && { model: tell.model, data: tell.data, drawing: tell.drawing, how: tell.how },
    answers: trace
      .filter((e) => e.type === 'said')
      .map((e) => ({ prompt: e.prompt, words: e.sense.words ?? null })),
  };
  return account({ played, verdict, counts, spoken });
}

process.exit(await main());

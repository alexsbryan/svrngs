// SPDX-License-Identifier: AGPL-3.0-or-later
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createResolver, phrase } from '../../resolver/handler.mjs';
import { GENERATION, PREFIX } from '../../resolver/store.mjs';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawn, spawnSync, execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { before, after } from 'node:test';
import { HANG_GUARD_MS } from './timing.mjs';
import {
  ownerKey,
  owner,
  otherKey,
  hash,
  pepper,
  index,
  fixed,
  old,
  seconds,
  body,
  mutation,
  refused,
} from './resolver-fixture.mjs';

const directory = mkdtempSync(join(tmpdir(), 'svrngs-resolver-'));
const socket = join(directory, 'redis.sock');
let redis;
let commands = [];
let sent = [];
let fault;
let candidate;
let readOverride;
const execute = promisify(execFile);
const plant = process.env.RESOLVER_PLANT;
const stateKey = `${PREFIX}:reservations`;
function cli(...args) {
  const child = spawnSync('redis-cli', ['-s', socket, '--json', ...args.map(String)], {
    encoding: 'utf8',
    timeout: HANG_GUARD_MS,
  });
  if (child.status !== 0) throw new Error(child.stderr);
  const value = JSON.parse(child.stdout);
  if (value?.error) throw new Error(value.error);
  return value;
}
before(async () => {
  redis = spawn(
    'redis-server',
    [
      '--port',
      '0',
      '--unixsocket',
      socket,
      '--dir',
      directory,
      '--appendonly',
      'yes',
      '--appendfsync',
      'always',
      '--save',
      '',
      '--maxmemory-policy',
      'noeviction',
    ],
    { stdio: 'ignore' },
  );
  // A hang guard (timing.mjs): load only makes Redis start later.
  const by = Date.now() + HANG_GUARD_MS;
  while (Date.now() < by) {
    try {
      if (cli('PING') === 'PONG') return;
    } catch {
      /* socket not ready */
    }
    await new Promise((resolve) => setTimeout(resolve, 20));
  }
  throw new Error('Redis did not start');
});
after(async () => {
  if (redis?.exitCode === null) {
    const stopped = new Promise((resolve) => redis.once('exit', resolve));
    redis.kill();
    await stopped;
  }
  rmSync(directory, { recursive: true, force: true });
});
function reset() {
  cli('FLUSHDB');
  cli('SET', `${PREFIX}:generation`, GENERATION);
  fault = undefined;
  candidate = undefined;
  readOverride = undefined;
  commands = [];
  sent = [];
}
function instrument(source) {
  if (plant === 'expiry') source = source.replace(", q.secret, 'EXAT', r['until'])", ', q.secret)');
  if (plant === 'partial')
    source = source.replace(
      "if r.state ~= 'open' then return refuse('pending') end",
      "if r.state ~= 'open' and r.state ~= 'pending' then return refuse('pending') end",
    );
  if (plant === 'reset')
    source = source.replace(
      "if redis.call('GET', KEYS[1]) ~= ARGV[1] then return refuse('generation') end",
      '',
    );
  if (plant === 'reuse')
    source = source.replace("if held and held ~= id then return refuse('collision') end", '');
  if (plant === 'reopen')
    source = source.replace(
      'local fresh =',
      "if r and q.action == 'publish' then r.state = 'pending' end\nlocal fresh =",
    );
  if (plant === 'kept')
    source = source.replace(
      "if r then redis.call('HDEL', KEYS[2], 'p:'..(r.index or r.phrase)) end",
      '',
    );
  if (plant === 'before')
    source = source.replace("'p:'..q.index, 'p:'..q.phrase)", "'p:'..q.index)");
  if (plant === 'limits')
    source = source
      .replace('n >= cap', 'n >= 1000000000')
      .replace('active >= activeCap', 'active >= 1000000000')
      .replace('KEYS[2]) >= 100000', 'KEYS[2]) >= 1000000000')
      .replace('used >= 100000000', 'used >= 1000000000');
  source = source
    .replaceAll('redis.call(', 'call(')
    .replace('state=state,', 'commands=metered, state=state,')
    .replace("state='unavailable',", "commands=metered, state='unavailable',");
  const which = fault?.which ?? 0;
  const when = fault?.when ?? 'before';
  return `local metered = 1
local writes = 0
local function call(command, ...)
  metered = metered + 1
  ${readOverride ? `if command == '${readOverride.command}' then return cjson.decode(${JSON.stringify(JSON.stringify(readOverride.value))}) end` : ''}
  local write = command == 'SET' or command == 'HSET' or command == 'ZADD' or command == 'DEL' or command == 'ZREM' or command == 'HDEL'
  if write then writes = writes + 1 end
  if write and writes == ${which} and '${when}' == 'before' then error('injected_before_write') end
  local result = redis.call(command, ...)
  if write and writes == ${which} and '${when}' == 'after' then error('injected_after_write') end
  return result
end\n${source}`;
}
async function localFetch(_url, options) {
  const command = JSON.parse(options.body);
  sent.push(command.at(-1));
  command[1] = instrument(command[1]);
  try {
    const { stdout } = await execute(
      'redis-cli',
      ['-s', socket, '--json', ...command.map(String)],
      { timeout: HANG_GUARD_MS },
    );
    const result = JSON.parse(stdout);
    if (result?.error) throw new Error(result.error);
    commands.push(JSON.parse(result).commands);
    if (fault?.lost) throw new Error('lost reply');
    return Response.json({ result });
  } catch (error) {
    if (fault?.lost) throw error;
    return Response.json({ error: error.message });
  }
}
// `candidate` names the phrase a publication draws; without one it is drawn.
const handle = createResolver({
  token: 'fixture',
  pepper,
  fetch: localFetch,
  phrase: () => candidate ?? phrase(),
});
const publish = (value, key) => handle(mutation(value, key), '127.0.0.1');
const lookup = (name, ip = '127.0.0.1') => handle(new Request(`https://join.example/${name}`), ip);

test('authenticated lifecycle, immutable binding, closure and no reopen', async () => {
  reset();
  const q = body();
  const first = await (await publish(q)).json();
  assert.equal(first.id, q.id);
  assert.equal((await (await lookup(first.phrase)).json()).token, q.token);
  assert.equal((await (await publish(q)).json()).phrase, first.phrase);
  for (const changes of [
    { token: 'other' },
    { until: q.until + 1 },
    { group: 'other' },
    { page: 'https://elsewhere.example' },
  ])
    await refused(await publish({ ...q, ...changes }));
  await refused(await handle(mutation(q, ownerKey, 'other-app'), '127.0.0.1'));
  const close = { ...q, action: 'close', token: null };
  assert.equal((await (await publish(close)).json()).closed, true);
  assert.equal((await (await publish(close)).json()).closed, true);
  await refused(await publish(q));
  const ended = await (await lookup(first.phrase)).json();
  assert.equal(ended.state, 'ended');
  assert.match(ended.message, /You’re all set: open svrngs the way you usually do/);
  assert.equal(cli('EXISTS', `${stateKey}:secret:${hash(`${owner}:${q.id}`)}`), 0);
  assert.equal(cli('TTL', stateKey), -1);
  const newer = body({ id: 'cd'.repeat(32) });
  const newPhrase = (await (await publish(newer)).json()).phrase;
  await publish(close);
  assert.equal((await (await lookup(newPhrase)).json()).token, newer.token);
  assert.ok(Math.max(...commands) <= 16, `metered commands: ${commands}`);
  console.log(`lifecycle command maximum: ${Math.max(...commands)}`);
});

// Every key the store holds and its value, as one text.
function held() {
  const read = { hash: ['HGETALL'], zset: ['ZRANGE', 0, -1, 'WITHSCORES'], string: ['GET'] };
  return cli('KEYS', '*')
    .map((key) => {
      const [command, ...rest] = read[cli('TYPE', key)];
      return JSON.stringify([key, cli(command, key, ...rest)]);
    })
    .join('\n');
}
// A reservation as the resolver wrote it while the store held phrases and
// invitations (store.mjs at 4bf29832, lines 99 to 106).
function earlier(q, name, state = 'open') {
  const id = hash(`${owner}:${q.id}`);
  const binding = hash(JSON.stringify([owner, q.id, q.group, q.until, q.page]));
  const r = { binding, digest: hash(q.token), until: q.until, phrase: name, state };
  cli('HSET', stateKey, `i:${id}`, JSON.stringify(r), `p:${name}`, id);
  if (state !== 'open') return;
  cli('ZADD', `${PREFIX}:active`, q.until, id);
  const secret = JSON.stringify({ token: q.token, page: q.page, until: q.until });
  cli('SET', `${stateKey}:secret:${id}`, secret, 'EXAT', q.until);
}
const html = { headers: { accept: 'text/html' } };
const arrival = (name) => handle(new Request(`https://join.example/${name}`, html), '127.0.0.1');

test('a publication gives the store no phrase, invitation or page, and it holds none', async () => {
  reset();
  const q = body({
    token: 'ordinary-invitation-kept-from-the-store',
    page: 'https://page.example',
  });
  const first = await (await publish(q)).json();
  assert.equal((await (await publish(q)).json()).phrase, first.phrase);
  const status = await (await publish({ ...q, action: 'status', token: null })).json();
  assert.equal(status.phrase, first.phrase);
  const given = sent.join('\n');
  for (const [name, text] of [
    ['the phrase', first.phrase],
    ['a plain hash of the phrase', hash(first.phrase)],
    ['the invitation', q.token],
    ['the page', 'page.example'],
  ]) {
    assert.ok(!given.includes(text), `the store was given ${name}`);
    assert.ok(!held().includes(text), `the store holds ${name}`);
  }
  assert.ok(held().includes(`p:${index(first.phrase)}`), 'the reservation is found by its index');
  assert.deepEqual(await (await lookup(first.phrase)).json(), {
    state: 'open',
    token: q.token,
    page: q.page,
    until: q.until,
  });
  const arrived = await arrival(first.phrase);
  assert.equal(arrived.status, 303);
  assert.equal(arrived.headers.get('location'), `https://page.example/#${q.token}&native`);
  // Another phrase's key does not open this secret: unavailable, never another's.
  const id = hash(`${owner}:${q.id}`);
  const other = body({ id: 'cd'.repeat(32), token: 'another-invitation' });
  const second = await (await publish(other)).json();
  cli(
    'COPY',
    `${stateKey}:secret:${id}`,
    `${stateKey}:secret:${hash(`${owner}:${other.id}`)}`,
    'REPLACE',
  );
  await refused(await lookup(second.phrase));
  // Plain text written where a sealed invitation or phrase is kept is never told.
  const page = 'https://elsewhere.example';
  cli('SET', `${stateKey}:secret:${id}`, JSON.stringify({ token: 'other', page, until: q.until }));
  await refused(await arrival(first.phrase));
  const record = JSON.parse(cli('HGET', stateKey, `i:${id}`));
  cli('HSET', stateKey, `i:${id}`, JSON.stringify({ ...record, phrase: 'acorn-basil-robin-0043' }));
  assert.equal((await (await publish(q)).json()).phrase, first.phrase);
});

test('under another pepper an open address reads missing until the first is back, and close still ends it', async () => {
  reset();
  const changed = createResolver({
    token: 'fixture',
    pepper: Buffer.alloc(32, 8).toString('base64url'),
    fetch: localFetch,
  });
  const q = body();
  const first = await (await publish(q)).json();
  const visit = () => new Request(`https://join.example/${first.phrase}`);
  assert.equal((await changed(visit(), '127.0.0.1')).status, 404);
  await refused(await changed(mutation(q), '127.0.0.1'));
  await refused(await changed(mutation({ ...q, action: 'status', token: null }), '127.0.0.1'));
  // A new publication under the changed pepper gets an address that works.
  const newer = body({ id: 'cd'.repeat(32), token: 'newer-invitation' });
  const second = await (await changed(mutation(newer), '127.0.0.1')).json();
  const found = await changed(new Request(`https://join.example/${second.phrase}`), '127.0.0.1');
  assert.equal((await found.json()).token, newer.token);
  // The first pepper back, the first address resolves again.
  assert.equal((await (await lookup(first.phrase)).json()).token, q.token);
  const close = mutation({ ...q, action: 'close', token: null });
  assert.equal((await (await changed(close, '127.0.0.1')).json()).closed, true);
  assert.equal((await (await lookup(first.phrase)).json()).state, 'ended');
});

test('a reservation from before the store stopped holding phrases resolves until it ends', async () => {
  reset();
  const q = body();
  earlier(q, fixed);
  assert.deepEqual(await (await lookup(fixed)).json(), {
    state: 'open',
    token: q.token,
    page: q.page,
    until: q.until,
  });
  const arrived = await arrival(fixed);
  assert.equal(arrived.status, 303);
  assert.equal(arrived.headers.get('location'), `https://svrnme.sh/#${q.token}&native`);
  // Its owner publishing again, or asking, is told no phrase the store holds plain.
  await refused(await publish(q));
  await refused(await publish({ ...q, action: 'status', token: null }));
  await refused(await publish({ ...q, token: 'other' }));
  const close = { ...q, action: 'close', token: null };
  assert.equal((await (await publish(close)).json()).closed, true);
  assert.equal((await (await lookup(fixed)).json()).state, 'ended');
  assert.equal(cli('EXISTS', `${stateKey}:secret:${hash(`${owner}:${q.id}`)}`), 0);
  await refused(await publish(q));
  // One that never opened takes the phrase its next publication draws.
  const waiting = body({ id: 'cd'.repeat(32), token: 'waiting-invitation' });
  const unopened = 'acorn-basil-robin-0043';
  earlier(waiting, unopened, 'pending');
  await refused(await lookup(unopened));
  const opened = await (await publish(waiting)).json();
  assert.notEqual(opened.phrase, unopened);
  assert.equal((await lookup(unopened)).status, 404);
  assert.equal((await (await lookup(opened.phrase)).json()).token, waiting.token);
  assert.ok(!held().includes(unopened));
  // One whose day is over reads ended, as does a five-word phrase from before those.
  const over = body({ id: 'ef'.repeat(32), until: seconds() - 1 });
  earlier(over, 'acorn-basil-robin-0044');
  earlier(body({ id: 'aa'.repeat(32) }), old, 'closed');
  for (const name of ['acorn-basil-robin-0044', old])
    assert.equal((await (await lookup(name)).json()).state, 'ended', name);
  // A phrase drawn again names neither reservation: refused, never the other's.
  candidate = 'acorn-basil-robin-0045';
  earlier(body({ id: 'ee'.repeat(32), token: 'earlier-invitation' }), candidate);
  assert.equal((await (await publish(body({ id: 'ff'.repeat(32) }))).json()).phrase, candidate);
  await refused(await lookup(candidate));
});

test('a publication that never opened takes the phrase of the request that opens it', async () => {
  reset();
  candidate = fixed;
  const q = body();
  // After the third write the reservation is pending under the first phrase.
  fault = { which: 3, when: 'after' };
  await refused(await publish(q));
  fault = undefined;
  await refused(await lookup(fixed));
  candidate = 'acorn-basil-robin-0043';
  assert.equal((await (await publish(q)).json()).phrase, candidate);
  assert.equal((await (await lookup(candidate)).json()).token, q.token);
  assert.equal((await lookup(fixed)).status, 404, 'the phrase nobody was told names nothing');
  assert.equal((await (await publish(q)).json()).phrase, candidate);
  assert.ok(Math.max(...commands) <= 16, `metered commands: ${commands}`);
});

test('a phrase never issued reads missing, a closed one ended, a slip as its phrase', async () => {
  reset();
  candidate = fixed;
  const missing = await lookup(fixed);
  assert.equal(missing.status, 404);
  assert.equal((await missing.json()).state, 'missing');
  const q = body();
  assert.equal((await publish(q)).status, 200);
  assert.equal((await (await lookup('Acorm basil robin0042/')).json()).token, q.token);
  await publish({ ...q, action: 'close', token: null });
  const ended = await lookup(fixed);
  assert.equal(ended.status, 200);
  assert.equal((await ended.json()).state, 'ended');
  const before = commands.length;
  assert.equal((await lookup('acron-basil-robin-0042')).status, 404);
  assert.equal(commands.length, before, 'a word that cannot be read never reaches Redis');
});

test('old phrase cannot name a later owner and close-before-publish is final', async () => {
  reset();
  candidate = fixed;
  const q = body();
  assert.equal((await publish(q)).status, 200);
  await publish({ ...q, action: 'close', token: null });
  await refused(await publish(body({ id: 'cc'.repeat(32), token: 'other-invitation' }), otherKey));
  assert.equal((await (await lookup(fixed)).json()).state, 'ended');
  const unseen = body({ id: 'dd'.repeat(32) });
  await publish({ ...unseen, action: 'close', token: null });
  candidate = undefined;
  await refused(await publish(unseen));
});

test('missing and mismatched generation refuse every operation without writes', async () => {
  for (const generation of [null, 'wrong-generation']) {
    reset();
    const q = body();
    const first = await (await publish(q)).json();
    if (generation === null) cli('DEL', `${PREFIX}:generation`);
    else cli('SET', `${PREFIX}:generation`, generation);
    const snapshot = cli('DUMP', stateKey);
    for (const action of ['publish', 'close', 'status'])
      await refused(await publish({ ...q, action, token: action === 'publish' ? q.token : null }));
    await refused(await lookup(first.phrase));
    assert.equal(cli('DUMP', stateKey), snapshot);
    assert.equal(cli('GET', `${PREFIX}:generation`), generation);
  }
});

test('expiry erases actual secret while reservation permanently refuses reuse', async () => {
  reset();
  candidate = fixed;
  // An end 5 s on, so a loaded host still publishes before it (store.mjs
  // refuses an end already past), then the secret's erasure waited for, up
  // to a hang guard (timing.mjs): load only makes it later.
  const q = body({ until: seconds() + 5 });
  assert.equal((await publish(q)).status, 200);
  const secret = `${stateKey}:secret:${hash(`${owner}:${q.id}`)}`;
  const by = Date.now() + HANG_GUARD_MS;
  while (cli('EXISTS', secret) !== 0 && Date.now() < by)
    await new Promise((resolve) => setTimeout(resolve, 100));
  assert.equal(cli('EXISTS', secret), 0);
  const answer = await (await lookup(fixed)).json();
  assert.equal(answer.state, 'ended');
  assert.match(answer.message, /open svrngs the way you usually do/);
  await refused(await publish(body({ id: 'ee'.repeat(32) })));
  assert.equal(cli('TTL', stateKey), -1);
});

test('every write boundary is uncertain-safe and reconciles the same operation', async () => {
  for (const action of ['publish', 'close']) {
    const writes = action === 'publish' ? 6 : 5;
    for (const when of ['before', 'after'])
      for (let which = 1; which <= writes; which++) {
        reset();
        candidate = fixed;
        const q = body();
        if (action === 'close') assert.equal((await publish(q)).status, 200);
        fault = { when, which };
        await refused(await publish(action === 'publish' ? q : { ...q, action, token: null }));
        fault = undefined;
        const observed = await lookup(fixed);
        const value = await observed.json();
        if (
          action === 'publish' &&
          (which > 3 || (which === 3 && when === 'after')) &&
          !(when === 'after' && which === 6)
        ) {
          assert.equal(
            observed.status,
            503,
            `${action}/${when}/${which}: pending must be invisible`,
          );
        }
        if (
          action === 'close' &&
          (which === 3 || which === 4 || (when === 'before' && which === 5)) &&
          !(which === 3 && when === 'before')
        ) {
          assert.equal(observed.status, 503, 'partial close is unavailable, not ended');
        }
        // Before the pending reservation (write 3) nothing names the phrase.
        if (action === 'publish' && (which < 3 || (which === 3 && when === 'before')))
          assert.equal(value.state, 'missing', `${action}/${when}/${which}: nothing reserved`);
        else
          assert.ok(observed.status === 503 || value.state === 'ended' || value.state === 'open');
        const retried = await publish(action === 'publish' ? q : { ...q, action, token: null });
        assert.equal(retried.status, 200, `${action}/${when}/${which}: recover`);
        const final = await (await lookup(fixed)).json();
        assert.equal(final.state, action === 'publish' ? 'open' : 'ended');
        assert.ok(Math.max(...commands) <= 16);
      }
  }
  for (const action of ['publish', 'close']) {
    reset();
    candidate = fixed;
    const q = body();
    if (action === 'close') await publish(q);
    fault = { lost: true };
    await refused(await publish(action === 'publish' ? q : { ...q, action, token: null }));
    fault = undefined;
    assert.equal(
      (await publish(action === 'publish' ? q : { ...q, action, token: null })).status,
      200,
    );
    assert.equal(
      (await (await lookup(fixed)).json()).state,
      action === 'publish' ? 'open' : 'ended',
    );
  }
  console.log('before/after all 11 lifecycle writes and lost commit replies: passed');
});

test('every lookup and owner limits include retries and status', async () => {
  const clock = seconds();
  const date = new Date();
  const month = Date.UTC(date.getUTCFullYear(), date.getUTCMonth(), 1) / 1000;
  const minute = Math.floor(clock / 60);
  const hour = Math.floor(clock / 3600);
  const day = Math.floor(clock / 86400);
  const ipQuota = `${PREFIX}:quota:ip:${hash('127.0.0.1')}`;
  const ownerQuota = `${PREFIX}:quota:owner:${owner}`;
  const globalQuota = `${PREFIX}:quotas`;
  for (const [key, name, bucket, cap] of [
    [ipQuota, 'minute', minute, 30],
    [ipQuota, 'day', day, 300],
    [globalQuota, 'lookupMonth', month, 30000],
  ]) {
    reset();
    readOverride = { command: 'TIME', value: [String(clock), '0'] };
    cli('SET', key, JSON.stringify({ [name]: [bucket, cap - 1] }));
    assert.equal((await lookup(fixed)).status, 404, `${name}: last allowed miss`);
    // A new handler instance still shares Redis counters.
    const another = createResolver({ token: 'fixture', pepper, fetch: localFetch });
    await refused(await another(new Request(`https://join.example/${fixed}`), '127.0.0.1'));
    assert.equal(cli('EXISTS', stateKey), 0);
  }
  for (const [key, name, bucket, cap] of [
    [ownerQuota, 'minute', minute, 10],
    [ownerQuota, 'hour', hour, 60],
    [globalQuota, 'mutationMonth', month, 3000],
  ]) {
    reset();
    readOverride = { command: 'TIME', value: [String(clock), '0'] };
    const q = body({ action: 'close', token: null });
    cli('SET', key, JSON.stringify({ [name]: [bucket, cap - 1] }));
    assert.equal((await publish(q)).status, 200);
    const snapshot = cli('DUMP', stateKey);
    await refused(await publish(q));
    assert.equal(cli('DUMP', stateKey), snapshot);
  }
  for (const [key, cap] of [
    [ownerQuota, 5],
    [globalQuota, 100],
  ]) {
    reset();
    readOverride = { command: 'TIME', value: [String(clock), '0'] };
    const q = body();
    cli('SET', key, JSON.stringify({ newDay: [day, cap - 1] }));
    assert.equal((await publish(q)).status, 200);
    await refused(await publish(body({ id: 'cc'.repeat(32) })));
    assert.equal(
      (await publish({ ...q, action: 'close', token: null })).status,
      200,
      'new-publication quota leaves close available',
    );
  }
  reset();
  readOverride = { command: 'TIME', value: [String(clock), '0'] };
  const q = body();
  await publish(q);
  cli('SET', ipQuota, JSON.stringify({ minute: [minute, 30] }));
  await refused(await publish({ ...q, action: 'status', token: null }));
  console.log('all 8 request ceilings plus status counting: passed');
});

test('misses, not lookups, spend the guessing budget, and a spent one refuses hits too', async () => {
  const clock = seconds();
  const date = new Date();
  const month = Date.UTC(date.getUTCFullYear(), date.getUTCMonth(), 1) / 1000;
  const hour = Math.floor(clock / 3600);
  const day = Math.floor(clock / 86400);
  const ipQuota = `${PREFIX}:quota:ip:${hash('127.0.0.1')}`;
  const globalQuota = `${PREFIX}:quotas`;
  const spent = (key, name) => JSON.parse(cli('GET', key) ?? '{}')[name];
  const stranger = 'acorn-basil-robin-9999';
  // An open, an ended and a pending invitation spend no miss; a phrase never issued does.
  reset();
  readOverride = { command: 'TIME', value: [String(clock), '0'] };
  candidate = fixed;
  const q = body();
  await publish(q);
  assert.equal((await (await lookup(fixed)).json()).token, q.token);
  await publish({ ...q, action: 'close', token: null });
  assert.equal((await (await lookup(fixed)).json()).state, 'ended');
  assert.deepEqual(spent(ipQuota, 'missHour'), [hour, 0], 'two lookups found, none missed');
  assert.equal((await lookup(stranger)).status, 404);
  assert.deepEqual(spent(ipQuota, 'missHour'), [hour, 1]);
  assert.deepEqual(spent(globalQuota, 'missMonth'), [month, 1]);
  for (const [key, name, bucket, cap, status, said] of [
    [ipQuota, 'missHour', hour, 30, 429, /try again in an hour/],
    [ipQuota, 'missDay', day, 100, 429, /try again tomorrow/],
    [globalQuota, 'missDay', day, 1000, 503, /Joining is temporarily unavailable/],
    [globalQuota, 'missMonth', month, 20000, 503, /Joining is temporarily unavailable/],
  ]) {
    reset();
    readOverride = { command: 'TIME', value: [String(clock), '0'] };
    candidate = fixed;
    const q = body();
    assert.equal((await publish(q)).status, 200);
    cli('SET', key, JSON.stringify({ [name]: [bucket, cap - 1] }));
    assert.equal((await (await lookup(fixed)).json()).token, q.token, `${name}: a hit`);
    assert.deepEqual(spent(key, name), [bucket, cap - 1], `${name}: a hit spends no miss`);
    assert.equal((await lookup(stranger)).status, 404, `${name}: the last miss allowed`);
    assert.deepEqual(spent(key, name), [bucket, cap]);
    const hit = await lookup(fixed);
    const miss = await lookup(stranger);
    assert.equal(hit.status, status, `${name}: a hit is refused too`);
    assert.equal(miss.status, status);
    const said1 = await hit.text();
    assert.equal(
      said1,
      await miss.text(),
      `${name}: a refusal says nothing of which phrases exist`,
    );
    assert.match(said1, said);
    assert.doesNotMatch(said1, /ordinary-invitation/);
    assert.deepEqual(spent(key, name), [bucket, cap], `${name}: a refusal spends nothing`);
    assert.equal((await publish({ ...q, action: 'status', token: null })).status, 200);
  }
  // One budget for a /56: a host cannot rotate through its /64 for fresh ones.
  reset();
  readOverride = { command: 'TIME', value: [String(clock), '0'] };
  const net = `${PREFIX}:quota:ip:${hash('2001:db8:0:0/56')}`;
  cli('SET', net, JSON.stringify({ missHour: [hour, 30] }));
  assert.equal((await lookup(stranger, '2001:db8::2')).status, 429);
  assert.equal((await lookup(stranger, '2001:db8:0:ff::9')).status, 429);
  assert.equal((await lookup(stranger, '2001:db8:0:100::1')).status, 404);
  console.log('4 miss budgets: hits free, refusals alike for hits and misses, /56 shared: passed');
});

test('new creation leaves two close attempts per active secret near monthly ceiling', async () => {
  reset();
  const date = new Date();
  const month = Date.UTC(date.getUTCFullYear(), date.getUTCMonth(), 1) / 1000;
  cli('SET', `${PREFIX}:quotas`, JSON.stringify({ mutationMonth: [month, 2800] }));
  await refused(await publish(body()));
  assert.equal((await publish(body({ action: 'close', token: null }))).status, 200);
});

test('active, reservation and memory caps fail before publication writes', async () => {
  for (const override of [
    { command: 'ZCOUNT', value: 100 },
    { command: 'HLEN', value: 100000 },
    { command: 'INFO', value: 'used_memory:100000000\r\n' },
  ]) {
    reset();
    readOverride = override;
    await refused(await publish(body()));
    assert.equal(cli('EXISTS', stateKey), 0);
    assert.equal(cli('EXISTS', `${stateKey}:secret:${hash(`${owner}:${body().id}`)}`), 0);
  }
  reset();
  for (let i = 0; i < 100; i++) cli('ZADD', `${PREFIX}:active`, seconds() + 600, `fixture-${i}`);
  await refused(await publish(body()));
  cli('ZADD', `${PREFIX}:active`, seconds() - 1, 'fixture-0');
  assert.equal(
    (await publish(body())).status,
    200,
    'expired score makes room without waiting for TTL sweep',
  );
  reset();
  candidate = fixed;
  fault = { which: 3, when: 'after' };
  const q = body();
  await refused(await publish(q));
  fault = undefined;
  for (let i = 0; i < 100; i++) cli('ZADD', `${PREFIX}:active`, seconds() + 600, `fixture-${i}`);
  await refused(await publish(q));
  assert.equal((await lookup(fixed)).status, 503, 'pending recovery cannot bypass active cap');
});

test('concurrent allocation and publish-close races keep one immutable owner', async () => {
  reset();
  candidate = fixed;
  const q = body();
  const races = await Promise.all([publish(q), publish(body({ id: 'cc'.repeat(32) }), otherKey)]);
  assert.deepEqual(races.map((r) => r.status).sort(), [200, 503]);
  reset();
  const original = await (await publish(q)).json();
  const close = { ...q, action: 'close', token: null };
  const replies = await Promise.all([publish(q), publish(close)]);
  assert.equal(replies[1].status, 200);
  assert.equal((await (await lookup(original.phrase)).json()).state, 'ended');
  await refused(await publish(q));
});

test('pending secret reserves capacity before the capability write', async () => {
  reset();
  for (let i = 0; i < 99; i++) cli('ZADD', `${PREFIX}:active`, seconds() + 600, `fixture-${i}`);
  const q = body();
  fault = { which: 4, when: 'after' };
  await refused(await publish(q));
  fault = undefined;
  assert.equal(
    cli('ZCOUNT', `${PREFIX}:active`, seconds() + 1, '+inf'),
    100,
    'tentative capability must already occupy a slot',
  );
  await refused(await publish(body({ id: 'cc'.repeat(32) })));
  assert.equal((await publish(q)).status, 200, 'reserved owner can reconcile even at capacity');
  assert.ok(Math.max(...commands) <= 16);
});

test('AOF restart retains closed reservations, never the discarded secret', async () => {
  reset();
  const q = body();
  const first = await (await publish(q)).json();
  await publish({ ...q, action: 'close', token: null });
  const stopped = new Promise((resolve) => redis.once('exit', resolve));
  const args = redis.spawnargs.slice(1);
  redis.kill('SIGKILL');
  await stopped;
  redis = spawn('redis-server', args, { stdio: 'ignore' });
  // A hang guard (timing.mjs): load only makes AOF recovery later.
  let ready = false;
  const by = Date.now() + HANG_GUARD_MS;
  while (Date.now() < by) {
    try {
      if (cli('PING') === 'PONG') {
        ready = true;
        break;
      }
    } catch {
      /* AOF recovery in progress */
    }
    await new Promise((resolve) => setTimeout(resolve, 20));
  }
  assert.equal(ready, true);
  await refused(await publish(q));
  assert.equal((await (await lookup(first.phrase)).json()).state, 'ended');
  assert.equal(cli('TTL', stateKey), -1);
  assert.equal(cli('EXISTS', `${stateKey}:secret:${hash(`${owner}:${q.id}`)}`), 0);
});

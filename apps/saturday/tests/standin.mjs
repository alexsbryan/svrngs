// A stand-in for svrngs's routes, for Saturday's tests and for playing its
// board on one computer. It never ships. It is Magnets' stand-in
// (apps/magnets/tests/standin.mjs), copied: it serves apps/saturday/
// (tests/ apart) under a carried page's policy, read from the trust floor,
// and answers svrngs/sql from the app's own schema.sql in SQLite
// (sqlite.py), so the SQL is real. To Magnets' it adds what Saturday's
// claims and votes rest on, as docs/guide/database.md "Whose row it is"
// says the real route does:
//
//   who asks   each person is served at an address of their own, as each
//              person's computer serves the app, and `GET svrngs/acts`
//              answers {you, you_key, group, people, spans, ops: [], link}
//   whose row  a table whose key begins person_key is owned: an op on a row
//              whose person_key isn't the asker's is refused `not-yours`,
//              and nothing of the list kept
//
// The svrngs/sql shape is Magnets' stand-in's, which docs/guide/database.md
// describes:
//
//   POST svrngs/sql, a JSON body, one of:
//     {sql, params}       one read; `params` an array bound to its `?` in
//                         order. Answers 200 {rows}, with `syncing: true`
//                         beside `rows` while that switch is on. A
//                         statement that writes is refused, its words
//                         naming the write form.
//     {write: [op, ...]}  one transaction. Answers 200 {count: <n>}. A
//                         refusal keeps nothing of the list. Each op is
//       {insert: <table>, row: {<column>: <value>, ...}}  (an upsert of
//           the columns named, naming every key column)
//       {update: <table>, key: {<every key column>: <value>}, set: {...}}
//       {delete: <table>, key: {<every key column>: <value>}}
//   GET svrngs/sql?q=<one read>, Accept: text/event-stream: an event stream
//   of that read's answers, at once and again each time those rows change.
//
//   most rows  a read gives its first MOST_ROWS rows, with `more: true`
//              when it had more (docs/guide/database.md, "Read")
//   too large  a POST body past MOST_BYTES is refused `too-large`, as the
//              real route refuses one (crates/svrngs-node/src/carried.rs
//              `sql`; a run on svrngs 1.13.3: 66,528 bytes taken, 66,577
//              refused)
//
// What it doesn't stand in for: limits but that one, sync between copies, merges, and
// a removed person's rows. It refuses in svrngs's one shape (carried.rs
// `told`), {error, kind, refused, words} at the kind's one status, marked
// `x-svrngs-refused: <kind>`, each word's kind as contract/svrngs.yaml's
// `SqlWord` says: `form`, `not-a-read`, `sql`, `not-yours`, `too-large`,
// `fault` for a fault of its own, and its switches (`set`):
//   syncing      every read's answer says `syncing: true`
//   unreachable  every request answered `away`, and every open stream cut
//   refusing     {refused, words}: every POST refused with that word
//   unjoined     names svrngs/acts leaves out of `people` and `spans`, as
//                if they hadn't joined yet
//
// Alone, `node apps/saturday/tests/standin.mjs [port]` prints where each
// person is served: Ana at the port given, Bo and Cy at the ports after.

import { spawn } from 'node:child_process';
import { readFile } from 'node:fs/promises';
import http from 'node:http';
import { extname, join, normalize } from 'node:path';
import { createInterface } from 'node:readline';
import { fileURLToPath, pathToFileURL } from 'node:url';

import { STATUS } from '../../../crates/svrngs-node/src/home/contract.js';
import { DOCUMENT, refused } from '../../client/standin.mjs';

const APP = fileURLToPath(new URL('..', import.meta.url));
const ROOT = fileURLToPath(new URL('../../..', import.meta.url));
export const SCHEMA = join(APP, 'schema.sql');
/** What the stand-in says unreachable with, as a route would. */
export const AWAY = 'None of your group’s computers is on.';
/** The largest POST body it takes, 65 KiB, between the real route's largest taken and smallest refused. */
export const MOST_BYTES = 66_560;
/** The most rows a read gives, as the guide says the route gives. */
export const MOST_ROWS = 1_000;
/** The people it serves, by name, each with a key of their own. */
export const PEOPLE = { Ana: 'key-ana', Bo: 'key-bo', Cy: 'key-cy' };

const TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json',
};

/** A carried page's policy as the floor pins it: its directives under `page carried`. */
async function carriedPolicy() {
  const floor = await readFile(join(ROOT, 'scripts/trust_floor.txt'), 'utf8');
  const block = floor.split('\npage carried ')[1].split('\n').slice(1);
  const lines = block.slice(
    0,
    block.findIndex((l) => !l.startsWith('  ')),
  );
  return lines.map((l) => l.trim().split(' | ')[0]).join('; ');
}

/** The database's finer words, each with its kind, as the document says them. */
const WORDS = DOCUMENT.components.schemas.SqlWord['x-svrngs-words'];

/** A request the route won't answer: `refused`, the database's word for why, under its `kind` and status, and `message`. */
export class Refused extends Error {
  constructor(word, words) {
    super(words);
    if (!Object.hasOwn(WORDS, word)) throw new TypeError(`${word}: not a word of svrngs/sql's`);
    this.refused = word;
    this.kind = WORDS[word].kind;
    this.status = STATUS[this.kind];
  }

  /** Answered as svrngs answers it: at its kind's one status, marked, its words as `error` too (carried.rs `told`). */
  answer(res) {
    refused(res, this.kind, this.message, { refused: this.refused, words: this.message });
  }
}

/** The write form, as every refusal that names it ends. */
const FORM =
  'A write goes as {write: [op, ...]}, each op one of {insert: <table>, row: {<column>: <value>, ...}}, ' +
  '{update: <table>, key: {<every key column>: <value>}, set: {<column>: <value>, ...}} ' +
  'or {delete: <table>, key: {<every key column>: <value>}}.';
const NOT_A_READ = `A read is one statement that only reads, and SQLite finds this one does more. ${FORM}`;
const BASE64 = /^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$/;
/** Each table's columns, from pragma_table_info: `name` and, for a key column, its place in the key. */
const TABLES =
  'SELECT t.name AS tbl, c.name, c.pk FROM sqlite_schema AS t, pragma_table_info(t.name) AS c ' +
  "WHERE t.type = 'table' AND substr(t.name, 1, 7) <> 'sqlite_'";

/** Refused as a body or an op the form doesn't take, in `words`. */
const refuse = (words) => {
  throw new Refused('form', words);
};
const isObject = (v) => typeof v === 'object' && v !== null && !Array.isArray(v);
const quote = (name) => `"${name.replaceAll('"', '""')}"`;
const listed = (names) => names.map((n) => JSON.stringify(n)).join(', ') || 'none';
const names = (entries) => entries.map(([column]) => column);
const values = (entries) => entries.map(([, v]) => v);
const same = (a, b) => JSON.stringify([...a].sort()) === JSON.stringify([...b].sort());

/** `v` as a value the route binds: null, a number, a string, or {base64} for a BLOB; else refused, naming `where`. */
function value(v, where) {
  const blob =
    isObject(v) &&
    same(Object.keys(v), ['base64']) &&
    typeof v.base64 === 'string' &&
    BASE64.test(v.base64);
  if (v === null || typeof v === 'string' || Number.isFinite(v) || blob) return v;
  refuse(
    `${where} is ${JSON.stringify(v)}: a value is null, a number, a string, or {base64: "..."} for a BLOB.`,
  );
}

/** `named`, columns of `table` to values, as its entries; refused for a column the table lacks or a value the route doesn't take. */
function columns(named, table, where) {
  if (!isObject(named))
    refuse(`${where} is ${JSON.stringify(named)}, not an object of columns to values.`);
  for (const [column, v] of Object.entries(named)) {
    if (!table.columns.includes(column))
      refuse(
        `${where} names ${JSON.stringify(column)}, but ${table.name} has no such column; its columns are ${listed(table.columns)}.`,
      );
    value(v, `${where}'s ${column}`);
  }
  return Object.entries(named);
}

/** `named` as a key of `table`: every key column, and no other. */
function keyOf(named, table, where) {
  const key = columns(named, table, `${where}'s key`);
  if (!same(names(key), table.key))
    refuse(
      `${where}'s key names ${listed(names(key))}: a key of ${table.name} names every key column, ${listed(table.key)}, and no other.`,
    );
  return key;
}

/** Each op's fields, by its kind. */
const OPS = {
  insert: ['insert', 'row'],
  update: ['update', 'key', 'set'],
  delete: ['delete', 'key'],
};

/** Refused `not-yours` where `table` is owned and the row `named` is someone else's. */
function owned(table, named, you, where) {
  if (table.key[0] !== 'person_key' || named.person_key === you) return;
  throw new Refused(
    'not-yours',
    `${where} names a row of ${table.name} whose person_key isn't yours: each row of ${table.name} is its person's own, so write your own, with person_key your you_key from svrngs/acts.`,
  );
}

/** One op as one statement on `tables` as `you`, its names quoted and every value bound; refused naming what to change. */
function statement(op, tables, you, where) {
  const kind = Object.keys(OPS).find((k) => isObject(op) && k in op);
  if (!kind || !same(Object.keys(op), OPS[kind]))
    refuse(`${where} is ${JSON.stringify(op)}. ${FORM}`);
  const table =
    tables.get(op[kind]) ??
    refuse(
      `${where} names the table ${JSON.stringify(op[kind])}, but there is no such table; the tables are ${listed([...tables.keys()])}.`,
    );
  if (!table.key.length)
    refuse(`${table.name} has no key column, so no write can name a row of it.`);
  const [name, key] = [quote(table.name), table.key.map(quote).join(', ')];

  if (kind === 'insert') {
    const row = columns(op.row, table, `${where}'s row`);
    const missing = table.key.filter((k) => !names(row).includes(k));
    if (missing.length)
      refuse(
        `${where}'s row leaves out ${listed(missing)}: an insert names every key column of ${table.name}, ${listed(table.key)}.`,
      );
    owned(table, op.row, you, where);
    const rest = names(row).filter((c) => !table.key.includes(c));
    const upsert = rest.length
      ? `DO UPDATE SET ${rest.map((c) => `${quote(c)} = excluded.${quote(c)}`).join(', ')}`
      : 'DO NOTHING';
    const holes = row.map(() => '?').join(', ');
    return {
      sql: `INSERT INTO ${name} (${names(row).map(quote).join(', ')}) VALUES (${holes}) ON CONFLICT (${key}) ${upsert}`,
      params: values(row),
    };
  }

  const keyed = keyOf(op.key, table, where);
  owned(table, op.key, you, where);
  const matched = names(keyed).map((c) => `${quote(c)} = ?`);
  if (kind === 'delete')
    return { sql: `DELETE FROM ${name} WHERE ${matched.join(' AND ')}`, params: values(keyed) };

  const set = columns(op.set, table, `${where}'s set`);
  const moved = names(set).filter((c) => table.key.includes(c));
  if (moved.length)
    refuse(
      `${where}'s set changes ${listed(moved)}, a key column of ${table.name}: to give a row another key, delete it and insert it.`,
    );
  if (!set.length)
    refuse(
      `${where}'s set names no column: an update sets one or more of the other columns of ${table.name}.`,
    );
  const assigned = names(set).map((c) => `${quote(c)} = ?`);
  return {
    sql: `UPDATE ${name} SET ${assigned.join(', ')} WHERE ${matched.join(' AND ')}`,
    params: [...values(set), ...values(keyed)],
  };
}

/**
 * The write form on `db` as `you`: each op checked against the tables and
 * columns pragma_table_info gives and against whose row it is, made one
 * statement, and the list run as one transaction; the rows changed in all,
 * or refused with nothing kept.
 */
export async function write(db, ops, you) {
  if (!Array.isArray(ops) || !ops.length)
    refuse(`write takes a list of one or more ops, not ${JSON.stringify(ops)}. ${FORM}`);
  const tables = new Map();
  for (const { tbl, name, pk } of (await db.run([{ sql: TABLES }]))[0].rows) {
    if (!tables.has(tbl)) tables.set(tbl, { name: tbl, columns: [], key: [] });
    tables.get(tbl).columns.push(name);
    if (pk > 0) tables.get(tbl).key[pk - 1] = name;
  }
  const answers = await db.run(ops.map((op, i) => statement(op, tables, you, `write[${i}]`)));
  return { count: answers.reduce((n, a) => n + a.count, 0) };
}

/** `text` as JSON, or undefined where it isn't. */
function parsed(text) {
  try {
    return JSON.parse(text);
  } catch {
    return undefined;
  }
}

/** A POST's body, as the text a page sends, answered from `db` as `you`: {rows} for {sql, params}, {count} for {write}, or refused. */
export async function posted(db, text, you = PEOPLE.Ana) {
  const asked = parsed(text);
  const fields = isObject(asked) ? Object.keys(asked) : [];
  if (same(fields, ['write'])) return write(db, asked.write, you);
  if ((same(fields, ['sql']) || same(fields, ['sql', 'params'])) && typeof asked.sql === 'string') {
    const params = asked.params ?? [];
    if (!Array.isArray(params))
      refuse(`params is ${JSON.stringify(params)}, not a list of values.`);
    return db.read(
      asked.sql,
      params.map((v, i) => value(v, `params[${i}]`)),
    );
  }
  const sent = asked === undefined ? 'a body that isn’t JSON' : text.slice(0, 200);
  refuse(`svrngs/sql takes {sql, params}, one read, or {write: [op, ...]}, not ${sent}. ${FORM}`);
}

/**
 * `schema` in SQLite, in a process of its own (sqlite.py), asked one thing
 * at a time: `run(statements)` runs them as one transaction, nothing
 * checked, and gives each one's answer in order; `read(sql, params)` runs
 * one statement only if SQLite finds it only reads, and gives its {rows};
 * `tables()` names the app's tables. Either rejects with a Refused,
 * nothing of it kept.
 */
export function database(schema = SCHEMA) {
  const child = spawn('python3', ['-I', join(APP, 'tests/sqlite.py'), schema], {
    stdio: ['pipe', 'pipe', 'inherit'],
  });
  const stop = () => (process.off('exit', stop), child.kill());
  process.once('exit', stop);
  const waiting = [];
  createInterface({ input: child.stdout }).on('line', (line) => {
    const answer = JSON.parse(line);
    const { done, fail } = waiting.shift();
    if (answer.refused === 'not-a-read') fail(new Refused('not-a-read', NOT_A_READ));
    else if ('refused' in answer) fail(new Refused(answer.refused, answer.words));
    else done(answer);
  });
  child.on('exit', (code) => {
    for (const w of waiting.splice(0)) w.fail(new Error(`the database ended (${code})`));
  });
  const ask = (asked) =>
    new Promise((done, fail) => {
      waiting.push({ done, fail });
      child.stdin.write(`${JSON.stringify(asked)}\n`);
    });
  const run = async (statements) => (await ask({ run: statements })).answers;
  return {
    run,
    read: (sql, params = []) => ask({ read: { sql, params } }),
    /** The app's tables, as the write form reads them (TABLES). */
    tables: async () => [...new Set((await run([{ sql: TABLES }]))[0].rows.map((r) => r.tbl))],
    stop,
  };
}

/** What `GET svrngs/acts` answers `name`: who asks, and the group's people. */
function acts(name, link, unjoined) {
  const joined = Object.entries(PEOPLE).filter(([person]) => !unjoined.includes(person));
  const spans = joined.map(([person, person_key]) => ({
    person,
    person_key,
    joined: 1_763_800_000,
    left: null,
  }));
  return {
    ops: [],
    you: name,
    you_key: PEOPLE[name],
    group: 'Test',
    people: joined.map(([person]) => person),
    spans,
    link,
  };
}

/**
 * The stand-in on 127.0.0.1: each person in PEOPLE at an address of their
 * own (`as`, `at` being Ana's), one database and its subscriptions between
 * them, its switches (`set`), and its end. `link` is what svrngs/acts gives
 * as the board's link, null by default.
 */
export async function serve({ port = 0, host = '127.0.0.1', link = null } = {}) {
  const policy = await carriedPolicy();
  const db = database();
  const switches = { syncing: false, unreachable: false, refusing: null, unjoined: [] };
  /** Each open stream, to its query and the last answer it was sent. */
  const streams = new Map();
  // Fedora's WebKit can hold the last bytes of an HTTP chunk until the next
  // write. A separate SSE comment lets an idle stream deliver its last event.
  const heartbeat = setInterval(() => {
    for (const res of streams.keys()) res.write(': keep-alive\n\n');
  }, 500);
  heartbeat.unref();
  /** An answer as this copy gives it: `syncing: true` beside its rows while that switch is on. */
  const given = (answer) => {
    if (!answer.rows) return answer;
    const most = {
      ...answer,
      rows: answer.rows.slice(0, MOST_ROWS),
      more: answer.rows.length > MOST_ROWS,
    };
    return switches.syncing ? { ...most, syncing: true } : most;
  };
  const read = async (sql) => given(await db.read(sql));
  const push = async () => {
    for (const [res, stream] of streams) {
      const data = JSON.stringify(await read(stream.q));
      if (data !== stream.last) res.write(`data: ${(stream.last = data)}\n\n`);
    }
  };

  const answering = (name) => async (req, res) => {
    res.setHeader('content-security-policy', policy);
    const url = new URL(req.url, 'http://app');
    const json = (status, body) =>
      res.writeHead(status, { 'content-type': 'application/json' }).end(JSON.stringify(body));
    if (url.pathname === '/svrngs/acts' && req.method === 'GET') {
      if (switches.unreachable) return refused(res, 'away', AWAY);
      return json(200, acts(name, link, switches.unjoined));
    }
    if (url.pathname === '/svrngs/sql') {
      if (switches.unreachable) return refused(res, 'away', AWAY);
      try {
        if (req.method === 'GET' && /text\/event-stream/.test(req.headers.accept ?? '')) {
          const q = url.searchParams.get('q') ?? '';
          const last = JSON.stringify(await read(q));
          res.writeHead(200, { 'content-type': 'text/event-stream', 'cache-control': 'no-store' });
          res.write(`data: ${last}\n\n`);
          streams.set(res, { q, last });
          res.on('close', () => streams.delete(res));
          return;
        }
        if (req.method !== 'POST')
          throw new Refused('form', 'Ask with POST, or GET with Accept: text/event-stream.');
        if (switches.refusing) return switches.refusing.answer(res);
        let body = '';
        for await (const chunk of req) body += chunk;
        if (Buffer.byteLength(body) > MOST_BYTES) {
          const words = `This is more than ${MOST_BYTES / 1024} KiB, the most svrngs/sql takes at once, so nothing of it was kept. Send a long list in parts, a write of fewer rows each.`;
          throw new Refused('too-large', words);
        }
        const answer = await posted(db, body, PEOPLE[name]);
        json(200, given(answer));
        if ('count' in answer) await push();
        return;
      } catch (e) {
        // A Refused is the route's answer; anything else is the stand-in's
        // own fault, said as one, never as the asker's.
        return (e instanceof Refused ? e : new Refused('fault', e.message)).answer(res);
      }
    }
    const file = join(APP, normalize(url.pathname === '/' ? 'index.html' : url.pathname));
    if (!file.startsWith(APP) || file.startsWith(join(APP, 'tests')))
      return res.writeHead(404).end();
    try {
      const bytes = await readFile(file);
      res.writeHead(200, { 'content-type': TYPES[extname(file)] ?? 'application/octet-stream' });
      res.end(bytes);
    } catch {
      res.writeHead(404).end();
    }
  };

  const servers = [];
  const as = {};
  for (const [i, name] of Object.keys(PEOPLE).entries()) {
    const server = http.createServer(answering(name));
    await new Promise((done) => server.listen(port && port + i, host, done));
    servers.push(server);
    as[name] = `http://${host}:${server.address().port}/`;
  }
  return {
    at: as.Ana,
    as,
    db,
    /** Change a switch, a refusing's word read here: open streams are sent the board again, or cut while unreachable. */
    async set(change) {
      const { refusing } = change;
      const word = refusing && { refusing: new Refused(refusing.refused, refusing.words) };
      Object.assign(switches, change, word);
      if (switches.unreachable) for (const res of streams.keys()) res.destroy();
      else await push();
    },
    stop() {
      clearInterval(heartbeat);
      for (const server of servers) {
        server.close();
        server.closeAllConnections();
      }
      db.stop();
    },
  };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [port = 0] = process.argv.slice(2);
  const standin = await serve({ port: Number(port) });
  for (const [name, at] of Object.entries(standin.as)) console.log(`${name}: ${at}`);
}

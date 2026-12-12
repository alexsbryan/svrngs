// SPDX-License-Identifier: AGPL-3.0-or-later
// The folder app's stand-in (preview.mjs) answers each call as the app
// contract says, its answers held to the document's schemas, in memory with no
// listener (client/standin.mjs `wire`).
import assert from 'node:assert/strict';
import http from 'node:http';
import { test } from 'node:test';

import { CONTRACT, HEADER, ROUTE, STATUS } from '../crates/svrngs-node/src/home/contract.js';
import { DOCUMENT, breaks, wire } from './client/standin.mjs';
import { folders } from './preview.mjs';

const AT = 'http://127.0.0.1:4200';
const POSTED = { origin: AT, 'content-type': 'application/json' };
const answers = (path, method) => DOCUMENT.paths[path][method].responses;
const schema = (path, method) => answers(path, method)['200'].content['application/json'].schema;
const REFUSED = DOCUMENT.components.responses.Refused.content['application/json'].schema;

/** One preview of Events and Money, asked as a page asks it: each answer's status, headers and JSON. */
function preview() {
  const connect = wire(http.createServer(folders()));
  return (method, path, body, headers = body === undefined ? {} : POSTED) =>
    new Promise((done, fail) => {
      const asked = {
        createConnection: connect,
        method,
        path,
        headers: { host: '127.0.0.1:4200', ...headers },
      };
      const req = http.request(asked, (res) => {
        let text = '';
        res.setEncoding('utf8').on('data', (chunk) => (text += chunk));
        res.on('end', () => {
          const json = res.headers['content-type'] === 'application/json';
          done({
            status: res.statusCode,
            headers: res.headers,
            body: json ? JSON.parse(text) : text,
          });
        });
      });
      req.on('error', fail).end(body === undefined ? undefined : JSON.stringify(body));
    });
}

test('a folder app reads and corrects its entries as the document answers them, each answer its schema', async () => {
  const ask = preview();
  const read = await ask('GET', `/events/sam${ROUTE.ACTS}`);
  assert.equal(read.status, 200);
  assert.equal(read.headers[HEADER.CONTRACT], CONTRACT);
  assert.equal(breaks(read.body, schema(ROUTE.ACTS, 'get'), 'GET'), null);
  assert.deepEqual([read.body.you, read.body.link], ['Sam', `${AT}/events/ana/`]);

  const note = await ask('POST', `/events/sam${ROUTE.ACTS}`, { op: { kind: 'note', words: 'hi' } });
  assert.equal(note.status, 200, JSON.stringify(note.body));
  assert.equal(breaks(note.body, schema(ROUTE.ACTS, 'post'), 'POST'), null);
  const voids = await ask('POST', `/events/sam${ROUTE.ACTS}`, { corrects: note.body.id, op: null });
  assert.equal(voids.status, 200, JSON.stringify(voids.body));

  const after = await ask('GET', `/events/ana${ROUTE.ACTS}`);
  assert.equal(breaks(after.body, schema(ROUTE.ACTS, 'get'), 'GET'), null);
  const [first, void_] = after.body.ops;
  assert.deepEqual(
    [first.voided, first.payload, first.person],
    [true, { kind: 'note', words: 'hi' }, 'Sam'],
  );
  assert.deepEqual([void_.corrects, 'payload' in void_, void_.seq], [note.body.id, false, 1]);
  assert.deepEqual(
    (await ask('GET', `/expenses/sam${ROUTE.ACTS}`)).body.ops,
    [],
    'each app its own',
  );

  const reads = await ask('GET', `/events/sam${ROUTE.READS}`);
  assert.equal(breaks(reads.body, schema(ROUTE.READS, 'get'), 'GET'), null);
  const page = await ask('GET', '/events/sam/');
  assert.deepEqual(
    [page.status, page.headers[HEADER.CONTRACT]],
    [200, undefined],
    'a file is the app’s',
  );
});

test('what the preview refuses, it says in svrngs’s one shape, each word at its one status', async () => {
  const ask = preview();
  const acts = `/events/sam${ROUTE.ACTS}`;
  for (const [method, path, body, kind, headers] of [
    ['POST', acts, { op: { words: 'no kind' } }, 'path'],
    ['POST', acts, { op: null }, 'path'],
    ['POST', acts, { corrects: 'none of its own', op: { kind: 'note' } }, 'closed'],
    ['POST', acts, { op: { kind: 'note' } }, 'closed', { 'content-type': 'application/json' }],
    ['GET', `/events/sam${ROUTE.SQL}?q=SELECT%201`, undefined, 'unlent'],
    ['GET', `/events/sam${ROUTE.TO}`, undefined, 'path'],
    ['GET', `/events/sam${ROUTE.LEND_HEAD}/films/search`, undefined, 'unlent'],
    ['GET', '/events/sam/no-such-file.js', undefined, 'unlent'],
  ]) {
    const said = await ask(method, path, body, headers);
    const what = `${method} ${path} ${JSON.stringify(body)}`;
    assert.deepEqual([said.status, said.headers[HEADER.REFUSED]], [STATUS[kind], kind], what);
    assert.equal(breaks(said.body, REFUSED, what), null);
    assert.equal(said.body.kind, kind, what);
  }
  const sql = await ask('POST', `/events/sam${ROUTE.SQL}`, { sql: 'SELECT 1' });
  assert.equal(sql.body.refused, 'not-here');
});

test('the schema reader names what an answer lacks, so a stand-in can’t answer what svrngs never would', () => {
  assert.match(breaks({ saved: true }, schema(ROUTE.ACTS, 'post'), 'POST'), /^POST lacks id$/);
  const entry = { id: 'a', actor: 'b', person: 'Sam', seq: 0, ts_unix: 1, voided: 'no' };
  assert.match(
    breaks(entry, DOCUMENT.components.schemas.Entry, 'it'),
    /^it\.voided is "no", not boolean$/,
  );
  // The examples the preview answers from are what their own schemas take.
  const example = answers(ROUTE.ACTS, 'get')['200'].content['application/json'].example;
  assert.equal(breaks(example, schema(ROUTE.ACTS, 'get'), 'the example'), null);
  const asked = DOCUMENT.paths[ROUTE.ACTS].post.requestBody.content['application/json'];
  assert.equal(breaks(asked.example, asked.schema, 'the example'), null);
});

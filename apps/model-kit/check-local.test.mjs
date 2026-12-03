import assert from 'node:assert/strict';
import http from 'node:http';
import { test } from 'node:test';
import { checkLocal } from './check-local.mjs';

async function serve(answer) {
  const server = http.createServer(answer);
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  return {
    url: `http://127.0.0.1:${server.address().port}`,
    close: () =>
      new Promise((resolve) => {
        server.close(resolve);
        server.closeAllConnections();
      }),
  };
}

test('a swapped speech model answers its API, but a missing phone page fails', async (t) => {
  const calls = [];
  const server = await serve(async (req, res) => {
    calls.push(req.url);
    if (req.url === '/v1/models') {
      res.writeHead(200, { 'content-type': 'application/json' });
      return res.end(JSON.stringify({ data: [{ id: 'replacement' }] }));
    }
    if (req.url === '/v1/audio/speech') {
      const chunks = [];
      for await (const chunk of req) chunks.push(chunk);
      assert.equal(JSON.parse(Buffer.concat(chunks).toString()).model, 'replacement');
      res.writeHead(200, { 'content-type': 'audio/wav' });
      return res.end('RIFF');
    }
    res.writeHead(404);
    res.end();
  });
  t.after(server.close);
  const result = await checkLocal('voice', server.url);
  assert.equal(result.listedIdChanged, true);
  assert.equal(result.api.state, 'answering');
  assert.match(result.browser, /^failed: root answered 404/);
  assert.deepEqual(calls, ['/v1/models', '/v1/audio/speech', '/']);
});

test('a decision is checked at its local path without naming a model', async (t) => {
  const server = await serve(async (req, res) => {
    if (req.url === '/v1/models') {
      res.writeHead(200, { 'content-type': 'application/json' });
      return res.end(JSON.stringify({ data: [{ id: 'decide' }] }));
    }
    assert.equal(req.url, '/v1/systemone');
    const chunks = [];
    for await (const chunk of req) chunks.push(chunk);
    assert.equal(JSON.parse(Buffer.concat(chunks).toString()).model, undefined);
    res.writeHead(200, { 'content-type': 'application/json' });
    res.end(JSON.stringify({ answers: { blue: { noul: 0.9 } } }));
  });
  t.after(server.close);
  const result = await checkLocal('decide', server.url);
  assert.equal(result.api.state, 'answering');
  assert.equal(result.browser, 'not required');
});

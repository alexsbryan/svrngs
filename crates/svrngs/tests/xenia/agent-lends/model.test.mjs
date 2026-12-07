// The model's two routes, with no model (5-session-plan.md §7 (ii)): the provider loop against a stand-in provider,
// and the senses' MCP answers. Run: node --test <this file>
import assert from 'node:assert/strict';
import http from 'node:http';
import { test } from 'node:test';
import { converse, resultOf, session, toolsOf } from './model.mjs';
import { answer } from './senses.mjs';
import { FRAME, OPENING, SENSES } from './words.mjs';

/** A provider that calls `lends`, then `tell`, then answers in words; every request it was sent, kept. */
async function provider() {
  const asked = [];
  const replies = [
    { tool_calls: [{ id: 'a', function: { name: 'lends', arguments: '{}' } }] },
    { tool_calls: [{ id: 'b', function: { name: 'tell', arguments: '{"how":"so"}' } }] },
    { content: 'Done.' },
  ];
  const server = http.createServer((req, res) => {
    let body = '';
    req.on('data', (c) => (body += c));
    req.on('end', () => {
      asked.push({ auth: req.headers.authorization, body: JSON.parse(body) });
      const message = { role: 'assistant', content: null, ...replies[asked.length - 1] };
      res.end(
        JSON.stringify({
          choices: [{ message }],
          usage: { prompt_tokens: 10, completion_tokens: 2 },
        }),
      );
    });
  });
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  return { asked, server, base_url: `http://127.0.0.1:${server.address().port}` };
}

test("the provider loop sends only the frame, Ana's opening, the senses and the stage's answers, at max effort", async () => {
  const p = await provider();
  process.env.AGENT_LENDS_TEST_KEY = 'k';
  const s = {
    reach: 'provider',
    call: 'm',
    base_url: p.base_url,
    key: 'AGENT_LENDS_TEST_KEY',
    reasoning_effort: 'max',
  };
  const acted = [];
  const act = async (name, input) => (acted.push([name, input]), { text: `answer to ${name}` });
  let transcript = '';
  await converse(s, FRAME, OPENING, act, (e) => (transcript += `${JSON.stringify(e)}\n`));
  p.server.close();
  const first = p.asked[0];
  assert.equal(first.auth, 'Bearer k');
  assert.equal(first.body.reasoning_effort, 'max');
  assert.deepEqual(first.body.messages, [
    { role: 'system', content: FRAME },
    { role: 'user', content: OPENING },
  ]);
  assert.deepEqual(
    first.body.tools.map((t) => t.function.name),
    SENSES.map((t) => t.name),
  );
  assert.deepEqual(acted, [
    ['lends', {}],
    ['tell', { how: 'so' }],
  ]);
  assert.deepEqual(p.asked[1].body.messages.at(-1), {
    role: 'tool',
    tool_call_id: 'a',
    content: 'answer to lends',
  });
  assert.equal(p.asked.length, 3, 'a reply with no call ends the session');
  assert.deepEqual(
    toolsOf(transcript),
    SENSES.map((t) => t.name),
  );
  assert.deepEqual(resultOf(transcript), {
    usage: { input_tokens: 30, output_tokens: 6 },
    total_cost_usd: null,
  });
});

test('the senses answer MCP: tools/list is the senses, tools/call relays, a notification gets nothing', async () => {
  const relayed = [];
  const ask = async (name, input) => (relayed.push([name, input]), { text: 'ok' });
  assert.deepEqual((await answer({ id: 1, method: 'tools/list' }, ask)).result.tools, SENSES);
  const called = await answer(
    { id: 2, method: 'tools/call', params: { name: 'lends', arguments: { from: 3 } } },
    ask,
  );
  assert.deepEqual(called.result.content, [{ type: 'text', text: 'ok' }]);
  assert.deepEqual(relayed, [['lends', { from: 3 }]]);
  assert.equal(await answer({ method: 'notifications/initialized' }, ask), null);
  assert.equal((await answer({ id: 3, method: 'resources/list' }, ask)).error.code, -32601);
});

test("the claude -p session is xenia's blind one: no built-in tool, no settings, the senses its only MCP server", () => {
  const argv = session('claude-sonnet-5-5', FRAME, {
    command: 'node',
    args: ['senses.mjs'],
    env: {},
  });
  const after = (flag) => argv[argv.indexOf(flag) + 1];
  assert.equal(after('--tools'), '');
  assert.equal(after('--setting-sources'), '');
  assert.equal(after('--allowedTools'), 'mcp__senses');
  assert.deepEqual(Object.keys(JSON.parse(after('--mcp-config')).mcpServers), ['senses']);
  for (const flag of [
    '--strict-mcp-config',
    '--restricted',
    '--no-session-persistence',
    '--disable-slash-commands',
  ])
    assert.ok(argv.includes(flag), flag);
});

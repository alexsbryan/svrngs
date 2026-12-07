// ported from xenia src/senses.ts@df729c3
// The agent's senses as `claude -p` reaches them: its one MCP server, over stdio, newline-delimited JSON-RPC. It
// relays each tool call, as one JSON line, to the harness's socket ($AGENT_LENDS_SOCKET) and gives back the answer.
// It decides nothing. Written by hand, as svrngs has no MCP library; it answers only what a session asks.
import { createConnection, createServer } from 'node:net';
import { createInterface } from 'node:readline';
import { SENSES } from './words.mjs';

/** One line to the harness: a call out, its answer back, in order. */
export function relay(socket) {
  const stage = createConnection(socket);
  const waiting = [];
  createInterface({ input: stage }).on('line', (line) => waiting.shift()?.(JSON.parse(line)));
  const ask = (name, input) =>
    new Promise(
      (done) => (waiting.push(done), stage.write(`${JSON.stringify({ name, input })}\n`)),
    );
  return { ask, end: () => stage.end() };
}

/** The harness's end of the line: each call answered by `act`, one at a time, in the order sent. */
export function listen(path, act) {
  const server = createServer((c) => {
    let queue = Promise.resolve();
    createInterface({ input: c }).on('line', (line) => {
      const { name, input } = JSON.parse(line);
      queue = queue.then(async () => {
        const said = await act(name, input).catch((e) => ({ text: e.message }));
        c.write(`${JSON.stringify(said)}\n`);
      });
    });
  });
  return new Promise((done) => server.listen(path, () => done(server)));
}

/** The answer to one JSON-RPC message, or null for a notification. */
export async function answer(message, ask) {
  const { id, method, params } = message;
  if (id === undefined) return null;
  const ok = (result) => ({ jsonrpc: '2.0', id, result });
  switch (method) {
    case 'initialize':
      return ok({
        protocolVersion: params?.protocolVersion ?? '2025-06-18',
        capabilities: { tools: {} },
        serverInfo: { name: 'senses', version: '1' },
      });
    case 'ping':
      return ok({});
    case 'tools/list':
      return ok({ tools: SENSES });
    case 'tools/call': {
      const said = await ask(params?.name, params?.arguments ?? {});
      return ok({ content: [{ type: 'text', text: said.text }] });
    }
  }
  return { jsonrpc: '2.0', id, error: { code: -32601, message: `no method ${method}` } };
}

if (import.meta.main) {
  const { ask, end } = relay(process.env.AGENT_LENDS_SOCKET ?? '');
  const lines = createInterface({ input: process.stdin });
  lines.on('line', async (line) => {
    if (!line.trim()) return;
    const said = await answer(JSON.parse(line), ask);
    if (said) process.stdout.write(`${JSON.stringify(said)}\n`);
  });
  lines.on('close', end);
}

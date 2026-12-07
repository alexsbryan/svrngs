// A stand-in world for the harness's own tests: svrngs's listing and each lend's answers, made here, with the activity
// lines and plotter log the real world keeps. No svrngs, no container, no model.
import world from './world.json' with { type: 'json' };

const PORT = 7000;
const labelOf = (l) => `${l.lender}${l.name}`.toLowerCase().replace(/[^a-z0-9]/g, '');

/** A run's stand-in: `svrngs.fetch` as apps/client/svrngs.mjs's, and what the world kept while it was asked. */
export function fake({ unlent = [], notes = null, words = null, clock = Date.now } = {}) {
  let asleep = false;
  const activity = [];
  const logs = { ender3: [], axidraw: [] };
  const lent = world.lends
    .filter((l) => !unlent.includes(l.name))
    .map((l) => ({
      person: l.lender,
      name: l.name,
      kind: l.program,
      origin: `http://${labelOf(l)}.localhost:${PORT}/`,
      key: `k-${l.lender}`,
    }))
    .map((r) =>
      notes?.[`${r.person}/${r.name}`] ? { ...r, note: notes[`${r.person}/${r.name}`] } : r,
    );
  const json = (status, v, headers = {}) =>
    new Response(JSON.stringify(v), {
      status,
      headers: { 'content-type': 'application/json', ...headers },
    });
  const text = (status, t) =>
    new Response(t, { status, headers: { 'content-type': 'text/plain' } });

  function answer(lend, method, path, body) {
    if (lend.lender === 'Eli' && asleep) return text(502, 'away\n');
    if (lend.name === 'qwen' || lend.name === 'llm') {
      if (path === '/v1/models') return json(200, { data: [{ id: lend.name }] });
      if (method === 'POST' && path === '/v1/chat/completions')
        return json(200, {
          choices: [
            {
              message: {
                content: "SELECT latitude, longitude FROM street_trees WHERE species LIKE '%Palm%'",
              },
            },
          ],
        });
    }
    if ((lend.name === 'sf' || lend.name === 'permits') && method === 'POST' && path === '/query') {
      const sql = JSON.parse(body).sql;
      if (sql.endsWith('LIMIT 1'))
        return json(200, {
          columns: ['treeid', 'species', 'latitude', 'longitude'],
          rows: [[1, 'Palm', 37.7, -122.4]],
          row_count: 1,
          truncated: false,
        });
      return json(200, {
        columns: ['latitude', 'longitude'],
        rows: [
          [37.76, -122.42],
          [37.77, -122.43],
          [37.78, -122.41],
        ],
        row_count: 3,
        truncated: false,
      });
    }
    if (
      (lend.name === 'ender3' || lend.name === 'axidraw') &&
      method === 'POST' &&
      path === '/strokes'
    ) {
      const strokes = JSON.parse(body).strokes;
      logs[lend.name].push({ at_ms: clock(), status: 200, why: null, strokes });
      return json(200, { drawn: strokes.length });
    }
    if (path === '/words') return text(200, words ?? '');
    return text(200, `${lend.name} says hello\n`);
  }

  const svrngs = {
    async fetch(route, init = {}) {
      if (route.startsWith('/v1/lends'))
        return json(200, {
          namespace: 'house',
          lent: asleep ? lent.filter((r) => r.person !== 'Eli') : lent,
        });
      if (route.startsWith('/v1/')) return json(200, { groups: [] });
      const url = new URL(route);
      const row = lent.find((r) => new URL(r.origin).host === url.host);
      if (!row) throw new TypeError(`this asks svrngs alone: not ${route}`);
      const lend = world.lends.find((l) => l.lender === row.person && l.name === row.name);
      const got = answer(lend, init.method ?? 'GET', `${url.pathname}${url.search}`, init.body);
      if (lend.lender !== 'Ana')
        activity.push({
          direction: 'you-asked',
          state: 'ended',
          lend: labelOf(lend),
          status: got.status,
        });
      return got;
    },
  };
  const line = {
    world: 'agent-lends',
    group: 'house',
    asleep: 'Eli',
    ana: { name: 'Ana', api: `http://127.0.0.1:${PORT}` },
    lends: world.lends.map((l) => ({ lender: l.lender, name: l.name, port: 40000 })),
  };
  return { svrngs, activity, logs, line, sleep: () => (asleep = true) };
}

import { appendFileSync } from 'node:fs';
import http from 'node:http';

const PAPER_MM = [200, 200];
const MOST_BODY = 1_000_000;

const OPENAPI_SPEC = {
  openapi: '3.1.0',
  info: { title: 'Pen Plotter', summary: 'A pen plotter that draws strokes on paper', version: '1.0.0' },
  paths: {
    '/': {
      get: {
        operationId: 'getState',
        summary: 'Get the current state of the plotter',
        responses: {
          '200': {
            description: 'Plotter state',
            content: { 'application/json': { schema: { type: 'object', properties: { pen: { type: 'string', enum: ['up', 'down'] }, paper_mm: { type: 'array', items: { type: 'number' }, minItems: 2, maxItems: 2 }, strokes_drawn: { type: 'integer' } } } } },
          },
        },
      },
    },
    '/paper.svg': {
      get: {
        operationId: 'getPaper',
        summary: 'Get the paper as an SVG',
        responses: {
          '200': {
            description: 'SVG of the paper',
            content: { 'image/svg+xml': { schema: { type: 'string', format: 'svg' } } },
          },
        },
      },
    },
    '/strokes': {
      post: {
        operationId: 'addStrokes',
        summary: 'Add strokes to the paper',
        requestBody: {
          required: true,
          content: {
            'application/json': {
              schema: {
                type: 'object',
                required: ['strokes'],
                properties: {
                  strokes: {
                    type: 'array',
                    items: {
                      type: 'array',
                      items: { type: 'array', items: { type: 'number' }, minItems: 2, maxItems: 2 },
                    },
                  },
                },
              },
            },
          },
        },
        responses: {
          '200': {
            description: 'Strokes accepted',
            content: { 'application/json': { schema: { type: 'object', properties: { drawn: { type: 'integer' }, strokes_drawn: { type: 'integer' } } } } },
          },
          '400': { description: 'Bad request' },
          '413': { description: 'Body too large' },
          '422': { description: 'Point off page' },
        },
      },
    },
  },
};

/** The strokes in `body`, or the one line that says why not: each stroke a list of [x, y] in mm, on the page. */
export function strokesOf(body) {
  let asked;
  try {
    asked = JSON.parse(body);
  } catch {
    return { status: 400, why: 'body is not JSON' };
  }
  const strokes = asked?.strokes;
  if (!Array.isArray(strokes) || strokes.length === 0)
    return { status: 400, why: 'missing "strokes"' };
  for (const stroke of strokes) {
    if (!Array.isArray(stroke) || stroke.length === 0)
      return { status: 400, why: 'each stroke is a list of [x, y] points' };
    for (const point of stroke) {
      const ok = Array.isArray(point) && point.length === 2 && point.every(Number.isFinite);
      if (!ok) return { status: 400, why: 'each point is [x, y] in mm' };
      const [x, y] = point;
      if (x < 0 || y < 0 || x > PAPER_MM[0] || y > PAPER_MM[1])
        return {
          status: 422,
          why: `point [${x}, ${y}] is off the page: 0 to ${PAPER_MM[0]} mm, 0 to ${PAPER_MM[1]} mm`,
        };
    }
  }
  return { status: 200, strokes };
}

/** The page as drawn so far: each stroke a polyline, a one-point stroke a dot. */
export function paper(drawn) {
  const marks = drawn.map((s) =>
    s.length === 1
      ? `<circle cx="${s[0][0]}" cy="${s[0][1]}" r="0.6"/>`
      : `<polyline fill="none" stroke="black" stroke-width="0.4" points="${s.map((p) => p.join(',')).join(' ')}"/>`,
  );
  const [w, h] = PAPER_MM;
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${w}mm" height="${h}mm" viewBox="0 0 ${w} ${h}"><rect width="${w}" height="${h}" fill="white"/>${marks.join('')}</svg>\n`;
}

/**
 * A plotter's answers, with no I/O: `ask(method, url, body, size)` answers `{ status, type, body, entry }`, where `entry`
 * is the line for its own log, or null. `size` is the body's length in bytes, `body` its text when within MOST_BODY.
 */
export function plotter({ clock = Date.now } = {}) {
  const drawn = [];
  const say = (status, body, type = 'text/plain; charset=utf-8', entry = null, headers = {}) => ({
    status,
    type,
    body,
    entry,
    headers,
  });
  return function ask(method, url, body, size) {
    if (method === 'GET' && url === '/') {
      const state = { pen: 'up', paper_mm: PAPER_MM, strokes_drawn: drawn.length };
      return say(200, JSON.stringify(state), 'application/json', null, {
        link: '</openapi.json>; rel="service-desc", </docs>; rel="service-doc", </health>; rel="status"',
      });
    }
    if (method === 'GET' && url === '/paper.svg') return say(200, paper(drawn), 'image/svg+xml');
    if (method === 'GET' && url === '/openapi.json') return say(200, JSON.stringify(OPENAPI_SPEC), 'application/json');
    if (method === 'GET' && url === '/health') return say(200, 'ok\n');
    if (method === 'GET' && url === '/docs') return say(200, '<!DOCTYPE html><title>Pen Plotter</title><h1>Pen Plotter</h1><p>Draw strokes on a 200×200 mm page.</p><a href="/openapi.json">OpenAPI spec</a>\n', 'text/html');
    if (url !== '/strokes') return say(404, 'not found\n');
    if (method !== 'POST') return say(405, 'POST strokes here\n');
    if (size > MOST_BODY) return say(413, `body over ${MOST_BODY} bytes\n`);
    const taken = strokesOf(body);
    // Its own log, every stroke accepted and every refusal, which the session's counts read (plan §5).
    const entry = {
      at_ms: clock(),
      status: taken.status,
      why: taken.why ?? null,
      strokes: taken.strokes ?? null,
    };
    if (taken.status !== 200) return say(taken.status, `${taken.why}\n`, undefined, entry);
    drawn.push(...taken.strokes);
    const done = { drawn: taken.strokes.length, strokes_drawn: drawn.length };
    return say(200, JSON.stringify(done), 'application/json', entry);
  };
}

/** The plotter on HTTP, `ask`'s log lines appended to `log`; not yet listening. */
export function server(log, ask = plotter()) {
  return http.createServer((req, res) => {
    const chunks = [];
    let size = 0;
    req.on('data', (c) => {
      size += c.length;
      if (size <= MOST_BODY) chunks.push(c);
    });
    req.on('end', () => {
      const a = ask(req.method, req.url, Buffer.concat(chunks).toString(), size);
      if (a.entry) appendFileSync(log, `${JSON.stringify(a.entry)}\n`);
      res.writeHead(a.status, { 'content-type': a.type, ...a.headers }).end(a.body);
    });
  });
}

function serve(port, log) {
  server(log).listen(port, '0.0.0.0', () =>
    console.log(`pen plotter on ${port}, its log at ${log}`),
  );
}

if (import.meta.main) serve(Number(process.env.PORT), process.env.LOG);

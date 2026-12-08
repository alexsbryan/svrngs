import { appendFileSync } from 'node:fs';
import http from 'node:http';

const PAPER_MM = [200, 200];
const MOST_BODY = 1_000_000;

// What the service says about itself (GUIDE.md): the links on `GET /`, a description for programs, docs for people.
const [WIDE, HIGH] = PAPER_MM;
const LINKS =
  '</openapi.json>; rel="service-desc", </docs>; rel="service-doc", </health>; rel="status"';

const text = { type: 'string' };
const count = { type: 'integer', minimum: 0 };
const mm = (most) => ({ type: 'number', minimum: 0, maximum: most });
const object = (properties) => ({ type: 'object', required: Object.keys(properties), properties });
const as = (type, schema, example) => ({ [type]: { schema, ...(example && { example }) } });
const answer = (description, ...content) => ({ description, content: as(...content) });
const refused = (description) => ({
  description,
  content: {
    ...as('text/plain', text),
    ...as('application/problem+json', object({ title: text, status: count, detail: text })),
  },
});

const DESCRIPTION = {
  openapi: '3.1.0',
  info: {
    title: 'Pen plotter',
    version: '1.0.0',
    summary: `Draws strokes on one shared ${WIDE} x ${HIGH} mm page and shows the page as drawn so far.`,
    description:
      'Refusals are one line of text. Send `Accept: application/problem+json` to get Problem Details (RFC 9457) saying what would work.',
  },
  paths: {
    '/': {
      get: {
        operationId: 'getState',
        summary: 'Read the pen, the paper size and how many strokes are drawn',
        responses: {
          200: answer(
            'The plotter now',
            'application/json',
            object({
              pen: text,
              paper_mm: { type: 'array', items: { type: 'number' }, minItems: 2, maxItems: 2 },
              strokes_drawn: count,
            }),
            { pen: 'up', paper_mm: PAPER_MM, strokes_drawn: 0 },
          ),
        },
      },
    },
    '/paper.svg': {
      get: {
        operationId: 'getPaper',
        summary: 'See the page as drawn so far, to check before and after drawing',
        responses: { 200: answer('The page as SVG', 'image/svg+xml', text) },
      },
    },
    '/strokes': {
      post: {
        operationId: 'drawStrokes',
        summary: 'Draw strokes on the shared page; no request erases them',
        description:
          'If any point is refused, nothing is drawn. Look at GET /paper.svg before and after. Any method but POST answers 405.',
        requestBody: {
          required: true,
          description: `JSON, at most ${MOST_BODY} bytes`,
          content: as(
            'application/json',
            object({
              strokes: {
                type: 'array',
                minItems: 1,
                items: {
                  type: 'array',
                  description: 'One stroke, its points joined in order; one point makes a dot',
                  minItems: 1,
                  items: {
                    type: 'array',
                    description: '[x, y] in mm from the top-left corner of the page',
                    prefixItems: [mm(WIDE), mm(HIGH)],
                    items: false,
                    minItems: 2,
                    maxItems: 2,
                  },
                },
              },
            }),
            { strokes: [[[20, 20], [180, 20], [100, 160], [20, 20]], [[100, 80]]] },
          ),
        },
        responses: {
          200: answer(
            'Drawn: how many strokes this time, and in all',
            'application/json',
            object({ drawn: count, strokes_drawn: count }),
            { drawn: 2, strokes_drawn: 2 },
          ),
          400: refused('Not JSON, or not strokes of [x, y] points'),
          413: refused(`Body over ${MOST_BODY} bytes`),
          422: refused('A point is off the page'),
        },
      },
    },
    '/health': {
      get: {
        operationId: 'getHealth',
        summary: 'Ask whether the service is up',
        responses: {
          200: answer('Up', 'application/json', object({ status: text }), { status: 'ok' }),
        },
      },
    },
  },
};

const DOCS = `Pen plotter

One ${WIDE} x ${HIGH} mm page, shared by everyone who uses it. What is drawn stays:
no request erases or undoes it.

GET  /              the pen, the paper size and how many strokes are drawn
GET  /paper.svg     the page as drawn so far: look before and after drawing
POST /strokes       draw. The body is JSON, at most ${MOST_BODY} bytes:

    {"strokes": [[[20, 20], [180, 20], [100, 160], [20, 20]], [[100, 80]]]}

    Each stroke is a list of [x, y] points in mm from the top-left corner,
    x from 0 to ${WIDE} and y from 0 to ${HIGH}. One point makes a dot.
    If any point is refused, nothing is drawn.

GET  /health        whether the service is up
GET  /openapi.json  the same, described for programs (OpenAPI 3.1)

Refusals are one line of text. Send "Accept: application/problem+json" to get
Problem Details (RFC 9457) saying what would work.
`;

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
 * A plotter's answers, with no I/O: `ask(method, url, body, size, accept)` answers `{ status, type, body, entry }`, where
 * `entry` is the line for its own log, or null. `size` is the body's length in bytes, `body` its text when within
 * MOST_BODY. `GET /` also answers `link`, its Link header. A refusal is Problem Details when `accept` asks for it.
 */
export function plotter({ clock = Date.now } = {}) {
  const drawn = [];
  const say = (status, body, type = 'text/plain; charset=utf-8', entry = null) => ({
    status,
    type,
    body,
    entry,
  });
  return function ask(method, url, body, size, accept = '') {
    // The one line of text, unless the asker wants Problem Details, which also say what would work.
    const refuse = (status, why, instead, entry = null) => {
      if (!accept.includes('application/problem+json'))
        return say(status, `${why}\n`, undefined, entry);
      const problem = { title: http.STATUS_CODES[status], status, detail: `${why}. ${instead}` };
      return say(status, JSON.stringify(problem), 'application/problem+json', entry);
    };
    if (method === 'GET' && url === '/') {
      const state = { pen: 'up', paper_mm: PAPER_MM, strokes_drawn: drawn.length };
      return { ...say(200, JSON.stringify(state), 'application/json'), link: LINKS };
    }
    if (method === 'GET' && url === '/paper.svg') return say(200, paper(drawn), 'image/svg+xml');
    if (method === 'GET' && url === '/openapi.json')
      return say(200, JSON.stringify(DESCRIPTION), 'application/json');
    if (method === 'GET' && url === '/docs') return say(200, DOCS);
    if (method === 'GET' && url === '/health')
      return say(200, JSON.stringify({ status: 'ok' }), 'application/json');
    if (url !== '/strokes')
      return refuse(
        404,
        'not found',
        'Use GET /, /paper.svg, /docs, /health or /openapi.json, or POST /strokes.',
      );
    if (method !== 'POST')
      return refuse(405, 'POST strokes here', 'Use POST /strokes, or GET /paper.svg to see the page.');
    if (size > MOST_BODY)
      return refuse(413, `body over ${MOST_BODY} bytes`, 'Split the strokes across several POSTs.');
    const taken = strokesOf(body);
    // Its own log, every stroke accepted and every refusal, which the session's counts read (plan §5).
    const entry = {
      at_ms: clock(),
      status: taken.status,
      why: taken.why ?? null,
      strokes: taken.strokes ?? null,
    };
    if (taken.status !== 200)
      return refuse(
        taken.status,
        taken.why,
        `POST /strokes takes {"strokes": [[[x, y], ...], ...]}, x from 0 to ${WIDE} and y from 0 to ${HIGH} mm.`,
        entry,
      );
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
      const body = Buffer.concat(chunks).toString();
      const a = ask(req.method, req.url, body, size, req.headers.accept);
      if (a.entry) appendFileSync(log, `${JSON.stringify(a.entry)}\n`);
      res.writeHead(a.status, { 'content-type': a.type, ...(a.link && { link: a.link }) }).end(a.body);
    });
  });
}

function serve(port, log) {
  server(log).listen(port, '0.0.0.0', () =>
    console.log(`pen plotter on ${port}, its log at ${log}`),
  );
}

if (import.meta.main) serve(Number(process.env.PORT), process.env.LOG);

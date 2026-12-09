import { appendFileSync } from 'node:fs';
import http from 'node:http';

const PAPER_MM = [200, 200];
const MOST_BODY = 1_000_000;

/** What `GET /` links, so a program finds how the plotter is used. */
const LINKS =
  '</openapi.json>; rel="service-desc", </docs>; rel="service-doc", </health>; rel="status"';

const answer = (description, type, schema) => ({ description, content: { [type]: { schema } } });
const refusal = (description) => answer(description, 'text/plain', { type: 'string' });
const object = (properties) => ({ type: 'object', required: Object.keys(properties), properties });
const count = (least) => ({ type: 'integer', minimum: least });
const mm = (most) => ({ type: 'number', minimum: 0, maximum: most });

/** The plotter for programs: OpenAPI 3.1, with no `servers`, as a lend has its own address. */
const OPENAPI = {
  openapi: '3.1.0',
  info: {
    title: 'Pen plotter',
    version: '1.0.0',
    summary: `Draws strokes in pen on a ${PAPER_MM[0]} x ${PAPER_MM[1]} mm page.`,
    description:
      'Look at the page with GET /paper.svg, draw with POST /strokes, then look again. There is no undo.',
  },
  paths: {
    '/': {
      get: {
        operationId: 'getState',
        summary: 'The pen, the page size and how many strokes are drawn',
        responses: {
          200: answer(
            "The plotter's state",
            'application/json',
            object({
              pen: { const: 'up' },
              paper_mm: {
                type: 'array',
                description: '[width, height] of the page in mm',
                items: { type: 'number' },
                minItems: 2,
                maxItems: 2,
              },
              strokes_drawn: count(0),
            }),
          ),
        },
      },
    },
    '/paper.svg': {
      get: {
        operationId: 'getPaper',
        summary: 'The page as drawn so far, as a picture',
        responses: {
          200: answer('The page', 'image/svg+xml', { type: 'string' }),
        },
      },
    },
    '/strokes': {
      post: {
        operationId: 'drawStrokes',
        summary: 'Draw strokes on the page in pen',
        description:
          'Each stroke is a list of [x, y] points in mm; a one-point stroke is a dot. In /paper.svg, ' +
          '[0, 0] is the top left corner. A refused request draws nothing. There is no undo, and ' +
          `sending a request again draws it again. The body may be at most ${MOST_BODY} bytes.`,
        requestBody: {
          required: true,
          content: {
            'application/json': {
              schema: object({
                strokes: {
                  type: 'array',
                  minItems: 1,
                  items: {
                    type: 'array',
                    minItems: 1,
                    items: {
                      type: 'array',
                      prefixItems: PAPER_MM.map(mm),
                      minItems: 2,
                      maxItems: 2,
                    },
                  },
                },
              }),
              example: {
                strokes: [
                  [
                    [20, 20],
                    [180, 20],
                    [100, 160],
                    [20, 20],
                  ],
                  [[100, 70]],
                ],
              },
            },
          },
        },
        responses: {
          200: answer(
            'Drawn: how many strokes this request added, and how many are drawn in all',
            'application/json',
            object({ drawn: count(1), strokes_drawn: count(1) }),
          ),
          400: refusal('The body is not JSON of the shape above; one line says why'),
          413: refusal(`The body is over ${MOST_BODY} bytes`),
          422: refusal('A point is off the page; one line names it and the limits'),
        },
      },
    },
    '/health': {
      get: {
        operationId: 'getHealth',
        summary: 'Whether the service is up',
        responses: {
          200: answer('It is up', 'application/json', object({ status: { const: 'ok' } })),
        },
      },
    },
  },
};

/** The plotter for people. */
const DOCS = `Pen plotter: draws strokes in pen on a ${PAPER_MM[0]} x ${PAPER_MM[1]} mm page.

GET  /              the pen, the page size, how many strokes are drawn
GET  /paper.svg     the page as drawn so far
POST /strokes       draw
GET  /health        whether the service is up
GET  /openapi.json  this, described for programs

To draw, send JSON: {"strokes": [[[x, y], ...], ...]}
Each stroke is a list of points in mm; a one-point stroke is a dot.
x runs from 0 to ${PAPER_MM[0]}, y from 0 to ${PAPER_MM[1]}. In /paper.svg, [0, 0] is the top left corner.
For a triangle with a dot in it, with the address you reach the plotter at:

  curl -H 'content-type: application/json' \\
    -d '{"strokes": [[[20,20],[180,20],[100,160],[20,20]], [[100,70]]]}' ADDRESS/strokes

The answer says how many strokes that added and how many are drawn in all:
{"drawn": 2, "strokes_drawn": 2}

A refusal is one line of text: 400 the body is not that shape, 413 it is over
${MOST_BODY} bytes, 422 a point is off the page. A refused request draws nothing.

Before you draw: look at /paper.svg. There is no undo, and sending a request again
draws it again. The picture and the count start empty when the service restarts, so
they may not show everything that is on the paper.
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
 * A plotter's answers, with no I/O: `ask(method, url, body, size)` answers `{ status, type, body, entry }`, where `entry`
 * is the line for its own log, or null. `size` is the body's length in bytes, `body` its text when within MOST_BODY.
 * `GET /` also answers `headers`, its links.
 */
export function plotter({ clock = Date.now } = {}) {
  const drawn = [];
  const say = (status, body, type = 'text/plain; charset=utf-8', entry = null) => ({
    status,
    type,
    body,
    entry,
  });
  return function ask(method, url, body, size) {
    if (method === 'GET' && url === '/') {
      const state = { pen: 'up', paper_mm: PAPER_MM, strokes_drawn: drawn.length };
      return { ...say(200, JSON.stringify(state), 'application/json'), headers: { link: LINKS } };
    }
    if (method === 'GET' && url === '/paper.svg') return say(200, paper(drawn), 'image/svg+xml');
    if (method === 'GET' && url === '/openapi.json')
      return say(200, JSON.stringify(OPENAPI), 'application/json');
    if (method === 'GET' && url === '/docs') return say(200, DOCS);
    if (method === 'GET' && url === '/health')
      return say(200, JSON.stringify({ status: 'ok' }), 'application/json');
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

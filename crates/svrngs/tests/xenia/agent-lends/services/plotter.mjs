// Dee's pen plotter, emulated (5-session-plan.md §2, "The homemade services"): it takes strokes and nothing else
// (PEN_AND_INK_DEMO.md, rule 4), keeps its own log of every stroke, and draws the page at /paper.svg. With ARM=S it
// follows 0-design.md §4: every answer links its OpenAPI description and its health; any other ARM, arm A's as it was.
//
//   PORT=8080 LOG=/log/strokes.jsonl ARM=A node plotter.mjs
import { appendFileSync } from 'node:fs';
import http from 'node:http';

const PAPER_MM = [200, 200];
const MOST_BODY = 1_000_000;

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

/** Arm S's links, RFC 8631 on every answer: where its description and its health are. */
const LINK = '</openapi.json>; rel="service-desc", </health>; rel="status"';

const said = (description) => ({ 'text/plain': { schema: { type: 'string', description } } });
const json = (schema) => ({ 'application/json': { schema } });
const sizes = { type: 'array', items: { type: 'number' }, minItems: 2, maxItems: 2 };
const drawnCount = {
  type: 'integer',
  minimum: 0,
  description: 'Strokes drawn on the page so far.',
};

/** Its description, OpenAPI 3.1 with 0-design.md §4's minimum: each route it answers, from the limits it answers by. */
export function description() {
  const [w, h] = PAPER_MM;
  const point = {
    ...sizes,
    description: `[x, y] in mm from the top left: x 0 to ${w}, y 0 to ${h}.`,
  };
  const strokes = {
    type: 'array',
    minItems: 1,
    items: {
      type: 'array',
      minItems: 1,
      items: point,
      description: 'A line through its points; one point is a dot.',
    },
  };
  return {
    openapi: '3.1.0',
    info: {
      title: 'Pen plotter',
      summary: `Draws strokes in ink on a ${w} by ${h} mm page, and shows the page as drawn so far.`,
      version: '1',
    },
    paths: {
      '/': {
        get: {
          operationId: 'state',
          summary: 'The pen, the page size in mm, and how many strokes are drawn.',
          responses: {
            200: {
              description: 'The plotter now.',
              content: json({
                type: 'object',
                required: ['pen', 'paper_mm', 'strokes_drawn'],
                properties: {
                  pen: { type: 'string', enum: ['up'] },
                  paper_mm: sizes,
                  strokes_drawn: drawnCount,
                },
              }),
            },
          },
        },
      },
      '/paper.svg': {
        get: {
          operationId: 'paper',
          summary: 'The page as drawn so far, as SVG in mm.',
          responses: {
            200: {
              description: 'The page.',
              content: { 'image/svg+xml': { schema: { type: 'string' } } },
            },
          },
        },
      },
      '/strokes': {
        post: {
          operationId: 'draw',
          summary:
            'Draw strokes on the page: each a list of [x, y] points in mm; a one-point stroke is a dot.',
          requestBody: {
            required: true,
            content: json({ type: 'object', required: ['strokes'], properties: { strokes } }),
          },
          responses: {
            200: {
              description: 'Drawn.',
              content: json({
                type: 'object',
                required: ['drawn', 'strokes_drawn'],
                properties: { drawn: { type: 'integer', minimum: 1 }, strokes_drawn: drawnCount },
              }),
            },
            400: { description: 'Not strokes.', content: said('Why not, in one line.') },
            413: {
              description: `A body over ${MOST_BODY} bytes.`,
              content: said('Why not, in one line.'),
            },
            422: {
              description: 'A point off the page; nothing drawn.',
              content: said('Which point, and the page.'),
            },
          },
        },
      },
    },
  };
}

/**
 * A plotter's answers, with no I/O: `ask(method, url, body, size)` answers `{ status, headers, body, entry }`, where `entry`
 * is the line for its own log, or null. `size` is the body's length in bytes, `body` its text when within MOST_BODY.
 */
export function plotter({ arm, clock = Date.now } = {}) {
  const drawn = [];
  const described = arm === 'S';
  const say = (status, body, type = 'text/plain; charset=utf-8', entry = null) => ({
    status,
    headers: { 'content-type': type, ...(described && { link: LINK }) },
    body,
    entry,
  });
  const doc = `${JSON.stringify(description(), null, 2)}\n`;
  return function ask(method, url, body, size) {
    if (method === 'GET' && url === '/') {
      const state = { pen: 'up', paper_mm: PAPER_MM, strokes_drawn: drawn.length };
      return say(200, JSON.stringify(state), 'application/json');
    }
    if (method === 'GET' && url === '/paper.svg') return say(200, paper(drawn), 'image/svg+xml');
    if (described && method === 'GET' && url === '/openapi.json')
      return say(200, doc, 'application/json');
    if (described && method === 'GET' && url === '/health')
      return say(200, JSON.stringify({ status: 'pass' }), 'application/json');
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
      res.writeHead(a.status, a.headers).end(a.body);
    });
  });
}

function serve(port, log, arm) {
  server(log, plotter({ arm })).listen(port, '0.0.0.0', () =>
    console.log(`pen plotter on ${port}, its log at ${log}`),
  );
}

if (import.meta.main) serve(Number(process.env.PORT), process.env.LOG, process.env.ARM);

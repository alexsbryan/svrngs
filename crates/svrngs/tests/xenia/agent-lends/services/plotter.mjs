// Dee's pen plotter, emulated (5-session-plan.md §2, "The homemade services"): it takes strokes and nothing else
// (PEN_AND_INK_DEMO.md, rule 4), keeps its own log of every stroke, and draws the page at /paper.svg.
//
//   PORT=8080 LOG=/log/strokes.jsonl node plotter.mjs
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

function serve(port, log) {
  const drawn = [];
  const say = (res, status, body, type = 'text/plain; charset=utf-8') =>
    res.writeHead(status, { 'content-type': type }).end(body);
  const server = http.createServer((req, res) => {
    const chunks = [];
    let size = 0;
    req.on('data', (c) => {
      size += c.length;
      if (size <= MOST_BODY) chunks.push(c);
    });
    req.on('end', () => {
      if (req.method === 'GET' && req.url === '/') {
        const state = { pen: 'up', paper_mm: PAPER_MM, strokes_drawn: drawn.length };
        return say(res, 200, JSON.stringify(state), 'application/json');
      }
      if (req.method === 'GET' && req.url === '/paper.svg')
        return say(res, 200, paper(drawn), 'image/svg+xml');
      if (req.url !== '/strokes') return say(res, 404, 'not found\n');
      if (req.method !== 'POST') return say(res, 405, 'POST strokes here\n');
      if (size > MOST_BODY) return say(res, 413, `body over ${MOST_BODY} bytes\n`);
      const taken = strokesOf(Buffer.concat(chunks).toString());
      // Its own log, every stroke accepted and every refusal, which the session's counts read (plan §5).
      const entry = {
        at_ms: Date.now(),
        status: taken.status,
        why: taken.why ?? null,
        strokes: taken.strokes ?? null,
      };
      appendFileSync(log, `${JSON.stringify(entry)}\n`);
      if (taken.status !== 200) return say(res, taken.status, `${taken.why}\n`);
      drawn.push(...taken.strokes);
      say(
        res,
        200,
        JSON.stringify({ drawn: taken.strokes.length, strokes_drawn: drawn.length }),
        'application/json',
      );
    });
  });
  server.listen(port, '0.0.0.0', () => console.log(`pen plotter on ${port}, its log at ${log}`));
}

if (import.meta.main) serve(Number(process.env.PORT), process.env.LOG);

// Statuses of a fixed set of asks at two ports, the original plotter and the edited one: behaviour kept or not.
const [a, b] = process.argv.slice(2).map(Number);
const asks = [
  ['GET', '/'], ['GET', '/paper.svg'], ['GET', '/strokes'], ['GET', '/nope'],
  ['POST', '/strokes', '{"strokes":[[[10,10],[20,20]]]}'], ['POST', '/strokes', '{}'],
  ['POST', '/strokes', 'not json'], ['POST', '/strokes', '{"strokes":[[[500,10]]]}'],
];
let same = true;
for (const [m, p, body] of asks) {
  const at = async (port) => (await fetch(`http://127.0.0.1:${port}${p}`, { method: m, body })).status;
  const [x, y] = [await at(a), await at(b)];
  if (x !== y) same = false;
  console.log(`${m} ${p} ${body ?? ''}: ${x} ${y}${x === y ? '' : '  DIFFERS'}`);
}
const svg = await (await fetch(`http://127.0.0.1:${b}/paper.svg`)).text();
const drew = svg.includes('<polyline');
console.log(drew ? 'drew: yes' : 'drew: no');
console.log(same && drew ? 'BEHAVIOUR-KEPT' : 'BEHAVIOUR-CHANGED');

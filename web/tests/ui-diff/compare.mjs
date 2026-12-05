// The home page before and after, on the same synthetic fixture (harness.mjs):
// each view of one commit beside the same view of another tree, with its counts.
//
//   [SCALE=large] node web/tests/ui-diff/compare.mjs [before ref] [after ref | "worktree"] [out dir]
//
// Defaults: b44e504f (the page as studied), the working tree, and
// svrngs's target/home-compare (ignored by git). It reads svrngs and writes only the out dir.
// Ported from svrn-docs rings/current/home-density/compare.mjs, where it was
// run by hand; here the checkout is the one this file is in.
import { execFileSync, spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const svrngs = fileURLToPath(new URL('../../../', import.meta.url)).replace(/\/$/, '');
const scale = process.env.SCALE ?? 'house';
const [
  before = 'b44e504f',
  after = 'worktree',
  out = `${svrngs}/target/home-compare${scale === 'house' ? '' : `-${scale}`}`,
] = process.argv.slice(2);
const harness = fileURLToPath(new URL('./harness.mjs', import.meta.url));
rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });

// A ref's tree, unpacked: only what the home page is served from.
function tree(ref, side) {
  if (ref === 'worktree') return svrngs;
  const dir = `${out}/tree-${side}`;
  mkdirSync(dir);
  const tar = execFileSync(
    'git',
    [
      '-C',
      svrngs,
      'archive',
      ref,
      'crates/svrngs-node/src/home',
      'crates/svrngs-node/src/webrtc/direct.rs',
      'crates/svrngs-node/src/room.rs',
      'web/vendor',
      'docs/brand/favicon.svg',
    ],
    { maxBuffer: 1 << 28 },
  );
  execFileSync('tar', ['-x', '-C', dir], { input: tar });
  return dir;
}
const named = (ref) =>
  ref === 'worktree'
    ? `working tree (${execFileSync('git', ['-C', svrngs, 'rev-parse', '--short', 'HEAD']).toString().trim()}${execFileSync('git', ['-C', svrngs, 'status', '--porcelain']).length ? ' + uncommitted' : ''})`
    : execFileSync('git', ['-C', svrngs, 'log', '-1', '--format=%h %s', ref]).toString().trim();
const sides = [
  ['before', before],
  ['after', after],
].map(([side, ref]) => {
  const run = spawnSync('node', [harness, `${out}/${side}`], {
    env: { ...process.env, SVRNGS_ROOT: tree(ref, side) },
    encoding: 'utf8',
  });
  if (run.status !== 0) {
    console.error(run.stdout, run.stderr);
    process.exit(1);
  }
  writeFileSync(`${out}/${side}/measured.txt`, run.stdout);
  return {
    side,
    name: named(ref),
    counts: JSON.parse(readFileSync(`${out}/${side}/counts.json`, 'utf8')),
  };
});

const VIEWS = {
  '1-overview': 'All your groups',
  '2-group1-closed': 'The largest group, folds closed',
  '2-group1-open': 'The same group, every fold open',
  '2-group2-closed': 'A second group, folds closed',
  '3-computer-closed': 'This computer, folds closed',
  '3-computer-open': 'This computer, every fold open',
  '4-join': 'Join a group',
  '4-make': 'Make a group',
};
const FIELDS = [
  ['screens', 'screens'],
  ['words', 'words'],
  ['wordsFirstScreen', 'words on the first screen'],
  ['controls', 'controls'],
  ['buttons', 'buttons'],
];
const A11Y = [
  ['sameName', 'controls sharing a name'],
  ['unnamed', 'controls with no name'],
  ['described', 'controls with a description'],
  ['under24px', 'controls under 24 px'],
];
const esc = (s) =>
  String(s).replace(/[&<>]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' })[c]);
const [b, a] = sides;
const rows = Object.entries(VIEWS)
  .map(([view, title]) => {
    const cells = FIELDS.map(([f]) => {
      const x = b.counts[view]?.[f],
        y = a.counts[view]?.[f];
      const d = +(y - x).toFixed(1);
      return `<td>${x} → <b>${y}</b>${d ? ` <small>(${d > 0 ? '+' : ''}${d})</small>` : ''}</td>`;
    }).join('');
    return `<tr><th><a href="#${view}">${esc(title)}</a></th>${cells}</tr>`;
  })
  .join('\n');
const access = Object.entries(VIEWS)
  .map(([view, title]) => {
    const cells = A11Y.map(([f]) => {
      const x = b.counts[view]?.a11y?.[f],
        y = a.counts[view]?.a11y?.[f];
      return `<td>${x} → <b>${y}</b></td>`;
    }).join('');
    return `<tr><th>${esc(title)}</th>${cells}<td><a href="before/${view}.a11y.txt">before</a> · <a href="after/${view}.a11y.txt">after</a></td></tr>`;
  })
  .join('\n');
const shots = Object.entries(VIEWS)
  .map(
    ([view, title]) =>
      `<section id="${view}"><h2>${esc(title)}</h2><div class="pair">${sides.map((s) => `<figure><figcaption>${s.side}: ${s.counts[view]?.words} words, ${s.counts[view]?.controls} controls, ${s.counts[view]?.screens} screens</figcaption><a href="${s.side}/${view}.png"><img src="${s.side}/${view}.png" alt="${s.side}: ${esc(title)}"></a></figure>`).join('')}</div></section>`,
  )
  .join('\n');
writeFileSync(
  `${out}/index.html`,
  `<!doctype html><meta charset="utf-8"><title>Home page, before and after</title>
<style>body{font:16px/1.45 system-ui;margin:1rem 2rem;color:CanvasText;background:Canvas;color-scheme:light dark}table{border-collapse:collapse}th,td{padding:.3rem .8rem .3rem 0;border-bottom:1px solid;text-align:left}.pair{display:grid;grid-template-columns:1fr 1fr;gap:1rem;align-items:start}figure{margin:0}img{width:100%;border:1px solid}figcaption{font-family:ui-monospace,monospace;padding:.25rem 0}section{border-top:3px solid;margin-top:2rem}small{opacity:.7}</style>
<h1>Home page, before and after</h1>
<p>Before: <code>${esc(b.name)}</code><br>After: <code>${esc(a.name)}</code></p>
<p>One synthetic fixture, nothing real, at scale <b>${scale}</b> (house: 3 groups, 8 people and 8 apps in the largest; large: 9 groups, 28 people and 40 apps in the largest, 12 things lent from here), 1280×800. A screen is 800 px. Each picture opens full size; each side's full text is in <a href="before/measured.txt">before/measured.txt</a> and <a href="after/measured.txt">after/measured.txt</a>.</p>
<table><thead><tr><th>View</th>${FIELDS.map(([, n]) => `<th>${n}</th>`).join('')}</tr></thead><tbody>
${rows}
</tbody></table>
<h2>What assistive technology is given</h2>
<p>Read from the page, not judged by a person: each control's name as a screen reader or voice control would get it. Controls sharing a name cannot be told apart in a list of links or buttons; a description is the sentence tied to a control (a permission caption). Each file lists every control in tab order and the page's accessibility tree. No count here says a page is accessible; it says where to look.</p>
<table><thead><tr><th>View</th>${A11Y.map(([, n]) => `<th>${n}</th>`).join('')}<th>Read it</th></tr></thead><tbody>
${access}
</tbody></table>
${shots}
`,
);
console.log(`${out}/index.html`);

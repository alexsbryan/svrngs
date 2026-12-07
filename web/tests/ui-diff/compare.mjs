// The home page before and after, on the same synthetic fixture (harness.mjs):
// each view of one commit beside the same view of another tree, with its counts.
//
//   SCALE=house|large node web/tests/ui-diff/compare.mjs <before ref> <after ref | worktree> [out dir]
//
// The out dir is target/ui-diff/<scale> unless given (target/ is ignored by
// git). It reads this checkout and writes only the out dir: index.html, the
// pictures side by side; summary.md and summary.json, for CI; and before/ and
// after/, each side's pictures, counts.json, measured.txt and a11y text.
// It exits 0 whatever the counts say, and nonzero only when a side could not
// be drawn: whether a regression in summary.json fails a run is CI's to decide.
// Ported from svrn-docs rings/current/home-density/compare.mjs.
import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { A11Y, summarize, VIEWS } from './summary.mjs';

const svrngs = fileURLToPath(new URL('../../../', import.meta.url)).replace(/\/$/, '');
const USAGE =
  'usage: SCALE=house|large node web/tests/ui-diff/compare.mjs <before ref> <after ref | worktree> [out dir]';
const refuse = (why) => {
  console.error(`${why}\n${USAGE}`);
  process.exit(2);
};

// No scale is assumed: the two draw different fixtures, and a count is only
// comparable to one at the same scale.
const scale = process.env.SCALE;
if (scale !== 'house' && scale !== 'large')
  refuse(`SCALE is ${JSON.stringify(scale ?? null)}: say house or large`);
const [before, after, given] = process.argv.slice(2);
if (!before || !after) refuse('name both trees: a ref to draw before, and a ref or worktree after');
const out = resolve(given ?? `${svrngs}/target/ui-diff/${scale}`);

// The out dir is emptied before each run, so it must be one this tool made
// (it leaves .ui-diff in it) or an empty one: a mistyped path is never emptied.
const MARK = '.ui-diff';
if (existsSync(out) && readdirSync(out).length && !existsSync(`${out}/${MARK}`))
  refuse(`${out} holds files compare.mjs did not write: name an empty or new directory`);
rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
writeFileSync(`${out}/${MARK}`, 'written by web/tests/ui-diff/compare.mjs; emptied each run\n');

const git = (...args) => execFileSync('git', ['-C', svrngs, ...args], { maxBuffer: 1 << 28 });
const commit = (ref) => {
  try {
    return git('rev-parse', '--verify', '--quiet', `${ref}^{commit}`).toString().trim();
  } catch {
    console.error(`${ref} names no commit here`);
    process.exit(1);
  }
};

// What the home page is served from (harness.mjs's static server), and the
// two files its route words are read from. Only the page's own directory is
// needed: an older commit without one of the rest is drawn without it, and
// said so; harness.mjs judges the route files' absence itself.
const HOME = 'crates/svrngs-node/src/home';
const SERVED = [
  HOME,
  'crates/svrngs-node/src/webrtc/direct.rs',
  'crates/svrngs-node/src/room.rs',
  'web/vendor',
  'docs/brand/favicon.svg',
];

// A ref's tree, unpacked: only what the home page is served from.
function tree(sha, ref, side) {
  const present = SERVED.filter((path) => {
    try {
      git('cat-file', '-e', `${sha}:${path}`);
      return true;
    } catch {
      return false;
    }
  });
  if (!present.includes(HOME)) {
    console.error(`${side} (${ref}): ${HOME} is not in that commit; there is no home page to draw`);
    process.exit(1);
  }
  for (const path of SERVED.filter((p) => !present.includes(p)))
    console.error(`${side} (${ref}): ${path} is not in that commit; drawn without it`);
  const dir = `${out}/trees/${side}`;
  mkdirSync(dir, { recursive: true });
  execFileSync('tar', ['-x', '-C', dir], { input: git('archive', sha, ...present) });
  return dir;
}

const named = (ref, sha) =>
  ref === 'worktree'
    ? `working tree (${git('rev-parse', '--short', 'HEAD').toString().trim()}${git('status', '--porcelain').length ? ' + uncommitted' : ''})`
    : git('log', '-1', '--format=%h %s', sha).toString().trim();

const harness = fileURLToPath(new URL('./harness.mjs', import.meta.url));
const sides = [
  ['before', before],
  ['after', after],
].map(([side, ref]) => {
  const sha = ref === 'worktree' ? null : commit(ref);
  const root = sha ? tree(sha, ref, side) : svrngs;
  // harness.mjs's output is each view's full text, past spawnSync's 1 MiB
  // default at the large scale; its notes and errors pass straight through.
  const run = spawnSync(process.execPath, [harness, `${out}/${side}`], {
    env: { ...process.env, SVRNGS_ROOT: root, UI_DIFF_SIDE: side, UI_DIFF_REF: ref },
    encoding: 'utf8',
    maxBuffer: 1 << 28,
    stdio: ['ignore', 'pipe', 'inherit'],
  });
  if (run.error || run.status !== 0) {
    const why = run.error?.message ?? `harness.mjs exited ${run.status ?? run.signal}`;
    console.error(`${side} (${ref}) could not be drawn: ${why}`);
    process.exit(run.status || 1);
  }
  writeFileSync(`${out}/${side}/measured.txt`, run.stdout);
  return {
    side,
    ref,
    name: named(ref, sha),
    counts: JSON.parse(readFileSync(`${out}/${side}/counts.json`, 'utf8')),
  };
});
rmSync(`${out}/trees`, { recursive: true, force: true });

const [b, a] = sides;
const { markdown, json } = summarize({ scale, before: b, after: a });
writeFileSync(`${out}/summary.md`, markdown);
writeFileSync(`${out}/summary.json`, `${JSON.stringify(json, null, 1)}\n`);

// index.html's columns: summary.md's, and buttons, as the study read them.
const COLUMNS = [
  ['screens', 'screens'],
  ['words', 'words'],
  ['wordsFirstScreen', 'words on the first screen'],
  ['controls', 'controls'],
  ['buttons', 'buttons'],
];
const esc = (s) =>
  String(s).replace(/[&<>]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' })[c]);
const rows = Object.entries(VIEWS)
  .map(([view, title]) => {
    const cells = COLUMNS.map(([f]) => {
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
<p>One synthetic fixture, nothing real, at scale <b>${scale}</b> (house: 3 groups, 8 people and 8 apps in the largest; large: 9 groups, 28 people and 40 apps in the largest, 12 things lent from here), 1280×800. A screen is 800 px. Each picture opens full size; each side's full text is in <a href="before/measured.txt">before/measured.txt</a> and <a href="after/measured.txt">after/measured.txt</a>, and the counts, for CI, in <a href="summary.md">summary.md</a> and <a href="summary.json">summary.json</a>.</p>
<table><thead><tr><th>View</th>${COLUMNS.map(([, n]) => `<th>${n}</th>`).join('')}</tr></thead><tbody>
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
console.log(`${out}/index.html\n${out}/summary.md`);

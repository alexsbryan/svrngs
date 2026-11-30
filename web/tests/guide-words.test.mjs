// What the guide quotes svrngs saying, svrngs says (AGENTS 3): each quote
// in docs/guide/*.md — a `*"…"*` or `***"…"***`, or a `>` block — reads as
// words a string literal of the pages, the home page, the apps or the
// command holds, `…` in the quote and an example's name standing where a
// literal fills words in (`${…}`, `{…}`, a tag). The words are often built
// of several literals, as `${silent('The computer lending this')} Try again
// later.` (web/lend.js), so a filled-in place may also read as another
// literal whole. A name fills at most four words and never a sentence,
// and at least one in four of a quote's letters must be the literals'
// own, so a literal that is mostly blanks reads as nothing. What a person
// named, a row's label, or an example app's own output is not svrngs's
// words, so the guide sets it in bold or as code, never in these quotes.
// crates/svrngs/tests/words.rs holds the `svrngs: …` lines the same way.

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';

const ROOT = new URL('../..', import.meta.url).pathname;
const HOLE = '\0';
const SOURCE =
  /^(web\/(?!tests\/|vendor\/)|crates\/svrngs(-node|-core)?\/src\/|apps\/(?!.*\/vendor)).*\.(m?js|html|rs)$/;
const NOT_SAID = /\.test\.m?js$|_tests?\.rs$|\/tests?\/|\/check\//;

const tracked = spawnSync('git', ['ls-files'], { cwd: ROOT, encoding: 'utf8' }).stdout.split('\n');
const sources = tracked.filter((f) => SOURCE.test(f) && !NOT_SAID.test(f));

// A tag a page draws, or a component (`<${Door} …>`): not a placeholder
// such as `<name>` in words a person reads.
const TAG = new RegExp(
  `</?(?:${HOLE}|(?:a|abbr|article|aside|b|body|br|button|code|dd|details|dialog|div|dl|dt|em|fieldset|figure|footer|form|h[1-6]|head|header|hr|html|i|img|input|kbd|label|legend|li|main|mark|meta|nav|ol|option|output|p|path|pre|q|s|section|select|small|span|strong|style|sub|summary|sup|svg|table|td|template|textarea|th|time|title|tr|u|ul)\\b)[^<>]*>`,
  'g',
);

// A literal's text: each `{…}` and tag a hole, an escape its character,
// its whitespace one space, holes side by side one hole, so they take one
// name between them. Each place after a tag, and each sentence, starts a
// literal too.
function said(raw, rust) {
  const text = raw
    .replace(/\\u\{([0-9a-f]+)\}|\\u([0-9a-f]{4})/gi, (_, a, b) =>
      String.fromCodePoint(parseInt(a ?? b, 16)),
    )
    .replace(/\\\n\s*/g, '')
    .replace(/\\[nt]/g, ' ')
    .replace(/\\(.)/g, '$1')
    .replace(/\{[\w.:?#]*\}/g, HOLE)
    .replace(/\s+/g, ' ');
  const parts = rust ? [text] : text.replace(TAG, '\u0001').split('\u0001');
  // A quote is a line or so, so a page's text past 600 letters is never read.
  return parts
    .flatMap((_, i) => {
      const from = parts.slice(i).join(HOLE).replace(/\0+/g, HOLE).trimStart();
      const starts = [0, ...[...from.matchAll(/[.?!] (?=\S)/g)].map((m) => m.index + 2)];
      return starts.map((k) => from.slice(k, k + 600));
    })
    .filter((s) => s.length);
}

// The literals of a script: '…', "…" and `…` (Rust's "…" only), outside
// comments, each `${…}` a hole whose own literals are read as well.
function scripted(text, rust, out) {
  let i = 0;
  const literal = (q) => {
    let raw = '';
    for (i++; i < text.length && text[i] !== q; i++) {
      if (text[i] === '\\') raw += text[i++] + (text[i] ?? '');
      else if (q === '`' && text.startsWith('${', i)) {
        i = scan(i + 2, true);
        raw += '{}';
      } else raw += text[i];
    }
    out.push(...said(raw, rust));
  };
  const scan = (from, inner) => {
    let depth = 0;
    for (i = from; i < text.length; i++) {
      const c = text[i];
      if (text.startsWith('//', i))
        i = text.indexOf('\n', i) === -1 ? text.length : text.indexOf('\n', i);
      else if (text.startsWith('/*', i)) i = text.indexOf('*/', i) + 1 || text.length;
      else if (rust && text.startsWith('r#"', i)) {
        const end = text.indexOf('"#', i + 3);
        out.push(...said(text.slice(i + 3, end).replace(/\\/g, '\\\\'), rust));
        i = end + 1;
      } else if (c === '"' || (!rust && (c === "'" || c === '`'))) literal(c);
      else if (rust && c === "'" && text[i + 1] === '\\') i = text.indexOf("'", i + 3);
      else if (rust && c === "'") i += text[i + 2] === "'" ? 2 : 0;
      else if (inner && c === '{') depth++;
      else if (inner && c === '}' && depth-- === 0) return i;
    }
    return i;
  };
  scan(0, false);
}

// The literals of a page: its text, and each script's.
function paged(text, out) {
  const body = text.replace(/<!--[\s\S]*?-->/g, '').replace(/<style[\s\S]*?<\/style>/g, '');
  for (const [, script] of body.matchAll(/<script[^>]*>([\s\S]*?)<\/script>/g))
    scripted(script, false, out);
  out.push(...said(body.replace(/<script[\s\S]*?<\/script>/g, ''), false));
}

// What a file's words may be built of: its own literals and those of the
// files it imports. A page imports the home's modules by the names
// scripts/build-web.sh copies them to, so a name not found beside it is
// looked for among the pages' and the home's. A Rust file's are every
// Rust file's, as the command says the node's words in its own.
const PAGES = /^(web|crates\/svrngs-node\/src\/home)\//;
const RUST = sources.filter((f) => f.endsWith('.rs'));
const base = (f) => f.slice(f.lastIndexOf('/') + 1);
const reach = new Map();
const literals = [];
for (const file of sources) {
  const text = readFileSync(join(ROOT, file), 'utf8');
  const found = [];
  if (file.endsWith('.html')) paged(text, found);
  else scripted(text, file.endsWith('.rs'), found);
  literals.push(...[...new Set(found)].map((l) => ({ l, file })));
  const dir = file.slice(0, file.lastIndexOf('/') + 1);
  const reached = new Set(file.endsWith('.rs') ? RUST : [file]);
  for (const [, spec] of text.matchAll(/(?:from|import\(?)\s*'(\.[^'?]+)/g)) {
    const at = new URL(spec, `file:///${dir}`).pathname.slice(1);
    if (sources.includes(at)) reached.add(at);
    else if (PAGES.test(file))
      for (const f of sources) if (PAGES.test(f) && base(f) === base(at)) reached.add(f);
  }
  reach.set(file, reached);
}
const own = (s) => s.split(HOLE).filter((r) => r.length);
const bare = (s) => !/\p{L}/u.test(s.replace(/\0/g, ' '));

// The quotes of a guide, `…` kept, each one line.
function quotes(guide) {
  const found = [...guide.matchAll(/(\*{1,3})"([\s\S]+?)"\1(?!\*)/g)].map((m) => m[2]);
  for (const block of guide.split(/\n(?! *>)|\n *>\s*\n/))
    if (/^ *>/.test(block)) found.push(block.replace(/^ *> ?/gm, ''));
  return found.map((q) => q.replace(/\s+/g, ' ').trim()).filter((q) => q.length);
}

// The literal `quote` reads as the start of, if any: its holes filled by a
// literal its file reaches, whole, or by a name: at most four words (a
// list one word), with no sentence's end in it, and never a sentence
// whole, so each sentence holds words a literal says. A literal with no
// letter of its own, as `{} {} {}.`, reads as nothing. A `…` takes the
// spaces beside it.
function reads(quote) {
  const within = ({ l }) => !bare(l) && own(l).every((r) => quote.includes(r));
  const fit = literals.filter(
    (one) =>
      within(one) ||
      own(one.l).some((r) => /\p{L}/u.test(r) && quote.includes(r.trimStart().slice(0, 12))),
  );
  const whole = fit.filter((one) => within(one) && own(one.l).join('').trim().length >= 4);
  const ends = (k) => /^[.?!]?$|^[.?!] /.test(quote.slice(k));
  const begins = (k) => k === 0 || /[.?!] $/.test(quote.slice(0, k));
  const names = Array.from({ length: quote.length }, (_, i) => {
    const at = [i];
    for (let k = i, words = 1; k < quote.length; k++) {
      if (/[.:;?!]/.test(quote[k]) && (quote[k + 1] ?? ' ') === ' ') break;
      if (quote[k] === ' ' && quote[k - 1] !== ',' && ++words > 4) break;
      const name = quote.slice(i, k + 1);
      const proper = !name.includes(' ') || /[^\p{Ll} ,]/u.test(name);
      if (proper && !(begins(i) && ends(k + 1))) at.push(k + 1);
    }
    return at;
  });
  const memo = new Map();
  // The most own letters of each way `l` reads quote[from..], keyed by
  // where in the quote it ends (-1 where `l` is a start and the quote ends).
  // A hole takes what the file of `top`, the literal the reading starts
  // from, reaches, where the words are put together, or what `one`'s does.
  const ways = (one, from, start, top = one) => {
    const key = `${start}\0${from}\0${top.file}\0${one.file}\0${one.l}`;
    if (memo.has(key)) return memo.get(key);
    memo.set(key, new Map());
    const { l } = one;
    const [mine, theirs] = [reach.get(one.file), reach.get(top.file)];
    const near = whole.filter((w) => mine.has(w.file) || theirs.has(w.file));
    const best = new Map();
    const keep = (at, n) => best.set(at, Math.max(best.get(at) ?? -1, n));
    const seen = new Map();
    const walk = (i, j, n) => {
      const k = i * 4096 + j;
      if ((seen.get(k) ?? -1) >= n) return;
      seen.set(k, n);
      if (j === l.length) keep(i, n);
      if (i === quote.length) return start ? keep(-1, n) : undefined;
      const q = quote[i],
        c = l[j];
      if (c === undefined) return;
      if (q === '…') {
        walk(i + 1, j, n);
        walk(i, j + 1, n);
        if (quote[i + 1] === ' ') walk(i + 2, j, n);
      }
      if (q === ' ' && quote[i + 1] === '…') walk(i + 1, j, n);
      if (c === HOLE) {
        for (const at of names[i]) walk(at, j + 1, n);
        for (const inner of near)
          for (const [at, m] of ways(inner, i, false, top)) if (at > i) walk(at, j + 1, n + m);
      } else if (c === q) walk(i + 1, j + 1, n + 1);
      // A quote starts at a word, after a space the literal holds.
      else if (c === ' ' && start && i === 0) walk(i, j + 1, n);
    };
    walk(from, 0, 0);
    memo.set(key, best);
    return best;
  };
  const letters = [...quote].filter((c) => c !== '…').length;
  return fit.find((one) => (ways(one, 0, true).get(-1) ?? -1) * 4 >= letters);
}

test('each quote in the guide reads as words svrngs says', () => {
  assert.ok(
    sources.includes('web/page/enter.js') && literals.length > 1000,
    'the sources are read',
  );
  const guides = tracked.filter((f) => /^docs\/guide\/[^/]+\.md$/.test(f));
  const all = guides.flatMap((f) =>
    quotes(readFileSync(join(ROOT, f), 'utf8')).map((q) => `${f}: ${q}`),
  );
  assert.ok(all.length >= 100, `the guide's quotes were not found: ${all.length}`);
  const never = all.filter((q) => !reads(q.slice(q.indexOf(': ') + 2)));
  assert.deepEqual(never, [], 'the guide quotes words svrngs never says');
});

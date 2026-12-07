import assert from 'node:assert/strict';
import { test } from 'node:test';

import { cell, judge, summarize, VIEWS } from './summary.mjs';

// Every view at the same counts, as harness.mjs's counts.json has them.
const counts = (a11y = {}, page = {}) =>
  Object.fromEntries(
    Object.keys(VIEWS).map((view) => [
      view,
      {
        words: 100,
        wordsFirstScreen: 40,
        screens: 1.5,
        controls: 12,
        ...page,
        a11y: { sameName: 2, unnamed: 0, described: 1, under24px: 3, ...a11y },
      },
    ]),
  );

test('a cell gives both counts and the change, and says what is missing', () => {
  assert.equal(cell(412, 398), '412 → 398 (-14)');
  assert.equal(cell(1.5, 1.7), '1.5 → 1.7 (+0.2)');
  assert.equal(cell(5, 5), '5 → 5');
  assert.equal(cell(undefined, 5), 'missing → 5');
});

test('a regression is a view whose unnamed or under-24px controls grow', () => {
  const before = counts();
  const after = counts();
  after['4-join'] = { ...after['4-join'], a11y: { ...after['4-join'].a11y, unnamed: 1 } };
  after['1-overview'] = {
    ...after['1-overview'],
    a11y: { ...after['1-overview'].a11y, under24px: 2 },
  };
  // sameName and described may rightly move either way: never a regression.
  after['4-make'] = {
    ...after['4-make'],
    a11y: { ...after['4-make'].a11y, sameName: 9, described: 0 },
  };
  assert.deepEqual(judge(before, after).regressions, [
    { view: '4-join', field: 'unnamed', before: 0, after: 1 },
  ]);
});

test('a count one side lacks is unjudged, never read as nought', () => {
  const before = counts();
  const after = counts();
  delete after['4-open'];
  const { regressions, unjudged } = judge(before, after);
  assert.deepEqual(regressions, []);
  assert.deepEqual(unjudged, [
    { view: '4-open', field: 'unnamed', missing: ['after'] },
    { view: '4-open', field: 'under24px', missing: ['after'] },
  ]);
});

test('summary.md tables each view before and after, and names each regression', () => {
  const before = { ref: 'main', name: 'abc1234 a | piped subject', counts: counts() };
  const after = {
    ref: 'worktree',
    name: 'working tree',
    counts: counts({ under24px: 4 }, { words: 90 }),
  };
  const { markdown, json } = summarize({ scale: 'house', before, after });
  assert.match(markdown, /Before: `abc1234 a \\\| piped subject`/);
  assert.match(
    markdown,
    /\| All your groups \| 100 → 90 \(-10\) \| 40 → 40 \| 1\.5 → 1\.5 \| 12 → 12 \|/,
  );
  assert.match(markdown, /\| Join a group \| 2 → 2 \| 0 → 0 \| 1 → 1 \| 3 → 4 \(\+1\) \|/);
  assert.match(markdown, /given less in 9 places/);
  assert.match(markdown, /- Make a group: controls under 24 px, 3 → 4/);
  assert.equal(json.regressions.length, Object.keys(VIEWS).length);
  assert.equal(json.a11y.under24px, 'controls under 24 px');
  assert.deepEqual(json.unjudged, []);
  assert.equal(json.before.counts, before.counts);
  assert.equal(json.after.ref, 'worktree');
});

test('with nothing grown, summary.md says so', () => {
  const side = { ref: 'x', name: 'x', counts: counts() };
  const { markdown, json } = summarize({ scale: 'large', before: side, after: side });
  assert.match(markdown, /No view has more controls with no name, or under 24 px, than before\./);
  assert.deepEqual(json.regressions, []);
});

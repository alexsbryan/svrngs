// What compare.mjs tells a reader who cannot open its pictures (a pull
// request's comment, a CI step): each view's counts before and after, and
// which views give assistive technology less than before. Pure: counts in,
// text and data out, so summary.test.mjs judges it with no browser.

// The views compare.mjs puts side by side, by the name harness.mjs gives
// each picture, with what each shows.
export const VIEWS = {
  '1-overview': 'All your groups',
  '2-group1-closed': 'The largest group, folds closed',
  '2-group1-open': 'The same group, every fold open',
  '2-group2-closed': 'A second group, folds closed',
  '3-computer-closed': 'This computer, folds closed',
  '3-computer-open': 'This computer, every fold open',
  '4-join': 'Join a group',
  '4-make': 'Make a group',
  '4-open': 'Open a link',
};

// How much a person reads and handles, each a field of harness.mjs's counts.
export const FIELDS = [
  ['words', 'words'],
  ['wordsFirstScreen', 'words on the first screen'],
  ['screens', 'screens'],
  ['controls', 'controls'],
];

// What a screen reader or voice control is given, each a field of a view's
// counts' `a11y`.
export const A11Y = [
  ['sameName', 'controls sharing a name'],
  ['unnamed', 'controls with no name'],
  ['described', 'controls with a description'],
  ['under24px', 'controls under 24 px'],
];

// The two a change should never raise: a control with no name cannot be
// found by voice or told apart by a screen reader, and one under 24 px is
// under WCAG 2.2's target size (2.5.8). sameName and described are listed
// for a person to read, not judged: either can rightly move both ways.
export const MUST_NOT_GROW = ['unnamed', 'under24px'];

// A view's counts by field: FIELDS at the top, A11Y under `a11y`.
const page = (counts, view, field) => counts[view]?.[field];
const given = (counts, view, field) => counts[view]?.a11y?.[field];

const known = (value) => typeof value === 'number' && Number.isFinite(value);

// One cell: "412 → 398 (-14)", or "412 → 412" unchanged. A count one side
// lacks is shown as missing, never as nought.
export function cell(before, after) {
  if (!known(before) || !known(after))
    return `${known(before) ? before : 'missing'} → ${known(after) ? after : 'missing'}`;
  const change = +(after - before).toFixed(1);
  return `${before} → ${after}${change ? ` (${change > 0 ? '+' : ''}${change})` : ''}`;
}

// Each view and field of MUST_NOT_GROW that is higher after than before;
// and, apart, each that one side did not count, which is no verdict either way.
export function judge(before, after, views = Object.keys(VIEWS)) {
  const regressions = [];
  const unjudged = [];
  for (const view of views) {
    for (const field of MUST_NOT_GROW) {
      const was = given(before, view, field);
      const is = given(after, view, field);
      if (!known(was) || !known(is)) {
        const sides = [!known(was) && 'before', !known(is) && 'after'].filter(Boolean);
        unjudged.push({ view, field, missing: sides });
      } else if (is > was) regressions.push({ view, field, before: was, after: is });
    }
  }
  return { regressions, unjudged };
}

// A name may carry a commit's subject, which may hold a pipe.
const md = (text) => String(text).replace(/\|/g, '\\|');

function table(fields, read, before, after) {
  const heads = fields.map(([, name]) => name);
  const rows = Object.entries(VIEWS).map(
    ([view, title]) =>
      `| ${md(title)} | ${fields.map(([field]) => cell(read(before, view, field), read(after, view, field))).join(' | ')} |`,
  );
  return [
    `| view | ${heads.join(' | ')} |`,
    `|---|${heads.map(() => '--:').join('|')}|`,
    ...rows,
  ].join('\n');
}

// summary.md's text and summary.json's data from both sides, each
// `{ ref, name, counts }` as compare.mjs read them.
export function summarize({ scale, before, after }) {
  const { regressions, unjudged } = judge(before.counts, after.counts);
  const title = (field) => A11Y.find(([f]) => f === field)[1];
  const verdict = regressions.length
    ? [
        `**Assistive technology is given less in ${regressions.length} place${regressions.length === 1 ? '' : 's'}:**`,
        '',
        ...regressions.map(
          (r) => `- ${md(VIEWS[r.view])}: ${title(r.field)}, ${r.before} → ${r.after}`,
        ),
      ]
    : ['No view has more controls with no name, or under 24 px, than before.'];
  const missing = unjudged.map(
    (u) => `- ${md(VIEWS[u.view])}: ${title(u.field)} not counted ${u.missing.join(' or ')}`,
  );
  const markdown = [
    '## Home page, before and after',
    '',
    `Before: \`${md(before.name)}\`  `,
    `After: \`${md(after.name)}\`  `,
    `Scale: ${scale}, 1280×800; a screen is 800 px.`,
    '',
    table(FIELDS, page, before.counts, after.counts),
    '',
    '### What assistive technology is given',
    '',
    table(A11Y, given, before.counts, after.counts),
    '',
    ...verdict,
    ...(missing.length ? ['', 'Not judged, a count missing on one side:', '', ...missing] : []),
    '',
  ].join('\n');
  const json = {
    scale,
    views: VIEWS,
    // Each a11y field's words, so a reader of the data says a regression as
    // summary.md does (scripts/pr_report.py).
    a11y: Object.fromEntries(A11Y),
    before: { ref: before.ref, name: before.name, counts: before.counts },
    after: { ref: after.ref, name: after.name, counts: after.counts },
    regressions,
    unjudged,
  };
  return { markdown, json };
}

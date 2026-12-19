// A lend's audience, on the home page with no browser: a new lend
// (home/page/lend-found.js LEND) is made to an explicit set of stable
// group ids, never to everyone by default, and a change of a lend
// (home/page/lend-change.js CHANGE) edits only its audience, preserving
// the lend. Each effect is read as data.
//
// Plant, watched failing at HEAD (git show HEAD:home/page/lend-found.js has
// no `choose`): LEND had no `choose`, so a ticked group was refused ("a
// program found takes no choose") and `lend` carried no `groups`; the
// planted law fails all its cases, `not ok 1..N`.
//
// A lend's row's words for its audience (lent-row.js `lentTo`) read
// `groups` from the owner's `/lent`: `[]` paused, `null` legacy needing
// selection (SCOPE_PARALLEL.md, owner `GET /lent`). Planted: shown
// `[]` and `null` alike, the paused/legacy case failed.

import assert from 'node:assert/strict';
import { register } from 'node:module';
import { test } from 'node:test';

register('./layout.mjs', import.meta.url);
const { LEND: lent } =
  await import('../../../crates/svrngs-node/src/home/page/lend-found.js?v=__VERSION__');
const { CHANGE } =
  await import('../../../crates/svrngs-node/src/home/page/lend-change.js?v=__VERSION__');
const { lentTo } =
  await import('../../../crates/svrngs-node/src/home/page/lent-row.js?v=__VERSION__');
const { GroupChoice } =
  await import('../../../crates/svrngs-node/src/home/page/group-choice.js?v=__VERSION__');

// The words a vnode tree draws, in order (fallback.test.mjs `words`).
const words = (v) =>
  v == null || typeof v === 'boolean'
    ? ''
    : typeof v !== 'object'
      ? String(v)
      : Array.isArray(v)
        ? v.map(words).join('')
        : words(v.props?.children);

const LEND = lent(() => {}),
  NEW = { at: { lend: 'unlent' }, port: 8096, raw: '', name: '', kind: '', said: '', groups: [] };
const run = (m, s, ...ms) =>
  ms.reduce(
    ([s, out], msg) => ((r) => [r.state, [...out, r.refused ?? r.effects]])(m.step(s, msg)),
    [s, []],
  );

test('a new lend chooses its groups and sends exactly those stable ids', () => {
  const [s, out] = run(
    LEND,
    NEW,
    { type: 'choose', id: 'house', on: true },
    { type: 'choose', id: 'trip', on: true },
    { type: 'choose', id: 'trip', on: false },
    { type: 'lend' },
  );
  assert.deepEqual(s.groups, ['house'], 'only the ticked group, by id');
  // Its end is a week from the press unless chosen (GIVE_BUT_BOUNDED D): this clock's, so read apart.
  const { ends, ...sent } = out[3][0];
  const week = Date.now() / 1000 + 7 * 86_400;
  assert.ok(ends > week - 60 && ends <= week, `a week from now: ${ends - week}`);
  assert.deepEqual(
    [sent],
    [
      {
        run: 'lend',
        port: 8096,
        raw: null,
        name: null,
        kind: null,
        groups: ['house'],
        terms: null,
        pid: null,
        start: null,
        keeps: null,
        save: false,
        says: null,
        limit: null,
        allowances: [],
        requires: [],
        conditions: [],
        failed: 'refused',
      },
    ],
  );
});

// GIVE_BUT_BOUNDED D: how many at a time and the end go with the first press, so the review reads them back, and the
// yes posts the same end, the instant fixed at that press. An amount typed after a review lets it go, its box kept,
// so the next press is read back too. Planted, watched failing: the yes taking its end from the clock again.
test('the bounds go with both presses, and one typed after a review lets it go', () => {
  const review = { token: 'reviewed', keeps: [], sends: [] };
  const measured = { can: [{ measure: 'http-body-out', unit: 'GB', per: 1e9 }] };
  const drawn = { type: 'drawn', drawn: { terms: '', said: 'read back', review, measured } };
  const typed = (field, value) => ({ type: 'typed', field, value });
  const [s, out] = run(
    LEND,
    NEW,
    { type: 'choose', id: 'house', on: true },
    typed('many', '2'),
    typed('until', 'tonight'),
    { type: 'lend' },
    drawn,
  );
  const [first] = out[3];
  const tonight = new Date().setHours(24, 0, 0, 0) / 1000;
  assert.deepEqual([first.limit, first.ends, first.token], [2, tonight, undefined]);
  const [, [[yes]]] = run(LEND, { ...s, ends: 7 }, { type: 'lend' });
  assert.deepEqual([yes.limit, yes.ends, yes.token], [2, 7, 'reviewed'], 'the end read back, kept');
  const [let_go, again] = run(LEND, s, typed('allowance GB', '10'), { type: 'lend' });
  assert.deepEqual([let_go.review, let_go.measured], [undefined, measured]);
  assert.deepEqual(
    [again[1][0].token, again[1][0].allowances],
    [undefined, [['http-body-out', 10e9]]],
    'reviewed again with the amount',
  );
  const [, stopped] = run(LEND, s, typed('until', 'none'), { type: 'lend' });
  assert.deepEqual([stopped[1][0].ends, stopped[1][0].token], [null, undefined]);
  for (const many of ['0', '1.5', '-2', 'two']) {
    const [refused, none] = run(LEND, s, typed('many', many), { type: 'lend' });
    assert.deepEqual(none[1], [], many);
    assert.ok(refused.said.includes('Say how many at a time: 1 or more'), refused.said);
  }
});

// A program svrngs ships no terms for asks which paths to keep back
// (can-73253e18435e): its review fills the box with what it offers, a path
// typed keeps the review, and Yes posts the paths and the tick. Planted:
// the effect's `keeps` always null.
test('the paths to keep back are offered filled, typed, and posted with Yes', () => {
  const question = 'Friends can reach every part of ollama. Keep any paths back? e.g. /api/delete';
  const ask = { question, reopened: null, kept: '/api/delete' };
  const review = { token: 'reviewed', keeps: [], sends: [] };
  const drawn = { type: 'drawn', drawn: { terms: '', said: '', review, ask } };
  const [s, out] = run(
    LEND,
    NEW,
    { type: 'choose', id: 'house', on: true },
    { type: 'lend' },
    drawn,
    { type: 'typed', field: 'keeps', value: '/api/delete /api/pull' },
    { type: 'save', on: true },
    { type: 'lend' },
  );
  assert.equal(out[1][0].keeps, null, 'nothing asked before the review');
  assert.equal(s.review?.token, 'reviewed', 'typing a path keeps the review');
  const yes = out[5][0];
  assert.deepEqual([yes.keeps, yes.save, yes.token], ['/api/delete /api/pull', true, 'reviewed']);
  const [filled] = run(LEND, NEW, drawn);
  assert.equal(filled.keeps, '/api/delete', 'offered filled');
});

// The program the look showed on the port is sent with its start, so the
// lend approves what was shown and a program that changed since is refused
// (home.rs `lend_one`; SHARE_BINDING §5.1). Planted, watched failing: the
// effect's `pid` always null.
test('a lend sends the process its look showed, and its start', () => {
  const [, out] = run(
    LEND,
    { ...NEW, pid: 812, start: 1_763_600_000 },
    { type: 'choose', id: 'house', on: true },
    { type: 'lend' },
  );
  assert.deepEqual([out[1][0].pid, out[1][0].start], [812, 1_763_600_000]);
});

// The terms a group's own programs file adds, drawn by the first press's
// review (home.rs `lend_one`), are posted back by the next with its token,
// so the lend keeps what its lender saw (CONTRACTS §6.8); a tick lets them
// go, to be read again. Planted, watched failing: the effect's `terms`
// always null.
test('terms drawn are posted back with the next press, and a tick lets them go', () => {
  const review = { token: 'reviewed', keeps: ['/admin'], sends: [] };
  const terms = '- notes keeps: /admin\n';
  const said = 'house can use it while it’s running.';
  const drawn = { type: 'drawn', drawn: { terms, said, review } };
  const [s, out] = run(
    LEND,
    NEW,
    { type: 'choose', id: 'house', on: true },
    { type: 'lend' },
    drawn,
    { type: 'lend' },
  );
  assert.deepEqual([s.at.lend, out[2]], ['lending', []]);
  assert.deepEqual(
    [out[3][0].terms, out[3][0].token],
    [terms, 'reviewed'],
    'the text drawn, posted back with its review',
  );
  const [after, again] = run(
    LEND,
    s,
    { type: 'refused', why: 'no' },
    { type: 'choose', id: 'trip', on: true },
    { type: 'lend' },
  );
  assert.equal(after.terms, undefined);
  assert.equal(again[2][0].terms, null, 'read again for the groups ticked now');
});

// A UDP row is lent as a port, and a TCP row as one once its lender says so, which lets a review go
// (home.rs `ToLend`, GIVE §6.1). Planted, watched failing: the effect's `raw` always null.
test('a game port is lent as a port: UDP always, TCP as chosen', () => {
  const house = { type: 'choose', id: 'house', on: true };
  const [, udp] = run(LEND, { ...NEW, raw: 'udp' }, house, { type: 'lend' });
  assert.equal(udp[1][0].raw, 'udp');
  const review = { token: 'reviewed', keeps: [], sends: [] };
  const [s, tcp] = run(
    LEND,
    { ...NEW, review },
    house,
    { type: 'typed', field: 'raw', value: 'tcp' },
    { type: 'lend' },
  );
  assert.deepEqual([tcp[2][0].raw, tcp[2][0].token, s.review], ['tcp', undefined, undefined]);
});

test('a new lend with no group chosen is refused, never made to everyone', () => {
  const [s, out] = run(LEND, NEW, { type: 'lend' });
  assert.deepEqual(out[0], []);
  assert.deepEqual([s.at.lend, s.said], ['unlent', 'Choose which groups can open this first.']);
});

test('a tick never expands the audience: it adds or removes just its own id', () => {
  const [s] = run(
    LEND,
    NEW,
    { type: 'choose', id: 'house', on: true },
    { type: 'choose', id: 'trip', on: true },
  );
  assert.deepEqual(s.groups, ['house', 'trip'], 'exactly the ticked ids, in tick order');
});

const rows = CHANGE('jellyfin', () => {}),
  ROW = { at: { change: 'idle' }, said: '', groups: [] };

test('a change sends only the audience, preserving every other setting', () => {
  const [s, out] = run(
    rows,
    ROW,
    { type: 'choose', id: 'house', on: true },
    { type: 'choose', id: 'trip', on: true },
    { type: 'audience' },
  );
  assert.deepEqual(s.groups, ['house', 'trip']);
  assert.deepEqual(out[2], [
    { run: 'change', to: { groups: ['house', 'trip'] }, failed: 'refused' },
  ]);
});

test('a limit change keeps the row’s chosen audience', () => {
  const [s] = run(rows, { ...ROW, groups: ['house'] }, { type: 'many', value: '3' });
  assert.deepEqual(s.groups, ['house'], 'the audience is not touched by a limit change');
});

test('saving the audience twice while one is under way is refused, then retried', () => {
  const [s1, out] = run(rows, { ...ROW, groups: ['house'] }, { type: 'audience' });
  assert.deepEqual(out[0], [{ run: 'change', to: { groups: ['house'] }, failed: 'refused' }]);
  assert.equal(s1.at.change, 'changing');
  const [s2] = run(rows, s1, { type: 'audience' });
  assert.equal(s2.at.change, 'changing', 'the second press changed nothing');
  const [s3] = run(rows, s2, { type: 'refused', why: 'busy' });
  assert.equal(s3.at.change, 'refused');
  const [s4, out4] = run(rows, s3, { type: 'audience' });
  assert.deepEqual(out4[0], [{ run: 'change', to: { groups: ['house'] }, failed: 'refused' }]);
  assert.equal(s4.at.change, 'changing', 'a retry after a refusal is taken');
});

const CHOICES = [
  { id: 'house', name: 'House' },
  { id: 'trip', name: 'Trip' },
];

test('a row’s words read paused from [], legacy needing selection from null, names otherwise', () => {
  assert.equal(lentTo({ groups: [] }, CHOICES), 'paused, no group can open it');
  assert.equal(lentTo({ groups: null }, CHOICES), 'choose which groups can open it');
  assert.equal(
    lentTo({ groups: ['house', 'trip'] }, CHOICES),
    'lent to House and Trip',
    'the selected rings, shown by name',
  );
});

// A row says who a lend is open to for groups only, keys only, both and
// neither (LENDING_CLUB_BUILD I15): a key the lender trusts is named by
// its lender's words (`trusts`, the owner's `/lent`), so a lend in no
// group with a key is open, never paused. Planted, watched failing: the
// row says "paused" for `groups: []` whatever its keys.
test('a row says who a lend is open to: groups, keys, both, or neither', () => {
  const keys = ['Film Club', 'Waller Block'];
  const passes = 'whoever holds a pass from Film Club or Waller Block';
  assert.equal(lentTo({ groups: ['house'] }, CHOICES), 'lent to House');
  assert.equal(lentTo({ groups: [], trusts: keys }, CHOICES), `open to ${passes}`);
  assert.equal(
    lentTo({ groups: ['house'], trusts: keys }, CHOICES),
    `lent to House, and to ${passes}`,
  );
  assert.equal(lentTo({ groups: [], trusts: [] }, CHOICES), 'paused, no group can open it');
});

// Who made a group and since when is said only where another of HOME's
// groups has its name. Planted, watched failing: `called` naming the maker
// of every group (the lone Trip said "Trip (sam’s, since …)").
test('two groups of one name are told apart in the boxes by who made them', () => {
  const boxes = (groups) => words(GroupChoice({ groups, ticked: [], send: () => {} }));
  const sams = { id: 'a', name: 'Trip', made: { name: 'Trip', maker: 'sam', since: 1 } };
  const both = boxes([sams, { id: 'b', name: 'Trip', made: null }]);
  assert.ok(both.includes('Trip (sam’s'), both);
  assert.ok(both.includes('Trip'), 'the person’s own group keeps the bare name');
  const mine = { id: 'h', name: 'House', made: { name: 'House', maker: null, since: 1 } };
  assert.equal(boxes([sams, mine]), 'TripHouse', 'no namesake, no maker said');
  assert.equal(lentTo({ groups: ['a', 'h'] }, [sams, mine]), 'lent to Trip and House');
});

// A row names every id of its audience (audit F10): one this computer holds
// no group for is said by its id's start, never dropped, so no row reads
// "lent to ,"; two groups of one name are told apart as the boxes tell them
// (group-choice.js). Planted: the ids HOME does not hold filtered out, and
// a bare name for each.
test('a row names every audience id, unheld ones by their id, namesakes apart', () => {
  const gone = '0123456789abcdef';
  assert.equal(
    lentTo({ groups: ['house', gone] }, CHOICES),
    'lent to House and a group this computer does not hold (01234567)',
  );
  const none = lentTo({ groups: [gone] }, CHOICES);
  assert.notEqual(none, 'lent to ');
  assert.ok(none.includes('01234567'), none);
  const trips = [
    { id: 'a', name: 'Trip', made: { name: 'Trip', maker: 'sam', since: 1 } },
    { id: 'b', name: 'Trip', made: null },
  ];
  const both = lentTo({ groups: ['a', 'b'] }, trips);
  assert.ok(both.startsWith('lent to Trip (sam’s'), both);
  assert.ok(both.endsWith(' and Trip'), both);
});

// Goes with is asked first, its words kept, and its yes posts the same set again (home.rs `change`, GIVE §6.1
// #7). Planted, watched failing: the yes posted without `yes`.
test('a set joined or left is asked first, and its yes posts it again', () => {
  for (const to of [{ with: 'valheim' }, { with: null }]) {
    const [s, out] = run(
      rows,
      ROW,
      { type: 'change', to },
      { type: 'ask', words: 'query was for nobody yet.', to },
      { type: 'pause', to },
    );
    assert.deepEqual(out[0], [{ run: 'change', to, failed: 'refused' }]);
    assert.deepEqual(out[2], [{ run: 'change', to, yes: true, failed: 'refused' }]);
    assert.equal(s.asking?.words, 'query was for nobody yet.');
  }
});

// An allowance typed as 0, blank or not a number is refused, said, and nothing posted: the limit stays; a real amount is
// posted in the measure's own unit (house-review: zero/blank never grants unlimited). Planted, watched failing: 0 posted
// as no limit.
test('an allowance of 0, blank or not a number keeps the limit, and a real one is posted', () => {
  const change = CHANGE('films', {});
  const first = { at: { change: 'idle' }, said: '', groups: [] };
  for (const value of ['0', '', 'ten', '-3']) {
    const [s, out] = run(change, first, {
      type: 'allowance',
      measure: 'http-body-out',
      value,
      per: 1e9,
    });
    assert.deepEqual(out, [[]], `${JSON.stringify(value)}: nothing posted`);
    assert.match(s.said, /more than 0\. The limit stays as it was/, JSON.stringify(value));
  }
  const [, out] = run(change, first, {
    type: 'allowance',
    measure: 'http-body-out',
    value: '10',
    per: 1e9,
  });
  assert.deepEqual(out[0][0].to, { allowance: ['http-body-out', 10_000_000_000] });
});

// A review of a service that says what it counts and commands: the allowance typed in its unit and the house ticked are
// posted with the yes, and an allowance of 0 is refused before any post (home.rs `lend_one`). Planted, watched failing:
// `requires` always [].
// Overfitting check 1 through the screen (APP_CONTRACT): the same review under names no demo uses, the same answers.
const NAMES = [
  {
    resource: 'oven',
    verb: 'bake',
    reading: 'model.idle_seconds',
    counted: 'tokens',
    unit: 'minutes',
    per: 60,
  },
  {
    resource: 'kiln',
    verb: 'fire',
    reading: 'glaze.rest_secs',
    counted: 'pours',
    unit: 'hours',
    per: 3600,
  },
];
for (const n of NAMES)
  test(`a review posts back what the service said, the allowance typed and the house its commands need (${n.resource})`, () => {
    const says = { v: 1, governed: { v: 1, resource: n.resource, commands: [{ verb: n.verb }] } };
    const readings = [
      {
        reading: n.reading,
        says: 'time since you last used it',
        unit: n.unit,
        per: n.per,
      },
    ];
    const measured = {
      can: [{ measure: { service: n.counted }, unit: n.counted, per: 1 }],
      readings,
    };
    const review = { token: 'reviewed', keeps: [], sends: [] };
    const drawn = { type: 'drawn', drawn: { terms: '', said: '', review, says, measured } };
    const start = [
      { type: 'choose', id: 'house', on: true },
      { type: 'lend' },
      drawn,
      { type: 'require', id: 'maker', on: true },
    ];
    const typed = (value) => ({ type: 'typed', field: `allowance ${n.counted}`, value });
    const idle = { type: 'typed', field: `when ${n.reading}`, value: '15' };
    // An amount typed after a review lets it go: the next press is read back, and the yes carries that review's token.
    const again = [typed('100000'), idle, { type: 'lend' }, drawn, { type: 'lend' }];
    const [, out] = run(LEND, NEW, ...start, ...again);
    assert.equal(out.at(-3)[0].token, undefined, 'reviewed again with the amount');
    const yes = out.at(-1)[0];
    // house-review: an owner active at its first request is already held back, so the condition goes with the yes too.
    assert.deepEqual(yes.conditions, [{ reading: n.reading, bound: { at_least: 15 * n.per } }]);
    assert.deepEqual(
      [yes.says, yes.allowances, yes.requires, yes.token],
      [says, [[{ service: n.counted }, 100_000]], ['maker'], 'reviewed'],
    );
    const [refused, none] = run(LEND, NEW, ...start, typed('0'), { type: 'lend' });
    assert.deepEqual(none.at(-1), [], 'nothing posted');
    assert.match(refused.said, /more than 0, or empty for no limit/);
  });

test('editing a bound while a preview loads requires a new review before Yes', () => {
  const draw = (token) => ({ type: 'drawn', drawn: { review: { token }, said: token, terms: '' } });
  const [edited] = run(
    LEND,
    { ...NEW, groups: ['house'] },
    { type: 'lend', preview: true },
    { type: 'typed', field: 'until', value: 'tonight' },
    draw('week'),
  );
  assert.equal(edited.review, undefined);
  assert.equal(edited.said, '');
  const press = { type: 'lend' };
  const [, [[next], , [yes]]] = run(LEND, edited, press, draw('tonight'), press);
  assert.equal(next.token, undefined);
  assert.equal(next.ends, new Date().setHours(24, 0, 0, 0) / 1000);
  assert.deepEqual([yes.token, yes.ends], ['tonight', next.ends]);
});

test('a delayed automatic review cannot confirm an offer already on screen', () => {
  const offer = { ...NEW, groups: ['house'], review: { token: 'reviewed' } };
  const step = LEND.step(offer, { type: 'lend', preview: true });
  assert.equal(step.effects.length, 0);
  assert.ok(step.refused);
});

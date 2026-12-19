// States of the home page a person reaches when something is wrong or
// changing, drawn over twin.mjs with no browser, each route answered as
// the node writes it: a lapsed session while the page reads (session.rs
// `refused`, a 401 with no body), and its own svrngs's update line
// (update-line.js, home.rs `update_check`). Each refusal says what
// stopped, a short why, and the fix.
//
// Plants, each watched failing in its product module, then put back:
// named in the commit that brought these laws.

import assert from 'node:assert/strict';
import { test } from 'node:test';
import { open } from './twin.mjs';

const AT = 'http://svrngs.localhost:4000';
const ADA = 'a1'.repeat(32);
const ENDED =
  'this page’s session has ended. Open svrngs from Start, Applications, or your applications menu, or run svrngs open in a terminal';
const alone = (more) => ({
  'GET /v1/groups': { groups: [], key: ADA },
  'GET /lent': { lent: [], signing: [], readers: {} },
  'GET /reaching': {},
  'GET /v1/room': [],
  'GET /v1/direct': { on: false, said: 'Direct connections are off for this WiFi.' },
  'GET /v1/play': [],
  'GET /update': { state: 'current' },
  ...more,
});
// Ada's computer in house, which she keeps alone.
const house = (more) =>
  alone({
    'GET /v1/groups': {
      groups: [
        {
          id: 'house',
          name: 'house',
          person: 'ada',
          removed: false,
          removals: [],
          left: false,
          keeps: true,
          made: null,
          folders: [],
          waiting: [],
          visiting: [],
          fallback: null,
        },
      ],
      key: ADA,
    },
    'GET /v1/rail/people?namespace=house': {
      people: [{ person: 'ada', person_key: ADA, key: ADA, device: 'computer', joined: 'started' }],
    },
    'GET /v1/lends?namespace=house': {
      lent: [],
      unanswered: [],
      unheard: [],
      refused: [],
      older: [],
      shelf: [],
      changed: [],
    },
    'GET /publication?group=house': { published: false },
    ...more,
  });
const page = (answers) => open(`${AT}/`, answers);
const text = (at) => at.text().join('\n');

// A read refused for a lapsed session is said as how to open the page
// again, never as a status number. Planted, watched failing: routes.js
// `get` without its 401 line, so the page said "answered 401".
test('the groups read on a lapsed session says how to open the page again', async () => {
  const at = await page(alone({ 'GET /v1/groups': { status: 401, body: undefined } }));
  assert.ok(text(at).includes(`This computer cannot read your groups: ${ENDED}`), text(at));
  assert.ok(!text(at).includes('401'), text(at));
});

// A new svrngs offered says where it comes from and that it is checked,
// with Update and restart and Later; Later puts it away for this page.
// Planted, watched failing: update-line.js `said` without its second
// sentence; its Later button taken out.
test('a new svrngs is offered with where it comes from, Update and restart, and Later', async () => {
  const at = await page(alone({ 'GET /update': { state: 'available' } }));
  assert.deepEqual(at.text('#update h2'), ['This computer’s svrngs']);
  assert.equal(
    at.text('#update p')[0],
    'A new svrngs is ready. It comes from the page this computer was installed from, and is checked against the svrngs release key’s signature before it replaces this one.',
  );
  assert.deepEqual(at.text('#update button'), ['Update and restart', 'Later']);
  await at.press('#update button', 'Later');
  assert.deepEqual(at.all('#update'), []);
  assert.ok(!at.asked.some(([method, path]) => method === 'POST' && path === '/update'));
});

// Not at its chosen port this run, the line says where svrngs is and the
// command, with its Copy, while the update is current; else nothing is drawn. Planted,
// watched failing: update-line.js drawing the section only for an update.
test('svrngs not at its chosen port says where it is, with the command to copy', async () => {
  const said =
    'Port 7876, where you keep svrngs, is held by node, so svrngs is at port 4000 for now. Go back with:';
  const at = await page(alone({ 'GET /port': { said, run: 'svrngs restart' } }));
  assert.deepEqual(at.text('#port'), [`${said} svrngs restart Copy the command`]);
  assert.deepEqual(at.text('#port code'), ['svrngs restart']);
  assert.equal(at.text('#update p').length, 1);
  const shared = await page(alone({}));
  assert.deepEqual(shared.all('#update'), []);
});

// A check that cannot be judged as the page opens (home.rs `update_check`,
// `unknown` and its why) says so, with Try again, which checks again.
// Before, the line was drawn only after its own Try again (update-line.js
// `tried`), which it never drew, so a failed check said nothing.
test('a failed update check says so, with Try again, which checks again', async () => {
  const checks = [
    { state: 'unknown', why: 'the page answered 404 Not Found' },
    { state: 'current' },
  ];
  const at = await page(alone({ 'GET /update': () => checks.shift() }));
  assert.deepEqual(at.text('#update p'), [
    'Couldn’t check for updates: the page answered 404 Not Found.',
    'Try again',
  ]);
  await at.press('#update button', 'Try again');
  assert.deepEqual(at.all('#update'), []);
  assert.equal(at.asked.filter(([, path]) => path === '/update').length, 2);
});

// Try again keeps the line and its button in place while the check it
// asked for runs, the button said busy (aria-disabled, so it keeps the
// focus a disabled one would drop), and the answer is said where the
// person is. Before, the line went while it checked (`checking` is quiet),
// and the focus with it.
test('Try again keeps the line and its focus while it checks', async () => {
  let answer;
  const checks = [
    { state: 'unknown', why: 'the page answered 404 Not Found' },
    new Promise((give) => (answer = give)),
  ];
  const at = await page(alone({ 'GET /update': () => checks.shift() }));
  const [button] = at.all('#update button');
  button.focus();
  await at.press('#update button', 'Try again');
  assert.deepEqual(at.text('#update p'), ['Checking for updates…', 'Try again']);
  assert.equal(at.all('#update button')[0], button, 'the same button, still on the page');
  assert.equal(button.attributes['aria-disabled'], 'true');
  await at.press('#update button', 'Try again');
  assert.equal(at.asked.filter(([, path]) => path === '/update').length, 2, 'pressed while busy');
  answer({ state: 'unknown', why: 'the page answered 404 Not Found' });
  await at.settle();
  assert.deepEqual(at.text('#update p'), [
    'Couldn’t check for updates: the page answered 404 Not Found.',
    'Try again',
  ]);
  assert.equal(at.all('#update button')[0], at.document.activeElement, 'the focus is kept');
  assert.equal(at.all('#update p')[0].attributes['aria-live'], 'polite', 'the answer is read out');
  assert.equal(button.attributes['aria-disabled'], 'false');
});

// While it updates, the line says what happens next, with nothing to
// press; done, that svrngs restarts. Planted, watched failing:
// update-line.js `updating` said as "Updating." alone.
test('while svrngs updates the line says the page restarts it, then that it is restarting', async () => {
  let done;
  const at = await page(
    alone({
      'GET /update': { state: 'available' },
      'POST /update': () => new Promise((give) => (done = give)),
      'GET /svrngs-session-epoch': { status: 503, body: undefined },
    }),
  );
  await at.press('#update button', 'Update and restart');
  assert.deepEqual(at.text('#update p'), [
    'Updating svrngs. This page restarts it when the new one is in place.',
  ]);
  assert.deepEqual(at.all('#update button'), []);
  done({ state: 'updated' });
  await at.settle();
  assert.deepEqual(at.text('#update p'), ['Updated. Restarting svrngs…']);
});

// A look that finds nothing says so and what to do; one that cannot be
// read says why in the node's words. Planted, watched failing:
// running-here.js `SAID.looked` without "Start one, then look again."
test('a look that finds nothing says to start a program and look again', async () => {
  const at = await open(`${AT}/?view=share`, house({ 'GET /running': { running: [], named: [] } }));
  await at.press('#lent > header button', 'Find apps here');
  assert.ok(
    at
      .text('#running p')
      .some((p) => p.startsWith('No other apps found. Start one, then look again.')),
    at.text('#running p').join('\n'),
  );
});

// "What you lend" is headed so, and a list this computer cannot read says
// why in the node's words, never as nothing lent. Planted, watched
// failing: what-you-lend.js dropping `${state.why}`; its heading renamed.
test('What you lend is headed so, and a list that cannot be read says why', async () => {
  const why = 'lends.json could not be read';
  const at = await page(house({ 'GET /lent': { status: 500, body: { error: why } } }));
  assert.deepEqual(at.text('#lent h2'), ['What you lend']);
  assert.ok(
    at.text('#lent p').includes(`This computer cannot read what you lend: ${why}`),
    at.text('#lent').join('\n'),
  );
  assert.ok(!at.text('#lent').join().includes('Nothing yet.'));
});

// Lend on a program svrngs keeps looks at its own port alone, never the
// whole machine, and opens the form its find opens, its name the kept
// one's, its groups to choose, and lends that port (#45). Planted, watched
// failing: what-you-lend.js's kept line's Lend as Lend apps' look.
test('Lend on a kept program’s line lends that program, not a look at the machine', async () => {
  const posted = [];
  const answer = { pid: 7, start: 9, program: 'llama-server' };
  const at = await page(
    house({
      'GET /run': {
        rows: [{ name: 'models', port: 8114, text: 'running', presses: [['stop', 'Stop models']] }],
        lending: false,
      },
      'GET /running?port=8114': {
        running: [{ port: 8114, kind: null, name: null, signs: null, keeps: null, answer }],
        named: [],
      },
      'POST /running': (body) => (posted.push(body), { name: 'models', port: 8114 }),
    }),
  );
  await at.press('#lent > ul button', 'Lend');
  const asked = at.asked.map(([method, path]) => `${method} ${path}`);
  assert.ok(!asked.includes('GET /running'), `the machine is not looked at: ${asked}`);
  assert.deepEqual(at.text('#running summary'), ['llama-server, at localhost:8114 · PID 7']);
  assert.notEqual(at.all('#running details')[0]?.attributes.open, undefined, 'its form open');
  assert.equal(at.all('#running input[name=name]')[0]?.value, 'models');
  await at.tick('#running input[type=checkbox]');
  await at.press('#running details button', 'Review → house');
  assert.deepEqual(
    posted.map(({ port, name, groups, pid }) => ({ port, name, groups, pid })),
    [{ port: 8114, name: 'models', groups: ['house'], pid: 7 }],
  );
});

// Lend on a kept program with nothing on its port says so and what to do,
// never Lend apps' words (#45). Planted, watched failing: running-here.js
// SAID `looked` without its kept program's words.
test('Lend on a kept program with nothing on its port says to start it', async () => {
  const at = await page(
    house({
      'GET /run': {
        rows: [{ name: 'notes', port: 8115, text: 'stopped', presses: [['start', 'Start notes']] }],
        lending: false,
      },
      'GET /running?port=8115': { running: [], named: [] },
    }),
  );
  await at.press('#lent > ul button', 'Lend');
  assert.deepEqual(at.text('#running p[role=status]'), [
    'Nothing on port 8115 can be lent now. Start notes, then press Lend again.',
  ]);
});

// A program svrngs runs is listed with its Stop; while a Stop is answered
// no second press is taken, and a refusal is said in the node's words.
// Planted, watched failing: running-here.js `useRuns` saying '' for a
// refusal; its button without `disabled=${busy}`.
test('a Stop under What you lend is held while answered, and a refusal is said', async () => {
  const why = 'coder could not be stopped: launchctl did not answer';
  let answer;
  const posted = [];
  const at = await page(
    alone({
      'GET /run': {
        rows: [{ name: 'coder', port: 8080, text: 'running', presses: [['stop', 'Stop coder']] }],
        lending: false,
      },
      'POST /run/action': (body) => (posted.push(body), new Promise((give) => (answer = give))),
    }),
  );
  assert.deepEqual(at.text('#lent > ul button'), ['Stop coder']);
  await at.press('#lent > ul button', 'Stop coder');
  assert.deepEqual(posted, [['coder', 'stop']]);
  const [stop] = at.all('#lent > ul button');
  assert.ok('disabled' in stop.attributes && stop.attributes.disabled !== false, 'held');
  answer({ status: 409, body: { error: why } });
  await at.settle();
  assert.deepEqual(at.text('#running > p[role=status]'), [why]);
});

// A program svrngs runs has its rules folded under its row, a box for each
// its person can set here and none for one that can set none, filled with
// what is set. Save rules sends each box as typed, an empty one as `none`,
// and takes no second press while it is answered; then the keeper's line
// is said and HOME reads again, the rows with it, or its refusal is said
// in its words. Planted, each watched failing: running-here.js `Rules` drawing
// every box, not those of `can`; RULES `save` sending `state[rule]` with
// no `none`; its `said` step keeping `said` ''; its `save` not telling
// HOME to read again.
test('a program’s rules are set under its row, and a refusal is said', async () => {
  const run = (name, text, rules, can) => {
    const button = `Stop ${name}`;
    return { name, port: 8080, text, presses: [['stop', button]], rules, can };
  };
  const any = ['first', 'cores', 'memory'];
  const rows = [
    run('coder', 'Run by svrngs. At most 2 cores.', { cores: '2' }, any),
    run('recipes', 'Run by svrngs.', {}, ['cores', 'memory']),
    run('notes', 'Run by svrngs.', {}, []),
  ];
  const after = 'coder was restarted to take them.';
  const why = '--memory takes a size above 0, such as 512m or 2g, or none; not lots';
  let answer;
  const posted = [];
  const at = await page(
    alone({
      'GET /run': () => ({ rows: [...rows], lending: false }),
      'POST /run/rules': (body) => (posted.push(body), new Promise((give) => (answer = give))),
    }),
  );
  assert.deepEqual(at.text('#lent > ul summary'), ['Rules for coder', 'Rules for recipes']);
  assert.ok(at.text('#lent > ul details p').includes('Most memory: An empty box is no limit.'));
  const boxes = at.all('#lent > ul details input').map((box) => [box.attributes.name, box.value]);
  assert.deepEqual(
    [boxes.slice(1, 3), boxes.slice(3)],
    [
      [
        ['cores', '2'],
        ['memory', ''],
      ],
      [
        ['cores', ''],
        ['memory', ''],
      ],
    ],
    'recipes, inside Podman’s machine on a Mac, has no box for first',
  );
  const [first] = at.all('#lent > ul details input[type=checkbox]');
  assert.ok(
    first.checked ?? first.attributes.checked,
    'your own work comes first until turned off',
  );
  assert.match(at.text('#lent > ul details label')[0], /^Your own work comes first It steps back/);
  // A number box hands a page '' for letters, which would save as no limit:
  // what is typed goes to the keeper as typed, which alone reads a count.
  const [cores] = at.all('#lent > ul details input[name=cores]');
  assert.notEqual(cores.attributes.type, 'number', 'what is typed in cores is sent as typed');
  await at.tick('#lent > ul details input[type=checkbox]');
  await at.type('#lent > ul details input[name=cores]', '');
  await at.type('#lent > ul details input[name=memory]', '4g');
  const set = { first: 'off', memory: '4g' };
  rows[0] = run('coder', 'Run by svrngs. At most 4g of memory.', set, any);
  await at.press('#lent > ul details button', 'Save rules');
  assert.deepEqual(posted, [['coder', { first: 'off', cores: 'none', memory: '4g' }]]);
  const [save] = at.all('#lent > ul details button');
  assert.ok('disabled' in save.attributes && save.attributes.disabled !== false, 'held');
  await at.press('#lent > ul details button', 'Save rules');
  assert.equal(posted.length, 1, 'no second press while it is answered');
  answer(after);
  await at.settle();
  assert.deepEqual(at.text('#lent > ul details [role=status]'), [after, '']);
  const reads = at.asked.filter(([method, path]) => method === 'GET' && path === '/run');
  assert.ok(reads.length > 1, 'the rows are read again once rules are saved');
  await at.type('#lent > ul details input[name=memory]', 'lots');
  await at.press('#lent > ul details button', 'Save rules');
  answer({ status: 403, body: { error: why } });
  await at.settle();
  assert.deepEqual(at.text('#lent > ul details [role=status]'), [why, '']);
});

test('a look that cannot be read says why, in the node’s words', async () => {
  const why = 'the ports could not be listed';
  const at = await open(
    `${AT}/?view=share`,
    house({ 'GET /running': { status: 500, body: { error: why } } }),
  );
  await at.press('#lent > header button', 'Find apps here');
  assert.ok(
    at.text('#running p').some((p) => p.startsWith(why)),
    at.text('#running p').join('\n'),
  );
});

// Allow your groups to run apps on this computer is a box under "What you
// lend", a permission in its words (the operator, 2026-12-06), drawn as
// GET /run's `lending` says, its words tied to it by aria-describedby. A
// tick posts `true`, an untick `false`; while one is answered the box is
// said busy and a second tick posts nothing; a refusal is said beside it in
// the node's words and the box put back as it was. Planted, each watched
// failing: running-here.js LENDS `refused` keeping `on` as ticked; its
// `turn` taken while a turn is answered.
test('Allow your groups to run apps on this computer is drawn from GET /run, posts its tick, and a refusal puts it back', async () => {
  const why =
    'Lending from this computer was not turned off: svrngs could not write custody/lending. Check that svrngs can write to its own folder, then try again.';
  const lending = [false];
  const answers = [];
  const posted = [];
  const at = await open(
    `${AT}/?view=settings`,
    house({
      'GET /run': () => ({ rows: [], lending: lending[0] }),
      'POST /run/lending': (body) => (posted.push(body), new Promise((give) => answers.push(give))),
    }),
  );
  const box = () => at.all('#lending input[type=checkbox]')[0];
  assert.deepEqual(at.text('#lending label'), ['Allow your groups to run apps on this computer']);
  assert.equal(box().checked, false, 'off, as GET /run said');
  assert.equal(box().attributes['aria-describedby'], 'lending-does');
  assert.deepEqual(at.text('#lending-does'), ['Each app asks you before it starts.']);
  await at.tick('#lending input');
  assert.deepEqual(posted, [true]);
  assert.equal(box().checked, true);
  assert.equal(box().attributes['aria-disabled'], 'true', 'held while it is answered');
  await at.tick('#lending input');
  assert.deepEqual(posted, [true], 'no second post while one is answered');
  lending[0] = true;
  answers.shift()(null);
  await at.settle();
  assert.equal(box().checked, true, 'on, as GET /run now says');
  assert.equal(box().attributes['aria-disabled'], 'false');
  await at.tick('#lending input');
  assert.deepEqual(posted, [true, false]);
  answers.shift()({ status: 500, body: { error: why, kind: 'fault' } });
  await at.settle();
  assert.deepEqual(at.text('#lending [role=status]'), [why]);
  assert.equal(box().checked, true, 'put back as it was');
});

// A computer that lends already draws its box ticked. Planted, watched
// failing: running-here.js `LendHere` without its `read` of `on`.
test('a computer that lends draws Allow your groups to run apps on this computer ticked', async () => {
  const at = await open(`${AT}/?view=settings`, house({ 'GET /run': { rows: [], lending: true } }));
  assert.equal(at.all('#lending input[type=checkbox]')[0].checked, true);
});

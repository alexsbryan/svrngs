// Real home pages and signed downloads. The login service is simulated:
// re-exec the installed path on exit 75, and never restart a failed update.
// In `by-hand` mode Sam's svrngs is started by `svrngs restart`, which
// nothing restarts: it must become the updated svrngs itself (cli.rs `again`).
// In `cli` mode Sam's svrngs is kept by a login entry, written as the last
// release's login.rs `keep` wrote it, and Sam takes `svrngs update` in a
// Terminal: the last release's own updater, which execs this build's
// `svrngs restart`, which asks the login service to restart svrngs
// (cli.rs `restart`). launchctl and systemctl are stubs on Sam's PATH that
// are that service for svrngs's own entry and pass anything else on.
// In `restarted` mode the menu Sam lent on the last release is stopped
// before the home page's Update and started again after it, before any
// request: Bo's bookmark must still open it (door/bound.rs `judged`).
import assert from 'node:assert/strict';
import { execFile as exec, spawn } from 'node:child_process';
import { chmodSync, closeSync, mkdirSync, openSync, writeFileSync } from 'node:fs';
import { readFile, rename, writeFile } from 'node:fs/promises';
import { once } from 'node:events';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { setTimeout as delay } from 'node:timers/promises';
import { promisify } from 'node:util';
import { svrngs } from '../../apps/client/svrngs.mjs';
import { arrived, launch } from './page.mjs';
import { HANG_GUARD_MS } from './timing.mjs';

const [archive, world, mode, engine = 'chromium'] = process.argv.slice(2);
const run = promisify(exec);
const live = new Set();
// The pids of svrngs started by hand, which this script stops at its end.
const byHandPids = new Set();
const logs = [];
// A hang guard (timing.mjs): load only makes a page or a restart later.
const limit = { timeout: HANG_GUARD_MS };

async function until(what, read) {
  const end = Date.now() + limit.timeout;
  let why;
  do {
    try {
      return await read();
    } catch (err) {
      why = err;
      await delay(200);
    }
  } while (Date.now() < end);
  throw new Error(what, { cause: why });
}

// What keeps svrngs at login for `home` over `dir`, running `program`, as
// the last release's login.rs `keep` wrote it (its form is this build's
// too: `git diff v1.18.0 -- crates/svrngs/src/login.rs` changes only how
// the label is spelled), and launchctl and systemctl stubbed in `stubs`:
// asked to restart svrngs's own entry, they stop the svrngs whose pid is
// at `pids`, wait for the supervisor here to start it again, and say how
// it runs, as launchd's `print` and systemd's `is-active` say it; anything
// else of that entry is refused, never asked of this computer's own.
function loginEntry(home, dir, program, stubs, pids) {
  const paths = `${join(program, '..')}:/usr/bin:/bin:/usr/sbin:/sbin`;
  if (process.platform === 'darwin') {
    const agents = join(home, 'Library/LaunchAgents');
    mkdirSync(agents, { recursive: true });
    const string = (s) => `<string>${s.replaceAll('&', '&amp;').replaceAll('<', '&lt;')}</string>`;
    const args = ['/bin/sh', '-c', '[ -x "$0" ] || exit 0; exec "$0"', program].map(string);
    writeFileSync(
      join(agents, 'sh.svrnme.svrngs.plist'),
      `<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>Label</key>${string('sh.svrnme.svrngs')}
<key>ProgramArguments</key><array>${args.join('')}</array>
<key>EnvironmentVariables</key><dict><key>PATH</key>${string(paths)}<key>SVRNGS_DIR</key>${string(dir)}</dict>
<key>RunAtLoad</key><true/>
<key>KeepAlive</key><dict><key>SuccessfulExit</key><false/></dict>
</dict></plist>
`,
    );
  } else {
    const units = join(home, '.config/systemd/user');
    mkdirSync(units, { recursive: true });
    writeFileSync(
      join(units, 'svrngs.service'),
      `[Unit]\nDescription=svrngs\n[Service]\nExecStart=${program}\nEnvironment=SVRNGS_DIR=${dir}\nEnvironment=PATH=${paths}\nRestart=on-failure\n\n[Install]\nWantedBy=default.target\n`,
    );
  }
  mkdirSync(stubs, { recursive: true });
  const stub = `#!/bin/sh
echo "$*" >>'${join(home, 'login.said')}'
pid=$(cat '${pids}')
case "$*" in
  "kickstart -k gui/"*"/sh.svrnme.svrngs" | "--user restart svrngs.service")
    kill "$pid"
    n=0
    while [ "$(cat '${pids}')" = "$pid" ]; do
      n=$((n + 1))
      [ $n -lt 600 ] || { echo "the login service's svrngs was not started again in 60 s" >&2; exit 1; }
      sleep 0.1
    done
    exit 0 ;;
  "print gui/"*"/sh.svrnme.svrngs")
    if kill -0 "$pid" 2>/dev/null; then echo "	pid = $pid"; else printf '\\tstate = not running\\n\\tlast exit code = 1\\n'; fi
    exit 0 ;;
  "--user is-active svrngs.service")
    kill -0 "$pid" 2>/dev/null && { echo active; exit 0; }
    echo inactive
    exit 3 ;;
  # Never this computer's own login service, for svrngs's entry.
  *sh.svrnme.svrngs* | *svrngs.service*) exit 1 ;;
esac
PATH=/usr/bin:/bin:/usr/sbin:/sbin exec "\${0##*/}" "$@"
`;
  for (const name of ['launchctl', 'systemctl']) {
    writeFileSync(join(stubs, name), stub);
    chmodSync(join(stubs, name), 0o755);
  }
}

function computer(name, byHand = false, login = false) {
  const home = join(world, name);
  const dir = join(home, '.svrngs');
  const stubs = join(home, 'stubs');
  const pids = join(home, 'login.pid');
  const env = {
    HOME: home,
    SVRNGS_DIR: dir,
    PATH: `${login ? `${stubs}:` : ''}/usr/bin:/bin:/usr/sbin:/sbin`,
    RUST_LOG: 'home=debug,update=debug,cli=debug',
  };
  const program = join(home, 'launcher', 'svrngs');
  if (login) loginEntry(home, dir, program, stubs, pids);
  const log = join(byHand ? dir : home, byHand ? 'svrngs.log' : 'node.log');
  logs.push(log);
  const cli = async (...args) => (await run(program, args, { env, ...limit })).stdout.trim();
  let starts = 0;
  let failure;
  function start() {
    starts++;
    // Apart from this script, in a process group of its own, its words in
    // its data dir: stopped by its pid at the end (`open`).
    if (byHand) return cli('restart').catch((e) => (failure = e));
    const fd = openSync(log, 'a');
    const child = spawn(program, { env, stdio: ['ignore', fd, fd] });
    closeSync(fd);
    live.add(child);
    if (login) writeFileSync(pids, String(child.pid));
    child.on('error', (e) => (failure = e));
    child.on('close', (code, signal) => {
      if (!live.delete(child)) return;
      // The login service starts it again once: on exit 75, or, kept by
      // its entry, once its restart stopped it.
      if ((code === 75 || login) && starts === 1) start();
      else failure = new Error(`${name} exited ${code ?? signal} after ${starts} starts`);
    });
  }
  // A CLI ask can restart svrngs during startup. The readiness check must
  // leave the child this supervisor owns in place to observe its update exit.
  const client = svrngs(dir);
  // The process holding the data dir's lock, as `lsof` names it.
  const holding = async () =>
    (await run('lsof', ['-t', join(dir, 'lock')]).catch((e) => e)).stdout.trim();
  const groups = async () => (await client.ask('/v1/groups')).groups;
  start();
  return {
    cli,
    said: () => readFile(join(home, 'login.said'), 'utf8').catch(() => ''),
    starts: () => starts,
    assertRunning: () => assert.ifError(failure),
    release: () => readFile(join(dir, 'release'), 'utf8'),
    holding,
    open: async () => {
      await until(`${name} is ready`, groups);
      assert.ifError(failure);
      if (byHand) byHandPids.add(Number(await holding()));
      return lastLine(await cli('open', '--print'))
        .split(' ')
        .at(-1);
    },
    groups,
  };
}

function lastLine(text) {
  // The release test executable prints libtest's header before the real CLI.
  return text.split('\n').at(-1);
}

async function fileOn(folder, name, text) {
  await until(`${name} arrives in ${folder}`, async () =>
    assert.equal(await readFile(join(folder, name), 'utf8'), text),
  );
}

// The menu Sam lends: a program of its own, apart from this script, so it
// can be stopped and started again as a person's program is (`restarted`).
// Each request Bo makes for its page is a line on its stdout, counted here
// as `menuReads`: what the actual app receives, independently of what the
// home page claims.
const MENU = `
const port = Number(process.argv.at(-1));
require('node:http')
  .createServer((req, res) => {
    if (req.url === '/' && req.headers['x-svrngs-person'] === 'Bo') console.log('read');
    res.writeHead(200, { 'content-type': 'text/plain', 'cache-control': 'no-store' });
    res.end(JSON.stringify({ menu: 'Pizza menu', person: req.headers['x-svrngs-person'], key: req.headers['x-svrngs-key'] }));
  })
  .on('error', (e) => { console.log(e.code); process.exit(1); })
  .listen(port, '127.0.0.1', () => console.log('listening'));
`;
let menuReads = 0;
const menuApp = { port: 0, child: null };
// The menu started on `port`, once it listens there; null where it can't.
async function startMenu(port) {
  const child = spawn(process.execPath, ['-e', MENU, String(port)], {
    stdio: ['ignore', 'pipe', 'inherit'],
  });
  const said = await new Promise((resolve) => {
    createInterface({ input: child.stdout }).on('line', (line) => {
      if (line === 'read') menuReads++;
      else resolve(line);
    });
    child.once('exit', () => resolve('exited'));
  });
  return said === 'listening' ? child : null;
}
async function stopMenu() {
  const child = menuApp.child;
  menuApp.child = null;
  child.kill();
  if (child.exitCode === null && child.signalCode === null) await once(child, 'exit');
}
const get = join(world, 'site', 'get');
const waiting = join(world, 'signed-release');
await rename(get, waiting);
// A computer's browser in `engine`: Chromium as itself, or WebKit as
// Desktop Safari, the home page a Mac's person opens (computer.mjs
// `DESKTOP`).
const DESKTOP = { chromium: undefined, webkit: 'Desktop Safari' };

// The link the page's Copy button puts on the clipboard, pressed on `page`.
// Chromium's clipboard is granted and read back; WebKit refuses a test's
// read of it (NotAllowedError, computer.mjs), so there the text is kept as
// the page hands it to `writeText`, which still writes it.
async function copiedBy(page, button) {
  if (engine === 'chromium')
    await page.context().grantPermissions(['clipboard-read', 'clipboard-write'], {
      origin: new URL(page.url()).origin,
    });
  else
    await page.evaluate(() => {
      const write = navigator.clipboard.writeText.bind(navigator.clipboard);
      navigator.clipboard.writeText = (text) => write((window.__written = text));
    });
  await button.click();
  await page.getByRole('button', { name: 'Copied.', exact: true }).waitFor();
  return page.evaluate(() =>
    window.__written === undefined ? navigator.clipboard.readText() : window.__written,
  );
}

const { context, close } = await launch(engine, {
  unopened: true,
  device: DESKTOP[engine],
});
try {
  // Use a port inside the range scanned by “Already running here”.
  for (let port = 38000; !menuApp.child; port++) {
    if (port > 38100) throw new Error('no port of 38000-38100 is free for the menu');
    menuApp.child = await startMenu(port);
    menuApp.port = port;
  }
  const sam = computer('sam', mode === 'by-hand', mode === 'cli');
  const bo = computer('bo');
  const host = await context.newPage();
  const friend = await context.newPage();
  for (const [person, page] of [
    [sam, host],
    [bo, friend],
  ]) {
    page.setDefaultTimeout(limit.timeout);
    await page.goto(await person.open());
    await arrived(page);
    assert.deepEqual(await person.groups(), [], 'each computer starts with no groups');
  }

  console.error('First run: make a group, copy its invitation, join as a friend.');
  // The previous release's words or this one's, as either draws this first
  // run (#25: a Group badge on each card, the names said to be for good, the
  // look's button renamed).
  const pizza = (page) => page.getByRole('link', { name: /^(?:group )?Pizza night(?: \(|$)/i });
  await host.getByRole('link', { name: 'Make a group', exact: true }).click();
  const make = host.locator('#make');
  await make
    .getByLabel(/^(A name for the group|Group name \(can’t be changed later\)):/)
    .fill('Pizza night');
  await make.getByLabel(/^Your name in it(?: \(can’t be changed later\))?:/).fill('Sam');
  await make.getByRole('button', { name: 'Make a group' }).click();
  await host.getByText(/You made Pizza night/).waitFor();
  await host.getByRole('link', { name: 'All your groups', exact: true }).click();
  await pizza(host).click();
  await host.getByRole('button', { name: 'Invite people' }).click();
  const invitation = host.getByRole('button', { name: 'Copy the link', exact: true });
  const link = await copiedBy(host, invitation);
  assert.match(link, /^http:\/\/127\.0\.0\.1:\d+\/#\S+$/);
  await friend.getByRole('link', { name: 'Join a group', exact: true }).click();
  const joining = friend.locator('#join');
  await joining.getByLabel('The link someone sent you:').fill(link);
  await joining.getByLabel(/^Your name in it(?: \(can’t be changed later\))?:/).fill('Bo');
  await joining.getByRole('button', { name: 'Join Pizza night as Bo' }).click();
  const [s] = await sam.groups();
  assert.ok(s.folders?.[0], `Sam's group has no folder: ${await host.locator('body').innerText()}`);
  const [b] = await until('Bo is in the same group', async () => {
    const groups = await bo.groups();
    assert.equal(groups.length, 1);
    assert.equal(groups[0].id, s.id);
    assert.ok(groups[0].folders?.[0], 'Bo’s group has no folder');
    return groups;
  });
  await friend.getByRole('link', { name: 'All your groups', exact: true }).click();
  await pizza(friend).click();
  const [ours, theirs] = [s.folders[0], b.folders[0]];
  await writeFile(join(ours, 'order.txt'), 'mushroom and olives\n');
  await fileOn(theirs, 'order.txt', 'mushroom and olives\n');

  console.error('First use: find a real localhost app, review the audience, open it as Bo.');
  await host.getByRole('link', { name: 'This computer', exact: true }).click();
  await host
    .getByRole('button', {
      name: /^(Look for programs running on this computer|Find apps to share|Lend an app)$/,
    })
    .click();
  const row = host.locator('#running details').filter({
    has: host.locator('summary', { hasText: new RegExp(`localhost:${menuApp.port}$`) }),
  });
  await row.locator('summary').click();
  await row.getByLabel('Its name:').fill('menu');
  await row.getByLabel('Which program:').fill('menu');
  const audience = row.getByRole('checkbox', { name: 'Pizza night' });
  assert.equal(await audience.isChecked(), false, 'no audience preselected');
  await audience.check();
  const shared = friend.getByRole('link', { name: /Sam.s menu/i });
  await row.getByRole('button', { name: 'Lend it to Pizza night' }).click();
  await row.getByText(/Pizza night can use it/).waitFor();
  assert.equal(await shared.count(), 0, 'review is not publication');
  await row.getByRole('button', { name: 'Yes, lend it' }).click();
  await host.getByText('Lent to Pizza night.', { exact: true }).waitFor();
  await friend.reload();
  await shared.waitFor();
  const menu = await context.newPage();
  await menu.goto(new URL(await shared.getAttribute('href'), friend.url()).href);
  await arrived(menu);
  const first = await menuBody(menu);
  assert.equal(first.menu, 'Pizza menu');
  assert.equal(first.person, 'Bo');
  assert.match(first.key, /^[0-9a-f]{64}$/);

  if (mode !== 'fresh') await update({ sam, bo, host, menu, pizza, s, b, first });
} catch (err) {
  for (const log of logs) {
    const recent = (await readFile(log, 'utf8')).split('\n').slice(-30).join('\n');
    console.error(`${log}:\n${recent}`);
  }
  throw err;
} finally {
  for (const child of live) child.kill();
  live.clear();
  for (const pid of byHandPids) {
    try {
      process.kill(pid);
    } catch {
      // Gone already: what a failed exec leaves.
    }
  }
  menuApp.child?.kill();
  await close();
}

async function menuBody(menu) {
  return JSON.parse(await menu.locator('body').innerText(limit));
}

async function update({ sam, bo, host, menu, pizza, s, b, first }) {
  const [ours, theirs] = [s.folders[0], b.folders[0]];
  const bookmark = menu.url();
  const installed = await sam.release();
  if (mode === 'cli') await inTerminal(sam);
  else await onTheHomePage({ sam, host, menu, pizza, first, installed });
  assert.equal(bo.starts(), 1, 'the friend does not have to update');
  sam.assertRunning();
  bo.assertRunning();
  assert.notEqual(await sam.release(), installed);
  const [after] = await sam.groups();
  assert.equal(after.id, s.id);
  assert.equal(after.person, s.person);
  assert.equal(after.folders[0], ours);
  await fileOn(ours, 'order.txt', 'mushroom and olives\n');
  await fileOn(theirs, 'order.txt', 'mushroom and olives\n');
  await writeFile(join(theirs, 'reply.txt'), 'make that two\n');
  await fileOn(ours, 'reply.txt', 'make that two\n');
  const beforeReopen = menuReads;
  await until(
    'Bo’s original bookmark works after the upgrade, with the same identity',
    async () => {
      const response = await menu.goto(bookmark, limit);
      assert.equal(response.status(), 200);
      assert.deepEqual(await menuBody(menu), first);
      assert.ok(menuReads > beforeReopen, 'the old bookmark reaches the app, not a cached page');
    },
  );
}

// The last release's own `svrngs update`, typed in a Terminal: it puts
// this build in place and execs its `svrngs restart`, which restarts
// svrngs by the login entry (`loginEntry`), once, with no step more.
async function inTerminal(sam) {
  console.error('Update: the last release’s own `svrngs update`, in a Terminal.');
  await rename(waiting, get);
  const said = await sam.cli('update');
  assert.match(said, /svrngs \S+ is running\./, `what \`svrngs update\` said: ${said}`);
  assert.match(
    await sam.said(),
    /^(kickstart -k gui\/\d+\/sh\.svrnme\.svrngs|--user restart svrngs\.service)$/m,
    'svrngs was restarted by its login entry',
  );
  assert.equal(sam.starts(), 2, 'one restart, by the login service');
}

// The home page's Update: a bad archive refused, the same page's retry
// takes the signed one and the tab returns to its home.
async function onTheHomePage({ sam, host, menu, pizza, first, installed }) {
  console.error('Update: a bad archive is refused; the same page offers a retry.');
  const held = await sam.holding();
  if (mode === 'by-hand') assert.match(held, /^\d+$/, 'one svrngs, started by hand, holds it');
  await host.getByRole('link', { name: 'All your groups', exact: true }).click();
  await pizza(host).click();
  const home = host.url();
  const realArchive = join(world, archive);
  await rename(join(waiting, archive), realArchive);
  await writeFile(join(waiting, archive), 'not the signed archive');
  await rename(waiting, get);
  await host.reload();
  await host.getByRole('button', { name: 'Update and restart' }).click();
  await host.getByText(/The update did not finish:/).waitFor();
  const beforeRefusalRead = menuReads;
  assert.equal((await menu.reload()).status(), 200);
  assert.deepEqual(await menuBody(menu), first);
  assert.ok(menuReads > beforeRefusalRead, 'the app still gets requests after the refusal');
  assert.equal(sam.starts(), 1, 'refusal never restarts the working computer');
  assert.equal(await sam.release(), installed, 'refusal leaves the installed release alone');

  console.error(
    'Retry: the signed candidate loads in the same tab and the group and app still work.',
  );
  await rename(realArchive, join(get, archive));
  // `restarted`: the lent program stops across the update and starts again
  // after it, before any request reaches it, so what svrngs knows of it is
  // only the last release's approval.
  if (mode === 'restarted') await stopMenu();
  const reply = host.waitForResponse(
    (r) => r.request().method() === 'POST' && new URL(r.url()).pathname === '/update',
    limit,
  );
  try {
    await Promise.all([
      reply.then((r) => assert.ok(r.ok(), `the signed retry answered ${r.status()}`)),
      host.waitForEvent('load', limit),
      host.getByRole('button', { name: 'Try again' }).click(),
    ]);
  } catch (error) {
    console.error(`After Try again: Sam started ${sam.starts()} time(s)`);
    console.error(await host.locator('body').innerText({ timeout: 1000 }).catch(String));
    sam.assertRunning();
    throw error;
  }
  await host.getByRole('heading', { name: /^(?:group )?Pizza night(?: \(|$)/i }).waitFor();
  if (mode === 'restarted') {
    menuApp.child = await startMenu(menuApp.port);
    assert.ok(menuApp.child, `the menu starts again on ${menuApp.port}`);
  }
  assert.equal(host.url(), home, 'the original browser tab returns to its home');
  // By hand, nothing restarts svrngs: the same process holds the data dir.
  if (mode === 'by-hand')
    assert.equal(
      await sam.holding(),
      held,
      'the svrngs started by hand became the new one by exec',
    );
  else assert.equal(sam.starts(), 2, 'one supervisor restart');
}

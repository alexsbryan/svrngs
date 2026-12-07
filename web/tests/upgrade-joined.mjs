// A friend on the last release joins a group made on this build, and their
// svrngs becomes this build the way the group's line makes it (install.sh:
// svrngs stopped, the new one put in place, the link joined, svrngs
// started, `svrngs open`), with their home page open from before. Each of
// their home pages, the one left open and the one the line opens, must
// show the group and what is lent in it with no reload by hand.
// (crates/svrngs/tests/upgrade/journey.rs
// `a_friend_on_the_last_release_joins_by_the_line_with_no_reload`)
//
//   node web/tests/upgrade-joined.mjs <world> <this build's svrngs> <line | form | update> [chromium | webkit]
//
// `update`: Bo, on this build, joins from the page, then takes `svrngs
// update` in a Terminal from the page the world serves (journey.rs
// `a_home_page_left_open_comes_back_after_svrngs_update`): the new svrngs
// put in place restarts svrngs onto itself, and the page left open must
// show the group again with no reload by hand.
//
// Exit 0 with a JSON line of what each page showed, and when; 1 else.
import { execFile as exec, spawn } from 'node:child_process';
import { closeSync, copyFileSync, openSync, renameSync } from 'node:fs';
import { readFile } from 'node:fs/promises';
import http from 'node:http';
import { join } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import { promisify } from 'node:util';
import { svrngs } from '../../apps/client/svrngs.mjs';
import { arrived, launch } from './page.mjs';
import { HANG_GUARD_MS } from './timing.mjs';

const [world, ours, order = 'line', engine = 'chromium'] = process.argv.slice(2);
const run = promisify(exec);
const live = new Set();
const logs = [];
// A hang guard (timing.mjs): load only makes a page or a restart later.
const limit = { timeout: HANG_GUARD_MS };

async function until(what, read, ms = limit.timeout) {
  const end = Date.now() + ms;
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

function computer(name) {
  const home = join(world, name);
  const dir = join(home, '.svrngs');
  const env = {
    HOME: home,
    SVRNGS_DIR: dir,
    PATH: '/usr/bin:/bin:/usr/sbin:/sbin',
    RUST_LOG: 'home=debug,update=debug,session=debug',
  };
  const program = join(home, 'launcher', 'svrngs');
  const log = join(home, 'node.log');
  logs.push(log);
  const cli = async (...args) => (await run(program, args, { env, ...limit })).stdout.trim();
  let child;
  function start() {
    const fd = openSync(log, 'a');
    child = spawn(program, { env, stdio: ['ignore', fd, fd] });
    closeSync(fd);
    live.add(child);
  }
  // A readiness probe must not restart the process this test just started.
  const client = svrngs(dir);
  const groups = async () => (await client.ask('/v1/groups')).groups;
  start();
  return {
    cli,
    groups,
    // The line's steps: stopped, the new one put in place, started.
    stop: async () => {
      live.delete(child);
      child.kill();
      await new Promise((done) => child.once('close', done));
    },
    put: (exe) => {
      const bin = join(home, '.local/bin');
      copyFileSync(exe, join(bin, 'svrngs.new'));
      renameSync(join(bin, 'svrngs.new'), join(bin, 'svrngs'));
    },
    start,
    // `svrngs update` as a person types it: put in place, it execs its own
    // `svrngs restart`, which asks the svrngs running to stop and starts
    // itself apart from this terminal; what it said.
    update: async () => {
      live.delete(child);
      return (await run(program, ['update'], { env, timeout: 120_000 })).stdout.trim();
    },
    // The svrngs the update started, which no child here holds, asked to stop.
    stopped: () => cli('ask', '/v1/stop', '{}').catch((e) => `not stopped: ${e.message}`),
    open: async (...at) => {
      await until(`${name} is ready`, groups);
      return lastLine(await cli('open', '--print', ...at))
        .split(' ')
        .at(-1);
    },
  };
}

function lastLine(text) {
  return text.split('\n').at(-1);
}

const app = http.createServer((req, res) => {
  res.writeHead(200, { 'content-type': 'text/plain', 'cache-control': 'no-store' });
  res.end(JSON.stringify({ menu: 'Pizza menu', person: req.headers['x-svrngs-person'] }));
});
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
const seen = {};
let stopAfter;
try {
  for (let port = 38100; ; port++) {
    try {
      await new Promise((resolve, reject) => {
        app.once('error', reject);
        app.listen(port, '127.0.0.1', resolve);
      });
      app.removeAllListeners('error');
      break;
    } catch (err) {
      if (err.code !== 'EADDRINUSE' || port >= 38200) throw err;
    }
  }
  const sam = computer('sam');
  const bo = computer('bo');
  const host = await context.newPage();
  const before = await context.newPage();
  context.on('console', (m) => logs.push(`console ${m.type()}: ${m.text()}`));
  for (const [person, page] of [
    [sam, host],
    [bo, before],
  ]) {
    page.setDefaultTimeout(limit.timeout);
    await page.goto(await person.open());
    await arrived(page);
  }
  const loads = new Map();
  context.on('page', () => {});
  for (const page of [before]) page.on('load', () => loads.set(page, (loads.get(page) ?? 0) + 1));

  // Sam, on this build, makes the group and lends the menu first.
  // The previous release's words or this one's, as either draws this first
  // run (#25: a Group badge on each card, the names said to be for good, the
  // look's button renamed).
  const pizza = (page) => page.getByRole('link', { name: /^(?:group )?Pizza night(?: \(|$)/i });
  const menu = (page) => page.getByRole('link', { name: /Sam.s menu/i });
  await host.getByRole('link', { name: 'Make a group', exact: true }).click();
  const make = host.locator('#make');
  await make
    .getByLabel(/^(A name for the group|Group name \(can’t be changed later\)):/)
    .fill('Pizza night');
  await make.getByLabel(/^Your name in it(?: \(can’t be changed later\))?:/).fill('Sam');
  await make.getByRole('button', { name: 'Make a group' }).click();
  await host.getByText(/You made Pizza night/).waitFor();
  await host.getByRole('link', { name: 'This computer', exact: true }).click();
  await host
    .getByRole('button', {
      name: /^(Look for programs running on this computer|Find apps to share|Lend an app|Lend apps)$/,
    })
    .click();
  const row = host.locator('#running details').filter({
    has: host.locator('summary', { hasText: new RegExp(`localhost:${app.address().port}$`) }),
  });
  await row.locator('summary').click();
  await row.getByLabel('Its name:').fill('menu');
  await row.getByLabel('Which program:').fill('menu');
  await row.getByRole('checkbox', { name: 'Pizza night' }).check();
  await row.getByRole('button', { name: 'Lend it to Pizza night' }).click();
  await row.getByRole('button', { name: 'Yes, lend it' }).click();
  await host.getByText('Lent to Pizza night.', { exact: true }).waitFor();
  await host.getByRole('link', { name: 'All your groups', exact: true }).click();
  await pizza(host).click();
  await host.getByRole('button', { name: 'Invite people' }).click();
  const invitation = await copiedBy(
    host,
    host.getByRole('button', { name: 'Copy the link', exact: true }),
  );

  // Bo takes the line: svrngs stopped, this build put in place, the link
  // joined, svrngs started, and the home page opened in a new tab.
  const t0 = Date.now();
  let after;
  if (order === 'line') {
    await bo.stop();
    bo.put(ours);
    await bo.cli('join', invitation, '--no-run', '--as', 'Bo');
    bo.start();
    after = await context.newPage();
    after.on('load', () => loads.set(after, (loads.get(after) ?? 0) + 1));
    after.setDefaultTimeout(limit.timeout);
    await after.goto(await bo.open());
    await arrived(after);
  }
  if (order === 'form' || order === 'update') {
    // Bo joins on the last release, from the home page left open, then
    // its svrngs restarts on this build, as an update does; or, on this
    // build, takes `svrngs update`.
    await before.getByRole('link', { name: 'Join a group', exact: true }).click();
    const joining = before.locator('#join');
    await joining.getByLabel('The link someone sent you:').fill(invitation);
    await joining.getByLabel(/^Your name in it(?: \(can’t be changed later\))?:/).fill('Bo');
    await joining.getByRole('button', { name: 'Join Pizza night as Bo' }).click();
    await before
      .getByText(/You joined Pizza night|Pizza night/)
      .first()
      .waitFor();
    seen.joined = await shows(before, 'the page joined on, on the last release');
    await before.goto(await bo.open());
    await arrived(before);
    // Drawn whole before svrngs stops: a page still loading its modules
    // as it stops is another case (svrn-docs SW_UPDATES_2026-11-29.md).
    await pizza(before).first().waitFor();
    if (order === 'update') {
      stopAfter = bo.stopped;
      seen.updated = await bo.update();
    } else {
      await bo.stop();
      bo.put(ours);
      bo.start();
    }
    await until('Bo is back', bo.groups);
  }
  // What a page shows with no reload by hand, read up to the hang guard: the group
  // listed, then, opened by its link as a person clicks it, the menu.
  async function shows(page, label) {
    const at = Date.now();
    const listed = await until(
      `${label} lists Pizza night`,
      async () => {
        if (!(await pizza(page).count())) throw new Error('not listed');
        return Date.now() - at;
      },
      HANG_GUARD_MS,
    ).catch((e) => `never: ${e.message}`);
    let lent = 'not looked';
    if (await menu(page).count()) lent = 0;
    else if (typeof listed === 'number') {
      await pizza(page).first().click();
      await page.waitForLoadState('load');
      const opened = Date.now();
      lent = await until(
        `${label} shows Sam's menu`,
        async () => {
          if (!(await menu(page).count())) throw new Error('no menu');
          return Date.now() - opened;
        },
        HANG_GUARD_MS,
      ).catch(
        async (e) =>
          `never: ${e.message}; page: ${(await page.locator('body').innerText()).slice(0, 600)}`,
      );
    }
    return { listed, lent, body: (await page.locator('body').innerText()).slice(0, 400) };
  }
  if (after) seen.opened = await shows(after, 'the page the line opened');
  // The tab left open, as a person comes back to it: its window behind
  // the Terminal the line was pasted in, then in front again, which a
  // browser says with a blur and a focus and no visibilitychange (headless,
  // no window covers another, so they are said here as it would say them).
  await before.evaluate(() => {
    window.dispatchEvent(new Event('blur'));
    window.dispatchEvent(new Event('focus'));
  });
  seen.left = await shows(before, 'the page left open');
  // Where it never showed the group, whether a tab shown again would have:
  // recorded, to tell a page that reads nothing from one never asked.
  if (typeof seen.left.listed !== 'number') {
    await before.evaluate(() => document.dispatchEvent(new Event('visibilitychange')));
    seen.shown = await shows(before, 'the page left open, shown again');
  }
  seen.loads = { left: loads.get(before) ?? 0, opened: after ? (loads.get(after) ?? 0) : null };
  seen.since = Date.now() - t0;
} catch (err) {
  seen.error = String(err?.stack ?? err);
} finally {
  for (const log of logs.filter((l) => l.endsWith('.log'))) {
    const recent = (await readFile(log, 'utf8').catch(() => '')).split('\n').slice(-25).join('\n');
    console.error(`${log}:\n${recent}`);
  }
  console.error(
    logs
      .filter((l) => l.startsWith('console'))
      .slice(-60)
      .join('\n'),
  );
  if (stopAfter) console.error(`after the update: ${await stopAfter()}`);
  for (const child of live) child.kill();
  app.closeAllConnections();
  app.close();
  await close();
}
console.log(JSON.stringify(seen));
process.exitCode = seen.error ? 1 : 0;

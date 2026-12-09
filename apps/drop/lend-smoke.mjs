// SPDX-License-Identifier: AGPL-3.0-or-later
// Run against an empty group created just for this smoke, with Playwright.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { once } from 'node:events';
import { mkdir, mkdtemp, readFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { freeChoice } from '../../web/tests/fresh.mjs';
import { launch } from '../../web/tests/page.mjs';
import { serveDrop } from './server.mjs';

const binary = resolve(process.argv[2] ?? 'target/debug/svrngs');
const home = await mkdtemp(join(tmpdir(), 'drop-smoke-'));
const group = 'Drop Smoke';
const env = { ...process.env, HOME: home, SVRNGS_DIR: join(home, '.svrngs') };
const clean = [() => rm(home, { recursive: true, force: true })];
const digest = (bytes) => createHash('sha256').update(bytes).digest('hex');

function run(args) {
  const child = spawn(binary, args, { env, stdio: ['pipe', 'pipe', 'inherit'] });
  child.stdin.end();
  const done = once(child, 'exit');
  clean.push(async () => {
    if (child.kill('SIGTERM')) await done;
  });
  return child;
}

async function said(child, pattern) {
  let output = '';
  const timer = setTimeout(() => child.kill(), 30_000);
  try {
    for await (const text of child.stdout.iterator({ destroyOnReturn: false })) {
      output += text;
      const match = pattern.exec(output);
      if (match) return match[1];
    }
    throw new Error(`svrngs did not announce ${pattern}`);
  } finally {
    clearTimeout(timer);
    child.stdout.resume();
  }
}

async function joined(engine, invite, name, device) {
  const browser = await launch(engine, { device, unopened: true, own: true });
  clean.push(browser.close);
  const page = await browser.context.newPage();
  const diagnostics = [];
  page.on('pageerror', (error) => diagnostics.push(error.message));
  page.on('console', (msg) => {
    if (['error', 'warning'].includes(msg.type())) diagnostics.push(msg.text());
  });
  page.on('requestfailed', (req) =>
    diagnostics.push(`${new URL(req.url()).origin} ${req.failure()?.errorText}`),
  );
  page.on('websocket', (ws) => diagnostics.push(`websocket ${new URL(ws.url()).origin}`));
  page.setDefaultTimeout(20_000);
  try {
    await page.goto(invite);
    await page.locator('#name').fill(name);
    await page.locator('#join button').click();
    await page.getByRole('button', { name: /drop/i }).click();
    await page.getByRole('heading', { name: 'Drop', exact: true }).waitFor();
    return page;
  } catch (error) {
    const status = await page
      .locator('#status')
      .textContent({ timeout: 1_000 })
      .catch(() => '');
    console.error(`${name}: ${status}`, diagnostics);
    throw error;
  }
}

async function post(page, note, filename, mimeType, buffer) {
  await page.getByLabel('Write a note').fill(note);
  await page.getByLabel('Attach a file').setInputFiles({ name: filename, mimeType, buffer });
  await page.getByRole('button', { name: 'Post', exact: true }).click();
  await page.getByText('Posted.', { exact: true }).waitFor();
}

async function download(page, note, author, filename, bytes) {
  const row = page.locator('#posts li').filter({ hasText: note });
  await row.getByText(author, { exact: true }).waitFor();
  const link = row.getByRole('link', { name: new RegExp(`^Download ${filename}`) });
  const [saved] = await Promise.all([page.waitForEvent('download'), link.click()]);
  assert.equal(saved.suggestedFilename(), filename);
  assert.equal(digest(await readFile(await saved.path())), digest(bytes));
  return new URL(await link.getAttribute('href'), page.url()).href;
}

try {
  await mkdir(env.SVRNGS_DIR);
  await freeChoice(env.SVRNGS_DIR);
  const app = await serveDrop({ keep: join(home, 'board'), port: 0 });
  clean.push(() => app.close());
  const host = run(['new', group, '--as', 'Host', '--origin', 'https://group.svrnme.sh/']);
  const invite = await said(host, /(https:\/\/group\.svrnme\.sh\/#\S+)/);
  const share = run(['share', String(app.address().port), '--program', 'drop', '--group', group]);
  share.stdout.resume();
  assert.equal((await once(share, 'exit'))[0], 0, 'the app is lent');

  const laptop = await joined('chromium', invite, 'Laptop');
  const photo = Buffer.from(
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jF1sAAAAASUVORK5CYII=',
    'base64',
  );
  const zip = Buffer.from('504b0506000000000000000000000000000000000000', 'hex');
  let url;
  for (const [engine, device, person] of [
    ['webkit', 'iPhone 15', 'iPhone'],
    ['chromium', 'Pixel 7', 'Android'],
  ]) {
    const phone = await joined(engine, invite, person, device);
    await post(phone, `${person} photo`, 'photo.png', 'image/png', photo);
    url = await download(laptop, `${person} photo`, person, 'photo.png', photo);
    await post(laptop, `ZIP for ${person}`, 'demo.zip', 'application/zip', zip);
    await download(phone, `ZIP for ${person}`, 'Laptop', 'demo.zip', zip);
    console.log(`${person}: byte-exact round trip through the lend`);
  }
  const outsider = await launch('chromium', { unopened: true, own: true });
  clean.push(outsider.close);
  const page = await outsider.context.newPage();
  await page.goto(new URL('/', url).href);
  // The public root is a bootstrap page, not an HTTP error. Without a pass
  // it sends the browser to the group page instead of opening Drop.
  await page.waitForURL((u) => u.hostname === 'group.svrnme.sh' && u.hash.endsWith('&cold'), {
    timeout: 10_000,
  });
  const file = await outsider.context.request.get(url);
  assert.ok(
    !file.headers()['content-disposition']?.startsWith('attachment'),
    'this address has no attachment outside the group',
  );
  assert.notEqual(digest(await file.body()), digest(photo), 'the host does not give out the photo');
  console.log('Unjoined browser: neither the board nor the copied file address answers');
} finally {
  for (const stop of clean.reverse()) await stop();
}

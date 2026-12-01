// SPDX-License-Identifier: AGPL-3.0-or-later
// From repo root: node demo/runs/events-money/2026-11-30/carried.mjs
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { copyFile, mkdir, mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { launch } from '../../../../web/tests/page.mjs';

const home = await mkdtemp(join(tmpdir(), 'events-money-smoke-'));
const name = 'DemoAppsSmoke';
const env = { ...process.env, HOME: home, SVRNGS_DIR: join(home, '.svrngs') };
await mkdir(env.SVRNGS_DIR);
const host = spawn(resolve('target/debug/svrngs'), ['new', name, '--as', 'Fixture host', '--origin', 'https://group.svrnme.sh/'], { env, stdio: ['ignore', 'pipe', 'inherit'] });
const ended = once(host, 'exit');
const browsers = [];
try {
  let invite;
  let transcript = '';
  const timer = setTimeout(() => host.kill(), 25_000);
  try {
    for await (const chunk of host.stdout.iterator({ destroyOnReturn: false })) {
      transcript += chunk;
      invite = transcript.match(/https:\/\/group\.svrnme\.sh\/#\S+/)?.[0];
      if (invite) break;
    }
  } finally {
    clearTimeout(timer);
    host.stdout.resume();
  }
  assert.ok(invite, 'host printed an invite');
  for (const [app, title] of [['events', 'Events'], ['expenses', 'Money']]) {
    const to = join(home, 'svrngs', name, 'apps', title);
    await mkdir(to, { recursive: true });
    for (const file of ['index.html', 'index.js', `${app}.js`]) await copyFile(join('apps', app, file), join(to, file));
    await copyFile('crates/svrngs-node/src/home/look.css', join(to, 'look.css'));
  }
  async function joinAs(engine, who) {
    const browser = await launch(engine, { unopened: true, own: true });
    browsers.push(browser);
    const page = await browser.context.newPage();
    page.setDefaultTimeout(18_000);
    await page.goto(invite);
    await page.locator('#name').fill(who);
    await page.locator('#join button').click();
    await page.getByText(new RegExp(`as ${who}`)).first().waitFor();
    return page;
  }
  async function open(page, title) {
    const bare = page.getByRole('button', { name: title, exact: true });
    const consent = page.getByRole('button', { name: new RegExp(`^(Open|Yes, open) ${title}$`, 'i') });
    await bare.or(consent).first().click();
    await page.getByRole('heading', { name: title, exact: true }).waitFor();
  }
  const sam = await joinAs('chromium', 'Sam');
  const ana = await joinAs('webkit', 'Ana');
  await sam.context().grantPermissions(['clipboard-read', 'clipboard-write']);
  await open(sam, 'Events');
  await sam.locator('#what').fill('Demo night');
  await sam.locator('#when').fill('Friday, 7 pm');
  await sam.locator('#where').fill('Room A');
  await sam.locator('#post').click();
  await sam.getByText('Friday, 7 pm · Room A').waitFor();
  await sam.getByRole('button', { name: 'Share event' }).click();
  await sam.getByText('Event link copied.').waitFor();
  const shared = new URL(await sam.evaluate(() => navigator.clipboard.readText()));
  const target = new URLSearchParams(shared.hash.slice(1)).get('at');
  assert.match(target, /^\/\?event=[a-f0-9]+$/);
  await ana.goto(shared.href);
  await ana.getByText('Friday, 7 pm · Room A').waitFor();
  assert.equal(new URL(ana.url()).search, target.slice(1));
  await ana.getByRole('button', { name: 'I’m coming', exact: true }).click();
  await sam.getByText('Coming: Ana.').waitFor();
  await sam.getByText('Edit time or place', { exact: true }).click();
  await sam.locator('details[data-edit]').getByLabel('Where').fill('Room B');
  await sam.getByRole('button', { name: 'Save changes' }).click();
  await ana.getByText('Friday, 7 pm · Room B').waitFor();
  await ana.getByText('You’re coming.', { exact: true }).waitFor();
  console.log('real carried Events: focused link, signed RSVP, and room edit kept the RSVP');
  for (const page of [sam, ana]) {
    await page.goto(new URL(invite).origin);
    await open(page, 'Money');
  }
  await sam.locator('#what').fill('Pizza');
  await sam.locator('#amount').fill('36');
  await sam.getByLabel('Ana', { exact: true }).check();
  await sam.locator('#add').click();
  await ana.getByRole('button', { name: 'Yes, I was in on Pizza' }).click();
  await ana.getByRole('button', { name: 'Say you paid Sam $18.00' }).click();
  await sam.getByText('Ana paid you $18.00', { exact: false }).waitFor();
  await ana.getByRole('button', { name: 'Undo payment record' }).click();
  await ana.getByText('You owe $18.00.', { exact: true }).waitFor();
  console.log('real carried Money: consent, payment history on another browser, and author undo');
} finally {
  await Promise.all(browsers.map((b) => b.close()));
  if (host.kill('SIGINT')) await ended;
  await rm(home, { recursive: true, force: true });
}

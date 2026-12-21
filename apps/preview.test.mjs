// SPDX-License-Identifier: AGPL-3.0-or-later
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { launch } from '../web/tests/page.mjs';
import { preview } from './preview.mjs';

test('demo night: a shared RSVP survives a room change, then the pizza is split and paid', async () => {
  const server = await preview(0);
  const at = `http://127.0.0.1:${server.address().port}`;
  const laptop = await launch('chromium', { unopened: true });
  const phone = await launch('webkit', { unopened: true });
  try {
    const sam = await laptop.context.newPage();
    const bo = await laptop.context.newPage();
    const ana = await phone.context.newPage();
    for (const page of [sam, ana, bo]) page.setDefaultTimeout(12_000);
    await sam.goto(`${at}/events/sam/`);
    await sam.getByLabel('What').fill('Demo night');
    await sam.getByLabel('Starts').fill('2031-05-02T19:00');
    await sam.getByLabel('Where').fill('Room A');

    // One real refusal at the page boundary must leave the form in place.
    const deny = (route) =>
      route.request().method() === 'POST'
        ? route.fulfill({ status: 503, json: { error: 'Try again in a moment' } })
        : route.continue();
    await sam.route('**/svrngs/acts', deny);
    await sam.getByRole('button', { name: 'Post it to your group' }).click();
    await sam.getByText('That isn’t saved: Try again in a moment.').waitFor();
    assert.equal(await sam.getByLabel('Where').inputValue(), 'Room A');
    await sam.unroute('**/svrngs/acts', deny);
    await sam.getByRole('button', { name: 'Post it to your group' }).click();
    await sam.getByRole('heading', { name: 'Demo night' }).waitFor();

    await laptop.context.grantPermissions(['clipboard-read', 'clipboard-write']);
    await sam.getByRole('button', { name: 'Share event' }).click();
    await sam.getByText('Event link copied.').waitFor();
    const link = new URL(await sam.evaluate(() => navigator.clipboard.readText()));
    assert.equal(link.pathname, '/events/ana/');
    assert.ok(link.searchParams.get('event'));
    await ana.goto(link.href);
    await ana.getByRole('link', { name: 'Room A' }).waitFor();
    await ana.getByRole('button', { name: 'I’m coming', exact: true }).click();
    await sam.getByText('Coming: Ana.').waitFor();
    await sam.getByText('Edit event', { exact: true }).click();
    await sam.locator('details[data-edit]').getByLabel('Where').fill('Room B');
    await sam.getByRole('button', { name: 'Save changes' }).click();
    await ana.getByRole('link', { name: 'Room B' }).waitFor();
    await ana.getByText('You’re coming.', { exact: true }).waitFor();

    await Promise.all([
      sam.goto(`${at}/expenses/sam/`),
      ana.goto(`${at}/expenses/ana/`),
      bo.goto(`${at}/expenses/bo/`),
    ]);
    await sam.getByLabel('What it was for').fill('Pizza');
    await sam.getByLabel('How much').fill('54');
    await sam.getByLabel('Ana', { exact: true }).check();
    await sam.getByLabel('Bo', { exact: true }).check();

    // A successful POST and a failed read are different outcomes.
    let saved = false;
    const loseRead = async (route) => {
      if (route.request().method() === 'POST') {
        const response = await route.fetch();
        saved = response.ok();
        return route.fulfill({ response });
      }
      return saved ? route.abort() : route.continue();
    };
    await sam.route('**/svrngs/acts', loseRead);
    await sam.getByRole('button', { name: 'Add it, paid by you' }).click();
    await sam.getByText('Money can’t be read just now', { exact: false }).waitFor();
    await sam.getByText('Saved.', { exact: true }).waitFor();
    await sam.unroute('**/svrngs/acts', loseRead);
    await sam.getByText('Waiting for Ana, Bo. Only confirmed shares count above.').waitFor();

    await ana.getByRole('heading', { name: 'Needs your answer' }).waitFor();
    await ana
      .getByText('Estimated share if everyone confirms: $18.00.', { exact: false })
      .waitFor();
    await ana.getByText('Confirming puts $27.00 on your balance now.', { exact: false }).waitFor();
    await ana.getByRole('button', { name: 'Yes, I was in on Pizza' }).click();
    await ana.getByText('You owe $27.00.', { exact: true }).waitFor();
    await bo.getByRole('button', { name: 'Yes, I was in on Pizza' }).click();
    await ana.getByText('You owe $18.00.', { exact: true }).waitFor();
    await sam.getByText('You’re owed $36.00.', { exact: true }).waitFor();
    await ana.getByRole('button', { name: 'Say you paid Sam $18.00' }).click();
    await ana.getByText('You’re square with everyone.', { exact: true }).waitFor();
    await bo.getByRole('heading', { name: 'Payments recorded' }).waitFor();
    assert.equal(await bo.getByRole('button', { name: 'Undo payment record' }).count(), 0);
    await ana.getByRole('button', { name: 'Undo payment record' }).click();
    await ana.getByText('You owe $18.00.', { exact: true }).waitFor();
    await sam.getByText('You’re owed $36.00.', { exact: true }).waitFor();
  } finally {
    await Promise.all([laptop.close(), phone.close()]);
    await new Promise((done) => server.close(done));
  }
});

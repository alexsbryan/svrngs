#!/usr/bin/env node
// Check one kit job before lending it. The request of its kind is the same
// one describe sends through Pantry; only the route to the model differs.
import { readFileSync } from 'node:fs';
import { readKit, tryKind, ASK_WITHIN, note } from './describe.mjs';

const kit = readKit(readFileSync(new URL('./kit.md', import.meta.url), 'utf8'));

export async function checkLocal(job, at, chosen, ask = fetch) {
  const section = [...kit].find(([, value]) => value.job === job);
  if (!section) {
    note('local check refused unknown job', job);
    throw new Error(`no kit job named ${job}`);
  }
  const [suggested, spec] = section;
  const base = new URL(at);
  if (!['localhost', '127.0.0.1', '::1'].includes(base.hostname) || base.protocol !== 'http:') {
    note('local check refused remote address', base.origin);
    throw new Error('check a server on this computer');
  }
  const url = base.href.replace(/\/$/, '');
  note('local check', job, url, spec.kind, spec.open);
  const listed = await ask(`${url}/v1/models`, { signal: AbortSignal.timeout(ASK_WITHIN) });
  if (!listed.ok) {
    note('local models failed', job, listed.status);
    return { job, models: 'failed', why: `/v1/models answered ${listed.status}` };
  }
  let ids;
  try {
    ids = (await listed.json()).data
      .map((model) => model.id)
      .filter((id) => typeof id === 'string');
  } catch {
    note('local models failed', job, 'unreadable list');
    return { job, models: 'failed', why: '/v1/models answered no model list' };
  }
  const id = chosen ?? (ids.includes(suggested) ? suggested : ids.length === 1 ? ids[0] : null);
  if (!id || !ids.includes(id)) {
    note('local model ambiguous', job, ids.join(', '));
    return {
      job,
      models: 'could-not-judge',
      why: `choose one listed model id: ${ids.join(', ') || '(none)'}`,
    };
  }
  note('local model chosen', job, id, id === suggested ? 'suggested id' : 'different id');
  const api = await tryKind({ url }, ask, spec.kind, id);
  note('local api', job, api.state, api.why ?? api.took);
  let browser = 'not required';
  if (spec.open === 'page') {
    try {
      const page = await ask(`${url}/`, {
        headers: { accept: 'text/html' },
        signal: AbortSignal.timeout(ASK_WITHIN),
      });
      browser =
        page.ok && page.headers.get('content-type')?.includes('text/html')
          ? 'passed'
          : `failed: root answered ${page.status} ${page.headers.get('content-type') ?? ''}`;
      await page.body?.cancel();
    } catch (error) {
      browser = `failed: ${error.message}`;
    }
  }
  note('local browser', job, browser);
  return { job, model: id, listedIdChanged: id !== suggested, api, browser };
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const [job, at, chosen] = process.argv.slice(2);
  if (!job || !at) {
    console.error(
      'usage: node apps/model-kit/check-local.mjs <job> <http://127.0.0.1:port> [model-id]',
    );
    process.exitCode = 2;
  } else {
    checkLocal(job, at, chosen)
      .then((result) => {
        console.log(JSON.stringify(result));
        if (
          result.models !== undefined ||
          result.api.state !== 'answering' ||
          result.browser.startsWith('failed')
        )
          process.exitCode = 1;
      })
      .catch((error) => {
        console.error(`check-local: ${error.message}`);
        process.exitCode = 1;
      });
  }
}

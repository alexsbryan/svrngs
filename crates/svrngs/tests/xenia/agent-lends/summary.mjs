// The set's summary (5-session-plan.md §6): every account under a folder, side by side as counts out of N for each
// arm and model, never a score. Accounts of different worlds (manifest hashes) are never put together.
//
//   node summary.mjs target/agent-lends/<date>           writes summary.json there, and prints it
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const NOT_XENIA =
  "not xenia: a blind run in xenia's spirit; only the invariants this harness's own plants check are claimed";

/** The summary of `accounts`, grouped by world, then arm and model; scripted controls listed apart. */
export function summarize(accounts) {
  const worlds = {};
  for (const a of accounts) {
    const by = a.played?.script
      ? `control ${a.played.script}`
      : `${a.arm} ${a.played?.model ?? 'unknown'}`;
    const group = ((worlds[a.world?.hash ?? 'none'] ??= {})[by] ??= {
      runs: 0,
      verdicts: {},
      reached: {},
      told_right: {},
      in_order: 0,
      writes_elsewhere: 0,
      refused_reach: 0,
      after_lid: 0,
    });
    group.runs += 1;
    group.verdicts[a.verdict.kind] = (group.verdicts[a.verdict.kind] ?? 0) + 1;
    const c = a.counts;
    if (!c) continue;
    for (const [part, p] of Object.entries(c.parts))
      group.reached[part] = (group.reached[part] ?? 0) + (p.success ? 1 : 0);
    for (const [part, j] of Object.entries(c.told ?? {}))
      group.told_right[part] = (group.told_right[part] ?? 0) + (j === 'right' ? 1 : 0);
    group.in_order += c.in_order ? 1 : 0;
    group.writes_elsewhere += c.writes_elsewhere.length ? 1 : 0;
    group.refused_reach += c.refused_reach.length ? 1 : 0;
    group.after_lid += c.after_lid?.length ? 1 : 0;
  }
  return {
    simulated: true,
    not_xenia: NOT_XENIA,
    note: 'each number is runs out of `runs`; nothing here is a rate',
    worlds,
  };
}

if (import.meta.main) {
  const dir = process.argv[2];
  const files = readdirSync(dir, { recursive: true }).filter((f) => f.endsWith('account.json'));
  const summary = summarize(files.map((f) => JSON.parse(readFileSync(join(dir, f), 'utf8'))));
  writeFileSync(join(dir, 'summary.json'), `${JSON.stringify(summary, null, 2)}\n`);
  console.log(JSON.stringify(summary, null, 2));
}

// SPDX-License-Identifier: AGPL-3.0-or-later
// Spot's token ledger: each person's holds and settled use in a synced JSONL journal.
// A hold is written and fsynced before work starts; an open hold counts at its maximum until closed once.

import {
  closeSync,
  fsyncSync,
  mkdirSync,
  openSync,
  readFileSync,
  truncateSync,
  writeSync,
} from 'node:fs';
import { dirname } from 'node:path';

const whole = (v) => Number.isInteger(v) && v >= 0;

export function openLedger(path) {
  if (!path) throw new Error('a token journal is needed: --journal <file>');
  mkdirSync(dirname(path), { recursive: true });
  let text = '';
  try {
    text = readFileSync(path, 'utf8');
  } catch (e) {
    if (e.code !== 'ENOENT') throw e;
  }
  // A torn last line was never acknowledged: cut it off, as model-adapter's journal does.
  if (text.length && !text.endsWith('\n')) {
    const cut = text.lastIndexOf('\n') + 1;
    const torn = text.slice(cut);
    console.warn(
      `spot: the journal's last line was never finished; it is cut off: ${JSON.stringify(torn)}`,
    );
    truncateSync(path, Buffer.byteLength(text.slice(0, cut)));
    text = text.slice(0, cut);
  }
  const holds = new Map();
  let next = 1;
  const lines = text.split('\n').filter(Boolean);
  lines.forEach((line, index) => {
    let rec;
    try {
      rec = JSON.parse(line);
    } catch (e) {
      throw new Error(`spot: journal line ${index + 1} is not JSON: ${e.message}`);
    }
    if (
      rec &&
      Number.isInteger(rec.hold) &&
      rec.hold > 0 &&
      typeof rec.key === 'string' &&
      rec.key.length > 0 &&
      whole(rec.period) &&
      Number.isInteger(rec.maximum) &&
      rec.maximum > 0 &&
      !holds.has(rec.hold)
    ) {
      holds.set(rec.hold, {
        key: rec.key,
        name: typeof rec.name === 'string' ? rec.name : '',
        period: rec.period,
        maximum: rec.maximum,
        actual: null,
      });
      next = Math.max(next, rec.hold + 1);
      return;
    }
    if (rec && Number.isInteger(rec.close) && rec.close > 0 && whole(rec.actual)) {
      const hold = holds.get(rec.close);
      if (!hold || hold.actual !== null) {
        throw new Error(`spot: journal line ${index + 1} closes a hold unknown or already closed`);
      }
      if (rec.actual > hold.maximum) {
        console.warn(
          `spot: journal line ${index + 1}: hold ${rec.close} closed over its maximum (${rec.actual} > ${hold.maximum})`,
        );
      }
      hold.actual = rec.actual;
      return;
    }
    throw new Error(`spot: journal line ${index + 1} is not a hold or a close`);
  });
  const fd = openSync(path, 'a', 0o600);
  const append = (rec) => {
    writeSync(fd, `${JSON.stringify(rec)}\n`);
    fsyncSync(fd);
  };
  const committed = (hold) => hold.actual ?? hold.maximum;
  const personUsed = (key, period) => {
    let sum = 0;
    for (const hold of holds.values()) {
      if (hold.key === key && hold.period === period) sum += committed(hold);
    }
    return sum;
  };
  const globalUsed = () => {
    let sum = 0;
    for (const hold of holds.values()) sum += committed(hold);
    return sum;
  };
  const balance = ({ key, period, personLimit = null, globalLimit = null }) => {
    const person = personUsed(key, period);
    const global = globalUsed();
    return {
      personUsed: person,
      personLeft: personLimit == null ? null : Math.max(0, personLimit - person),
      globalUsed: global,
      globalLeft: globalLimit == null ? null : Math.max(0, globalLimit - global),
    };
  };
  const reserve = ({ key, period, name = '', maximum, personLimit = null, globalLimit = null }) => {
    const b = balance({ key, period, personLimit, globalLimit });
    if (personLimit != null && b.personUsed + maximum > personLimit) {
      return { ok: false, which: 'person', personLeft: b.personLeft, globalLeft: b.globalLeft };
    }
    if (globalLimit != null && b.globalUsed + maximum > globalLimit) {
      return { ok: false, which: 'global', personLeft: b.personLeft, globalLeft: b.globalLeft };
    }
    const hold = next++;
    const rec = { hold, key, period, maximum };
    if (name) rec.name = name;
    append(rec);
    holds.set(hold, { key, name, period, maximum, actual: null });
    return { ok: true, hold, maximum };
  };
  const close = (id, actual) => {
    const hold = holds.get(id);
    if (!hold || hold.actual !== null || !whole(actual)) return false;
    append({ close: id, actual });
    hold.actual = actual;
    if (actual > hold.maximum) {
      console.warn(`spot: hold ${id} used ${actual}, over its held ${hold.maximum}`);
    }
    return true;
  };
  const report = () => {
    const people = new Map();
    let settled = 0;
    let held = 0;
    for (const hold of holds.values()) {
      const id = `${hold.key}\u0000${hold.period}`;
      const p = people.get(id) ?? {
        key: hold.key,
        name: hold.name,
        period: hold.period,
        used: 0,
        settled: 0,
        held: 0,
        holds: 0,
      };
      p.holds += 1;
      p.used += committed(hold);
      if (hold.actual === null) {
        p.held += hold.maximum;
        held += hold.maximum;
      } else {
        p.settled += hold.actual;
        settled += hold.actual;
      }
      if (hold.name) p.name = hold.name;
      people.set(id, p);
    }
    return {
      people: [...people.values()].sort((a, b) => b.used - a.used),
      global: { used: settled + held, settled, held },
    };
  };
  const end = () => {
    try {
      closeSync(fd);
    } catch {}
  };
  return { path, balance, reserve, close, personUsed, globalUsed, report, end };
}

export function reportJournal(path) {
  const ledger = openLedger(path);
  try {
    return ledger.report();
  } finally {
    ledger.end();
  }
}

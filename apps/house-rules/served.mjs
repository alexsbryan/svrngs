// svrngs's `svrngs/acts` answer as a carried page reads it (crates/svrngs-node/src/carried.rs `acts`), for House
// rules' tests in Node and in browsers alike: each answer, span and entry held to what the app contract says svrngs
// always sends (contract/svrngs.json `Acts`, `Span`, `Entry`), so no test's stand-in drifts from svrngs.
import { readFileSync } from 'node:fs';

const SCHEMAS = JSON.parse(
  readFileSync(new URL('../../contract/svrngs.json', import.meta.url), 'utf8'),
).components.schemas;

/** `value`, holding every field the contract's `name` requires: what svrngs always sends. */
export function held(name, value) {
  const missing = SCHEMAS[name].required.filter((field) => !(field in value));
  if (missing.length)
    throw new Error(`${name} lacks ${missing.join(', ')}, which svrngs always sends`);
  return value;
}

/** A person's first key, as these tests name it. */
export const key = (person) => `${person}-id`;

/** The people who founded the group, each standing since, by name and first key. */
export const founders = (...people) =>
  people.map((person) =>
    held('Span', { person, joined: null, left: null, person_key: key(person) }),
  );

/** What `svrngs/acts` answers `you`: the group, its people and their time in it, and the app's entries. */
export const acts = (you, spans, ops) =>
  held('Acts', {
    you,
    you_key: key(you),
    group: 'house1',
    page: null,
    link: null,
    people: spans.filter((s) => s.left == null).map((s) => s.person),
    spans: spans.map((s) => held('Span', s)),
    ops: ops.map((o) => held('Entry', o)),
  });

/** An entry `computer` signs for `person`, the next in its order, timed after every entry held, as svrngs times a
 * new one (crates/svrngs-core/src/command.rs:243-250). */
export function written(ops, computer, person, payload) {
  const actor = `${computer}-device`;
  return held('Entry', {
    id: `op${ops.length + 1}`,
    actor,
    seq: ops.filter((o) => o.actor === actor).length + 1,
    ts_unix: Math.max(Math.floor(Date.now() / 1000), (ops.at(-1)?.ts_unix ?? 0) + 1),
    person: computer,
    person_key: key(computer),
    on_behalf_of: person,
    voided: false,
    payload,
  });
}

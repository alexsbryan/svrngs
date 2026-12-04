// SPDX-License-Identifier: AGPL-3.0-or-later
// What people call a group and a lend. The feed names a group by its id, and
// a lend this computer asks by its label, the long word in the lend's
// address here: neither is a word a person knows, so neither is ever shown.
// svrngs tells a program of this computer's the names, and they are kept
// here apart from the feed's lines, as the page's own knowledge. No I/O here.

/** The names known before any are learned: of each group by its id, of each lend by its label. */
export const none = () => ({ groups: new Map(), lends: new Map() });

/** Where the names learned beside a file of the feed are kept. */
export const beside = (path) => `${path}.names.json`;

const LOCALHOST = '.localhost';

/**
 * The label in a lend's address on this computer, `http://<label>.localhost:<port>/`
 * (crates/svrngs-node/src/origin.rs `origin`), or null for an address not of that shape.
 */
export function label(origin) {
  let host;
  try {
    host = new URL(origin).hostname;
  } catch {
    return null;
  }
  return host.endsWith(LOCALHOST) && host.length > LOCALHOST.length
    ? host.slice(0, -LOCALHOST.length)
    : null;
}

const named = (name) => typeof name === 'string' && name !== '';

/** The id of each group in svrngs's answer to `/v1/groups`, to ask what each one's people lend. */
export function ids(groups) {
  if (!Array.isArray(groups?.groups))
    throw new Error("svrngs's answer to /v1/groups has no list of groups");
  return groups.groups.map((group) => group?.id).filter(named);
}

/**
 * The names in svrngs's two answers: `/v1/groups`, each group's id and name,
 * and `/v1/lends/each`, by group id what its people lend, each lend's name
 * and its address here. A group with no name known to svrngs, a lend with no
 * address here, and a group svrngs answers no lends for add no name.
 */
export function learned(groups, lends) {
  if (lends === null || typeof lends !== 'object' || Array.isArray(lends))
    throw new Error("svrngs's answer to /v1/lends/each is not an answer for each group");
  const names = none();
  for (const id of ids(groups)) {
    const { name } = groups.groups.find((group) => group?.id === id);
    if (named(name)) names.groups.set(id, name);
  }
  for (const told of Object.values(lends)) {
    if (!Array.isArray(told?.lent)) continue;
    for (const lend of told.lent) {
      const at = label(lend?.origin);
      if (at !== null && named(lend.name)) names.lends.set(at, lend.name);
    }
  }
  return names;
}

/** `names` with `more` over them, and whether that changed anything. */
export function merged(names, more) {
  const next = { groups: new Map(names.groups), lends: new Map(names.lends) };
  let changed = false;
  for (const kind of ['groups', 'lends'])
    for (const [key, name] of more[kind]) {
      changed ||= next[kind].get(key) !== name;
      next[kind].set(key, name);
    }
  return { names: next, changed };
}

/**
 * What an ask names that has no name known: its group's id, and of an ask
 * this computer sent, its lend's label. An ask of this computer says the
 * lend's own name.
 */
export function unknown(names, ask) {
  const keys = [];
  if (ask.group !== undefined && !names.groups.has(ask.group)) keys.push(`group ${ask.group}`);
  if (ask.direction === 'you-asked' && !names.lends.has(ask.lend)) keys.push(`lend ${ask.lend}`);
  return keys;
}

/** The names as the text of their file. */
export function written(names) {
  const kept = { groups: Object.fromEntries(names.groups), lends: Object.fromEntries(names.lends) };
  return `${JSON.stringify(kept, null, 2)}\n`;
}

/** The names in the text of their file, or an error that says what in it is not names. */
export function read(text) {
  let kept;
  try {
    kept = JSON.parse(text);
  } catch {
    throw new Error('it is not JSON');
  }
  const map = (kind) => {
    const held = kept?.[kind];
    if (held === null || typeof held !== 'object' || Array.isArray(held))
      throw new Error(
        `it has no "${kind}", each name by its ${kind === 'groups' ? 'id' : 'label'}`,
      );
    for (const [key, name] of Object.entries(held))
      if (!named(name)) throw new Error(`in "${kind}", "${key}" is not a name`);
    return new Map(Object.entries(held));
  };
  return { groups: map('groups'), lends: map('lends') };
}

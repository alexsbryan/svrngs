// Made by `cargo xtask contract` from contract/svrngs.yaml 0.1: edit that, never this.

export const HEADER = Object.freeze({
  PREFIX: 'x-svrngs-',
  PERSON: 'x-svrngs-person',
  KEY: 'x-svrngs-key',
  DEVICE: 'x-svrngs-device',
  USER: 'x-svrngs-user',
  APP: 'x-svrngs-app',
  LABEL: 'x-svrngs-label',
  PAGES: 'x-svrngs-pages',
  DECLARED_SHARE_BPS: 'x-svrngs-declared-share-bps',
  VOUCHED: 'x-svrngs-vouched',
  ASK: 'x-svrngs-ask',
  REFUSED: 'x-svrngs-refused',
  APPEND: 'x-svrngs-append',
  HOLDER: 'x-svrngs-holder',
});

export const ROUTE = Object.freeze({
  LEND_HEAD: '/svrngs-lend',
  LEND: '/svrngs-lend/{label}/{path}',
  READS: '/svrngs-reads',
  READS_STOP_HEAD: '/svrngs-reads',
  READS_STOP_TAIL: '/svrngs-stop',
  READS_STOP: '/svrngs-reads/{label}/svrngs-stop',
  TO: '/svrngs-to',
  ACTS: '/svrngs/acts',
  SQL: '/svrngs/sql',
  ACTIVITY: '/v1/activity',
  GROUPS: '/v1/groups',
  LENDS: '/v1/lends',
  LENDS_EACH: '/v1/lends/each',
  RAIL_APPEND: '/v1/rail/append',
  RAIL_LOG: '/v1/rail/log',
  RAIL_PEOPLE: '/v1/rail/people',
  SOURCE: '/v1/source',
});

export const LEND_INERT = Object.freeze({
  'cache-control': 'no-store',
  'content-security-policy': 'sandbox',
  'x-content-type-options': 'nosniff',
});

export const LEND_DATA = Object.freeze([
  'application/json',
  'image/jpeg',
  'image/png',
  'image/webp',
  'text/plain',
]);

export const STATUS = Object.freeze({
  away: 502,
  pass: 403,
  unvouched: 403,
  closed: 403,
  unlent: 404,
  path: 400,
  full: 503,
  fault: 500,
  unasked: 403,
  stopped: 403,
  removed: 403,
  ended: 403,
  limit: 429,
  share: 429,
  using: 503,
  kept: 403,
  gone: 410,
  unproven: 401,
  room: 507,
});

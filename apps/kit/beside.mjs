// SPDX-License-Identifier: AGPL-3.0-or-later
// For an app's page run in Node by a test: its `./kit.js` is this folder's, as the shelf brings it beside the app.
// A test registers it before it imports the page: `register('<path to>/apps/kit/beside.mjs', import.meta.url)`.
export async function resolve(specifier, context, next) {
  const beside = specifier === './kit.js' && context.parentURL?.includes('/apps/');
  return next(beside ? new URL('kit.js', import.meta.url).href : specifier, context);
}

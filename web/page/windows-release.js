// SPDX-License-Identifier: AGPL-3.0-or-later
// A site without a Windows release has no setup command. Release staging
// supplies the public download and checksum for the exact build.
/** @type {string | null} */
export const windowsRelease = null;

/** @import { State } from './page.js?v=__VERSION__' */
export const windowsSetup = (/** @type {State} */ state) =>
  state.windows === true && Boolean(state.windowsRelease);

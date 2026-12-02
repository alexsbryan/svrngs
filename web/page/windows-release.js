// SPDX-License-Identifier: AGPL-3.0-or-later
// An unsigned site build has no Windows setup command. The release build
// replaces null with the exact signed payload and its public download.
/** @type {string | null} */
export const windowsRelease = null;

/** @import { State } from './page.js?v=__VERSION__' */
export const windowsSetup = (/** @type {State} */ state) =>
  state.windows === true && Boolean(state.windowsRelease);

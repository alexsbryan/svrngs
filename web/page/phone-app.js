// SPDX-License-Identifier: AGPL-3.0-or-later
// #phone: on Android, while the name is asked, one line offering svrngs's
// app, which opens what the group lends in the phone's other apps, as a
// browser can't. The page host serves it (scripts/release.sh puts it in
// get/), and the app takes this link by svrngs's own scheme (svrngs-core
// link.rs, `svrngs://join/`), so joining there asks only the name.
import { html } from '../ui/view.js?v=__VERSION__';
/** @import { Props } from './page.js?v=__VERSION__' */

export const APK = 'https://group.svrnme.sh/get/svrngs-android.apk';

/** @param {Props} props */
export function PhoneApp({ s: state }) {
  const token = state.joining?.token;
  const shown = Boolean(state.android && token && ['naming', 'taken'].includes(state.at.join));
  return html`
    <section id="phone" hidden=${!shown}>
      ${
        shown &&
        html`<p>To open ${state.joining?.group?.name} in your other apps, <a href=${APK}>get the Android app</a>, allow the install, then <a href=${`svrngs://join/${token}`}>open this link in it</a>.</p>`
      }
    </section>
  `;
}

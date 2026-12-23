// SPDX-License-Identifier: AGPL-3.0-or-later
// "Make a group" on the home page: the group's name and the person's, and
// Make a group (make.js MAKE). The machine is the form's own (ui/view.js
// `useMachine`), so HOME's step never sees it. This file, not make.js,
// names the place: the form imports make.js, so make.js cannot import it
// back (`import/no-cycle`), and the law reads MAKE from make.js.
import { html, useMachine } from '../ui/view.js?v=__VERSION__';
import { Act, Field } from '../ui/parts.js?v=__VERSION__';
import { FIRST, MAKE } from './make.js?v=__VERSION__';
/** @import { Drawn } from '../ui/view.js?v=__VERSION__' */
/** @import { PlaceProps } from './home-reading.js?v=__VERSION__' */

// Each label says the name is for good, as nothing renames a group or a
// person in it (the operator, 2026-12-04; join-form.js says it too), inside
// the label, read with its field.
/** @param {PlaceProps} props */
function MakeForm({ home }) {
  const [state, send] = useMachine('MAKE', MAKE(home), FIRST);
  const doing = { state: state.at.make === 'making' ? 'busy' : 'idle', said: state.said };
  return html`
    <section id="make">
      <h2>Make a group</h2>
      <p>
        <${Field} name="name" words="Group name (can’t be changed later): " value=${state.name} send=${send} />
        <${Field} name="person" words="Your name in it (can’t be changed later): " value=${state.person} send=${send} />
        <${Act} words="Make a group" doing=${doing} on=${{ type: 'make' }} send=${send} />
      </p>
      <p>${state.before}</p>
    </section>
  `;
}

/** @type {{ make: (props: PlaceProps) => Drawn }} */
export const view = { make: MakeForm };

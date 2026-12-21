// SPDX-License-Identifier: AGPL-3.0-or-later
// "Bring things to the table", both pages': the shelf, svrngs's own apps
// as `shelf` lists them, each not on group `g`'s table yet unticked, and
// under them the apps its person's other groups carry, as the page gives
// them (`copies`), and one button bringing the ticked ones by the page's
// `bring(g, ticks)`, which answers each `{app, already}`; what happened
// said beside the button, where it is looked for, not over the words above
// the boxes. Folded as "Bring more to <group>" for someone who has just `joined`. Its
// machine, SHELF, is the part's own (ui/view.js `useMachine`), its trace
// `SHELF:`. While it brings, the button and the boxes are held, "Bringing…"
// said beside it, and a second bring is refused; then what it brought is
// offered no more, and the page's `after()` reads the group again, so it
// is said in the group already from the group's own answer, never a reload.
// The group lists an app brought once its folder has placed the files in
// its record (carried.rs `carried`), a moment after the bring is answered,
// so each read that does not list it yet is followed by another, a second,
// then two, four and eight on, at the edge, and then no more (`listed`).
import { html, useEffect, useMachine } from './view.js?v=__VERSION__';
import { assertNever, go, no } from './machine.js?v=__VERSION__';
import { Act, Fold, Tick } from './parts.js?v=__VERSION__';
import { list, spoken } from '../question.js?v=__VERSION__';
/** @import { Machine, Store } from './machine.js?v=__VERSION__' */
/** @import { Drawn, Targeted } from './view.js?v=__VERSION__' */
/** @import { Shelved } from '../question.js?v=__VERSION__' */

/**
 * A group as the shelf reads it: its id, and its name, `null` when this
 * computer cannot read it. A page gives its own group, which the shelf
 * gives back to the page's `bring`.
 * @typedef {{ id: string, name: string | null }} ShelfGroup
 */

/**
 * A lend as the shelf reads it: the group carrying it, if any, and its kind.
 * @typedef {{ group?: string | null, kind: string }} ShelfLent
 */

/**
 * An app to tick: the shelf's by its name, or one another group of the
 * person's carries, which says what it is `called`, and is posted as `tick`,
 * `<that group's id>/<its name>` (carried.rs `Ticks`).
 * @typedef {Shelved & { called?: string, tick?: string }} Offered
 */

/**
 * /shelf's answer for each app brought: whether it was in the group already.
 * @typedef {{ app: string, already: boolean }} Brought
 */

/**
 * SHELF's state: where its bring is; the apps ticked, as each is posted,
 * and those brought, by kind; whether its fold is open; what its bring
 * said; the group's name, as the bring under way names it; and how often
 * the group was read again without naming all it brought.
 * @typedef {object} ShelfState
 * @property {{ bring: 'idle' | 'bringing' | 'brought' | 'refused' }} at
 * @property {Record<string, number>} [asked]
 * @property {string[]} ticked
 * @property {string[]} brought
 * @property {boolean} open
 * @property {string} said
 * @property {string} [name]
 * @property {number} [tries]
 */

/**
 * The messages SHELF takes: a box ticked or not; its fold; a bring to the
 * group `g`; its answers, or why none; the group read again; and what that
 * read does not list yet.
 * @template {ShelfGroup} G
 * @typedef {{ type: 'tick', app: string, on: boolean }
 *   | { type: 'fold', fold: 'shelf', open: boolean }
 *   | { type: 'bring', g: G, name: string, apps: string[] }
 *   | { type: 'brought', answers: Brought[], why: string }
 *   | { type: 'told', why: string }
 *   | { type: 'listed', missing: string[], why: string }
 *   | { type: 'unbrought', why: string }} ShelfMessage
 */

/**
 * The effects SHELF's step answers: the apps brought to `g`, and the group
 * read again `ms` on.
 * @template {ShelfGroup} G
 * @typedef {{ run: 'bring', g: G, apps: string[], failed: 'unbrought' }
 *   | { run: 'after', ms: number, failed: 'told' }} ShelfEffect
 */

/** @param {string} name */
const done = (name) => (/** @type {Brought} */ answer) =>
  answer.already
    ? `${spoken(answer.app)} is already in ${name}.`
    : `You brought ${spoken(answer.app)} to ${name}: everyone in it can open it in a few seconds.`;
const BUSY = 'a bring is under way, and is answered first';
const TRIES = 4;
const UNLISTED = `not listed after ${TRIES} reads again; the next read says it`;
// Whether `app` is on `group`'s table, as its read `lent` says.
/**
 * @param {ShelfGroup} group
 * @param {ShelfLent[]} lent
 */
const on = (group, lent) => (/** @type {string} */ app) =>
  lent.some((lend) => lend.group === group.id && lend.kind === app);
/**
 * The shelf's machine, bringing by the page's `bring` and reading the
 * group again by its `after`.
 * @template {ShelfGroup} G
 * @param {(g: G, apps: string[]) => Promise<Brought[]>} bring
 * @param {() => void} after
 * @returns {Machine<ShelfState, ShelfMessage<G>, ShelfEffect<G>>}
 */
export const SHELF = (bring, after) => ({
  states: { bring: ['idle', 'bringing', 'brought', 'refused'] },
  step: (state, message) => {
    switch (message.type) {
      case 'tick': {
        if (state.at.bring === 'bringing') return no(state, BUSY);
        const ticked = message.on
          ? [...state.ticked, message.app]
          : state.ticked.filter((app) => app !== message.app);
        return go(state, {}, { ticked });
      }
      case 'fold':
        return go(state, {}, { open: message.open });
      case 'bring':
        if (state.at.bring === 'bringing') return no(state, BUSY);
        return go(
          state,
          { bring: 'bringing' },
          { name: message.name },
          { run: 'bring', g: message.g, apps: message.apps, failed: 'unbrought' },
        );
      case 'brought': {
        const apps = message.answers.map((answer) => answer.app);
        // `name` is the bring's, which this answers.
        const answered = message.answers.map(done(/** @type {string} */ (state.name)));
        return go(
          state,
          { bring: 'brought' },
          {
            said: answered.join(' ') || 'Tick something to bring first.',
            brought: [...state.brought, ...apps],
            // Another group's is ticked under that group's id.
            ticked: state.ticked.filter((app) => !apps.includes(app.replace(/.*\//, ''))),
            tries: 0,
          },
          { run: 'after', ms: 0, failed: 'told' },
        );
      }
      case 'told':
        return go(state, {});
      case 'listed': {
        // `brought` sets `tries` to 0, and it is the one way to `brought`.
        const tries = /** @type {number} */ (state.tries);
        if (!message.missing.length || state.at.bring !== 'brought') return go(state, {});
        if (tries >= TRIES) return no(state, `${message.why} ${UNLISTED}`);
        return go(
          state,
          {},
          { tries: tries + 1 },
          { run: 'after', ms: 1000 * 2 ** tries, failed: 'told' },
        );
      }
      case 'unbrought':
        return go(state, { bring: 'refused' }, { said: `Nothing was brought: ${message.why}` });
      default:
        return assertNever(state, message, 'the shelf');
    }
  },
  io: {
    after: ({ ms }) =>
      new Promise((resolve) => setTimeout(resolve, ms)).then(() => {
        after();
        return { type: 'told', why: `the group is read again, ${ms} ms on` };
      }),
    bring: ({ g: group, apps }) =>
      bring(group, apps).then((answers) => ({
        type: 'brought',
        answers,
        why:
          answers.map((answer) => `${answer.app}${answer.already ? ' already' : ''}`).join(', ') ||
          'none ticked',
      })),
  },
});

/** @type {ShelfState} */
const FIRST = { at: { bring: 'idle' }, ticked: [], brought: [], open: false, said: '' };
/**
 * The shelf's props: the group, its lends and shelf as its last read
 * gives them, whether it was just joined here, and the page's `bring` and
 * `after`.
 * @template {ShelfGroup} G
 * @typedef {object} ShelfProps
 * @property {G} g
 * @property {ShelfLent[]} lent
 * @property {Shelved[]} shelf
 * @property {Offered[]} [copies] what the person's other groups carry and the shelf doesn't offer
 * @property {boolean} [joined]
 * @property {(g: G, apps: string[]) => Promise<Brought[]>} bring
 * @property {() => void} after
 * @property {Drawn} [more] what a page adds under the button: the other way to add something, where it has one
 * @property {string | null} [unpacked] why the starter pack's apps aren't offered, in words to act on (contract.js `Lends`)
 */

/**
 * @template {ShelfGroup} G
 * @param {ShelfProps<G>} props
 */
export function Shelf(props) {
  const [state, send] = useMachine('SHELF', SHELF(props.bring, props.after), FIRST);
  // Each read the page gives after a bring: what it brought and the read does not list yet.
  useEffect(() => {
    if (state.at.bring !== 'brought') return;
    const listed = on(props.g, props.lent);
    const missing = state.brought.filter((app) => !listed(app));
    send({ type: 'listed', missing, why: missing.join(', ') || 'all listed' });
  }, [props.lent]);
  return drawn(state, send, props);
}

// What of the shelf is in the group already, in one line however many, by
// name: an answer to someone who came to add one, where a line an app read
// as a dead end.
/** @param {string[]} names @param {string} name */
const already = (names, name) =>
  names.length > 0 &&
  html`<p>${list(names)} ${names.length > 1 ? 'are' : 'is'} already in ${name}.</p>`;

// An app as /shelf is asked for it.
const posted = (/** @type {Offered} */ app) => app.tick ?? app.name;

// `apps` to tick, under what is said of them, and what follows them; nothing where there are none.
/** @param {{ legend: string, apps: Offered[], s: ShelfState, send: (m: { type: 'tick', app: string, on: boolean }) => void, children?: Drawn }} props */
function Boxes({ legend, apps, s: state, send, children }) {
  const boxes = apps.map((app) => {
    const change = (/** @type {Targeted<HTMLInputElement>} */ ticked) =>
      send({ type: 'tick', app: posted(app), on: ticked.currentTarget.checked });
    return html`<${Tick}
      disabled=${state.at.bring === 'bringing'}
      on=${state.ticked.includes(posted(app))}
      change=${change}
    > ${app.called ?? spoken(app.name)}${app.words && `: ${app.words}`}<//>`;
  });
  return (
    apps.length > 0 && html`<fieldset><legend>${legend}</legend>${boxes}</fieldset>${children}`
  );
}

// `lent` and `shelf` as the group's last read gives them; `group` its id and name; `unpacked` why the pack's apps
// aren't among them, said above the boxes, so the list is never silently short.
/**
 * The shelf drawn from its state.
 * @template {ShelfGroup} G
 * @param {ShelfState} state
 * @param {Store<ShelfState, ShelfMessage<G>>['dispatch']} send
 * @param {Pick<ShelfProps<G>, 'g' | 'lent' | 'shelf' | 'copies' | 'joined' | 'more' | 'unpacked'>} props
 * @returns {Drawn}
 */
export function drawn(state, send, props) {
  const { g: group, lent, shelf, copies = [], joined, more, unpacked } = props;
  const name = group.name ?? 'your group';
  const listed = (/** @type {Shelved} */ app) => on(group, lent)(app.name);
  const left = (/** @type {Offered} */ app) => !listed(app) && !state.brought.includes(app.name);
  const offered = shelf.filter(left);
  const copied = copies.filter(left);
  const bringing = state.at.bring === 'bringing';
  const here = shelf.filter(listed).map((app) => spoken(app.name));
  // The shelf's apps are examples, to use or to change (docs/guide/apps.md,
  // "Make them your own"), and said so, never the list of what a group may
  // have. Then how, and what comes of it, in the words said after a bring
  // (`done`): the legend of the boxes it is about.
  const offering = `These are svrngs’s examples, to use or to change. Tick what you want and press the button: it goes in ${name}’s folder, and everyone in ${name} can open it in a few seconds.`;
  // How one is made, opened up and changed: the guide's ladder, after the
  // boxes and never in their legend, which is read with each box.
  const how = html`<p><a href="https://github.com/alexsbryan/svrngs/blob/main/docs/guide/examples.md">See how they’re made</a>, and how to change one.</p>`;
  const copying = `These are from your other groups. Tick what you want and press the button: a copy of the app goes in ${name}’s folder. What people put in it stays in the group it came from.`;
  /** @type {Offered[]} */
  const all = [...offered, ...copied];
  const apps = all.map(posted).filter((app) => state.ticked.includes(app));
  const doing = { state: bringing ? 'busy' : state.at.bring, said: state.said && ` ${state.said}` };
  const bringLine =
    (all.length > 0 || state.said) &&
    html`
      <p aria-live="polite">
        <${Act}
          words=${`Bring the ticked ones to ${name}`}
          doing=${doing}
          on=${{ type: 'bring', g: group, name, apps }}
          send=${send}
        />
        ${bringing && ' Bringing…'}
      </p>
    `;
  const section = html`
    <section>
      <h3>Bring things to the table</h3>
      ${already(here, name)}
      ${unpacked && html`<p>${unpacked}</p>`}
      <${Boxes} legend=${offering} apps=${offered} s=${state} send=${send}>${how}<//>
      <${Boxes} legend=${copying} apps=${copied} s=${state} send=${send} />
      ${bringLine}
      ${more}
    </section>
  `;
  if (!joined) return section;
  return html`
    <${Fold} summary=${`Bring more to ${name}`} fold="shelf" open=${state.open} send=${send}>
      ${section}
    <//>
  `;
}

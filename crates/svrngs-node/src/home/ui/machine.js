// SPDX-License-Identifier: AGPL-3.0-or-later
// The pages' one core, both pages' (svrn-docs
// rings/current/PAGE_STATE.md §3). A machine owns its page's state: views
// read it and `dispatch` a `message`, and never write it. `step(state, message)` is
// the page's, pure and synchronous, and answers the next state and the
// effects to run, as data; the edge's `io` runs each and answers one
// message, done, or `failed` with why, so nothing idles quietly. `state.at`
// holds one named state per region, each region a closed set (`states`), and
// a step that answers outside it is refused here (AGENTS.md 9). No DOM, no
// Preact, no clock, no storage, no state of the module's own.

/**
 * What every machine's state holds beside its page's own fields: `at`, one
 * named state per region, and `asked`, the number of the last read asked of
 * each kind (`ask`).
 * @typedef {{ at: Record<string, string>, asked?: Record<string, number> }} Core
 */

/**
 * An effect, as data: `run` names the io that runs it, and `failed` the
 * message it answers when it cannot, carrying `n`, the read it answers.
 * @typedef {{ run: string, failed?: string, n?: number }} Effect
 */

/**
 * What a step answers: the next state and the effects to run, or the same
 * state, nothing to run, and why it was refused.
 * @template State
 * @template {Effect} [E=Effect]
 * @typedef {{ state: State, effects: E[], refused?: string }} Step
 */

/**
 * The io of a machine: for each effect's `run`, the one function that runs
 * it and answers one message, or a promise of one.
 * @template {Effect} E
 * @template Message
 * @typedef {{ [Run in E['run']]: (effect: Extract<E, { run: Run }>) => Message | Promise<Message> }} Io
 */

/**
 * The key a message is taken by, as web/page/page.js `compose` looks it up:
 * a part's own message (ui/parts.js: Fold's `{ type: 'fold', fold }`,
 * Field's `{ type: 'typed', field }`) by its type and its part's name,
 * `fold acts`, `typed name`; every other by its type.
 * @template {{ type: string }} M
 * @typedef {M extends { fold: string } ? `${M['type']} ${M['fold']}` : M extends { field: string } ? `${M['type']} ${M['field']}` : M['type']} TakenBy
 */

/**
 * A table of steps, as each phone flow's `takes` (web/page/page.js
 * `compose`): for each message of `Message`, by the key it is taken by
 * (`TakenBy`), the one step that takes it, given that message's own type.
 * A message with no step, or a step for no message, fails `types`: the
 * check that a table is exhaustive, as `assertNever` is a `switch`'s.
 * @template State
 * @template {{ type: string }} Message
 * @template {Effect} [E=Effect]
 * @typedef {{ [M in Message as TakenBy<M>]: (s: State, m: M) => Step<State, E> }} Takes
 */

/**
 * The io as `machine` reads it, by an effect's `run`, which may name no
 * function: the one place a run and its effect are not paired by type, so
 * its effect is `any` (`Io` pairs them for every machine that declares one).
 * @template Message
 * @typedef {Partial<Record<string, (effect: any) => Message | Promise<Message>>>} Runners
 */

/**
 * A page's machine, `Machine<State, Message>`: each region of `State['at']`
 * with its closed set of named states, `step`, pure and synchronous, and the
 * `io` that runs the effects it answers.
 * @template {Core} State
 * @template {{ type: string, why?: string }} Message
 * @template {Effect} [E=Effect]
 * @typedef {object} Machine
 * @property {{ [Region in keyof State['at']]: readonly State['at'][Region][] }} states
 * @property {(state: State, message: Message) => Step<State, E>} step
 * @property {Io<E, Message>} io
 */

/**
 * A machine running: its state now, the one way to change it, and
 * `subscribe`, which answers the way to stop.
 * @template State
 * @template Message
 * @typedef {object} Store
 * @property {() => State} get
 * @property {(message: Message) => void} dispatch
 * @property {(changed: () => void) => () => void} subscribe
 */

/**
 * The next state, `at` naming the regions that move, and the effects to run.
 * @template {Core} State
 * @template {Effect} E
 * @param {State} state
 * @param {Partial<State['at']>} at
 * @param {Partial<State>} [patch]
 * @param {...E} effects
 * @returns {Step<State, E>}
 */
export const go = (state, at, patch = {}, ...effects) => ({
  state: { ...state, ...patch, at: { ...state.at, ...at } },
  effects,
});

/**
 * The same state, nothing run, and why: traced, never drawn over.
 * @template State
 * @param {State} state
 * @param {string} why
 * @returns {Step<State, never>}
 */
export const no = (state, why) => ({ state: state, effects: [], refused: why });

/**
 * One more read of `kind` asked: the counts to keep and this read's number.
 * @param {Pick<Core, 'asked'>} state
 * @param {string} kind
 * @param {number} [serial]
 * @returns {[Record<string, number>, number]}
 */
export const ask = (state, kind, serial = (state.asked?.[kind] ?? 0) + 1) => [
  { ...state.asked, [kind]: serial },
  serial,
];

/**
 * Why an answer to read `serial` of `kind` is older than the last asked, or ''.
 * @param {Core} state
 * @param {string} kind
 * @param {number | undefined} serial
 */
export const late = (state, kind, serial) =>
  serial === state.asked?.[kind]
    ? ''
    : `${kind} ${serial} answered after ${kind} ${state.asked?.[kind]} was asked`;

/**
 * The step of a page's one read of something in `region`: `start` asks it,
 * numbered, and an answer older than the last read asked is refused by name,
 * before any case takes it, with what its message carries. `done` answers it, at `at`, the `fields` it
 * carries kept; `unread` fails it. `taker` says whose step it is.
 * @param {{ region: string, start: string, reading: string, done: string, at: string, fields: string[], taker: string }} read
 * @returns {(state: any, message: any) => any}
 */
export const reads =
  ({ region, start, reading, done, at, fields, taker }) =>
  (state, message) => {
    const [asked, serial] = ask(state, region);
    const old = message.type === start ? '' : late(state, region, message.n);
    if (old) return no(state, old);
    const { type, ...carried } = message;
    if (type === start)
      return go(
        state,
        { [region]: reading },
        { asked },
        { ...carried, run: start, n: serial, failed: 'unread' },
      );
    if (message.type === done)
      return go(
        state,
        { [region]: at },
        Object.fromEntries(fields.map((field) => [field, message[field]])),
      );
    if (message.type === 'unread') return go(state, { [region]: 'unread' }, { why: message.why });
    return no(state, `${taker} takes no ${message.type}`);
  };

/**
 * The end of a step's `switch (message.type)`, where the compiler gives `message` the
 * type `never` once every case is taken: a message type a step declares and
 * no case takes fails `types` here. A message no type foresaw, such as an
 * io's answer the page does not declare, still reaches it as the page runs,
 * and is refused with why, as every refusal is: "`taker` takes no <type>".
 * @template State
 * @param {State} state
 * @param {never} message
 * @param {string} taker
 * @returns {Step<State, never>}
 */
export const assertNever = (state, message, taker) =>
  no(state, `${taker} takes no ${/** @type {{ type: string }} */ (message).type}`);

/**
 * A machine named `name` (its trace's prefix), from `state`, `first` run as it starts.
 * @template {Core} State
 * @template {{ type: string, why?: string }} Message
 * @template {Effect} E
 * @param {string} name
 * @param {Machine<State, Message, E>} machine
 * @param {State} state
 * @param {E[]} [first]
 * @returns {Store<State, Message>}
 */
export function machine(name, { states, step, io }, state, first = []) {
  const subs = new Set();
  const regions = /** @type {(keyof State['at'] & string)[]} */ (Object.keys(states));
  /** @param {State} current */
  const where = (current) => regions.map((region) => current.at[region]).join('/');
  // Each effect after the step that gave it, in its order; whatever it
  // answers but a message (a rejection, a throw, no io, nothing) is its
  // `failed` message with why.
  /** @param {E[]} effects */
  const run = (effects) =>
    effects.forEach((effect) => {
      const runner = /** @type {Runners<Message>} */ (io)[effect.run];
      Promise.resolve()
        .then(() => {
          if (!runner) throw new Error(`nothing here runs ${effect.run}`);
          return runner(effect);
        })
        // Typed as a runner answers, though an io that breaks its type answers nothing.
        .then(
          (/** @type {Message | undefined} */ message) =>
            message ?? Promise.reject(new Error(`${effect.run} answered nothing`)),
        )
        // Its `failed` message, which no type here can show its machine's
        // Message declares: a step that does not take it refuses it, by name.
        .then(dispatch, (error) =>
          dispatch(
            /** @type {Message} */ (
              /** @type {unknown} */ ({
                type: effect.failed,
                n: effect.n,
                why: error?.message ?? String(error),
              })
            ),
          ),
        );
    });
  // Why a step's answer is refused: the step's own `refused`, else a
  // region `next` is in that is not one of its region's closed set.
  /**
   * @param {string | undefined} refused
   * @param {State} next
   */
  const refusal = (refused, next) => {
    if (refused) return refused;
    const out = regions.find(
      (region) => !(/** @type {readonly unknown[]} */ (states[region]).includes(next.at[region])),
    );
    return out && `${out} ${next.at[out]} is not one of ${states[out].join(', ')}`;
  };
  // The one trace of every step and refusal, both pages', to their sink
  // (ui/trace.js), as web/store.js:88 traces to it too.
  /** @param {Message} message */
  function dispatch(message) {
    const { state: next, effects, refused } = step(state, message);
    const why = refusal(refused, next);
    if (why)
      return globalThis.__trace?.(`${name}: ${message.type} refused in ${where(state)}: ${why}`);
    const running = effects.length
      ? `, running ${effects.map((effect) => effect.run).join(', ')}`
      : '';
    globalThis.__trace?.(
      `${name}: ${message.type}${message.why ? ` (${message.why})` : ''}: ${where(state)} -> ${where(next)}${running}`,
    );
    if (next !== state) {
      state = next;
      subs.forEach((listener) => listener());
    }
    run(effects);
  }
  run(first);
  return {
    get: () => state,
    dispatch,
    subscribe: (listener) => {
      subs.add(listener);
      return () => subs.delete(listener);
    },
  };
}

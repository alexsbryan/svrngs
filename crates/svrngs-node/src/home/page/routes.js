// SPDX-License-Identifier: AGPL-3.0-or-later
// The home page's edge: each request it makes of this computer's routes,
// and how a route's refusal is said. A feature's `io` calls these; no step
// and no view does. A route's answer is the JSON its server writes (`any`),
// typed where it is read, by the reader that knows its route.

// What a route refused for the page's lapsed session (home.rs:198,
// session.rs `refused`) is said as: how to open the page again.
export const ENDED =
  'this page’s session has ended. Open svrngs from Start, Applications, or your applications menu, or run svrngs open in a terminal';

// A response's JSON, or `{}` where it has none, so a refusal with no body
// is said by its status.
/**
 * @param {Response} response
 * @returns {Promise<{ error?: string } & Record<string, any>>}
 */
const read = (response) => response.json().catch(() => ({}));

// A refusal in the route's own words, else by its status, with the groups
// it names to open (home.rs `opening`), when it names any.
/**
 * @param {Response} response
 * @param {{ error?: string, groups?: [id: string, name: string][] }} answer
 */
export const refusal = (response, answer) =>
  Object.assign(new Error(answer.error || `answered ${response.status}`), {
    groups: answer.groups,
  });

// `body` posted as JSON to `path`: the response, and its JSON as `read`
// answers it, whatever its status, for a reader that reads a refusal's
// body itself.
/**
 * @param {string} path
 * @param {unknown} body
 */
export async function sent(path, body) {
  const response = await fetch(path, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(body),
  });
  return { response, answer: await read(response) };
}

// `body` posted as JSON to `path`: its answer, or its words when it refuses.
/**
 * @param {string} path
 * @param {unknown} body
 * @returns {Promise<any>}
 */
export async function post(path, body) {
  const { response, answer } = await sent(path, body);
  if (response.ok) return answer;
  throw refusal(response, answer);
}

// This computer's svrngs's epoch, 16 random bytes each start draws
// (session.rs `Sessions::new`, once per node.rs `start_on`): none where it
// does not answer, or refuses.
/** @returns {Promise<string | null>} */
export const epoch = () =>
  fetch('/svrngs-session-epoch', { cache: 'no-store' })
    .then((answer) => (answer.ok ? answer.text() : null))
    .catch(() => null);

// Once this computer's svrngs answers under an epoch other than `was`, read
// before it stopped, so the old one's last answers never count. Asked each
// half second, for a minute at most; unanswered, the next turn asks again.
/** @param {string | null} was */
export async function back(was) {
  for (let i = 0; i < 120; i++) {
    await new Promise((resolve) => setTimeout(resolve, 500));
    const now = await epoch();
    if (now !== null && now !== was) return;
  }
  throw new Error('this page did not hear from svrngs again');
}

// An `io`'s answer once its act changed what HOME's read shows: HOME told
// to read the groups and the list again, then the message `say` makes of
// the route's answer.
/**
 * @template Answer, Message
 * @param {(message: { type: 'again' }) => void} home
 * @param {(answer: Answer) => Message} say
 * @returns {(answer: Answer) => Message}
 */
export const again = (home, say) => (answer) => {
  home({ type: 'again' });
  return say(answer);
};

// An `io` effect that has HOME read the groups again and says so: asked by
// the sections whose own act changed what the groups' read shows.
/**
 * @param {(message: { type: 'again' }) => void} home
 * @returns {(effect?: unknown) => { type: 'told', why: string }}
 */
export const groupsAgain = (home) =>
  again(home, () => ({ type: 'told', why: 'the groups read again' }));

// A route's answer, or its words when it refuses, never read as empty;
// refused for the page's lapsed session, said as `ENDED`.
/**
 * @param {string} path
 * @returns {Promise<any>}
 */
export async function get(path) {
  const response = await fetch(path);
  if (response.ok) return response.json();
  if (response.status === 401) throw new Error(ENDED);
  throw refusal(response, await read(response));
}

// SPDX-License-Identifier: AGPL-3.0-or-later
// What an answer means to the page, apart from the page so its tests need no browser.
export const AWAY =
  'The computer with these notes can’t be reached right now. It may be asleep or off: try again once it’s awake.';
export const NONE = 'No Markdown notes in this folder yet.';

// Notes' own answer as `{ body }`, else `{ words }` to show in its place. An answer svrngs gave in
// place of Notes carries x-svrngs-refused (docs/guide/build.md); `away` is a computer that didn't answer.
/** @param {Response} res */
export async function answerOf(res) {
  const kind = res.headers.get('x-svrngs-refused');
  if (kind) {
    const said = await res.text();
    if (kind === 'away') return { words: AWAY };
    try {
      return { words: JSON.parse(said).error ?? said };
    } catch {
      return { words: said };
    }
  }
  const body = await res.json().catch(() => null);
  if (!body) return { words: 'Notes didn’t answer as expected. Try again.' };
  return res.ok ? { body } : { words: body.words, status: res.status };
}

// A fetch that failed outright reached no computer: said as one that can't be reached, never as no notes.
/** @param {string} url @param {RequestInit} [init] */
export async function ask(url, init) {
  try {
    return await answerOf(await fetch(url, init));
  } catch (error) {
    console.debug('notes: no answer', error);
    return { words: AWAY };
  }
}

// What the list says above its notes: why there are none, or that some aren't listed.
/** @param {{ words?: string, body?: { notes: unknown[], more: boolean } }} answer */
export function listSays(answer) {
  if (answer.words) return answer.words;
  if (answer.body?.more) return 'Only the most recently changed notes are listed here.';
  return answer.body?.notes.length ? '' : NONE;
}
